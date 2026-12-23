use openscq30_lib_macros::Has;

use crate::devices::soundcore::common::structures::{
    CaseBatteryLevel, DisableAllButtons, DualBatteryLevel, DualFirmwareVersion, LowBatteryPrompt,
    SerialNumber, TwsStatus,
};

use super::packets::inbound::D1105StateUpdatePacket;

#[derive(Debug, Clone, PartialEq, Eq, Has)]
pub struct D1105State {
    tws_status: TwsStatus,
    dual_battery_level: DualBatteryLevel,
    case_battery_level: CaseBatteryLevel,
    dual_firmware_version: DualFirmwareVersion,
    serial_number: SerialNumber,
    disable_all_buttons: DisableAllButtons,
    low_battery_prompt: LowBatteryPrompt,
}

impl From<D1105StateUpdatePacket> for D1105State {
    fn from(packet: D1105StateUpdatePacket) -> Self {
        let D1105StateUpdatePacket {
            tws_status,
            dual_battery_level,
            case_battery_level,
            dual_firmware_version,
            serial_number,
            disable_all_buttons,
            low_battery_prompt,
        } = packet;
        Self {
            tws_status,
            dual_battery_level,
            case_battery_level,
            dual_firmware_version,
            serial_number,
            disable_all_buttons,
            low_battery_prompt,
        }
    }
}
