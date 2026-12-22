use crate::devices::soundcore::{
    common::packet,
    d1303::structures::{AutoStopTimer, AutoSwitchOnceAsleep},
};

/// Same command as on the Sleep A30, but the body is only enabled and duration.
pub fn set_auto_stop_timer(auto_stop_timer: &AutoStopTimer) -> packet::Outbound {
    packet::Outbound::new(
        packet::Command([21, 133]),
        // does not include time left
        std::iter::once(u8::from(auto_stop_timer.is_enabled))
            .chain(auto_stop_timer.duration_in_minutes.to_le_bytes())
            .collect(),
    )
}

/// Same command as on the Sleep A30, but the values mean something different and there is no
/// separate command for the action (see [`AutoSwitchOnceAsleep`]).
pub fn set_auto_switch_once_asleep(value: AutoSwitchOnceAsleep) -> packet::Outbound {
    packet::Outbound::new(packet::Command([21, 143]), value.bytes().to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Captured from a Sleep Earbuds 4 while setting the timer to 10 and then 20 minutes in the
    /// official app.
    #[test]
    fn set_auto_stop_timer_matches_captured_packets() {
        for (minutes, expected) in [
            (
                10,
                [
                    0x08, 0xee, 0x00, 0x00, 0x00, 0x15, 0x85, 0x0d, 0x00, 0x01, 0x0a, 0x00, 0xa8,
                ],
            ),
            (
                20,
                [
                    0x08, 0xee, 0x00, 0x00, 0x00, 0x15, 0x85, 0x0d, 0x00, 0x01, 0x14, 0x00, 0xb2,
                ],
            ),
        ] {
            let timer = AutoStopTimer {
                is_enabled: true,
                duration_in_minutes: minutes,
                time_left_in_seconds: 0,
            };
            assert_eq!(
                expected,
                set_auto_stop_timer(&timer).bytes_with_checksum()[..]
            );
        }
    }
}
