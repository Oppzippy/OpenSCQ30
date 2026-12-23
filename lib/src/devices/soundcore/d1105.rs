use std::collections::HashMap;

use crate::devices::soundcore::{
    common::{
        device::fetch_state_from_state_update_packet,
        macros::soundcore_device,
        modules::{
            case_battery_level::CaseBatteryLevelConfiguration,
            dual_battery_level::DualBatteryLevelConfiguration,
        },
        packet::outbound::{RequestState, ToPacket},
    },
    d1105::{packets::inbound::D1105StateUpdatePacket, state::D1105State},
};

mod packets;
mod state;

soundcore_device!(
    D1105State,
    async |packet_io| {
        fetch_state_from_state_update_packet::<D1105State, D1105StateUpdatePacket>(packet_io).await
    },
    async |builder| {
        builder.module_collection().add_state_update();

        // The button actions are in the state update packet, but the device acknowledges the usual
        // set button action command (04 81) without applying it, so they are not exposed.
        builder.disable_all_buttons();

        builder.low_battery_prompt();

        builder.tws_status();
        // As with the original AeroClip, battery levels are 0 to 9, where 0 means 10% and 9 means
        // 100%.
        builder.dual_battery_level_custom(DualBatteryLevelConfiguration {
            max_level: 10,
            level_offset: 1,
        });
        builder.case_battery_level_custom(CaseBatteryLevelConfiguration {
            max_level: 10,
            level_offset: 1,
        });
        builder.serial_number_and_dual_firmware_version();
    },
    {
        HashMap::from([(
            RequestState::COMMAND,
            D1105StateUpdatePacket::default().to_packet(),
        )])
    },
);

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use nom_language::error::VerboseError;

    use crate::{
        DeviceModel,
        devices::soundcore::common::{
            device::{SoundcoreDeviceConfig, test_utils::TestSoundcoreDevice},
            packet::{self, inbound::FromPacketBody, outbound::ToPacket},
        },
        settings::SettingId,
    };

    use super::packets::inbound::D1105StateUpdatePacket;

    // Read from a real AeroClip 2 on firmware 07.62. The serial number, the address in tag 0x39 and
    // the value of tag 0x33 are replaced.
    const STATE_UPDATE_BODY: &[u8] = &[
        1, 1, 0, 2, 1, 1, 3, 2, 0, 8, 4, 2, 0, 8, 5, 5, 48, 55, 46, 54, 50, 6, 5, 48, 55, 46, 54,
        50, 7, 16, 49, 49, 48, 53, 48, 48, 48, 48, 48, 48, 48, 48, 48, 48, 48, 48, 8, 2, 0, 2, 9,
        5, 48, 49, 46, 51, 51, 10, 1, 49, 11, 2, 0, 0, 12, 32, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 13, 2, 6, 6, 15, 2, 2, 3, 17,
        2, 19, 19, 19, 2, 15, 15, 14, 2, 6, 6, 16, 2, 3, 3, 18, 2, 19, 19, 20, 2, 15, 15, 25, 2, 1,
        0, 32, 14, 255, 1, 0, 1, 1, 3, 0, 0, 0, 0, 0, 0, 0, 1, 26, 1, 18, 27, 3, 8, 32, 2, 28, 1,
        2, 39, 3, 255, 255, 255, 44, 3, 1, 0, 0, 47, 1, 1, 48, 1, 2, 49, 1, 0, 51, 6, 0, 0, 0, 0,
        0, 0, 52, 66, 5, 1, 205, 204, 204, 63, 0, 0, 96, 66, 113, 61, 138, 63, 1, 133, 235, 153,
        64, 0, 0, 170, 66, 205, 204, 204, 62, 1, 195, 245, 104, 191, 0, 128, 150, 67, 102, 102, 54,
        64, 1, 154, 153, 249, 191, 0, 8, 19, 70, 195, 245, 232, 63, 2, 72, 225, 186, 64, 0, 16, 53,
        70, 174, 71, 225, 62, 53, 1, 0, 57, 7, 0, 0, 0, 0, 0, 0, 0, 60, 1, 100, 86, 2, 255, 255,
        87, 2, 255, 255, 80, 5, 1, 0, 30, 0, 0,
    ];

    async fn test_device(body: Vec<u8>) -> TestSoundcoreDevice {
        TestSoundcoreDevice::new(
            super::device_registry,
            DeviceModel::SoundcoreD1105,
            HashMap::from([(
                packet::Command([1, 1]),
                packet::Inbound::new(packet::Command([1, 1]), body),
            )]),
            SoundcoreDeviceConfig::default(),
        )
        .await
    }

    #[tokio::test(start_paused = true)]
    async fn parses_state_update_packet_from_real_device() {
        let device = test_device(STATE_UPDATE_BODY.to_vec()).await;
        device.assert_setting_values([
            (SettingId::ButtonsEnabled, true.into()),
            (SettingId::LowBatteryPrompt, true.into()),
            (SettingId::TwsStatus, "Connected".into()),
            (SettingId::HostDevice, "Left".into()),
            (SettingId::BatteryLevelLeft, "9/10".into()),
            (SettingId::BatteryLevelRight, "9/10".into()),
            (SettingId::CaseBatteryLevel, "3/10".into()),
            (SettingId::FirmwareVersionLeft, "07.62".into()),
            (SettingId::FirmwareVersionRight, "07.62".into()),
            (SettingId::SerialNumber, "1105000000000000".into()),
        ]);
    }

    // A real device applies both of these, which was checked by reading the state back.
    #[tokio::test(start_paused = true)]
    async fn flags_are_set_with_the_same_commands_as_other_devices() {
        let mut device = test_device(STATE_UPDATE_BODY.to_vec()).await;
        device
            .assert_set_settings_response(
                vec![(SettingId::ButtonsEnabled, false.into())],
                vec![packet::Outbound::new(
                    packet::Command([0x10, 0x94]),
                    vec![1],
                )],
            )
            .await;
        device
            .assert_set_settings_response(
                vec![(SettingId::LowBatteryPrompt, false.into())],
                vec![packet::Outbound::new(
                    packet::Command([0x10, 0x82]),
                    vec![0],
                )],
            )
            .await;
    }

    #[test]
    fn state_update_packet_round_trips() {
        let (_, packet) =
            D1105StateUpdatePacket::take::<VerboseError<_>>(STATE_UPDATE_BODY).unwrap();
        let (_, reparsed) =
            D1105StateUpdatePacket::take::<VerboseError<_>>(&packet.to_packet().body).unwrap();
        assert_eq!(packet, reparsed);
    }

    #[test]
    fn truncated_state_update_packet_is_an_error() {
        let truncated = &STATE_UPDATE_BODY[..STATE_UPDATE_BODY.len() - 1];
        D1105StateUpdatePacket::take::<VerboseError<_>>(truncated).unwrap_err();
    }
}
