//! When an input hook that ended is started again: 1, 2, 4 ... 60 seconds after each quick
//! failure (ADR 2sak decision 3). Time is passed in; nothing here reads a clock.

use std::time::Duration;

/// The longest wait between two starts.
pub const MAX_BACKOFF: Duration = Duration::from_secs(60);

/// A run that lasted this long was not a failure: the next wait starts at one second again.
pub const STABLE: Duration = Duration::from_secs(60);

/// The restart schedule of one input hook.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Restarts {
    failures: u32,
    started: Option<Duration>,
    not_before: Duration,
}

impl Restarts {
    /// Whether the hook may be started at `now`.
    #[must_use]
    pub fn may_start(&self, now: Duration) -> bool {
        now >= self.not_before
    }

    /// The hook was started at `now`.
    pub fn started(&mut self, now: Duration) {
        self.started = Some(now);
    }

    /// The hook ended at `now`; it may start again after the returned wait.
    pub fn ended(&mut self, now: Duration) -> Duration {
        let ran = self
            .started
            .take()
            .map_or(Duration::ZERO, |at| now.saturating_sub(at));
        if ran >= STABLE {
            self.failures = 0;
        }
        let wait = Duration::from_secs(1_u64 << self.failures.min(6)).min(MAX_BACKOFF);
        self.failures = self.failures.saturating_add(1);
        self.not_before = now + wait;
        wait
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn s(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    #[test]
    fn s6_c05_the_wait_doubles_to_sixty_seconds_and_a_long_run_resets_it() {
        let mut restarts = Restarts::default();
        assert!(restarts.may_start(s(0)));
        let mut now = s(100);
        let mut waits = Vec::new();
        for _ in 0..9 {
            restarts.started(now);
            waits.push(restarts.ended(now).as_secs());
            assert!(!restarts.may_start(now));
            now += *waits
                .last()
                .map(|w| Duration::from_secs(*w))
                .as_ref()
                .unwrap();
            assert!(restarts.may_start(now));
        }
        assert_eq!(waits, [1, 2, 4, 8, 16, 32, 60, 60, 60]);
        // It ran for a minute: the next failure waits one second again.
        restarts.started(now);
        assert_eq!(restarts.ended(now + s(60)), s(1));
        // One that ends before it was started counts as a quick failure.
        assert_eq!(restarts.ended(now + s(61)), s(2));
    }
}
