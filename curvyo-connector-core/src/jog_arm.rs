//! How long an armed jog input may stay without any jog before it disarms itself
//! (`specs/3q0n` S5-C10, S6-C4; ADR w7dv decision 1).
//!
//! Time is passed in as the time since any fixed start; nothing here reads a clock.

use std::time::Duration;

/// Ten minutes without jog input disarm a device (Frage rva5 C).
pub const ARM_IDLE: Duration = Duration::from_secs(600);

/// The last minute of the idle time, in which the device says how long it has left.
pub const ARM_WARNING: Duration = Duration::from_secs(60);

/// One armed device's idle clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArmClock {
    last_input: Duration,
}

impl ArmClock {
    /// A clock started by arming at `now`.
    #[must_use]
    pub fn arm(now: Duration) -> Self {
        Self { last_input: now }
    }

    /// A jog input at `now` restarts the count.
    pub fn touch(&mut self, now: Duration) {
        self.last_input = self.last_input.max(now);
    }

    /// Whether the idle time is over at `now`.
    #[must_use]
    pub fn expired(&self, now: Duration) -> bool {
        self.remaining(now).is_zero()
    }

    /// The time left at `now`, zero when over.
    #[must_use]
    pub fn remaining(&self, now: Duration) -> Duration {
        ARM_IDLE.saturating_sub(now.saturating_sub(self.last_input))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn s(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    #[test]
    fn s5_c10_a_clock_expires_ten_minutes_after_the_last_input() {
        let mut clock = ArmClock::arm(s(100));
        assert!(!clock.expired(s(699)));
        assert!(clock.expired(s(700)));
        clock.touch(s(650));
        assert!(!clock.expired(s(700)));
        assert_eq!(clock.remaining(s(1190)), s(60));
        assert!(clock.expired(s(1250)));
    }

    #[test]
    fn s5_c10_an_older_input_never_moves_the_clock_back() {
        let mut clock = ArmClock::arm(s(100));
        clock.touch(s(50));
        assert_eq!(clock.remaining(s(100)), ARM_IDLE);
    }
}
