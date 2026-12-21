use std::iter;

use nom::{
    IResult, Parser,
    combinator::map,
    error::{ContextError, ParseError, context},
    number::complete::{le_i16, le_i32},
};

use crate::devices::soundcore::common::{packet::parsing::take_bool, structures::flag};

flag!(AutoPowerOffPrompt);
flag!(ListeningModePrompt);
flag!(NoiseCancelingPrompt);
flag!(IncomingCallsDuringBluetoothMode);
flag!(TapControlsDisabled);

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
