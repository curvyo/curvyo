//! The fire step of a laser power test: its bounds, the lines it writes and why it is refused
//! (`specs/3q0n` S12-C5 to C8, ADR p4a3 decision 10).
//!
//! The lines are the pulse block of `0118` 2d with a longer dwell: `G1` first because GRBL's
//! laser mode switches the beam off under the default `G0`, then `M3 S<n>` (constant power
//! keeps the beam on at standstill, `M4` does not), `G4 P<seconds>`, and `M5 S0`, which every
//! end of the step ends in. Whether a dwell fires on real hardware is not verified (see the
//! plan of the story).

use std::time::Duration;

use serde::{Deserialize, Serialize};

/// The longest dwell of one step, in milliseconds (S12-C5, Proposal).
pub const MAX_DWELL_MS: u32 = 3_000;

/// The shortest dwell of one step, in milliseconds.
pub const MIN_DWELL_MS: u32 = 50;

/// How old the last status may be when a step fires (S12-C7).
pub const STATUS_FRESH: Duration = Duration::from_secs(2);

/// How a fire step ended; every way leaves the laser off.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FireOutcome {
    /// The block ran to its own `M5`.
    Done,
    /// Stop ended it.
    Stopped,
    /// The controller or the connector ended it for the reason: a hold, the door, an alarm, a
    /// refused line, a block that did not end in time.
    Failed {
        /// The sentence.
        detail: String,
    },
    /// Nothing was written: the connector refused the step.
    Refused {
        /// The sentence.
        detail: String,
    },
    /// The controller or the link was lost; the connector's safety bytes went out.
    Lost,
}

/// Why a step is not fired, in the sentence the app shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum FireRefusal {
    /// `S` is zero or the dwell is outside 50 ms to 3,000 ms.
    #[error("The power or the duration is outside what a test may fire.")]
    Request,
    /// The machine is not `Idle` (a job, a jog, an alarm, a stop in flight).
    #[error("Not idle.")]
    NotIdle,
    /// The controller reports a state word (`Door`, `Hold`, `Check`, `Sleep`).
    #[error("Controller state: {0}.")]
    Word(&'static str),
    /// The controller reports an open door (`Pn:D`).
    #[error("The door is open.")]
    Door,
    /// The laser mode (`$32`) is off or not known.
    #[error("Laser mode is off.")]
    LaserMode,
    /// `$30` is not known, or `S` is above it.
    #[error("S is above the controller's maximum.")]
    AboveMaximum,
    /// The fresh report's accessory field shows the laser on.
    #[error("The laser is on.")]
    LaserOn,
    /// The last status is older than 2 s or none arrived.
    #[error("No recent status.")]
    NoRecentStatus,
}

/// What the job machine knows when a fire step is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StateFacts<'a> {
    /// The machine is `Idle` (not `Ready`, not running, not stopping).
    pub idle: bool,
    /// The controller state word outside the job's states, if any.
    pub word: Option<&'a str>,
    /// The controller's laser mode is off or could not be read.
    pub laser_unusable: bool,
}

/// The refusal the job machine gives before anything reaches the controller.
#[must_use]
pub fn fire_state_refusal(s: u32, dwell_ms: u32, facts: &StateFacts<'_>) -> Option<FireRefusal> {
    if s == 0 || !(MIN_DWELL_MS..=MAX_DWELL_MS).contains(&dwell_ms) {
        return Some(FireRefusal::Request);
    }
    if !facts.idle {
        return Some(FireRefusal::NotIdle);
    }
    if let Some(word) = facts.word {
        return Some(match word {
            "Door" => FireRefusal::Door,
            "Hold" => FireRefusal::Word("Hold"),
            "Check" => FireRefusal::Word("Check"),
            "Sleep" => FireRefusal::Word("Sleep"),
            _ => FireRefusal::NotIdle,
        });
    }
    facts.laser_unusable.then_some(FireRefusal::LaserMode)
}

/// What the controller side knows right before the bytes go out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WireFacts<'a> {
    /// How long ago the last status report was read; `None` when none was.
    pub status_age: Option<Duration>,
    /// The state word of that report.
    pub state: &'a str,
    /// The input pins of that report (`Pn:`).
    pub pins: &'a str,
    /// `$32` as read: laser mode on.
    pub laser_mode: Option<bool>,
    /// `$30` as read.
    pub s_max: Option<u32>,
}

/// The refusal at the controller, with the facts of its last status: the answer to a stale
/// status, an open door, laser mode off and an `S` above `$30` (S12-C2, C7).
#[must_use]
pub fn fire_wire_refusal(s: u32, facts: &WireFacts<'_>) -> Option<FireRefusal> {
    match facts.status_age {
        Some(age) if age <= STATUS_FRESH => {}
        _ => return Some(FireRefusal::NoRecentStatus),
    }
    if facts.state != "Idle" {
        return Some(if facts.state == "Door" {
            FireRefusal::Door
        } else {
            FireRefusal::NotIdle
        });
    }
    if facts.pins.contains('D') {
        return Some(FireRefusal::Door);
    }
    if facts.laser_mode != Some(true) {
        return Some(FireRefusal::LaserMode);
    }
    match facts.s_max {
        Some(max) if s <= max => None,
        _ => Some(FireRefusal::AboveMaximum),
    }
}

/// The three lines of a fire step: `G1 M3 S<s>`, the dwell in seconds with three decimals,
/// and `M5 S0`.
#[must_use]
pub fn fire_lines(s: u32, dwell_ms: u32) -> [String; 3] {
    [
        format!("G1 M3 S{s}\n"),
        format!("G4 P{}.{:03}\n", dwell_ms / 1_000, dwell_ms % 1_000),
        "M5 S0\n".to_owned(),
    ]
}

#[cfg(test)]
mod tests;
