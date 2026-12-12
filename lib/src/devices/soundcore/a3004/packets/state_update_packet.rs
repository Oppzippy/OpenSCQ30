use std::iter;

use nom::{
    IResult, Parser,
    bytes::complete::take,
    combinator::map,
    error::{ContextError, ParseError, context},
};

use crate::devices::soundcore::{
    a3004::state::A3004State,
    common::{
        macros::state_update_packet_module,
        packet::{self, Command, inbound::FromPacketBody, outbound::ToPacket, parsing::take_bool},
        structures::{
            CommonEqualizerConfiguration, FirmwareVersion, SerialNumber, SingleBattery, SoundModes,
        },
    },
};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct A3004StateUpdatePacket {
    pub battery: SingleBattery,
    pub equalizer_configuration: CommonEqualizerConfiguration<1, 10>,
    pub sound_modes: SoundModes,
    pub firmware_version: FirmwareVersion,
    pub serial_number: SerialNumber,
    pub dual_connections_enabled: bool,
}

impl FromPacketBody for A3004StateUpdatePacket {
    type DirectionMarker = packet::InboundMarker;

    fn take<'a, E: ParseError<&'a [u8]> + ContextError<&'a [u8]>>(
        input: &'a [u8],
    ) -> IResult<&'a [u8], Self, E> {
        context(
            "a3004 state update packet",
            map(
                (
                    SingleBattery::take,
                    FirmwareVersion::take,
                    SerialNumber::take,
                    CommonEqualizerConfiguration::take,
                    SoundModes::take,
                    take(2usize),
                    take_bool,
                ),
                |(
                    battery,
                    firmware_version,
                    serial_number,
                    equalizer_configuration,
                    sound_modes,
                    _unknown,
                    dual_connections_enabled,
                )| {
                    Self {
                        battery,
                        equalizer_configuration,
                        sound_modes,
                        firmware_version,
                        serial_number,
                        dual_connections_enabled,
                    }
                },
            ),
        )
        .parse_complete(input)
    }
}

impl ToPacket for A3004StateUpdatePacket {
    type DirectionMarker = packet::InboundMarker;

    fn command(&self) -> Command {
        packet::inbound::STATE_COMMAND
    }

    fn body(&self) -> Vec<u8> {
        self.battery
            .bytes()
            .into_iter()
            .chain(self.firmware_version.bytes())
            .chain(self.serial_number.bytes())
            .chain(self.equalizer_configuration.bytes())
            .chain(self.sound_modes.bytes())
            .chain([0, 0])
            .chain(iter::once(self.dual_connections_enabled.into()))
            .collect()
    }
}

state_update_packet_module!(A3004State, A3004StateUpdatePacket);

#[cfg(test)]
mod tests {
    use nom_language::error::VerboseError;

    use crate::devices::soundcore::common::{
        packet::inbound::TryToPacket,
        structures::{AmbientSoundMode, IsBatteryCharging},
    };

    use super::*;

    #[test]
    fn serialize_and_deserialize() {
        let bytes = A3004StateUpdatePacket::default()
            .to_packet()
            .bytes_with_checksum();
        let (_, packet) = packet::Inbound::take_with_checksum::<VerboseError<_>>(&bytes).unwrap();
        let _: A3004StateUpdatePacket = packet.try_to_packet().unwrap();
    }

    #[test]
    fn parse_q20i_state_update_packet() {
        let body = [
            0x04, 0x00, 0x30, 0x30, 0x2e, 0x32, 0x36, 0x33, 0x30, 0x30, 0x34, 0x38, 0x39, 0x30,
            0x39, 0x35, 0x62, 0x65, 0x32, 0x33, 0x38, 0x62, 0x30, 0xfe, 0xfe, 0x78, 0x78, 0x78,
            0x78, 0x78, 0x78, 0x78, 0x78, 0x78, 0x78, 0x00, 0x3f, 0x02, 0xff, 0x01, 0xff, 0x01,
            0x31, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
            0xff, 0xff, 0xff, 0xff, 0xff,
        ];
        let packet = packet::Inbound::new(packet::inbound::STATE_COMMAND, body.to_vec());
        let parsed: A3004StateUpdatePacket = packet.try_to_packet().unwrap();
        assert_eq!(parsed.battery.level.0, 4);
        assert_eq!(parsed.battery.is_charging, IsBatteryCharging::No);
        assert_eq!(parsed.firmware_version.to_string(), "00.26");
        assert_eq!(parsed.serial_number.as_str(), "300489095be238b0");
        assert_eq!(parsed.equalizer_configuration.preset_id(), 0xfefe);
        assert_eq!(
            parsed.sound_modes.ambient_sound_mode,
            AmbientSoundMode::NoiseCanceling
        );
        assert!(parsed.dual_connections_enabled);
    }

    #[test]
    fn parse_q20i_bass_booster_state_update_packet() {
        let body = [
            5, 0, 48, 48, 46, 50, 54, 51, 48, 48, 52, 54, 99, 57, 99, 53, 52, 101, 50, 51, 56, 98,
            48, 126, 126, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 0, 255, 255, 255, 255,
            255, 1, 49, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
            255, 255, 255,
        ];
        let packet = packet::Inbound::new(packet::inbound::STATE_COMMAND, body.to_vec());
        let parsed: A3004StateUpdatePacket = packet.try_to_packet().unwrap();
        assert_eq!(parsed.battery.level.0, 5);
        assert_eq!(parsed.battery.is_charging, IsBatteryCharging::No);
        assert_eq!(parsed.firmware_version.to_string(), "00.26");
        assert_eq!(parsed.equalizer_configuration.preset_id(), 0x7e7e);
        assert!(parsed.dual_connections_enabled);
    }

    #[test]
    fn parse_q21i_nc_state_update_packet() {
        let mut body = [
            3, 0, 48, 48, 46, 50, 56, 51, 48, 48, 52, 56, 97, 99, 52, 54, 100, 101, 50, 51, 56, 98,
            48, 126, 126, 120, 120, 120, 120, 120, 120, 120, 120, 120, 120, 0, 63, 2, 255, 1, 255,
            1, 49, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
            255, 255,
        ];
        let packet = packet::Inbound::new(packet::inbound::STATE_COMMAND, body.to_vec());
        let parsed: A3004StateUpdatePacket = packet.try_to_packet().unwrap();
        assert_eq!(parsed.battery.level.0, 3);
        assert_eq!(parsed.battery.is_charging, IsBatteryCharging::No);
        assert_eq!(parsed.firmware_version.to_string(), "00.28");
        assert_eq!(parsed.serial_number.as_str(), "30048ac46de238b0");
        assert_eq!(parsed.equalizer_configuration.preset_id(), 0x7e7e);
        assert_eq!(
            parsed.sound_modes.ambient_sound_mode,
            AmbientSoundMode::NoiseCanceling
        );
        assert!(parsed.dual_connections_enabled);

        body[41] = 0;
        let packet_disabled = packet::Inbound::new(packet::inbound::STATE_COMMAND, body.to_vec());
        let parsed_disabled: A3004StateUpdatePacket = packet_disabled.try_to_packet().unwrap();
        assert!(!parsed_disabled.dual_connections_enabled);
    }
}
