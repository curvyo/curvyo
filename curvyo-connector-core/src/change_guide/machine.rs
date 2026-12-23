//! The tool-change guide as a pure state machine (`specs/3q0n` slice 7, ADR bnmk): events from the
//! controller side and from owners in, actions out. An Automatic row changes only on a report; a
//! You row only on an owner's confirmation; the last row (Measure or Release) is the Resume of its
//! hold and is refused until every row before it stands.

use super::plan::{ChangePlan, PlannedChange};
use super::rows::{Actor, Row};
use super::view::{Failure, GuideView, RowState, RowView};
use crate::job_list::ToolLength;

mod changer;
mod events;
mod owner;
mod steps;
pub use changer::StopRecord;
pub use events::{ChangeRefusal, GuideAction, GuideEvent};

/// How far a reported position may be from the described one (spec, 0.05 mm).
const POSITION_TOL: f64 = 0.05;
/// How far `[TLO:]` may be from the offset sent (0.01 mm).
const TLO_TOL: f64 = 0.01;

#[derive(Debug, Clone)]
struct Current {
    change: usize,
    /// The hold the job stands at, `None` while the measuring lines run.
    hold: Option<usize>,
    /// The hold that comes next while the lines run.
    next: usize,
    rows: Vec<(Row, RowState)>,
    /// The index of each hold's first row in `rows`.
    starts: Vec<usize>,
}

/// The guide of one job.
#[derive(Debug, Clone)]
pub struct Guide {
    plan: ChangePlan,
    current: Option<Current>,
    z_ref: Option<f64>,
    contact: Option<[f64; 3]>,
    sent: Option<f64>,
    /// The reference Z and the last `G43.1` value a sensor change wrote; kept after the change
    /// ends, so an interruption stores it (`specs/x0k2-continue-job` adrs X5).
    length: Option<ToolLength>,
    zero_is_reference: bool,
    spindle_on: Option<bool>,
    probe_pin: Option<bool>,
    mpos: Option<[f64; 3]>,
    moved: bool,
    failure: Option<Failure>,
    stopped: Option<StopRecord>,
}

impl Guide {
    /// A guide for `plan`, before the first hold.
    #[must_use]
    pub fn new(plan: ChangePlan) -> Self {
        Self {
            plan,
            current: None,
            z_ref: None,
            contact: None,
            sent: None,
            length: None,
            zero_is_reference: false,
            spindle_on: None,
            probe_pin: None,
            mpos: None,
            moved: false,
            failure: None,
            stopped: None,
        }
    }

    /// A guide for `plan` that knows the sensor's reference Z of the run before it, so a change
    /// later in a continued job measures against it (`specs/x0k2-continue-job` adrs X7).
    #[must_use]
    pub fn with_length(plan: ChangePlan, length: ToolLength) -> Self {
        Self {
            z_ref: Some(length.reference_z.0),
            length: Some(length),
            ..Self::new(plan)
        }
    }

    /// The sensor's reference Z and the last offset written, when a sensor change measured one.
    #[must_use]
    pub fn length(&self) -> Option<ToolLength> {
        self.length
    }

    /// Whether `line` is a hold of the plan.
    #[must_use]
    pub fn has_hold(&self, line: u32) -> bool {
        self.plan.locate(line).is_some()
    }

    /// The plan.
    #[must_use]
    pub fn plan(&self) -> &ChangePlan {
        &self.plan
    }

    /// Whether the measuring lines of a change run now (between its two holds).
    #[must_use]
    pub fn measuring(&self) -> bool {
        self.current.as_ref().is_some_and(|c| c.hold.is_none())
    }

    /// Whether the change stands for a failure: nothing resumes until Retry or Stop.
    #[must_use]
    pub fn failed(&self) -> bool {
        self.failure.is_some()
    }

    /// Whether the job stands at one of the plan's holds.
    #[must_use]
    pub fn at_hold(&self) -> bool {
        self.current.as_ref().is_some_and(|c| c.hold.is_some())
    }

    /// The measuring lines of the change shown, for a retry.
    #[must_use]
    pub fn measure_lines(&self) -> Option<(u32, u32)> {
        let c = self.current.as_ref()?;
        self.plan.changes[c.change]
            .measure
            .map(|m| (m.first, m.last))
    }

    fn change(&self) -> Option<&PlannedChange> {
        self.current.as_ref().map(|c| &self.plan.changes[c.change])
    }

    fn set(&mut self, row: Row, state: RowState) {
        if let Some(c) = self.current.as_mut()
            && let Some(slot) = c.rows.iter_mut().find(|(r, _)| *r == row)
        {
            slot.1 = state;
        }
    }

    fn state_of(&self, row: Row) -> Option<RowState> {
        self.current
            .as_ref()?
            .rows
            .iter()
            .find(|(r, _)| *r == row)
            .map(|(_, s)| *s)
    }

    fn stopped(&self) -> bool {
        self.current.as_ref().is_some_and(|c| match c.hold {
            Some(0) => c
                .rows
                .iter()
                .find(|(r, _)| *r == Row::Stopped)
                .is_none_or(|(_, s)| *s == RowState::Done),
            Some(_) => true,
            None => false,
        })
    }

    /// Whether the You rows are offered now.
    #[must_use]
    pub fn offered(&self) -> bool {
        self.at_hold() && self.stopped() && self.spindle_on != Some(true)
    }

    /// The guide shown to every client; `None` outside a change.
    #[must_use]
    pub fn view(&self) -> Option<GuideView> {
        let c = self.current.as_ref()?;
        let planned = &self.plan.changes[c.change];
        Some(GuideView {
            change: u32::try_from(c.change).unwrap_or(u32::MAX),
            tool: planned.tool,
            reference: planned.reference,
            hold: c.hold.map(|h| u32::try_from(h).unwrap_or(u32::MAX)),
            rows: c
                .rows
                .iter()
                .map(|&(row, state)| RowView { row, state })
                .collect(),
            offered: self.offered(),
            ready: self.ready(),
            failure: self.failure.clone(),
        })
    }

    /// Ends the change: Stop, a lost connection, an alarm or a door. Every confirmation is gone and
    /// nothing resumes; the next change begins at its first row.
    pub fn end(&mut self) {
        self.stopped = self.stop_record().or_else(|| self.stopped.take());
        self.current = None;
        self.failure = None;
        self.contact = None;
        self.sent = None;
        self.moved = false;
    }
}

/// `value` to the micrometre without trailing zeros.
fn short(value: f64) -> String {
    let text = format!("{value:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" {
        "0".to_owned()
    } else {
        text.to_owned()
    }
}
