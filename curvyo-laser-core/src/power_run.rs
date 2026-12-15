//! The fire sequence of a laser power test as a pure state machine (`specs/3q0n` S12-C5 to C8,
//! ADR p4a3 decision 10): the checklist, the duration, the steps in ascending order, the one step
//! that fires per press, and "Laser state not confirmed" after every end.
//!
//! Nothing here fires: [`PowerRun::fire`] gives the order the host sends as `FireTest`, and only
//! when every gate is open. The connector is the one that keeps the laser off; this is what the
//! maker sees and what the app may ask.

use crate::power_curve::{CURVE_STEPS, ReadingError, step_percent};

/// The rows the maker confirms before a step may fire (UX 16.4).
pub const CHECKS: [&str; 5] = [
    "No material is under the head.",
    "The power meter is under the head.",
    "The lid is closed.",
    "I wear eye protection.",
    "My hand is on the emergency stop.",
];

/// The duration of a new test, in milliseconds (a **Proposal**).
pub const DEFAULT_DURATION: &str = "2.0";
/// The longest duration, in milliseconds (a **Proposal**).
pub const MAX_DURATION_MS: u32 = 3_000;
/// The shortest duration, in milliseconds.
pub const MIN_DURATION_MS: u32 = 100;

/// Where the sequence stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// No step runs and the laser is known off (or was never lit).
    Ready,
    /// The step (0 based) fires.
    Firing(usize),
    /// A step ended and no status has confirmed the laser off yet.
    NotConfirmed,
}

/// How a step ended, as the connector said it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    /// The block ran to its own `M5`.
    Done,
    /// Stop ended it.
    Stopped,
    /// The controller or the connector ended it, with the sentence.
    Failed(String),
    /// The connector wrote nothing, with the sentence.
    Refused(String),
    /// The controller or the link was lost.
    Lost,
}

/// What the app knows of the machine when the maker presses Fire.
#[derive(Debug, Clone, Copy, Default)]
#[allow(clippy::struct_excessive_bools)] // independent facts of the link, each read on its own
pub struct GateFacts<'a> {
    /// The maker is an owner of the connector.
    pub owner: bool,
    /// The connector knows `FireTest` (an older one answered `UnknownType`).
    pub supported: bool,
    /// Why the link cannot be used.
    pub link_cause: Option<&'a str>,
    /// The connector's state name.
    pub state: Option<&'a str>,
    /// The controller reports the door open (`Door`, `Pn:D`).
    pub door_open: bool,
    /// No status of the controller has reached the app. The app cannot see a status's age, the
    /// pins or `$32`: the connector refuses on those at the wire (`fire_wire_refusal`) and its
    /// words reach the failure line, so they are not gates here.
    pub no_status: bool,
}

/// A step the host sends as `FireTest`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FireOrder {
    /// The step, 0 based.
    pub step: usize,
    /// The spindle value, at most the profile's maximum.
    pub s: u32,
    /// The dwell in milliseconds, 100 to 3,000.
    pub dwell_ms: u32,
}

/// One power test's run.
#[derive(Debug, Clone, PartialEq)]
pub struct PowerRun {
    checks: [bool; CHECKS.len()],
    duration: String,
    readings: [String; CURVE_STEPS],
    fired: [bool; CURVE_STEPS],
    phase: Phase,
    words: Option<String>,
}

impl Default for PowerRun {
    fn default() -> Self {
        Self {
            checks: [false; CHECKS.len()],
            duration: DEFAULT_DURATION.to_owned(),
            readings: Default::default(),
            fired: [false; CURVE_STEPS],
            phase: Phase::Ready,
            words: None,
        }
    }
}

/// The milliseconds of a typed duration in seconds, or the words of the field's refusal.
fn parse_duration(text: &str) -> Result<u32, &'static str> {
    let seconds: f64 = text
        .trim()
        .replace(',', ".")
        .parse()
        .map_err(|_| "A number of seconds")?;
    if !seconds.is_finite() || seconds <= 0.0 {
        return Err("A number of seconds");
    }
    if seconds > f64::from(MAX_DURATION_MS) / 1_000.0 {
        return Err("At most 3 s");
    }
    // invariant: finite, above 0 and at most 3 s, so the product fits a `u32`.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let ms = (seconds * 1_000.0).round() as u32;
    if ms < MIN_DURATION_MS {
        return Err("At least 0.1 s");
    }
    Ok(ms)
}

impl PowerRun {
    /// Ticks or clears the checklist row `index`; a row that does not exist changes nothing.
    pub fn set_check(&mut self, index: usize, on: bool) {
        if let Some(slot) = self.checks.get_mut(index) {
            *slot = on;
        }
    }

    /// The rows as ticked.
    #[must_use]
    pub const fn checks(&self) -> &[bool; CHECKS.len()] {
        &self.checks
    }

    /// Types the duration in seconds.
    pub fn set_duration(&mut self, text: &str) {
        text.clone_into(&mut self.duration);
    }

    /// The duration as typed.
    #[must_use]
    pub fn duration_text(&self) -> &str {
        &self.duration
    }

    /// The duration in milliseconds, or the words of the field's refusal.
    ///
    /// # Errors
    /// The refusal text of the field.
    pub fn duration_ms(&self) -> Result<u32, &'static str> {
        parse_duration(&self.duration)
    }

    /// Types the reading of `step` (0 based); the text is kept as typed.
    pub fn set_reading(&mut self, step: usize, text: &str) {
        if let Some(slot) = self.readings.get_mut(step) {
            text.clone_into(slot);
        }
    }

    /// The reading texts.
    #[must_use]
    pub const fn readings(&self) -> &[String; CURVE_STEPS] {
        &self.readings
    }

    /// The readings that are numbers: a gap or a refused text is `None` here (the field shows the
    /// refusal, the curve a gap).
    #[must_use]
    pub fn watts(&self) -> [Option<curvyo_library_core::Watts>; CURVE_STEPS] {
        self.readings
            .clone()
            .map(|text| crate::power_curve::reading(&text).ok().flatten())
    }

    /// The refusal of the reading of `step`, if its text is one.
    #[must_use]
    pub fn reading_error(&self, step: usize) -> Option<ReadingError> {
        self.readings
            .get(step)
            .and_then(|text| crate::power_curve::reading(text).err())
    }

    /// Where the sequence stands.
    #[must_use]
    pub const fn phase(&self) -> Phase {
        self.phase
    }

    /// The step the maker fires next: the lowest not fired yet; `None` when all ten fired.
    #[must_use]
    pub fn current(&self) -> Option<usize> {
        self.fired.iter().position(|fired| !fired)
    }

    /// Whether `step` fired in this sequence.
    #[must_use]
    pub fn fired(&self, step: usize) -> bool {
        self.fired.get(step).copied().unwrap_or(false)
    }

    /// The failure line, "Fire stopped at step 3: ...".
    #[must_use]
    pub fn words(&self) -> Option<&str> {
        self.words.as_deref()
    }

    /// Puts `words` in the failure line, for a pick that was refused.
    pub fn say(&mut self, words: String) {
        self.words = Some(words);
    }

    /// "Laser state not confirmed" stands until a status shows Idle.
    #[must_use]
    pub const fn unconfirmed(&self) -> bool {
        matches!(self.phase, Phase::NotConfirmed)
    }

    /// Makes the full-power step current again with an empty reading, for Check again after the
    /// scale was used (S14-C6): one press fires it once; nothing else is fired or cleared.
    pub fn reopen_last(&mut self) {
        self.fired[CURVE_STEPS - 1] = false;
        self.readings[CURVE_STEPS - 1].clear();
    }

    /// Makes step 1 current again; the readings stay and the checklist is kept.
    pub fn start_over(&mut self) {
        self.fired = [false; CURVE_STEPS];
    }

    /// The first cause that keeps Fire grey, `None` when a press fires (UX 16.5).
    #[must_use]
    pub fn cause(&self, facts: &GateFacts<'_>) -> Option<String> {
        if !facts.owner {
            return Some("Only an owner fires".to_owned());
        }
        if !facts.supported {
            return Some("This connector cannot fire a test".to_owned());
        }
        if let Some(cause) = facts.link_cause {
            return Some(cause.to_owned());
        }
        match self.phase {
            Phase::Firing(_) => return Some("A step is firing".to_owned()),
            Phase::NotConfirmed => return Some("Laser state not confirmed".to_owned()),
            Phase::Ready => {}
        }
        if facts.state != Some("Idle") {
            return Some(
                match facts.state {
                    Some("Running" | "Paused" | "AwaitingLocalStart") => "A job is running",
                    Some("Alarm") => "The machine is in Alarm",
                    _ => "The machine is not idle",
                }
                .to_owned(),
            );
        }
        if facts.door_open {
            return Some("The door is open".to_owned());
        }
        if facts.no_status {
            return Some("No recent status".to_owned());
        }
        if self.checks.iter().any(|on| !on) {
            return Some("Not everything confirmed".to_owned());
        }
        if let Err(words) = self.duration_ms() {
            return Some(words.to_owned());
        }
        self.current().is_none().then(|| "Start over".to_owned())
    }

    /// Fires the current step: the order, or `None` with every gate shut. `s_max` is the
    /// profile's maximum `S`; `S` is the step's percent of it and never above it.
    pub fn fire(&mut self, s_max: u32, facts: &GateFacts<'_>) -> Option<FireOrder> {
        if s_max == 0 || self.cause(facts).is_some() {
            return None;
        }
        let step = self.current()?;
        let dwell_ms = self.duration_ms().ok()?;
        let s = (u64::from(s_max) * u64::from(step_percent(step)) / 100).clamp(1, u64::from(s_max));
        self.phase = Phase::Firing(step);
        self.words = None;
        Some(FireOrder {
            step,
            // invariant: at most `s_max`, a `u32`.
            s: u32::try_from(s).unwrap_or(s_max),
            dwell_ms,
        })
    }

    /// The step ended. A refusal wrote nothing and leaves the laser as it was; every other end
    /// leaves "Laser state not confirmed" until [`PowerRun::status`] shows Idle.
    pub fn ended(&mut self, how: Ended) {
        let Phase::Firing(step) = self.phase else {
            return;
        };
        let line = |why: &str| format!("Fire stopped at step {}: {why}.", step + 1);
        match how {
            Ended::Done => {
                self.fired[step] = true;
                self.phase = Phase::NotConfirmed;
            }
            Ended::Stopped => self.phase = Phase::NotConfirmed,
            Ended::Failed(why) => {
                self.words = Some(line(why.trim_end_matches('.')));
                self.phase = Phase::NotConfirmed;
            }
            Ended::Lost => {
                self.words = Some(line("the connection was lost"));
                self.phase = Phase::NotConfirmed;
            }
            Ended::Refused(why) => {
                self.words = Some(line(why.trim_end_matches('.')));
                self.phase = Phase::Ready;
            }
        }
    }

    /// A status: Idle, with the spindle off where the controller says so (`A:`), confirms the
    /// laser off. `spindle_on` is `None` where the controller sends no `A:`.
    pub fn status(&mut self, idle: bool, spindle_on: Option<bool>) {
        if self.phase == Phase::NotConfirmed && idle && spindle_on != Some(true) {
            self.phase = Phase::Ready;
        }
    }

    /// The maker left the step: the checklist clears, a step that fires is the connector's to
    /// stop (the host sends Stop), and the readings and the fired marks stay.
    pub fn leave(&mut self) {
        self.checks = [false; CHECKS.len()];
    }
}

#[cfg(test)]
#[path = "power_run_tests.rs"]
mod tests;
