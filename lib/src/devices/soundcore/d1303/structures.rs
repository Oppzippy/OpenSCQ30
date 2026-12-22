use std::iter;

use nom::{
    IResult, Parser,
    combinator::map,
    error::{ContextError, ParseError, context},
    number::complete::{le_i16, le_i32, le_u8},
};
use strum::{EnumIter, EnumString, FromRepr, IntoStaticStr, VariantArray};

use crate::devices::soundcore::common::{packet::parsing::take_bool, structures::flag};

flag!(AutoPowerOffPrompt);
flag!(ListeningModePrompt);
flag!(NoiseCancelingPrompt);
flag!(IncomingCallsDuringBluetoothMode);
flag!(TapControlsDisabled);

/// What the earbuds do with audio once they detect you are asleep.
///
/// The official app offers the same three choices for the Sleep A30, but there they are split
/// into an enable flag and an action. Here a single value holds all three, and 0 means pause
/// rather than off.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Default,
    EnumIter,
    EnumString,
    FromRepr,
    IntoStaticStr,
    VariantArray,
    openscq30_i18n_macros::Translate,
)]
// Named like the Sleep A30's values, so that both devices accept the same ones.
#[allow(clippy::enum_variant_names)]
#[repr(u8)]
pub enum AutoSwitchOnceAsleep {
    PauseAudio = 0,
    // The Sleep A30's label adds that noise canceling is turned off, which the app does not say
    // for this device.
    #[translate("play-local-audio-once-asleep")]
    PlayLocalAudio = 1,
    #[default]
    KeepAudio = 2,
}

impl AutoSwitchOnceAsleep {
    pub fn take<'a, E: ParseError<&'a [u8]> + ContextError<&'a [u8]>>(
        input: &'a [u8],
    ) -> IResult<&'a [u8], Self, E> {
        context(
            "auto switch once asleep",
            map(le_u8, |value| Self::from_repr(value).unwrap_or_default()),
        )
        .parse_complete(input)
    }

    pub fn bytes(&self) -> [u8; 1] {
        [*self as u8]
    }
}

/// Like the Sleep A30's auto stop timer, but without the byte between the duration and the time
/// left.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AutoStopTimer {
    pub is_enabled: bool,
    pub duration_in_minutes: i16,
    pub time_left_in_seconds: i32,
}

impl AutoStopTimer {
    pub fn take<'a, E: ParseError<&'a [u8]> + ContextError<&'a [u8]>>(
        input: &'a [u8],
    ) -> IResult<&'a [u8], Self, E> {
        context(
            "auto stop timer",
            map(
                (take_bool, le_i16, le_i32),
                |(is_enabled, duration_in_minutes, time_left_in_seconds)| Self {
                    is_enabled,
                    duration_in_minutes,
                    time_left_in_seconds,
                },
            ),
        )
        .parse_complete(input)
    }

    pub fn bytes(&self) -> impl Iterator<Item = u8> {
        iter::once(u8::from(self.is_enabled))
            .chain(self.duration_in_minutes.to_le_bytes())
            .chain(self.time_left_in_seconds.to_le_bytes())
    }
}

#[cfg(test)]
mod tests {
    use nom_language::error::VerboseError;

    use super::*;

    #[test]
    fn parses_auto_stop_timer() {
        // 10 minutes, 600 seconds left
        let (_, timer) = AutoStopTimer::take::<VerboseError<_>>(&[1, 10, 0, 88, 2, 0, 0]).unwrap();
        assert_eq!(
            AutoStopTimer {
                is_enabled: true,
                duration_in_minutes: 10,
                time_left_in_seconds: 600,
            },
            timer,
        );
        assert_eq!(
            vec![1, 10, 0, 88, 2, 0, 0],
            timer.bytes().collect::<Vec<_>>()
        );
    }
}
