use nom::{
    IResult, Parser,
    error::{ContextError, ParseError, context},
    multi::{length_data, many0},
    number::complete::le_u8,
};

use crate::devices::soundcore::{
    common::{
        macros::state_update_packet_module,
        packet::{self, Command, inbound::FromPacketBody, outbound::ToPacket},
        structures::{
            BatteryLevel, DualBatteryLevel, DualFirmwareVersion, LowBatteryPrompt, SerialNumber,
            TwsStatus, button_configuration::ButtonStatusCollection,
        },
    },
    d1301,
    d1303::{self, state::D1303State},
};

/// Unlike older devices, the Sleep Earbuds 4 send their state as a list of tag, length, value
/// entries rather than as fields at fixed offsets.
mod tag {
    pub const HOST_DEVICE: u8 = 0x01;
    pub const TWS_CONNECTED: u8 = 0x02;
    pub const BATTERY_LEFT: u8 = 0x03;
    pub const BATTERY_RIGHT: u8 = 0x04;
    pub const FIRMWARE_VERSION_LEFT: u8 = 0x05;
    pub const FIRMWARE_VERSION_RIGHT: u8 = 0x06;
    pub const SERIAL_NUMBER: u8 = 0x07;
    /// One tag per button, in the order of [`d1301::BUTTON_CONFIGURATION_SETTINGS`].
    pub const BUTTONS: [u8; 4] = [0x0f, 0x10, 0x11, 0x12];
    pub const PROMPTS: u8 = 0x1a;
    pub const FLAGS: u8 = 0x1b;
    pub const AUTO_SWITCH_ONCE_ASLEEP: u8 = 0x21;
    pub const AUTO_STOP_TIMER: u8 = 0x51;
}

/// Bits of the first byte of [`tag::PROMPTS`].
mod prompt_bit {
    pub const LOW_BATTERY: u8 = 0x02;
    pub const AUTO_POWER_OFF: u8 = 0x04;
    pub const LISTENING_MODE: u8 = 0x20;
    pub const NOISE_CANCELING: u8 = 0x40;
}

/// Byte offsets in [`tag::FLAGS`].
mod flag_byte {
    pub const TAP_CONTROLS_DISABLED: usize = 0;
    pub const INCOMING_CALLS: usize = 2;
    /// Value of the incoming calls byte when enabled, as the official app leaves it.
    pub const INCOMING_CALLS_ENABLED: u8 = 0xa0;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct D1303StateUpdatePacket {
    pub tws_status: TwsStatus,
    pub dual_battery_level: DualBatteryLevel,
    pub dual_firmware_version: DualFirmwareVersion,
    pub serial_number: SerialNumber,
    pub button_configuration: ButtonStatusCollection<4>,
    pub low_battery_prompt: LowBatteryPrompt,
    pub auto_power_off_prompt: d1303::structures::AutoPowerOffPrompt,
    pub listening_mode_prompt: d1303::structures::ListeningModePrompt,
    pub noise_canceling_prompt: d1303::structures::NoiseCancelingPrompt,
    pub incoming_calls_during_bluetooth_mode: d1303::structures::IncomingCallsDuringBluetoothMode,
    pub tap_controls_disabled: d1303::structures::TapControlsDisabled,
    pub auto_stop_timer: d1303::structures::AutoStopTimer,
    pub auto_switch_once_asleep: d1303::structures::AutoSwitchOnceAsleep,
}

impl Default for D1303StateUpdatePacket {
    fn default() -> Self {
        Self {
            tws_status: Default::default(),
            dual_battery_level: Default::default(),
            dual_firmware_version: Default::default(),
            serial_number: Default::default(),
            button_configuration: d1301::BUTTON_CONFIGURATION_SETTINGS.default_status_collection(),
            low_battery_prompt: Default::default(),
            auto_power_off_prompt: Default::default(),
            listening_mode_prompt: Default::default(),
            noise_canceling_prompt: Default::default(),
            incoming_calls_during_bluetooth_mode: Default::default(),
            tap_controls_disabled: Default::default(),
            auto_stop_timer: d1303::structures::AutoStopTimer {
                is_enabled: false,
                duration_in_minutes: 30,
                time_left_in_seconds: 0,
            },
            auto_switch_once_asleep: Default::default(),
        }
    }
}

fn take_entries<'a, E: ParseError<&'a [u8]> + ContextError<&'a [u8]>>(
    input: &'a [u8],
) -> IResult<&'a [u8], Vec<(u8, &'a [u8])>, E> {
    context("tlv entries", many0((le_u8, length_data(le_u8)))).parse_complete(input)
}

/// Runs `parser` on the value of `tag`, or returns `None` if the tag is missing. A value that
/// does not parse is an error rather than a missing tag, since that means the format changed.
fn parse_value<'a, O, E, P>(
    entries: &[(u8, &'a [u8])],
    tag: u8,
    mut parser: P,
) -> Result<Option<O>, nom::Err<E>>
where
    E: ParseError<&'a [u8]> + ContextError<&'a [u8]>,
    P: Parser<&'a [u8], Output = O, Error = E>,
{
    entries
        .iter()
        .find(|(t, _)| *t == tag)
        .map(|(_, value)| parser.parse_complete(value).map(|(_, output)| output))
        .transpose()
}

/// For values that have to be put together from several entries before parsing, and so do not
/// borrow from the packet.
type LocalError<'b> = nom::error::Error<&'b [u8]>;

fn verify_error<'a, E: ParseError<&'a [u8]> + ContextError<&'a [u8]>>(
    input: &'a [u8],
    context: &'static str,
) -> nom::Err<E> {
    nom::Err::Error(E::add_context(
        input,
        context,
        E::from_error_kind(input, nom::error::ErrorKind::Verify),
    ))
}

fn value<'a>(entries: &[(u8, &'a [u8])], tag: u8) -> Option<&'a [u8]> {
    entries.iter().find(|(t, _)| *t == tag).map(|(_, v)| *v)
}

impl FromPacketBody for D1303StateUpdatePacket {
    type DirectionMarker = packet::InboundMarker;

    fn take<'a, E: ParseError<&'a [u8]> + ContextError<&'a [u8]>>(
        input: &'a [u8],
    ) -> IResult<&'a [u8], Self, E> {
        let (remaining, entries) =
            context("d1303 state update packet", take_entries).parse_complete(input)?;
        let default = Self::default();

        let tws_status = match (
            value(&entries, tag::HOST_DEVICE),
            value(&entries, tag::TWS_CONNECTED),
        ) {
            (Some([host_device]), Some([tws_connected])) => {
                TwsStatus::take::<LocalError>(&[*host_device, *tws_connected])
                    .map_err(|_| verify_error(input, "tws status"))?
                    .1
            }
            _ => default.tws_status,
        };

        // [?, level in percent]; the first byte has always been 0 so far, so it is not known
        // whether it is the charging flag.
        let battery_level = |tag| match value(&entries, tag) {
            Some([_, level]) => Some(BatteryLevel(*level)),
            _ => None,
        };
        let dual_battery_level = DualBatteryLevel {
            left: battery_level(tag::BATTERY_LEFT).unwrap_or_default(),
            right: battery_level(tag::BATTERY_RIGHT).unwrap_or_default(),
        };

        let dual_firmware_version = match (
            value(&entries, tag::FIRMWARE_VERSION_LEFT),
            value(&entries, tag::FIRMWARE_VERSION_RIGHT),
        ) {
            (Some(left), Some(right)) => {
                let bytes = [left, right].concat();
                DualFirmwareVersion::take::<LocalError>(&bytes)
                    .map_err(|_| verify_error(input, "firmware version"))?
                    .1
            }
            _ => default.dual_firmware_version,
        };

        let serial_number =
            parse_value(&entries, tag::SERIAL_NUMBER, SerialNumber::take)?.unwrap_or_default();

        // Each button is [action, action]. Both have always been equal so far; they are assumed
        // to be the TWS disconnected and connected actions, packed into the nibbles the shared
        // button configuration code expects.
        let button_configuration = if tag::BUTTONS
            .iter()
            .all(|tag| matches!(value(&entries, *tag), Some([_, _])))
        {
            let bytes = tag::BUTTONS
                .iter()
                .filter_map(|tag| value(&entries, *tag))
                .map(|v| (v[0] << 4) | (v[1] & 0x0f))
                .collect::<Vec<_>>();
            ButtonStatusCollection::take::<LocalError, 4>(
                d1301::BUTTON_CONFIGURATION_SETTINGS.parse_settings(),
            )(&bytes)
            .map_err(|_| verify_error(input, "button configuration"))?
            .1
        } else {
            default.button_configuration
        };

        let prompts = value(&entries, tag::PROMPTS)
            .and_then(|v| v.first().copied())
            .unwrap_or_default();
        let flags = value(&entries, tag::FLAGS).unwrap_or_default();
        let flag_byte = |index: usize| flags.get(index).copied().unwrap_or_default();

        let auto_stop_timer = parse_value(
            &entries,
            tag::AUTO_STOP_TIMER,
            d1303::structures::AutoStopTimer::take,
        )?
        .unwrap_or(default.auto_stop_timer);

        let auto_switch_once_asleep = parse_value(
            &entries,
            tag::AUTO_SWITCH_ONCE_ASLEEP,
            d1303::structures::AutoSwitchOnceAsleep::take,
        )?
        .unwrap_or_default();

        Ok((
            remaining,
            Self {
                tws_status,
                dual_battery_level,
                dual_firmware_version,
                serial_number,
                button_configuration,
                low_battery_prompt: LowBatteryPrompt(prompts & prompt_bit::LOW_BATTERY != 0),
                auto_power_off_prompt: d1303::structures::AutoPowerOffPrompt(
                    prompts & prompt_bit::AUTO_POWER_OFF != 0,
                ),
                listening_mode_prompt: d1303::structures::ListeningModePrompt(
                    prompts & prompt_bit::LISTENING_MODE != 0,
                ),
                noise_canceling_prompt: d1303::structures::NoiseCancelingPrompt(
                    prompts & prompt_bit::NOISE_CANCELING != 0,
                ),
                incoming_calls_during_bluetooth_mode:
                    d1303::structures::IncomingCallsDuringBluetoothMode(
                        flag_byte(flag_byte::INCOMING_CALLS) != 0,
                    ),
                tap_controls_disabled: d1303::structures::TapControlsDisabled(
                    flag_byte(flag_byte::TAP_CONTROLS_DISABLED) != 0,
                ),
                auto_stop_timer,
                auto_switch_once_asleep,
            },
        ))
    }
}

impl ToPacket for D1303StateUpdatePacket {
    type DirectionMarker = packet::InboundMarker;

    fn command(&self) -> Command {
        packet::inbound::STATE_COMMAND
    }

    fn body(&self) -> Vec<u8> {
        let [host_device, tws_connected] = self.tws_status.bytes();
        let firmware = self.dual_firmware_version.bytes().collect::<Vec<_>>();
        let (firmware_left, firmware_right) = firmware.split_at(firmware.len() / 2);
        let buttons = self
            .button_configuration
            .bytes(d1301::BUTTON_CONFIGURATION_SETTINGS.parse_settings())
            .collect::<Vec<_>>();

        let mut prompts = 0;
        for (enabled, bit) in [
            (self.low_battery_prompt.0, prompt_bit::LOW_BATTERY),
            (self.auto_power_off_prompt.0, prompt_bit::AUTO_POWER_OFF),
            (self.listening_mode_prompt.0, prompt_bit::LISTENING_MODE),
            (self.noise_canceling_prompt.0, prompt_bit::NOISE_CANCELING),
        ] {
            if enabled {
                prompts |= bit;
            }
        }
        let mut flags = [0; 4];
        flags[flag_byte::TAP_CONTROLS_DISABLED] = self.tap_controls_disabled.0.into();
        if self.incoming_calls_during_bluetooth_mode.0 {
            flags[flag_byte::INCOMING_CALLS] = flag_byte::INCOMING_CALLS_ENABLED;
        }

        let mut entries: Vec<(u8, Vec<u8>)> = vec![
            (tag::HOST_DEVICE, vec![host_device]),
            (tag::TWS_CONNECTED, vec![tws_connected]),
            (tag::BATTERY_LEFT, vec![0, self.dual_battery_level.left.0]),
            (tag::BATTERY_RIGHT, vec![0, self.dual_battery_level.right.0]),
            (tag::FIRMWARE_VERSION_LEFT, firmware_left.to_vec()),
            (tag::FIRMWARE_VERSION_RIGHT, firmware_right.to_vec()),
            (tag::SERIAL_NUMBER, self.serial_number.bytes().collect()),
        ];
        entries.extend(
            tag::BUTTONS
                .iter()
                .zip(buttons)
                .map(|(tag, byte)| (*tag, vec![byte >> 4, byte & 0x0f])),
        );
        entries.extend([
            (tag::PROMPTS, vec![prompts, 0]),
            (tag::FLAGS, flags.to_vec()),
            (
                tag::AUTO_SWITCH_ONCE_ASLEEP,
                self.auto_switch_once_asleep.bytes().to_vec(),
            ),
            (tag::AUTO_STOP_TIMER, self.auto_stop_timer.bytes().collect()),
        ]);

        entries
            .into_iter()
            .flat_map(|(tag, value)| {
                [tag, u8::try_from(value.len()).expect("values are short")]
                    .into_iter()
                    .chain(value)
            })
            .collect()
    }
}

state_update_packet_module!(D1303State, D1303StateUpdatePacket);
