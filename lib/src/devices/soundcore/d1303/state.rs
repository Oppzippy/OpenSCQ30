use openscq30_lib_macros::Has;

use crate::devices::soundcore::{
    common::{
        modules::reset_button_configuration::ResetButtonConfigurationPending,
        state::Update,
        structures::{
            DualBatteryLevel, DualFirmwareVersion, LowBatteryPrompt, SerialNumber, TwsStatus,
            button_configuration::ButtonStatusCollection,
        },
    },
    d1303,
};

use super::packets::inbound::D1303StateUpdatePacket;

#[derive(Debug, Clone, PartialEq, Eq, Has)]
pub struct D1303State {
    tws_status: TwsStatus,
    dual_battery_level: DualBatteryLevel,
    dual_firmware_version: DualFirmwareVersion,
    serial_number: SerialNumber,
    button_configuration: ButtonStatusCollection<4>,
    low_battery_prompt: LowBatteryPrompt,
    auto_power_off_prompt: d1303::structures::AutoPowerOffPrompt,
    listening_mode_prompt: d1303::structures::ListeningModePrompt,
    noise_canceling_prompt: d1303::structures::NoiseCancelingPrompt,
    incoming_calls_during_bluetooth_mode: d1303::structures::IncomingCallsDuringBluetoothMode,
    tap_controls_disabled: d1303::structures::TapControlsDisabled,
    auto_stop_timer: d1303::structures::AutoStopTimer,
    auto_switch_once_asleep: d1303::structures::AutoSwitchOnceAsleep,
    button_reset_pending: ResetButtonConfigurationPending,
}

impl D1303State {
    pub fn new(packet: D1303StateUpdatePacket) -> Self {
        let D1303StateUpdatePacket {
            tws_status,
            dual_battery_level,
            dual_firmware_version,
            serial_number,
            button_configuration,
            low_battery_prompt,
            auto_power_off_prompt,
            listening_mode_prompt,
            noise_canceling_prompt,
            incoming_calls_during_bluetooth_mode,
            tap_controls_disabled,
            auto_stop_timer,
            auto_switch_once_asleep,
        } = packet;
        Self {
            tws_status,
            dual_battery_level,
            dual_firmware_version,
            serial_number,
            button_configuration,
            low_battery_prompt,
            auto_power_off_prompt,
            listening_mode_prompt,
            noise_canceling_prompt,
            incoming_calls_during_bluetooth_mode,
            tap_controls_disabled,
            auto_stop_timer,
            auto_switch_once_asleep,
            button_reset_pending: ResetButtonConfigurationPending::default(),
        }
    }
}

impl Update<D1303StateUpdatePacket> for D1303State {
    fn update(&mut self, partial: D1303StateUpdatePacket) {
        let button_reset_pending = self.button_reset_pending;
        *self = Self::new(partial);
        self.button_reset_pending = button_reset_pending;
    }
}
