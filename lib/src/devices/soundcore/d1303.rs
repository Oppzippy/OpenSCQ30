use std::collections::HashMap;

use crate::devices::soundcore::{
    common::{
        macros::soundcore_device,
        modules::dual_battery_level::DualBatteryLevelConfiguration,
        packet::{
            inbound::TryToPacket,
            outbound::{RequestState, ToPacket},
        },
    },
    d1301,
    d1303::{packets::inbound::D1303StateUpdatePacket, state::D1303State},
};

mod modules;
mod packets;
mod state;
mod structures;

// The Sleep Earbuds 4 understand most of the Sleep A30's commands, but report their state in a
// different format (see packets::inbound::state_update).
soundcore_device!(
    D1303State,
    async |packet_io| {
        let state_update_packet: D1303StateUpdatePacket = packet_io
            .send_with_response(&RequestState.to_packet())
            .await?
            .try_to_packet()?;
        Ok(D1303State::new(state_update_packet))
    },
    async |builder| {
        builder.module_collection().add_state_update();

        builder.d1303_tap_controls_disabled();
        builder.button_configuration(&d1301::BUTTON_CONFIGURATION_SETTINGS);

        // misc
        builder.d1303_auto_stop_timer();
        builder.d1303_auto_switch_once_asleep();

        // misc: prompts
        builder.d1303_incoming_calls_during_bluetooth_mode();
        builder.low_battery_prompt();
        builder.d1303_auto_power_off_prompt();
        builder.d1303_listening_mode_prompt();
        builder.d1303_noise_canceling_prompt();

        // info
        builder.tws_status();
        builder.dual_battery_level_custom(DualBatteryLevelConfiguration {
            max_level: 100,
            level_offset: 0,
        });
        builder.serial_number_and_dual_firmware_version();
    },
    {
        HashMap::from([(
            RequestState::COMMAND,
            D1303StateUpdatePacket::default().to_packet(),
        )])
    },
);

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    use crate::{
        DeviceModel,
        devices::soundcore::common::{
            device::{SoundcoreDeviceConfig, test_utils::TestSoundcoreDevice},
            packet,
        },
        settings::SettingId,
    };

    /// State update packet from a Sleep Earbuds 4, with serial number, firmware versions and an
    /// address (tag 0x29) replaced.
    const STATE_UPDATE_BODY: &[u8] = &[
        160, 2, 1, 2, 161, 2, 171, 205, 1, 1, 0, 2, 1, 1, 3, 2, 0, 100, 4, 2, 0, 100, 5, 5, 48, 49,
        46, 48, 48, 6, 5, 48, 49, 46, 48, 48, 7, 16, 49, 51, 48, 51, 48, 48, 48, 48, 48, 48, 48,
        48, 48, 48, 48, 48, 8, 2, 0, 80, 9, 5, 48, 49, 46, 48, 48, 10, 1, 113, 15, 2, 13, 13, 16,
        2, 8, 8, 17, 2, 1, 1, 18, 2, 0, 0, 26, 2, 113, 0, 27, 4, 0, 0, 0, 1, 31, 2, 0, 0, 32, 74,
        33, 0, 0, 7, 0, 3, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 144, 0, 0,
        0, 0, 0, 0, 4, 3, 0, 144, 0, 0, 0, 0, 0, 0, 4, 4, 0, 144, 0, 0, 0, 0, 0, 0, 4, 5, 0, 144,
        0, 0, 0, 0, 0, 0, 4, 6, 0, 144, 0, 0, 0, 0, 0, 0, 4, 33, 1, 1, 36, 3, 0, 0, 0, 40, 1, 0,
        41, 6, 0, 0, 0, 0, 0, 0, 42, 1, 1, 47, 1, 0, 96, 1, 0, 64, 1, 0, 81, 7, 0, 20, 0, 0, 0, 0,
        0,
    ];

    async fn test_device() -> TestSoundcoreDevice {
        TestSoundcoreDevice::new(
            super::device_registry,
            DeviceModel::SoundcoreD1303,
            HashMap::from([(
                packet::Command([1, 1]),
                packet::Inbound::new(packet::Command([1, 1]), STATE_UPDATE_BODY.to_vec()),
            )]),
            SoundcoreDeviceConfig::default(),
        )
        .await
    }

    #[tokio::test(start_paused = true)]
    async fn settings_match_soundcore_app() {
        let device = test_device().await;
        device.assert_setting_values([
            (SettingId::BatteryLevelLeft, "100/100".into()),
            (SettingId::BatteryLevelRight, "100/100".into()),
            (SettingId::AutoStopTimer, false.into()),
            (SettingId::AutoStopTimerDuration, 20.into()),
            (SettingId::AutoSwitchOnceAsleep, "PlayLocalAudio".into()),
            (SettingId::ButtonsEnabled, true.into()),
            (SettingId::LeftDoublePress, Some("ChangeMode").into()),
            (SettingId::RightDoublePress, Some("NoiseCanceling").into()),
            (SettingId::LeftTriplePress, Some("VolumeDown").into()),
            (SettingId::RightTriplePress, Some("VolumeUp").into()),
            (SettingId::IncomingCallsDuringBluetoothMode, false.into()),
            (SettingId::LowBatteryPrompt, false.into()),
            (SettingId::AutoPowerOffPrompt, false.into()),
            (SettingId::NoiseCancelingPrompt, true.into()),
            (SettingId::ListeningModePrompt, true.into()),
            (SettingId::FirmwareVersionLeft, "01.00".into()),
            (SettingId::FirmwareVersionRight, "01.00".into()),
            (SettingId::SerialNumber, "1303000000000000".into()),
        ]);
    }

    /// Commands and bodies as the official app sent them (HCI capture).
    #[tokio::test(start_paused = true)]
    async fn set_settings_send_the_same_packets_as_the_app() {
        let mut device = test_device().await;
        device
            .assert_set_settings_response(
                vec![(SettingId::IncomingCallsDuringBluetoothMode, true.into())],
                vec![packet::Outbound::new(
                    packet::Command([0x10, 0x75]),
                    vec![1],
                )],
            )
            .await;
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
                vec![(SettingId::LowBatteryPrompt, true.into())],
                vec![packet::Outbound::new(
                    packet::Command([0x10, 0x82]),
                    vec![1],
                )],
            )
            .await;
        device
            .assert_set_settings_response(
                vec![(SettingId::ListeningModePrompt, false.into())],
                vec![packet::Outbound::new(
                    packet::Command([0x10, 0x9f]),
                    vec![0],
                )],
            )
            .await;
        device
            .assert_set_settings_response(
                vec![(SettingId::NoiseCancelingPrompt, false.into())],
                vec![packet::Outbound::new(
                    packet::Command([0x10, 0x77]),
                    vec![0],
                )],
            )
            .await;
        device
            .assert_set_settings_response(
                vec![(SettingId::AutoPowerOffPrompt, true.into())],
                vec![packet::Outbound::new(
                    packet::Command([0x10, 0x9e]),
                    vec![1],
                )],
            )
            .await;
        device
            .assert_set_settings_response(
                vec![
                    (SettingId::AutoStopTimer, true.into()),
                    (SettingId::AutoStopTimerDuration, 10.into()),
                ],
                vec![packet::Outbound::new(
                    packet::Command([0x15, 0x85]),
                    vec![1, 10, 0],
                )],
            )
            .await;
        // The app sent [1, 0, 0x86] (right, double press, previous action in the high nibble).
        device
            .assert_set_settings_response(
                vec![(SettingId::RightDoublePress, Some("PlayPause").into())],
                vec![packet::Outbound::new(
                    packet::Command([0x04, 0x81]),
                    vec![1, 0, 0x86],
                )],
            )
            .await;
    }

    /// The app sent 2 for keep playing, 1 for local audio and 0 for stop. On the Sleep A30, 0 would
    /// keep playing.
    #[tokio::test(start_paused = true)]
    async fn auto_switch_once_asleep_sends_the_same_packets_as_the_app() {
        let mut device = test_device().await;
        for (value, byte) in [("KeepAudio", 2), ("PlayLocalAudio", 1), ("PauseAudio", 0)] {
            device
                .assert_set_settings_response(
                    vec![(SettingId::AutoSwitchOnceAsleep, value.into())],
                    vec![packet::Outbound::new(
                        packet::Command([0x15, 0x8f]),
                        vec![byte],
                    )],
                )
                .await;
        }
    }

    #[test]
    fn parses_auto_switch_once_asleep() {
        use crate::devices::soundcore::common::packet::inbound::FromPacketBody;
        use nom_language::error::VerboseError;
        use structures::AutoSwitchOnceAsleep;

        let tag_index = STATE_UPDATE_BODY
            .windows(5)
            .position(|bytes| bytes == [33, 1, 1, 36, 3])
            .expect("the packet contains tag 0x21");
        for (byte, expected) in [
            (0, AutoSwitchOnceAsleep::PauseAudio),
            (1, AutoSwitchOnceAsleep::PlayLocalAudio),
            (2, AutoSwitchOnceAsleep::KeepAudio),
        ] {
            let mut body = STATE_UPDATE_BODY.to_vec();
            body[tag_index + 2] = byte;
            let (_, packet) = D1303StateUpdatePacket::take::<VerboseError<_>>(&body).unwrap();
            assert_eq!(expected, packet.auto_switch_once_asleep);
        }
    }

    #[test]
    fn state_update_packet_round_trips() {
        use crate::devices::soundcore::common::packet::inbound::FromPacketBody;
        use nom_language::error::VerboseError;

        let (_, packet) =
            D1303StateUpdatePacket::take::<VerboseError<_>>(STATE_UPDATE_BODY).unwrap();
        let (_, reparsed) =
            D1303StateUpdatePacket::take::<VerboseError<_>>(&packet.to_packet().body).unwrap();
        assert_eq!(packet, reparsed);
    }
}
