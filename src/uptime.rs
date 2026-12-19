//! Elapsed time in the supported QEMU PC profile: the BIOS programs PIT
//! channel 0 (1,193,182 Hz) in rate-generator mode, reload 0 = 65536.
use core::fmt;

pub(crate) const PIT_INPUT_HZ: u128 = 1_193_182;
pub(crate) const RELOAD: u128 = 65_536;
// Round up a one-second wait to the next whole interrupt tick.
pub(crate) const TICKS_PER_SECOND: u64 = ((PIT_INPUT_HZ + RELOAD - 1) / RELOAD) as u64;

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Uptime {
    hours: u64,
    minutes: u8,
    seconds: u8,
}

impl Uptime {
    pub(crate) fn from_ticks(ticks: u64) -> Self {
        // Widen before multiplication; the quotient is always <= the input.
        let total = (u128::from(ticks) * RELOAD / PIT_INPUT_HZ) as u64;
        Self {
            hours: total / 3600,
            minutes: (total / 60 % 60) as u8,
            seconds: (total % 60) as u8,
        }
    }
}

impl fmt::Display for Uptime {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{:02}:{:02}:{:02}", self.hours, self.minutes, self.seconds)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test_case]
    fn converts_adjacent_ticks_at_minute_hour_day_and_u64_max() {
        for (tick, hours, minutes, seconds) in [
            (0, 0, 0, 0),
            (1092, 0, 0, 59), (1093, 0, 1, 0),
            (65543, 0, 59, 59), (65544, 1, 0, 0),
            (1573042, 23, 59, 59), (1573043, 24, 0, 0),
            (u64::MAX, 281443005066058, 55, 48),
        ] {
            assert_eq!(Uptime::from_ticks(tick), Uptime { hours, minutes, seconds });
        }
    }
}
