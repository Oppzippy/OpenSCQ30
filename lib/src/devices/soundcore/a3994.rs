use std::collections::HashMap;

use crate::devices::soundcore::{
    a3994::{packets::inbound::A3994StateUpdatePacket, state::A3994State},
    common::{
        device::fetch_state_from_state_update_packet,
        macros::soundcore_device,
        packet::outbound::{RequestState, ToPacket},
    },
};

mod packets;
mod state;

// The state update packet has the same header, battery, firmware and serial number layout as the
// A3949, but the equalizer, button and gaming mode fields are all zero, so only the read-only
// values are exposed.
soundcore_device!(
    A3994State,
    async |packet_io| {
        fetch_state_from_state_update_packet::<A3994State, A3994StateUpdatePacket>(packet_io).await
    },
    async |builder| {
        builder.module_collection().add_state_update();

        builder.serial_number_and_dual_firmware_version();
        builder.tws_status();
        builder.dual_battery(5);
    },
    {
        HashMap::from([(
            RequestState::COMMAND,
            A3994StateUpdatePacket::default().to_packet(),
        )])
    },
);

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use crate::{
        DeviceModel,
        devices::soundcore::common::{
            device::{SoundcoreDeviceConfig, test_utils::TestSoundcoreDevice},
            packet,
        },
        settings::SettingId,
    };

    async fn device_with_state_update_body(body: Vec<u8>) -> TestSoundcoreDevice {
        TestSoundcoreDevice::new(
            super::device_registry,
            DeviceModel::SoundcoreA3994,
            HashMap::from([(
                packet::Command([1, 1]),
                packet::Inbound::new(packet::Command([1, 1]), body),
            )]),
            SoundcoreDeviceConfig::default(),
        )
        .await
    }

    // header (4 bytes), firmware (2x5), serial (16), then zeros and unknown bytes
    fn body(header: [u8; 6]) -> Vec<u8> {
        let mut body = header.to_vec();
        body.extend(*b"00.3100.31");
        body.extend(*b"3994ABCDEF123456");
        body.extend([0; 22]);
        body.extend([
            10, 255, 255, 99, 102, 255, 255, 255, 255, 255, 49, 0, 1, 1, 2, 0, 0, 0, 0, 0,
        ]);
        body
    }

    #[tokio::test(start_paused = true)]
    async fn both_earbuds_out_of_case_matches_soundcore_app() {
        let device = device_with_state_update_body(body([0, 1, 5, 5, 0, 0])).await;
        device.assert_setting_values([
            (SettingId::BatteryLevelLeft, "5/5".into()),
            (SettingId::BatteryLevelRight, "5/5".into()),
            (SettingId::IsChargingLeft, "No".into()),
            (SettingId::IsChargingRight, "No".into()),
            (SettingId::FirmwareVersionLeft, "00.31".into()),
            (SettingId::FirmwareVersionRight, "00.31".into()),
            (SettingId::SerialNumber, "3994ABCDEF123456".into()),
        ]);
    }

    #[tokio::test(start_paused = true)]
    async fn left_earbud_in_case_reports_unavailable_battery() {
        let device = device_with_state_update_body(body([1, 0, 255, 5, 0, 0])).await;
        device.assert_setting_values([
            (SettingId::BatteryLevelRight, "5/5".into()),
            (SettingId::FirmwareVersionLeft, "00.31".into()),
        ]);
    }
}
