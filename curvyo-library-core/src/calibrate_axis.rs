//! The Calibrate step of the Set up tab as a pure state machine from events to actions.
//!
//! S11-C2, C3 and C9 of `specs/3q0n-machine-setup-and-jog` (ADR p4a3 decision 1). The session
//! feeds it what the maker typed and what the machine did; it keeps the typed numbers and the
//! proposal of [`correct`] and discards the proposal on every cause of S11-C9. It sends nothing
//! and writes nothing: the Mark and the Write are the session's, on the maker's own press.

use std::time::Duration;

pub use crate::correction::IDLE_LIMIT;
use crate::correction::{
    Expiry, Measurement, Outcome, Proposal as Correction, Quantity, SecondError, correct,
    second_entry,
};
use crate::machine_shape::Axis;
use crate::setup_test_events::Fact;
use crate::setup_units::{LengthMm, StepsPerMm};

/// The commanded length of an axis when the maker has not typed one (S11-C3, UX D39).
#[must_use]
pub fn default_commanded(axis: Axis) -> f64 {
    if axis == Axis::Z { 10.0 } else { 100.0 }
}

/// What happened.
#[derive(Debug, Clone, PartialEq)]
pub enum CalEvent {
    /// The maker picked an axis.
    Pick(Axis),
    /// The maker typed the commanded length.
    Commanded(String),
    /// What the controller says: the last read of the axis's key and the axis's travel.
    Context {
        /// The last read of the picked axis's key.
        old: Option<f64>,
        /// The picked axis's travel, when known.
        travel: Option<f64>,
    },
    /// The maker pressed Mark (or a leg of it).
    MarkPressed,
    /// The marking ended on its own.
    MarkEnded,
    /// The maker typed the measured length.
    Measured(String),
    /// The maker typed the second measurement.
    Again(String),
    /// The proposal was written, or the maker left the step.
    Done,
    /// Back, another tab, another profile, closing the pane.
    Back,
    /// Stop.
    Stop,
    /// The connection was lost.
    Lost,
    /// The machine's state changed.
    StateChanged(Fact),
}

/// What the session does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalAction {
    /// Cancel the marking: no motion is pending, the laser is off.
    Cancel,
}

/// Where the step stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalPhase {
    /// Nothing moves.
    Setup,
    /// The Mark is running.
    Marking,
}

/// What the measurement came to, for the correction block.
#[derive(Debug, Clone, PartialEq)]
pub enum CalResult {
    /// Nothing to show yet.
    Empty,
    /// "Within tolerance, no change proposed".
    Within,
    /// A proposal.
    Proposal(Correction),
    /// The two measurements differ by this many mm; no change is proposed.
    Differ(f64),
}

/// One Calibrate step of one profile; session state only.
#[derive(Debug, Clone)]
pub struct CalibrateRun {
    axis: Axis,
    commanded: Option<String>,
    old: Option<f64>,
    travel: Option<f64>,
    phase: CalPhase,
    fact: Fact,
    measured: String,
    again: String,
    armed: bool,
    result: CalResult,
    /// Why the measured length gives no proposal, in words (S11-C2).
    refusal: Option<String>,
    touched: Expiry,
}

impl CalibrateRun {
    /// A new step, X, nothing typed.
    #[must_use]
    pub fn new() -> Self {
        Self {
            axis: Axis::X,
            commanded: None,
            old: None,
            travel: None,
            phase: CalPhase::Setup,
            fact: Fact::Ready,
            measured: String::new(),
            again: String::new(),
            armed: false,
            result: CalResult::Empty,
            refusal: None,
            touched: Expiry::default(),
        }
    }

    /// The picked axis.
    #[must_use]
    pub fn axis(&self) -> Axis {
        self.axis
    }

    /// Where the step stands.
    #[must_use]
    pub fn phase(&self) -> CalPhase {
        self.phase
    }

    /// The commanded length as the field shows it.
    #[must_use]
    pub fn commanded_text(&self) -> String {
        self.commanded
            .clone()
            .unwrap_or_else(|| format!("{:.3}", default_commanded(self.axis)))
    }

    /// The measured length as typed.
    #[must_use]
    pub fn measured_text(&self) -> &str {
        &self.measured
    }

    /// The second measurement as typed.
    #[must_use]
    pub fn again_text(&self) -> &str {
        &self.again
    }

    /// The controller's last read of the axis's key.
    #[must_use]
    pub fn old(&self) -> Option<f64> {
        self.old
    }

    /// The axis's travel, when known.
    #[must_use]
    pub fn travel(&self) -> Option<f64> {
        self.travel
    }

    /// What the measurement came to.
    #[must_use]
    pub fn result(&self) -> &CalResult {
        &self.result
    }

    /// The commanded length in mm, or why it is not a length.
    ///
    /// # Errors
    /// The words of the field's refusal.
    pub fn commanded(&self) -> Result<f64, String> {
        let value = match &self.commanded {
            Some(text) => number(text).ok_or_else(|| "A positive number".to_owned())?,
            None => default_commanded(self.axis),
        };
        match self.travel {
            Some(t) if value > t + 0.0005 => Err(format!(
                "At most the {:?} travel, {} mm",
                self.axis,
                trim_number(t)
            )),
            _ => Ok(value),
        }
    }

    /// The refusal of the measured field, in words (S11-C2): not a positive number, or a length
    /// the controller could not store.
    #[must_use]
    pub fn measured_error(&self) -> Option<String> {
        if !self.measured.trim().is_empty() && number(&self.measured).is_none() {
            return Some("A positive number".to_owned());
        }
        self.refusal.clone()
    }

    /// Why Mark is not taken now; `None` when it is.
    #[must_use]
    pub fn mark_refusal(&self) -> Option<String> {
        if self.phase == CalPhase::Marking {
            return Some("Marking".to_owned());
        }
        match self.fact {
            Fact::Ready => {}
            Fact::Alarm => return Some("The machine is in Alarm".to_owned()),
            Fact::Hold => return Some("The machine is on hold".to_owned()),
            Fact::Busy => return Some("A job is running".to_owned()),
        }
        self.commanded().err()
    }

    /// Why a measured length is not taken now; `None` when it is.
    #[must_use]
    pub fn measured_refusal(&self) -> Option<&'static str> {
        self.old.is_none().then_some("Read the settings first")
    }

    /// Feeds one event at the time `now` (the injected clock); returns what the session does.
    pub fn step(&mut self, event: CalEvent, now: Duration) -> Vec<CalAction> {
        let mut actions = Vec::new();
        if self.expired(now) {
            self.discard();
        }
        match event {
            CalEvent::Pick(axis) if self.phase == CalPhase::Setup && axis != self.axis => {
                self.axis = axis;
                self.commanded = None;
                self.old = None;
                self.travel = None;
                self.reset_measurement();
                self.touched.touch(now);
            }
            CalEvent::Commanded(text) if self.phase == CalPhase::Setup => {
                self.commanded = Some(text);
                self.reset_measurement();
                self.touched.touch(now);
            }
            CalEvent::Context { old, travel } => {
                let moved = self.old != old;
                self.old = old;
                self.travel = travel;
                if moved {
                    self.discard();
                }
            }
            CalEvent::MarkPressed if self.mark_refusal().is_none() => {
                self.phase = CalPhase::Marking;
                self.reset_measurement();
                self.touched.touch(now);
            }
            CalEvent::MarkEnded => self.phase = CalPhase::Setup,
            CalEvent::Measured(text) => {
                self.measured = text;
                self.again.clear();
                self.armed = true;
                self.touched.touch(now);
                self.compute();
            }
            CalEvent::Again(text) => {
                self.again = text;
                self.touched.touch(now);
                self.compute_again();
            }
            CalEvent::Done | CalEvent::Back | CalEvent::Stop | CalEvent::Lost => {
                self.leave(&mut actions);
            }
            CalEvent::StateChanged(fact) => {
                self.fact = fact;
                if fact == Fact::Ready {
                    self.compute();
                } else {
                    self.discard();
                    if self.phase == CalPhase::Marking && matches!(fact, Fact::Hold | Fact::Alarm) {
                        self.phase = CalPhase::Setup;
                        actions.push(CalAction::Cancel);
                    }
                }
            }
            _ => {}
        }
        actions
    }

    fn leave(&mut self, actions: &mut Vec<CalAction>) {
        if self.phase == CalPhase::Marking {
            self.phase = CalPhase::Setup;
            actions.push(CalAction::Cancel);
        }
        self.discard();
    }

    fn expired(&self, now: Duration) -> bool {
        matches!(self.result, CalResult::Proposal(_)) && self.touched.expired(now)
    }

    /// The proposal goes; the typed numbers stay and a new entry computes again (UX 14.9).
    fn discard(&mut self) {
        self.armed = false;
        self.result = CalResult::Empty;
        self.refusal = None;
    }

    fn reset_measurement(&mut self) {
        self.measured.clear();
        self.again.clear();
        self.discard();
    }

    fn compute(&mut self) {
        self.result = CalResult::Empty;
        self.refusal = None;
        if !self.armed || self.fact != Fact::Ready {
            return;
        }
        let (Some(old), Ok(commanded), Some(measured)) =
            (self.old, self.commanded(), number(&self.measured))
        else {
            return;
        };
        let m = Measurement::typed_steps(StepsPerMm(old), LengthMm(commanded), LengthMm(measured));
        self.result = match correct(&m) {
            Ok(Outcome::WithinTolerance { .. }) => CalResult::Within,
            Ok(Outcome::Propose(p)) => CalResult::Proposal(p),
            Err(e) => {
                self.refusal = Some(e.to_string());
                CalResult::Empty
            }
        };
    }

    fn compute_again(&mut self) {
        let CalResult::Proposal(first) = self.result.clone() else {
            return;
        };
        let (Some(measured), Quantity::Steps(old)) = (number(&self.again), first.old) else {
            return;
        };
        let again = Measurement::typed_steps(old, first.commanded, LengthMm(measured));
        match second_entry(&first, &again) {
            Ok(agreed) => self.result = CalResult::Proposal(agreed),
            Err(SecondError::Disagree { difference }) => {
                self.result = CalResult::Differ(difference.0);
                self.armed = false;
            }
            Err(_) => {}
        }
    }
}

impl Default for CalibrateRun {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether the commas of `text` are thousands marks: only in the whole part, in groups of three
/// after a first group of one to three digits ("1,234.5", never "1,5,5" or "12,34").
fn commas_are_thousands(text: &str) -> bool {
    let whole = text.split('.').next().unwrap_or_default();
    if !whole.contains(',') {
        return !text.contains(',');
    }
    let mut groups = whole.split(',');
    let first = groups.next().unwrap_or_default();
    let digits = |g: &str| g.bytes().all(|b| b.is_ascii_digit());
    (1..=3).contains(&first.len())
        && digits(first)
        && groups.all(|g| g.len() == 3 && digits(g))
        && !text.split_once('.').is_some_and(|(_, f)| f.contains(','))
}

/// A positive finite number from typed text (a comma is a thousands mark, a dot the decimal).
fn number(text: &str) -> Option<f64> {
    let text = text.trim();
    if !commas_are_thousands(text) {
        return None;
    }
    let v: f64 = text.replace(',', "").parse().ok()?;
    (v.is_finite() && v > 0.0).then_some(v)
}

fn trim_number(v: f64) -> String {
    let s = format!("{v:.3}");
    s.trim_end_matches('0').trim_end_matches('.').to_owned()
}

#[cfg(test)]
mod tests;
