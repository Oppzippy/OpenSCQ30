use std::sync::Arc;

use crate::{
    devices::soundcore::{
        common::{
            modules::{ModuleCollection, flag::FlagConfiguration},
            packet::{self, PacketIOController},
        },
        d1303::{self, state::D1303State},
    },
    settings::{CategoryId, SettingId},
};

impl ModuleCollection<D1303State> {
    pub fn add_d1303_auto_power_off_prompt(&mut self, packet_io: Arc<PacketIOController>) {
        self.add_flag::<d1303::structures::AutoPowerOffPrompt>(
            packet_io,
            FlagConfiguration {
                category_id: CategoryId::Miscellaneous,
                setting_id: SettingId::AutoPowerOffPrompt,
                set_command: packet::Command([16, 158]),
                update_command: None,
                is_inverted: false,
            },
        );
    }

    pub fn add_d1303_listening_mode_prompt(&mut self, packet_io: Arc<PacketIOController>) {
        self.add_flag::<d1303::structures::ListeningModePrompt>(
            packet_io,
            FlagConfiguration {
                category_id: CategoryId::Miscellaneous,
                setting_id: SettingId::ListeningModePrompt,
                set_command: packet::Command([16, 159]),
                update_command: None,
                is_inverted: false,
            },
        );
    }

    pub fn add_d1303_incoming_calls_during_bluetooth_mode(
        &mut self,
        packet_io: Arc<PacketIOController>,
    ) {
        self.add_flag::<d1303::structures::IncomingCallsDuringBluetoothMode>(
            packet_io,
            FlagConfiguration {
                category_id: CategoryId::Miscellaneous,
                setting_id: SettingId::IncomingCallsDuringBluetoothMode,
                set_command: packet::Command([16, 117]),
                update_command: None,
                is_inverted: false,
            },
        );
    }

    pub fn add_d1303_tap_controls_disabled(&mut self, packet_io: Arc<PacketIOController>) {
        self.add_flag::<d1303::structures::TapControlsDisabled>(
            packet_io,
            FlagConfiguration {
                category_id: CategoryId::ButtonConfiguration,
                setting_id: SettingId::ButtonsEnabled,
                set_command: packet::Command([16, 148]),
                update_command: None,
                is_inverted: true,
            },
        );
    }

    pub fn add_d1303_noise_canceling_prompt(&mut self, packet_io: Arc<PacketIOController>) {
        self.add_flag::<d1303::structures::NoiseCancelingPrompt>(
            packet_io,
            FlagConfiguration {
                category_id: CategoryId::Miscellaneous,
                setting_id: SettingId::NoiseCancelingPrompt,
                set_command: packet::Command([16, 119]),
                update_command: None,
                is_inverted: false,
            },
        );
    }
}
