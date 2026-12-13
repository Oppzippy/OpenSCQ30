use openscq30_lib_macros::Has;

use crate::devices::soundcore::common::{
    state::Update,
    structures::{
        CommonEqualizerConfiguration, DualConnections, DualConnectionsDevice, FirmwareVersion,
        SerialNumber, SingleBattery, SoundModes,
    },
};

use super::packets::A3004StateUpdatePacket;

#[derive(Debug, Clone, PartialEq, Eq, Has)]
pub struct A3004State {
    pub battery: SingleBattery,
    pub equalizer_configuration: CommonEqualizerConfiguration<1, 10>,
    pub sound_modes: SoundModes,
    pub firmware_version: FirmwareVersion,
    pub serial_number: SerialNumber,
    pub dual_connections: DualConnections,
}

impl A3004State {
    pub fn new(
        state_update_packet: A3004StateUpdatePacket,
        dual_connections_devices: Vec<DualConnectionsDevice>,
    ) -> Self {
        Self {
            battery: state_update_packet.battery,
            equalizer_configuration: state_update_packet.equalizer_configuration,
            sound_modes: state_update_packet.sound_modes,
            firmware_version: state_update_packet.firmware_version,
            serial_number: state_update_packet.serial_number,
            dual_connections: DualConnections {
                is_enabled: state_update_packet.dual_connections_enabled,
                devices: dual_connections_devices,
            },
        }
    }
}

impl Update<A3004StateUpdatePacket> for A3004State {
    fn update(&mut self, partial: A3004StateUpdatePacket) {
        let A3004StateUpdatePacket {
            battery,
            equalizer_configuration,
            sound_modes,
            firmware_version,
            serial_number,
            dual_connections_enabled,
        } = partial;
        self.battery = battery;
        self.equalizer_configuration = equalizer_configuration;
        self.sound_modes = sound_modes;
        self.firmware_version = firmware_version;
        self.serial_number = serial_number;
        self.dual_connections.is_enabled = dual_connections_enabled;
    }
}

#[cfg(test)]
mod tests {
    use macaddr::MacAddr6;

    use super::*;

    #[test]
    fn state_update_preserves_dual_connections_devices() {
        let initial_devices = vec![DualConnectionsDevice {
            is_connected: true,
            mac_address: MacAddr6::new(0x00, 0x11, 0x22, 0x33, 0x44, 0x55),
            name: "Test Device".to_string(),
        }];
        let mut state = A3004State::new(
            A3004StateUpdatePacket {
                dual_connections_enabled: true,
                ..Default::default()
            },
            initial_devices.clone(),
        );

        state.update(A3004StateUpdatePacket {
            dual_connections_enabled: false,
            ..Default::default()
        });

        assert!(!state.dual_connections.is_enabled);
        assert_eq!(state.dual_connections.devices, initial_devices);
    }
}
