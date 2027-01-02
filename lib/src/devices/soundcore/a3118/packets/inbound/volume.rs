use nom::{
    IResult, Parser,
    combinator::map,
    error::{ContextError, ParseError, context},
};

use crate::devices::soundcore::{
    a3118,
    common::packet::{self, inbound::FromPacketBody, outbound::ToPacket},
};

/// Sent by the device when its volume is changed with its buttons
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct A3118VolumePacket(pub a3118::structures::Volume);

impl A3118VolumePacket {
    pub const COMMAND: packet::Command = packet::Command([0x01, 0x09]);
}

impl FromPacketBody for A3118VolumePacket {
    type DirectionMarker = packet::InboundMarker;

    fn take<'a, E: ParseError<&'a [u8]> + ContextError<&'a [u8]>>(
        input: &'a [u8],
    ) -> IResult<&'a [u8], Self, E> {
        context(
            "a3118 volume packet",
            map(a3118::structures::Volume::take, Self),
        )
        .parse_complete(input)
    }
}

impl ToPacket for A3118VolumePacket {
    type DirectionMarker = packet::InboundMarker;

    fn command(&self) -> packet::Command {
        Self::COMMAND
    }

    fn body(&self) -> Vec<u8> {
        self.0.bytes().collect()
    }
}

#[cfg(test)]
mod tests {
    use nom_language::error::VerboseError;

    use crate::devices::soundcore::common::packet::inbound::TryToPacket;

    use super::*;

    #[test]
    fn parses_captured_packet() {
        let bytes = [
            0x09, 0xff, 0x00, 0x00, 0x01, 0x01, 0x09, 0x0b, 0x00, 0x09, 0x27,
        ];
        let (_, inbound) = packet::Inbound::take_with_checksum::<VerboseError<_>>(&bytes).unwrap();
        let packet: A3118VolumePacket = inbound.try_to_packet().unwrap();
        assert_eq!(A3118VolumePacket(a3118::structures::Volume(9)), packet);
    }
}
