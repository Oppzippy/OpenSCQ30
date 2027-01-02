use std::iter;

use nom::{
    IResult, Parser,
    combinator::map,
    error::{ContextError, ParseError, context},
    number::complete::le_u8,
};

use crate::devices::soundcore::{
    a3118::{self, packets::outbound::REQUEST_STATE_COMMAND},
    common::{
        packet::{self, Command, inbound::FromPacketBody, outbound::ToPacket},
        structures::{
            FirmwareVersion, OptionalVolumeAdjustmentsExt, SerialNumber, SingleBattery, VoicePrompt,
        },
    },
};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct A3118StateUpdatePacket {
    pub battery: SingleBattery,
    pub equalizer_configuration: a3118::structures::EqualizerConfiguration,
    pub bass_up: a3118::structures::BassUp,
    pub volume: a3118::structures::Volume,
    pub voice_prompt: VoicePrompt,
    pub auto_power_off_duration: a3118::structures::AutoPowerOffDuration,
    pub firmware_version: FirmwareVersion,
    pub serial_number: SerialNumber,
}

impl FromPacketBody for A3118StateUpdatePacket {
    type DirectionMarker = packet::InboundMarker;

    fn take<'a, E: ParseError<&'a [u8]> + ContextError<&'a [u8]>>(
        input: &'a [u8],
    ) -> IResult<&'a [u8], Self, E> {
        context(
            "a3118 state update packet",
            map(
                (
                    SingleBattery::take,
                    a3118::structures::BassUp::take,
                    a3118::structures::take_equalizer_configuration,
                    le_u8, // unknown
                    a3118::structures::Volume::take,
                    VoicePrompt::take,
                    a3118::structures::AutoPowerOffDuration::take,
                    FirmwareVersion::take,
                    SerialNumber::take,
                ),
                |(
                    battery,
                    bass_up,
                    equalizer_configuration,
                    _unknown,
                    volume,
                    voice_prompt,
                    auto_power_off_duration,
                    firmware_version,
                    serial_number,
                )| Self {
                    battery,
                    equalizer_configuration,
                    bass_up,
                    volume,
                    voice_prompt,
                    auto_power_off_duration,
                    firmware_version,
                    serial_number,
                },
            ),
        )
        .parse_complete(input)
    }
}

impl ToPacket for A3118StateUpdatePacket {
    type DirectionMarker = packet::InboundMarker;

    fn command(&self) -> Command {
        REQUEST_STATE_COMMAND
    }

    fn body(&self) -> Vec<u8> {
        [self.battery.level.0, self.battery.is_charging as u8]
            .into_iter()
            .chain(self.bass_up.bytes())
            .chain(iter::once(self.equalizer_configuration.preset_id() as u8))
            .chain(
                self.equalizer_configuration
                    .volume_adjustments_channel_1()
                    .bytes(),
            )
            .chain(iter::once(0)) // unknown
            .chain(self.volume.bytes())
            .chain(self.voice_prompt.bytes())
            .chain(self.auto_power_off_duration.bytes())
            .chain(self.firmware_version.to_string().into_bytes())
            .chain(self.serial_number.as_str().as_bytes().iter().copied())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use nom_language::error::VerboseError;

    use crate::devices::soundcore::common::packet::inbound::TryToPacket;

    use super::*;

    #[test]
    fn serialize_and_deserialize() {
        let packet = A3118StateUpdatePacket::default();
        let bytes = packet.to_packet().bytes_with_checksum();
        let (_, inbound) = packet::Inbound::take_with_checksum::<VerboseError<_>>(&bytes).unwrap();
        let parsed: A3118StateUpdatePacket = inbound.try_to_packet().unwrap();
        assert_eq!(packet, parsed);
    }
}
