use std::collections::HashMap;

use crate::devices::soundcore::{
    a3004::{packets::A3004StateUpdatePacket, state::A3004State},
    common::{
        macros::soundcore_device,
        modules::{dual_connections, sound_modes::AvailableSoundModes},
        packet::{
            inbound::{DualConnectionsDevicePacket, TryToPacket},
            outbound::{RequestState, ToPacket},
        },
        structures::AmbientSoundMode,
    },
};

mod modules;
mod packets;
mod state;

soundcore_device!(
    A3004State,
    async |packet_io| {
        let state_update_packet: A3004StateUpdatePacket = packet_io
            .send_with_response(&RequestState.to_packet())
            .await?
            .try_to_packet()?;
        let dual_connections_devices = if state_update_packet.dual_connections_enabled {
            dual_connections::take_dual_connection_devices(&packet_io).await?
        } else {
            Vec::new()
        };
        Ok(A3004State::new(
            state_update_packet,
            dual_connections_devices,
        ))
    },
    async |builder| {
        builder.module_collection().add_state_update();
        builder.sound_modes(AvailableSoundModes {
            ambient_sound_modes: vec![
                AmbientSoundMode::Normal,
                AmbientSoundMode::Transparency,
                AmbientSoundMode::NoiseCanceling,
            ],
            transparency_modes: vec![],
            noise_canceling_modes: vec![],
        });
        builder
            .equalizer_with_drc(modules::equalizer::equalizer_settings())
            .await;
        builder.dual_connections();
        builder.single_battery(5);
        builder.serial_number_and_firmware_version();
    },
    {
        HashMap::from([
            (
                RequestState::COMMAND,
                A3004StateUpdatePacket::default().to_packet(),
            ),
            (
                DualConnectionsDevicePacket::COMMAND,
                DualConnectionsDevicePacket::demo().to_packet(),
            ),
        ])
    },
);

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use crate::{
        DeviceModel,
        devices::soundcore::common::{
            device::{SoundcoreDeviceConfig, test_utils::TestSoundcoreDevice},
            packet::{self, inbound::DualConnectionsDevicePacket, outbound::ToPacket},
        },
        settings::SettingId,
    };

    #[tokio::test(start_paused = true)]
    async fn q21i_nc_state_update_and_dual_connections() {
        let mut device = TestSoundcoreDevice::new(
            super::device_registry,
            DeviceModel::SoundcoreA3004,
            HashMap::from([
                (
                    packet::Command([1, 1]),
                    packet::Inbound::new(
                        packet::Command([1, 1]),
                        vec![
                            3, 0, 48, 48, 46, 50, 56, 51, 48, 48, 52, 56, 97, 99, 52, 54, 100, 101,
                            50, 51, 56, 98, 48, 126, 126, 120, 120, 120, 120, 120, 120, 120, 120,
                            120, 120, 0, 63, 2, 255, 1, 255, 1, 49, 255, 255, 255, 255, 255, 255,
                            255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
                        ],
                    ),
                ),
                (
                    DualConnectionsDevicePacket::COMMAND,
                    DualConnectionsDevicePacket::demo().to_packet(),
                ),
            ]),
            SoundcoreDeviceConfig::default(),
        )
        .await;

        device.assert_setting_values([
            (SettingId::BatteryLevel, "3/5".into()),
            (SettingId::IsCharging, "No".into()),
            (SettingId::FirmwareVersion, "00.28".into()),
            (SettingId::SerialNumber, "30048ac46de238b0".into()),
            (SettingId::AmbientSoundMode, "NoiseCanceling".into()),
            (
                SettingId::PresetEqualizerProfile,
                Some("BassBooster").into(),
            ),
            (SettingId::DualConnections, true.into()),
        ]);

        device
            .assert_set_settings_response(
                vec![(SettingId::DualConnections, false.into())],
                vec![packet::outbound::set_dual_connections_enabled(false)],
            )
            .await;

        device.assert_setting_values([(SettingId::DualConnections, false.into())]);

        device
            .set_settings(vec![
                (
                    SettingId::PresetEqualizerProfile,
                    Some("SoundcoreSignature").into(),
                ),
                (SettingId::AmbientSoundMode, "Normal".into()),
            ])
            .await;
        device.assert_setting_values([
            (
                SettingId::PresetEqualizerProfile,
                Some("SoundcoreSignature").into(),
            ),
            (SettingId::AmbientSoundMode, "Normal".into()),
        ]);

        device
            .set_settings(vec![(
                SettingId::PresetEqualizerProfile,
                Some("BassBooster").into(),
            )])
            .await;
        device.assert_setting_values([(
            SettingId::PresetEqualizerProfile,
            Some("BassBooster").into(),
        )]);
    }
}
