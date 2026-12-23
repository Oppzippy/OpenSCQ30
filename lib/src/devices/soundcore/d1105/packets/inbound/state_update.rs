use nom::{
    IResult, Parser,
    combinator::{all_consuming, map},
    error::{ContextError, ParseError, context},
    multi::{length_data, many0},
    number::complete::le_u8,
};

use crate::devices::soundcore::{
    common::{
        macros::state_update_packet_module,
        packet::{self, Command, inbound::FromPacketBody, outbound::ToPacket},
        structures::{
            BatteryLevel, CaseBatteryLevel, DisableAllButtons, DualBatteryLevel,
            DualFirmwareVersion, FirmwareVersion, HostDevice, LowBatteryPrompt, SerialNumber,
            TwsStatus,
        },
    },
    d1105::state::D1105State,
};

/// The AeroClip 2 sends its state as a list of tag, length, value entries, rather than as fields at
/// fixed offsets like the original AeroClip (A3388). Unknown tags are skipped.
mod tag {
    pub const HOST_DEVICE: u8 = 0x01;
    pub const TWS_CONNECTED: u8 = 0x02;
    // Battery values are two bytes: unknown (always seen as 0, possibly charging), then the level.
    pub const BATTERY_LEFT: u8 = 0x03;
    pub const BATTERY_RIGHT: u8 = 0x04;
    pub const FIRMWARE_VERSION_LEFT: u8 = 0x05;
    pub const FIRMWARE_VERSION_RIGHT: u8 = 0x06;
    pub const SERIAL_NUMBER: u8 = 0x07;
    pub const BATTERY_CASE: u8 = 0x08;
    pub const PROMPTS: u8 = 0x1a;
    pub const BUTTON_FLAGS: u8 = 0x1b;
}

const LOW_BATTERY_PROMPT_BIT: u8 = 0x02;
const DISABLE_ALL_BUTTONS_BIT: u8 = 0x01;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct D1105StateUpdatePacket {
    pub tws_status: TwsStatus,
    pub dual_battery_level: DualBatteryLevel,
    pub case_battery_level: CaseBatteryLevel,
    pub dual_firmware_version: DualFirmwareVersion,
    pub serial_number: SerialNumber,
    pub disable_all_buttons: DisableAllButtons,
    pub low_battery_prompt: LowBatteryPrompt,
}

impl FromPacketBody for D1105StateUpdatePacket {
    type DirectionMarker = packet::InboundMarker;

    fn take<'a, E: ParseError<&'a [u8]> + ContextError<&'a [u8]>>(
        input: &'a [u8],
    ) -> IResult<&'a [u8], Self, E> {
        let (input, entries) = context(
            "d1105 state update packet",
            all_consuming(many0((le_u8, length_data(le_u8)))),
        )
        .parse_complete(input)?;

        let mut state = Self::default();
        let mut firmware_version_left = None;
        let mut firmware_version_right = None;
        for (tag, value) in entries {
            match (tag, value) {
                (tag::HOST_DEVICE, _) => {
                    state.tws_status.host_device = HostDevice::take(value)?.1;
                }
                (tag::TWS_CONNECTED, [is_connected, ..]) => {
                    state.tws_status.is_connected = *is_connected == 1;
                }
                (tag::BATTERY_LEFT, [_, level, ..]) => {
                    state.dual_battery_level.left = BatteryLevel(*level);
                }
                (tag::BATTERY_RIGHT, [_, level, ..]) => {
                    state.dual_battery_level.right = BatteryLevel(*level);
                }
                (tag::BATTERY_CASE, [_, level, ..]) => {
                    state.case_battery_level = CaseBatteryLevel(BatteryLevel(*level));
                }
                (tag::FIRMWARE_VERSION_LEFT, _) => {
                    firmware_version_left = take_firmware_version(value)?.1;
                }
                (tag::FIRMWARE_VERSION_RIGHT, _) => {
                    firmware_version_right = take_firmware_version(value)?.1;
                }
                (tag::SERIAL_NUMBER, _) => {
                    state.serial_number = SerialNumber::take(value)?.1;
                }
                (tag::PROMPTS, [prompts, ..]) => {
                    state.low_battery_prompt =
                        LowBatteryPrompt(prompts & LOW_BATTERY_PROMPT_BIT != 0);
                }
                (tag::BUTTON_FLAGS, [flags, ..]) => {
                    state.disable_all_buttons =
                        DisableAllButtons(flags & DISABLE_ALL_BUTTONS_BIT != 0);
                }
                _ => (),
            }
        }
        state.dual_firmware_version = match (firmware_version_left, firmware_version_right) {
            (Some(left), Some(right)) => DualFirmwareVersion::Both { left, right },
            (Some(left), None) => DualFirmwareVersion::LeftOnly(left),
            (None, Some(right)) => DualFirmwareVersion::RightOnly(right),
            (None, None) => state.dual_firmware_version,
        };

        Ok((input, state))
    }
}

/// As with other earbuds, a version of all 0s or all 255s is taken to mean that it is unavailable.
fn take_firmware_version<'a, E: ParseError<&'a [u8]> + ContextError<&'a [u8]>>(
    input: &'a [u8],
) -> IResult<&'a [u8], Option<FirmwareVersion>, E> {
    if input.iter().all(|byte| *byte == 0) || input.iter().all(|byte| *byte == 255) {
        return Ok((&[], None));
    }
    map(FirmwareVersion::take, Some).parse_complete(input)
}

impl ToPacket for D1105StateUpdatePacket {
    type DirectionMarker = packet::InboundMarker;

    fn command(&self) -> Command {
        packet::inbound::STATE_COMMAND
    }

    fn body(&self) -> Vec<u8> {
        let [host_device, tws_connected] = self.tws_status.bytes();
        let firmware_version_bytes =
            |version: Option<FirmwareVersion>| version.map_or([0; 5], |version| version.bytes());
        let serial_number = self.serial_number.bytes().collect::<Vec<_>>();

        let mut body = Vec::new();
        let mut push = |tag: u8, value: &[u8]| {
            body.extend([tag, value.len() as u8]);
            body.extend(value);
        };
        push(tag::HOST_DEVICE, &[host_device]);
        push(tag::TWS_CONNECTED, &[tws_connected]);
        push(tag::BATTERY_LEFT, &[0, self.dual_battery_level.left.0]);
        push(tag::BATTERY_RIGHT, &[0, self.dual_battery_level.right.0]);
        push(
            tag::FIRMWARE_VERSION_LEFT,
            &firmware_version_bytes(self.dual_firmware_version.left()),
        );
        push(
            tag::FIRMWARE_VERSION_RIGHT,
            &firmware_version_bytes(self.dual_firmware_version.right()),
        );
        push(tag::SERIAL_NUMBER, &serial_number);
        push(tag::BATTERY_CASE, &[0, self.case_battery_level.0.0]);
        push(
            tag::PROMPTS,
            &[if self.low_battery_prompt.0 {
                LOW_BATTERY_PROMPT_BIT
            } else {
                0
            }],
        );
        push(
            tag::BUTTON_FLAGS,
            &[
                if self.disable_all_buttons.0 {
                    DISABLE_ALL_BUTTONS_BIT
                } else {
                    0
                },
                0,
                0,
            ],
        );
        body
    }
}

state_update_packet_module!(D1105State, D1105StateUpdatePacket);
