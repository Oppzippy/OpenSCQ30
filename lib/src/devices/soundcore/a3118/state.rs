use openscq30_lib_macros::Has;

use crate::devices::soundcore::{
    a3118,
    common::structures::{FirmwareVersion, SerialNumber, SingleBattery, VoicePrompt},
};

use super::packets::inbound::A3118StateUpdatePacket;

#[derive(Debug, Clone, PartialEq, Eq, Has)]
pub struct A3118State {
    battery: SingleBattery,
    equalizer_configuration: a3118::structures::EqualizerConfiguration,
    bass_up: a3118::structures::BassUp,
    volume: a3118::structures::Volume,
    voice_prompt: VoicePrompt,
    auto_power_off_duration: a3118::structures::AutoPowerOffDuration,
    firmware_version: FirmwareVersion,
    serial_number: SerialNumber,
    power_off_pending: a3118::structures::PowerOffPending,
}

impl From<A3118StateUpdatePacket> for A3118State {
    fn from(packet: A3118StateUpdatePacket) -> Self {
        Self {
            battery: packet.battery,
            equalizer_configuration: packet.equalizer_configuration,
            bass_up: packet.bass_up,
            volume: packet.volume,
            voice_prompt: packet.voice_prompt,
            auto_power_off_duration: packet.auto_power_off_duration,
            firmware_version: packet.firmware_version,
            serial_number: packet.serial_number,
            power_off_pending: Default::default(),
        }
    }
}
