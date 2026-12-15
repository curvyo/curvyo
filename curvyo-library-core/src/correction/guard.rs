//! When a correction may be proposed and when a proposal is discarded (S14-C4, S14-C5, ADR je51).
//!
//! The rules are the same for steps, power and offsets: only an idle machine gets a proposal, and
//! a proposal not touched for [`IDLE_LIMIT`] is gone. No clock is read here, the caller passes
//! the time in; nothing here sends anything or reads a probe.

use std::time::Duration;

/// Ten minutes without input discard a proposal (S11-C9, S14-C4).
pub const IDLE_LIMIT: Duration = Duration::from_secs(600);

/// The host's clock in milliseconds as a duration; NaN and a negative one are 0, an infinite one
/// is the largest duration (it never reads as time zero). The session refuses a clock that is
/// not a finite, non-negative number before it asks (see [`clock_is_sane`]).
#[must_use]
pub fn clock(ms: f64) -> Duration {
    if ms == f64::INFINITY {
        Duration::MAX
    } else if ms.is_finite() && ms > 0.0 {
        // invariant: finite and positive; a clock beyond u64 milliseconds saturates.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        Duration::from_millis(ms as u64)
    } else {
        Duration::ZERO
    }
}

/// Whether the host's clock is a finite, non-negative number of milliseconds; any other value is
/// not a time, and the proposal asked with it counts as expired.
#[must_use]
pub fn clock_is_sane(ms: f64) -> bool {
    ms.is_finite() && ms >= 0.0
}

/// Whether the controller's state allows a proposal and a write: Idle, Ready or Done. A job
/// running, a Start in progress, Alarm, Hold, Jog, Home and an unknown state do not (S14-C5).
#[must_use]
pub fn state_is_idle(state: Option<&str>) -> bool {
    matches!(state, Some("Idle" | "Ready" | "Done"))
}

/// When a proposal was last touched; it is discarded [`IDLE_LIMIT`] later (the injected clock).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Expiry {
    touched: Option<Duration>,
}

impl Expiry {
    /// Starts or restarts the ten minutes at `now`.
    pub fn touch(&mut self, now: Duration) {
        self.touched = Some(now);
    }

    /// Whether ten minutes have passed since the last touch at `now`.
    #[must_use]
    pub fn expired(&self, now: Duration) -> bool {
        self.touched
            .is_some_and(|t| now.saturating_sub(t) >= IDLE_LIMIT)
    }

    /// Forgets the touch (the proposal is gone).
    pub fn clear(&mut self) {
        self.touched = None;
    }

    /// Whether the proposal has been touched at all.
    #[must_use]
    pub fn is_set(&self) -> bool {
        self.touched.is_some()
    }
}

/// The life of one proposal that a measurement armed (power, offset): it ends with the events of
/// safety rule (b) and S14-C5, and nothing of it is stored.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Life {
    old: Option<f64>,
    expiry: Expiry,
}

impl Life {
    /// A measurement armed a proposal computed from `old` at `now`.
    pub fn arm(&mut self, old: f64, now: Duration) {
        self.old = Some(old);
        self.expiry.touch(now);
    }

    /// The maker's input in the step keeps the proposal alive another ten minutes.
    pub fn touch(&mut self, now: Duration) {
        if self.old.is_some() {
            self.expiry.touch(now);
        }
    }

    /// Whether a proposal is armed, for the machine's `idle` state and link, the value `old` the
    /// controller or profile has now, and the clock `now` (`None`: the host gave none). One that
    /// is not idle, not linked, computed from another old value or ten minutes old is discarded.
    pub fn alive(&mut self, idle: bool, linked: bool, old: f64, now: Option<Duration>) -> bool {
        let Some(was) = self.old else {
            return false;
        };
        if !old.is_finite() {
            // An unknown old value is a changed old value.
            self.discard();
            return false;
        }
        let aged = now.is_some_and(|n| self.expiry.expired(n));
        if !idle || !linked || (was - old).abs() > 1e-9 || aged {
            self.discard();
            return false;
        }
        true
    }

    /// The proposal is gone (Back, Stop, a write, a lost connection).
    pub fn discard(&mut self) {
        self.old = None;
        self.expiry.clear();
    }

    /// Whether a proposal is armed.
    #[must_use]
    pub fn is_armed(&self) -> bool {
        self.old.is_some()
    }
}
