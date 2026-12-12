use std::collections::HashMap;

use uuid::uuid;

use crate::connection::RfcommServiceSelectionStrategy;
use crate::devices::soundcore::a3118::packets::inbound::A3118StateUpdatePacket;
use crate::devices::soundcore::a3118::state::A3118State;
use crate::devices::soundcore::common::device::SoundcoreDeviceConfig;
use crate::devices::soundcore::common::macros::soundcore_device;
use crate::devices::soundcore::common::packet::{self, inbound::TryToPacket, outbound::ToPacket};

mod modules;
mod packets;
mod state;
mod structures;

soundcore_device!(
    A3118State,
    async |packet_io| {
        let state_update_packet: A3118StateUpdatePacket = packet_io
            .send_with_response(&packets::outbound::request_state())
            .await?
            .try_to_packet()?;
        Ok(A3118State::from(state_update_packet))
    },
    async |builder| {
        // No state update handler: the device has only been seen sending its state when asked for it
        builder.a3118_equalizer().await;
        builder.a3118_volume(31);
        builder.a3118_voice_prompt();
        builder.a3118_bass_up();
        builder.a3118_auto_power_off();
        builder.a3118_power_off();
        builder.single_battery(5);
        builder.serial_number_and_firmware_version();
    },
    {
        HashMap::from([(
            packets::outbound::REQUEST_STATE_COMMAND,
            A3118StateUpdatePacket::default().to_packet(),
        )])
    },
    CONFIG,
);

const CONFIG: SoundcoreDeviceConfig = SoundcoreDeviceConfig {
    checksum_kind: packet::ChecksumKind::Suffix,
    // The device also exposes ...7c3118, but the Soundcore app uses this one
    rfcomm_service_selection_strategy: RfcommServiceSelectionStrategy::Constant(uuid!(
        "0cf12d31-fac3-4553-bd80-d6832e7b3118"
    )),
};

#[cfg(test)]
mod tests {
    use std::{borrow::Cow, sync::Arc, time::Duration};

    use macaddr::MacAddr6;
    use tokio::sync::mpsc;

    use crate::{
        DeviceModel,
        api::device::{OpenSCQ30Device, OpenSCQ30DeviceRegistry},
        connection_backend::mock::rfcomm::MockRfcommBackend,
        devices::soundcore::{
            a3118::packets::{
                inbound::{A3118VolumePacket, BASS_UP_UPDATE_COMMAND},
                outbound::{
                    POWER_OFF_COMMAND, REQUEST_STATE_COMMAND, SET_AUTO_POWER_OFF_COMMAND,
                    SET_BASS_UP_COMMAND, SET_EQUALIZER_COMMAND, SET_VOICE_PROMPT_COMMAND,
                    SET_VOLUME_COMMAND,
                },
            },
            common::device::test_utils::TestSoundcoreDevice,
        },
        settings::{self, SettingId},
        storage::OpenSCQ30Database,
    };

    use super::*;

    /// State update packet captured from a real device, with the serial number replaced
    fn captured_state_packet() -> packet::Inbound {
        state_packet(
            0xfe, // custom
            [0x86, 0x65, 0x43, 0x38, 0x5f, 0x60, 0x87, 0x87, 0x60],
        )
    }

    fn state_packet(equalizer_preset_id: u8, equalizer_bands: [u8; 9]) -> packet::Inbound {
        packet::Inbound::new(
            REQUEST_STATE_COMMAND,
            [
                0x03, // battery level
                0x00, // is charging
                0x00, // bass up
                equalizer_preset_id,
            ]
            .into_iter()
            .chain(equalizer_bands)
            .chain([
                0x00, // unknown
                0x0d, // volume
                0x01, // voice prompt
                0x02, // auto power off (30 minutes)
            ])
            .chain(*b"00.55") // firmware version
            .chain(*b"ABCDEFABCDEFABCD") // serial number
            .collect(),
        )
    }

    async fn test_device() -> TestSoundcoreDevice {
        TestSoundcoreDevice::new(
            super::device_registry,
            DeviceModel::SoundcoreA3118,
            HashMap::from([(REQUEST_STATE_COMMAND, captured_state_packet())]),
            CONFIG,
        )
        .await
    }

    #[tokio::test(start_paused = true)]
    async fn parses_captured_state_update_packet() {
        let device = test_device().await;

        device.assert_setting_values([
            (SettingId::BatteryLevel, Cow::from("3/5").into()),
            (SettingId::IsCharging, Cow::from("No").into()),
            (SettingId::Volume, 13.into()),
            (SettingId::VoicePrompt, true.into()),
            (SettingId::BassUp, false.into()),
            (SettingId::AutoPowerOff, Cow::from("ThirtyMinutes").into()),
            (SettingId::FirmwareVersion, Cow::from("00.55").into()),
            (
                SettingId::SerialNumber,
                Cow::from("ABCDEFABCDEFABCD").into(),
            ),
            (
                SettingId::PresetEqualizerProfile,
                settings::Value::OptionalString(None),
            ),
            (
                SettingId::VolumeAdjustments,
                settings::Value::I16Vec(vec![54, 21, -13, -24, 15, 16, 55, 55, 16]),
            ),
        ]);
    }

    /// While a preset is selected, the device reports the custom volume adjustments, not the preset's
    #[tokio::test(start_paused = true)]
    async fn parses_state_update_packet_with_preset_selected() {
        let device = TestSoundcoreDevice::new(
            super::device_registry,
            DeviceModel::SoundcoreA3118,
            HashMap::from([(
                REQUEST_STATE_COMMAND,
                state_packet(
                    0x00, // anker signature
                    [0x7d, 0x65, 0x3c, 0x35, 0x5c, 0x60, 0x86, 0x86, 0x60],
                ),
            )]),
            CONFIG,
        )
        .await;

        device.assert_setting_values([
            (
                SettingId::PresetEqualizerProfile,
                Some("AnkerSignature").into(),
            ),
            (
                SettingId::VolumeAdjustments,
                settings::Value::I16Vec(vec![45, 21, -20, -27, 12, 16, 54, 54, 16]),
            ),
        ]);
    }

    /// Replays the soundcore app's packets from a capture: selecting each preset in turn, then
    /// switching back to custom
    #[tokio::test(start_paused = true)]
    async fn switching_presets_matches_soundcore_app() {
        let custom_bands = [0x7d, 0x65, 0x3c, 0x35, 0x5c, 0x60, 0x86, 0x86, 0x60];
        let custom_volume_adjustments =
            settings::Value::I16Vec(vec![45, 21, -20, -27, 12, 16, 54, 54, 16]);
        let mut device = TestSoundcoreDevice::new(
            super::device_registry,
            DeviceModel::SoundcoreA3118,
            HashMap::from([(REQUEST_STATE_COMMAND, state_packet(0xfe, custom_bands))]),
            CONFIG,
        )
        .await;

        for (preset_name, preset_id) in [
            ("AnkerSignature", 0x00),
            ("Voice", 0x01),
            ("TrebleBoost", 0x02),
            ("Balanced", 0x03),
        ] {
            device
                .assert_set_settings_response(
                    vec![(SettingId::PresetEqualizerProfile, Some(preset_name).into())],
                    vec![packet::Outbound::new(
                        SET_EQUALIZER_COMMAND,
                        vec![preset_id, 0, 0, 0, 0, 0, 0, 0, 0, 0],
                    )],
                )
                .await;
            // the custom volume adjustments are kept, matching what the device reports
            device.assert_setting_values([
                (SettingId::PresetEqualizerProfile, Some(preset_name).into()),
                (
                    SettingId::VolumeAdjustments,
                    custom_volume_adjustments.clone(),
                ),
            ]);
        }

        // switching back to custom restores the custom volume adjustments
        device
            .assert_set_settings_response(
                vec![(
                    SettingId::PresetEqualizerProfile,
                    settings::Value::OptionalString(None),
                )],
                vec![packet::Outbound::new(
                    SET_EQUALIZER_COMMAND,
                    [0xfe].into_iter().chain(custom_bands).collect(),
                )],
            )
            .await;
        device.assert_setting_values([
            (
                SettingId::PresetEqualizerProfile,
                settings::Value::OptionalString(None),
            ),
            (SettingId::VolumeAdjustments, custom_volume_adjustments),
        ]);
    }

    /// Expected packets match what the Soundcore app sent in a capture
    #[tokio::test(start_paused = true)]
    async fn set_volume_matches_soundcore_app() {
        let mut device = test_device().await;
        device
            .assert_set_settings_response_unordered(
                vec![(SettingId::Volume, 31.into())],
                vec![packet::Outbound::new(SET_VOLUME_COMMAND, vec![0x1f])],
            )
            .await;
        device.assert_setting_values([(SettingId::Volume, 31.into())]);
    }

    /// Byte 2 changed from 0 to 1 when BassUp was turned on with the Bass button
    #[tokio::test(start_paused = true)]
    async fn parses_state_update_packet_with_bass_up_on() {
        let mut state_packet = captured_state_packet();
        state_packet.body[2] = 0x01;
        let device = TestSoundcoreDevice::new(
            super::device_registry,
            DeviceModel::SoundcoreA3118,
            HashMap::from([(REQUEST_STATE_COMMAND, state_packet)]),
            CONFIG,
        )
        .await;
        device.assert_setting_values([(SettingId::BassUp, true.into())]);
    }

    /// Connects to a device and returns it with a sender for packets the device sends unprompted
    async fn connect_with_inbound_sender() -> (
        Arc<dyn OpenSCQ30Device + Send + Sync>,
        mpsc::Sender<Vec<u8>>,
        mpsc::Receiver<Vec<u8>>,
    ) {
        let (inbound_sender, inbound_receiver) = mpsc::channel(10);
        let (outbound_sender, outbound_receiver) = mpsc::channel(10);
        let registry = super::device_registry(
            Arc::new(MockRfcommBackend::new(inbound_receiver, outbound_sender)),
            Arc::new(OpenSCQ30Database::new_in_memory().await.unwrap()),
            DeviceModel::SoundcoreA3118,
        );
        inbound_sender
            .send(captured_state_packet().bytes(CONFIG.checksum_kind))
            .await
            .unwrap();
        let device = registry.connect(MacAddr6::nil()).await.unwrap();
        (device, inbound_sender, outbound_receiver)
    }

    /// The device sends 01 09 with the new volume when its volume buttons are pressed
    #[tokio::test(start_paused = true)]
    async fn volume_button_press_updates_volume() {
        let (device, inbound_sender, _outbound_receiver) = connect_with_inbound_sender().await;

        inbound_sender
            .send(
                packet::Inbound::new(A3118VolumePacket::COMMAND, vec![0x09])
                    .bytes(CONFIG.checksum_kind),
            )
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(1)).await;

        assert_eq!(
            settings::Value::from(9),
            settings::Value::from(device.setting(&SettingId::Volume).unwrap())
        );
    }

    /// The device sends 01 0a with the new state when its Bass button is pressed
    #[tokio::test(start_paused = true)]
    async fn bass_button_press_updates_bass_up() {
        let (device, inbound_sender, _outbound_receiver) = connect_with_inbound_sender().await;

        inbound_sender
            .send(
                packet::Inbound::new(BASS_UP_UPDATE_COMMAND, vec![0x01])
                    .bytes(CONFIG.checksum_kind),
            )
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(1)).await;

        assert_eq!(
            settings::Value::from(true),
            settings::Value::from(device.setting(&SettingId::BassUp).unwrap())
        );
    }

    /// Expected packets match what the Soundcore app sent in a capture
    #[tokio::test(start_paused = true)]
    async fn set_bass_up_matches_soundcore_app() {
        let mut device = test_device().await;
        device
            .assert_set_settings_response_unordered(
                vec![(SettingId::BassUp, true.into())],
                vec![packet::Outbound::new(SET_BASS_UP_COMMAND, vec![0x01])],
            )
            .await;
        device.assert_setting_values([(SettingId::BassUp, true.into())]);
    }

    #[tokio::test(start_paused = true)]
    async fn set_equalizer_matches_soundcore_app() {
        let mut device = test_device().await;
        device
            .assert_set_settings_response_unordered(
                vec![(
                    SettingId::VolumeAdjustments,
                    // first band changed from +5.4db to +5.2db
                    settings::Value::I16Vec(vec![52, 21, -13, -24, 15, 16, 55, 55, 16]),
                )],
                vec![packet::Outbound::new(
                    SET_EQUALIZER_COMMAND,
                    vec![0xfe, 0x84, 0x65, 0x43, 0x38, 0x5f, 0x60, 0x87, 0x87, 0x60],
                )],
            )
            .await;
    }

    #[tokio::test(start_paused = true)]
    async fn set_voice_prompt_matches_soundcore_app() {
        let mut device = test_device().await;
        device
            .assert_set_settings_response_unordered(
                vec![(SettingId::VoicePrompt, false.into())],
                vec![packet::Outbound::new(SET_VOICE_PROMPT_COMMAND, vec![0x00])],
            )
            .await;
    }

    #[tokio::test(start_paused = true)]
    async fn set_auto_power_off_matches_soundcore_app() {
        let mut device = test_device().await;
        device
            .assert_set_settings_response_unordered(
                vec![(SettingId::AutoPowerOff, Cow::from("FiveMinutes").into())],
                vec![packet::Outbound::new(
                    SET_AUTO_POWER_OFF_COMMAND,
                    vec![0x00],
                )],
            )
            .await;
    }

    #[tokio::test(start_paused = true)]
    async fn power_off_matches_soundcore_app() {
        let mut device = test_device().await;
        device
            .assert_set_settings_response(
                vec![(SettingId::PowerOff, true.into())],
                vec![packet::Outbound::new(POWER_OFF_COMMAND, Vec::new())],
            )
            .await;
    }
}
