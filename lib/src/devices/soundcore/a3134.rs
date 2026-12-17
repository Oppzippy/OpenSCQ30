use std::collections::HashMap;

use uuid::uuid;

use crate::{
    connection::RfcommServiceSelectionStrategy,
    devices::soundcore::{
        a3134::{
            packets::{
                inbound::{A3134StateUpdatePacket, ButtonLightPacket},
                outbound::request_button_light,
            },
            state::A3134State,
        },
        common::{
            device::SoundcoreDeviceConfig,
            macros::soundcore_device,
            modules::auto_power_off::AutoPowerOffDuration,
            packet::{
                self,
                inbound::TryToPacket,
                outbound::{RequestState, ToPacket},
            },
        },
    },
};

mod modules;
mod packets;
mod state;
mod structures;

soundcore_device!(
    A3134State,
    async |packet_io| {
        let state_update_packet: A3134StateUpdatePacket = packet_io
            .send_with_response(&RequestState.to_packet())
            .await?
            .try_to_packet()?;
        // Only checked on firmware 9.4.3, so don't fail to connect without it
        let button_light: Option<ButtonLightPacket> = packet_io
            .send_with_response(&request_button_light())
            .await
            .ok()
            .and_then(|packet| packet.try_to_packet().ok());
        Ok(A3134State::new(state_update_packet, button_light))
    },
    async |builder| {
        builder.module_collection().add_state_update();
        builder.a3134_equalizer().await;
        builder.a3134_bass_up();
        builder.a3134_lights();
        let packet_io = builder.packet_io_controller().clone();
        builder
            .module_collection()
            .add_a3134_button_light(packet_io.clone());
        builder
            .module_collection()
            .add_a3134_volume(packet_io.clone());
        builder.module_collection().add_a3134_play_pause(packet_io);
        builder.a3134_auracast();
        builder.voice_prompt();
        builder.auto_power_off(AutoPowerOffDuration::five_ten_twenty_sixty());
        builder.single_battery(5);
        builder
            .module_collection()
            .add_a3134_serial_number_and_firmware_version();
    },
    {
        HashMap::from([
            (
                RequestState::COMMAND,
                A3134StateUpdatePacket::default().to_packet(),
            ),
            (
                ButtonLightPacket::COMMAND,
                ButtonLightPacket::default().to_packet(),
            ),
        ])
    },
    CONFIG,
);

// The speaker also offers ...7c3134, which leaves state requests unanswered (checked on firmware 03.12).
const CONFIG: SoundcoreDeviceConfig = SoundcoreDeviceConfig {
    checksum_kind: packet::ChecksumKind::Suffix,
    rfcomm_service_selection_strategy: RfcommServiceSelectionStrategy::Constant(uuid!(
        "0cf12d31-fac3-4553-bd80-d6832e7b3134"
    )),
};

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use nom_language::error::VerboseError;

    use crate::{
        DeviceModel,
        devices::soundcore::common::{
            device::test_utils::TestSoundcoreDevice, packet::inbound::FromPacketBody,
        },
        settings::{Setting, SettingId, Value},
    };

    use super::*;

    fn state_update_body() -> Vec<u8> {
        vec![
            0, 4, 0, 0, 1, 1, 2, 48, 51, 46, 49, 50, 65, 66, 67, 68, 69, 70, 65, 66, 67, 68, 69,
            70, 65, 66, 67, 68, 0, 49, 255, 255, 255, 0, 120, 7, 10, 120, 7, 10, 120, 7, 10, 120,
            7, 10, 120, 7, 10, 120, 7, 10, 120, 7, 10, 120, 6, 10, 120, 1, 10, 0, 0, 0, 86, 3, 100,
            0, 0, 6, 255, 0, 216, 138, 0, 255, 0, 20, 255, 0, 255, 204, 255, 252, 0, 255, 58, 0, 1,
            1, 0, 178, 255, 2, 4, 255, 30, 0, 255, 122, 0, 255, 168, 0, 255, 226, 0, 3, 1, 255,
            255, 255, 4, 4, 0, 20, 255, 94, 0, 255, 138, 0, 255, 204, 0, 255, 5, 2, 255, 252, 0, 0,
            255, 41, 6, 2, 0, 20, 255, 204, 0, 255, 7, 2, 0, 173, 255, 0, 255, 204, 0, 0, 0, 0,
        ]
    }

    /// Captured on firmware 9.4.3 with BassUp on and the custom profile selected in the official app,
    /// serial number replaced
    fn state_update_body_firmware_9() -> Vec<u8> {
        vec![
            3, 4, 0, 1, 1, 1, 2, 57, 46, 52, 46, 51, 65, 66, 67, 68, 69, 70, 65, 66, 67, 68, 69,
            70, 65, 66, 67, 68, 1, 49, 0, 0, 0, 254, 135, 0, 0, 120, 0, 0, 120, 0, 0, 120, 0, 0,
            120, 0, 0, 120, 0, 0, 120, 0, 0, 120, 0, 0, 120, 0, 0, 121, 0, 0, 86, 4, 33, 1, 0, 6,
            255, 0, 216, 138, 0, 255, 0, 20, 255, 1, 184, 255, 255, 128, 0, 255, 9, 67, 1, 1, 19,
            255, 42, 2, 4, 255, 30, 0, 255, 122, 0, 255, 168, 0, 255, 226, 0, 3, 1, 255, 255, 255,
            4, 4, 0, 20, 255, 94, 0, 255, 138, 0, 255, 204, 0, 255, 5, 2, 97, 8, 255, 4, 255, 230,
            6, 2, 0, 20, 255, 204, 0, 255, 7, 2, 0, 173, 255, 0, 255, 204, 1, 0,
        ]
    }

    async fn test_device() -> TestSoundcoreDevice {
        test_device_with_state(state_update_body()).await
    }

    async fn test_device_with_state(body: Vec<u8>) -> TestSoundcoreDevice {
        TestSoundcoreDevice::new(
            super::device_registry,
            DeviceModel::SoundcoreA3134,
            HashMap::from([
                (
                    packet::inbound::STATE_COMMAND,
                    packet::Inbound::new(packet::inbound::STATE_COMMAND, body),
                ),
                (
                    ButtonLightPacket::COMMAND,
                    packet::Inbound::new(ButtonLightPacket::COMMAND, vec![100]),
                ),
            ]),
            CONFIG,
        )
        .await
    }

    fn band_hz(device: &TestSoundcoreDevice) -> Vec<u16> {
        match device.inner().setting(&SettingId::VolumeAdjustments) {
            Some(Setting::Equalizer { setting, .. }) => setting.band_hz.to_vec(),
            other => panic!("expected an equalizer, got {other:?}"),
        }
    }

    #[tokio::test(start_paused = true)]
    async fn packet_from_firmware_9_is_parsed() {
        let device = test_device_with_state(state_update_body_firmware_9()).await;
        device.assert_setting_values([
            (SettingId::BatteryLevel, Cow::from("4/5").into()),
            (SettingId::FirmwareVersion, Cow::from("9.4.3").into()),
            (
                SettingId::SerialNumber,
                Cow::from("ABCDEFABCDEFABCD").into(),
            ),
            (SettingId::BassUp, true.into()),
            (
                SettingId::PresetEqualizerProfile,
                Value::OptionalString(None),
            ),
            (
                SettingId::VolumeAdjustments,
                Value::I16Vec(vec![15, 0, 0, 0, 0, 0, 0, 0, 0]),
            ),
            (SettingId::LightsEnabled, true.into()),
            (SettingId::LightsBrightness, 33.into()),
            (SettingId::LightsMode, Cow::from("Energy").into()),
            (SettingId::Volume, 3.into()),
            (SettingId::VoicePrompt, true.into()),
            (SettingId::AutoPowerOff, Cow::from("20m").into()),
            (SettingId::ButtonLight, true.into()),
            (SettingId::Auracast, false.into()),
        ]);
    }

    #[tokio::test(start_paused = true)]
    async fn light_colors_are_sent_with_the_effect() {
        let mut device = test_device_with_state(state_update_body_firmware_9()).await;
        device.assert_setting_values([
            (SettingId::LightColor1, Cow::from("#0014ff").into()),
            (SettingId::LightColor4, Cow::from("#cc00ff").into()),
        ]);
        assert_eq!(device.inner().setting(&SettingId::LightColor5), None);

        device
            .assert_set_settings_response(
                vec![(SettingId::LightColor1, Cow::from("#ffffff").into())],
                vec![packet::Outbound::new(
                    packet::Command([0x0e, 0x07]),
                    vec![4, 4, 255, 255, 255, 94, 0, 255, 138, 0, 255, 204, 0, 255],
                )],
            )
            .await;
        device.assert_setting_values([(SettingId::LightColor1, Cow::from("#ffffff").into())]);
    }

    #[tokio::test(start_paused = true)]
    async fn auracast_is_read_with_and_without_extra_trailing_bytes() {
        for (mut body, index) in [
            (state_update_body(), 151),
            (state_update_body_firmware_9(), 151),
        ] {
            body[index] = 1;
            let device = test_device_with_state(body).await;
            device.assert_setting_values([(SettingId::Auracast, true.into())]);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn controls_send_same_commands_as_official_app() {
        let mut device = test_device_with_state(state_update_body_firmware_9()).await;
        for (setting_id, value, command, body) in [
            (SettingId::Volume, Value::I32(16), [0x01, 0x88], vec![16]),
            (
                SettingId::AutoPowerOff,
                Cow::from("60m").into(),
                [0x01, 0x86],
                vec![1, 3],
            ),
            (SettingId::VoicePrompt, false.into(), [0x01, 0x90], vec![0]),
            (SettingId::ButtonLight, false.into(), [0x10, 0x92], vec![0]),
            (SettingId::ButtonLight, true.into(), [0x10, 0x92], vec![100]),
            (SettingId::Auracast, true.into(), [0x10, 0x71], vec![1]),
            (SettingId::PlayPause, true.into(), [0x01, 0x91], vec![0]),
            (SettingId::PlayPause, true.into(), [0x01, 0x91], vec![0]),
        ] {
            device
                .assert_set_settings_response(
                    vec![(setting_id, value)],
                    vec![packet::Outbound::new(packet::Command(command), body)],
                )
                .await;
        }
    }

    #[tokio::test(start_paused = true)]
    async fn band_frequencies_follow_the_reported_steps() {
        assert_eq!(
            band_hz(&test_device().await),
            [80, 150, 300, 600, 1200, 2500, 5000, 9000, 13000],
        );
        assert_eq!(
            band_hz(&test_device_with_state(state_update_body_firmware_9()).await),
            [48, 95, 190, 379, 759, 1500, 3000, 6000, 12100],
        );
    }

    #[tokio::test(start_paused = true)]
    async fn presets_are_raised_by_bass_up() {
        let mut device = test_device_with_state(state_update_body_firmware_9()).await;
        // As captured from the official app with BassUp on
        for (preset, id, gains) in [
            (
                "SoundcoreSignature",
                0,
                [180, 120, 130, 120, 130, 110, 120, 135, 135],
            ),
            ("Voice", 1, [150, 120, 140, 130, 140, 140, 140, 120, 120]),
            (
                "TrebleBooster",
                2,
                [160, 110, 130, 120, 140, 120, 130, 140, 160],
            ),
            ("Balanced", 3, [160, 110, 120, 110, 120, 110, 120, 130, 110]),
        ] {
            let body = [id, 1, 255]
                .into_iter()
                .chain(gains.into_iter().flat_map(|gain| [gain, 0, 0]))
                .collect();
            device
                .assert_set_settings_response(
                    vec![(
                        SettingId::PresetEqualizerProfile,
                        Value::OptionalString(Some(preset.into())),
                    )],
                    vec![packet::Outbound::new(packet::Command([0x02, 0x88]), body)],
                )
                .await;
        }
    }

    #[test]
    fn state_update_packet_round_trips() {
        let (_, packet) =
            A3134StateUpdatePacket::take::<VerboseError<_>>(&state_update_body()).unwrap();
        assert_eq!(packet.body(), state_update_body());
    }

    #[test]
    fn truncated_state_update_packet_is_rejected() {
        let mut body = state_update_body();
        body.truncate(body.len() - 8);
        A3134StateUpdatePacket::take::<VerboseError<_>>(&body).unwrap_err();
    }

    #[tokio::test(start_paused = true)]
    async fn packet_from_device_is_parsed() {
        let device = test_device().await;
        device.assert_setting_values([
            (SettingId::BatteryLevel, Cow::from("4/5").into()),
            (SettingId::IsCharging, Cow::from("No").into()),
            (SettingId::FirmwareVersion, Cow::from("03.12").into()),
            (
                SettingId::SerialNumber,
                Cow::from("ABCDEFABCDEFABCD").into(),
            ),
            (SettingId::BassUp, false.into()),
            (
                SettingId::PresetEqualizerProfile,
                Value::OptionalString(Some("SoundcoreSignature".into())),
            ),
            (
                SettingId::VolumeAdjustments,
                Value::I16Vec(vec![10, 0, 10, 0, 10, -10, 0, 15, 15]),
            ),
            (SettingId::LightsEnabled, false.into()),
            (SettingId::LightsBrightness, 100.into()),
            (SettingId::LightsMode, Cow::from("Lightning").into()),
        ]);
    }

    #[tokio::test(start_paused = true)]
    async fn set_bass_up_sends_flag() {
        let mut device = test_device().await;
        device
            .assert_set_settings_response(
                vec![(SettingId::BassUp, true.into())],
                vec![packet::Outbound::new(
                    packet::Command([0x02, 0x84]),
                    vec![1],
                )],
            )
            .await;
    }

    #[tokio::test(start_paused = true)]
    async fn set_preset_sends_official_app_curve() {
        let mut device = test_device().await;
        let cases = [
            (
                "Voice",
                [
                    1, 1, 255, 100, 7, 10, 120, 7, 10, 140, 7, 10, 130, 7, 10, 140, 7, 10, 140, 7,
                    10, 140, 7, 10, 120, 6, 10, 120, 1, 10,
                ],
            ),
            (
                "TrebleBooster",
                [
                    2, 1, 255, 110, 7, 10, 110, 7, 10, 130, 7, 10, 120, 7, 10, 140, 7, 10, 120, 7,
                    10, 130, 7, 10, 140, 6, 10, 160, 1, 10,
                ],
            ),
            (
                "Balanced",
                [
                    3, 1, 255, 110, 7, 10, 110, 7, 10, 120, 7, 10, 110, 7, 10, 120, 7, 10, 110, 7,
                    10, 120, 7, 10, 130, 6, 10, 110, 1, 10,
                ],
            ),
            (
                "SoundcoreSignature",
                [
                    0, 1, 255, 130, 7, 10, 120, 7, 10, 130, 7, 10, 120, 7, 10, 130, 7, 10, 110, 7,
                    10, 120, 7, 10, 135, 6, 10, 135, 1, 10,
                ],
            ),
        ];
        for (preset, body) in cases {
            device
                .assert_set_settings_response(
                    vec![(
                        SettingId::PresetEqualizerProfile,
                        Value::OptionalString(Some(preset.into())),
                    )],
                    vec![packet::Outbound::new(
                        packet::Command([0x02, 0x88]),
                        body.to_vec(),
                    )],
                )
                .await;
        }
    }

    #[tokio::test(start_paused = true)]
    async fn set_volume_adjustments_sends_custom_profile() {
        let mut device = test_device().await;
        let cases = [
            (
                [0, 0, 0, 0, 0, 0, 0, 0, 0],
                [
                    254, 1, 255, 120, 7, 10, 120, 7, 10, 120, 7, 10, 120, 7, 10, 120, 7, 10, 120,
                    7, 10, 120, 7, 10, 120, 6, 10, 120, 1, 10,
                ],
            ),
            (
                [60, -60, 10, 0, 0, 0, 0, 0, -10],
                [
                    254, 1, 255, 180, 7, 10, 60, 7, 10, 130, 7, 10, 120, 7, 10, 120, 7, 10, 120, 7,
                    10, 120, 7, 10, 120, 6, 10, 110, 1, 10,
                ],
            ),
        ];
        for (volume_adjustments, body) in cases {
            device
                .assert_set_settings_response(
                    vec![(
                        SettingId::VolumeAdjustments,
                        Value::I16Vec(volume_adjustments.to_vec()),
                    )],
                    vec![packet::Outbound::new(
                        packet::Command([0x02, 0x88]),
                        body.to_vec(),
                    )],
                )
                .await;
        }
    }

    fn set_flame_effect() -> packet::Outbound {
        packet::Outbound::new(
            packet::Command([0x0e, 0x07]),
            vec![2, 4, 255, 30, 0, 255, 122, 0, 255, 168, 0, 255, 226, 0],
        )
    }

    #[tokio::test(start_paused = true)]
    async fn set_lights_enabled_sends_toggle() {
        let mut device = test_device().await;
        device
            .assert_set_settings_response(
                vec![(SettingId::LightsEnabled, true.into())],
                vec![packet::Outbound::new(
                    packet::Command([0x0e, 0x08]),
                    vec![1],
                )],
            )
            .await;
    }

    #[tokio::test(start_paused = true)]
    async fn selecting_effect_turns_lights_on() {
        let mut device = test_device().await;
        device
            .assert_set_settings_response(
                vec![(SettingId::LightsMode, Cow::from("Flame").into())],
                vec![set_flame_effect()],
            )
            .await;
        device.assert_setting_values([(SettingId::LightsEnabled, true.into())]);
    }
}
