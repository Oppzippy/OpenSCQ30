use openscq30_lib_macros::Has;

use crate::devices::soundcore::{
    a3994::packets::inbound::A3994StateUpdatePacket,
    common::structures::{DualBattery, DualFirmwareVersion, SerialNumber, TwsStatus},
};

#[derive(Debug, Clone, PartialEq, Eq, Has)]
pub struct A3994State {
    tws_status: TwsStatus,
    battery: DualBattery,
    firmware_version: DualFirmwareVersion,
    serial_number: SerialNumber,
}

impl From<A3994StateUpdatePacket> for A3994State {
    fn from(value: A3994StateUpdatePacket) -> Self {
        Self {
            tws_status: value.tws_status,
            battery: value.battery,
            firmware_version: value.firmware_version,
            serial_number: value.serial_number,
        }
    }
}
