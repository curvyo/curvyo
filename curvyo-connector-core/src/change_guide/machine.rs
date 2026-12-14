//! The tool-change guide as a pure state machine (`specs/3q0n` slice 7, ADR bnmk): events from the
//! controller side and from owners in, actions out. An Automatic row changes only on a report; a
//! You row only on an owner's confirmation; the last row (Measure or Release) is the Resume of its
//! hold and is refused until every row before it stands.

use super::plan::{ChangePlan, MeasureKind, PlannedChange};
use super::rows::{Actor, Row};
use super::view::{Failure, GuideView, RowState, RowView};

/// How far a reported position may be from the described one (spec, 0.05 mm).
const POSITION_TOL: f64 = 0.05;
/// How far `[TLO:]` may be from the offset sent (0.01 mm).
const TLO_TOL: f64 = 0.01;

/// Something the controller side or an owner did.
#[derive(Debug, Clone, PartialEq)]
pub enum GuideEvent {
    /// The job stands at the `M0` on `line`: Idle with every line before it answered.
    HoldReached {
        /// The 1-based line of the `M0`.
        line: u32,
    },
    /// A status report: the machine position, the work offset, the `A:` accessory state (true
    /// when the spindle or coolant is reported on) and the probe pin (`Pn:P`).
    Report {
        /// The machine position.
        mpos: Option<[f64; 3]>,
        /// The work coordinate offset.
        wco: Option<[f64; 3]>,
        /// What `A:` said; `None` when the report has no `A:`.
        spindle_on: Option<bool>,
        /// Whether the probe pin is set.
        probe_pin: Option<bool>,
    },
    /// `[PRB:x,y,z:1]`: the probe touched at this machine position.
    Probe([f64; 3]),
    /// `[TLO:z]` of `$#`.
    Tlo(f64),
    /// The probe failed: `ALARM:4`, `ALARM:5` or an `error:` on a measuring line.
    ProbeFailed(String),
    /// A jog went out during the hold.
    Jogged,
    /// A homing cycle ran during the hold.
    Homed,
    /// Zero Z was taken during the hold.
    ZeroZ,
}

/// What the connector does for the guide.
#[derive(Debug, Clone, PartialEq)]
pub enum GuideAction {
    /// Write this line to the controller.
    Send(String),
    /// Read `$#`.
    ReadOffsets,
    /// `$X`, `G53 G0 Z<safe>`, then the lines `first` to `last` of the job again.
    Replay {
        /// The first line, 1-based.
        first: u32,
        /// The last line, inclusive.
        last: u32,
        /// The safe Z in machine mm.
        safe_z: f64,
    },
    /// Resume the job; with `to_safe_z` the head first goes to `G53 G0 Z<value>`.
    Resume {
        /// The safe Z when a jog or Home moved the head.
        to_safe_z: Option<f64>,
    },
    /// A line for `admin.log`.
    Log(String),
}

/// Why a press was refused.
#[derive(Debug, Clone, PartialEq)]
pub enum ChangeRefusal {
    /// There is no hold to press in, or the row is not one of it.
    NotHere,
    /// The You rows are not offered yet (the controller has not stopped, or reports the spindle on).
    NotOffered,
    /// This row stands open; the press waits for it.
    Open(Row),
    /// The change stands still for the failure.
    Failed(Failure),
}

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
    zero_is_reference: bool,
    spindle_on: Option<bool>,
    probe_pin: Option<bool>,
    mpos: Option<[f64; 3]>,
    moved: bool,
    failure: Option<Failure>,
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
            zero_is_reference: false,
            spindle_on: None,
            probe_pin: None,
            mpos: None,
            moved: false,
            failure: None,
        }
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

    /// Applies one event and returns what the connector does.
    pub fn step(&mut self, event: GuideEvent) -> Vec<GuideAction> {
        match event {
            GuideEvent::HoldReached { line } => self.hold_reached(line),
            GuideEvent::Report {
                mpos,
                wco,
                spindle_on,
                probe_pin,
            } => {
                self.report(mpos, wco, spindle_on, probe_pin);
                Vec::new()
            }
            GuideEvent::Probe(at) => {
                // Kept whenever it comes: the reference run probes before its only hold.
                self.contact = Some(at);
                if self.measuring() {
                    self.set(Row::ProbeTouched, RowState::Done);
                }
                Vec::new()
            }
            GuideEvent::Tlo(value) => {
                if let Some(sent) = self.sent.filter(|_| self.at_hold()) {
                    if (value - sent).abs() <= TLO_TOL {
                        self.set(Row::LengthStored, RowState::Done);
                    } else {
                        self.failure = Some(Failure::LengthNotStored);
                        self.set(Row::LengthStored, RowState::Failed);
                    }
                }
                Vec::new()
            }
            GuideEvent::ProbeFailed(text) => {
                if self.measuring() || self.at_hold() {
                    self.failure = Some(Failure::ProbeNoContact { text });
                    self.set(Row::ProbeTouched, RowState::Failed);
                }
                Vec::new()
            }
            GuideEvent::Jogged | GuideEvent::Homed => {
                if self.at_hold() {
                    self.moved = true;
                    if self.state_of(Row::AtChangePosition) == Some(RowState::Done) {
                        self.set(Row::AtChangePosition, RowState::Waiting);
                    }
                }
                Vec::new()
            }
            GuideEvent::ZeroZ => self.zero_z(),
        }
    }

    /// Zero Z during a hold of a sensor change: the fitted tool becomes the reference (S7-C14,
    /// ADR bnmk note 43). `G49` goes first; when this change already stored its offset, the
    /// contact it measured becomes the reference at once and `G43.1 Z0` is stored and read back,
    /// so a later change is measured against this tool.
    fn zero_z(&mut self) -> Vec<GuideAction> {
        if !self.at_hold() || !self.is_sensor() {
            return Vec::new();
        }
        self.zero_is_reference = true;
        let mut actions = vec![GuideAction::Send("G49".to_owned())];
        if self.sent.is_some() && self.contact.is_some() {
            self.set(Row::LengthStored, RowState::Waiting);
            actions.extend(self.store_length());
        }
        actions
    }

    fn is_sensor(&self) -> bool {
        self.change()
            .and_then(|c| c.measure)
            .is_some_and(|m| m.kind == MeasureKind::Sensor)
    }

    fn hold_reached(&mut self, line: u32) -> Vec<GuideAction> {
        let Some((change, hold)) = self.plan.locate(line) else {
            return Vec::new();
        };
        let same = self.current.as_ref().is_some_and(|c| c.change == change);
        if !same {
            self.current = Some(self.new_current(change));
            self.sent = None;
            self.failure = None;
            self.zero_is_reference = false;
        }
        self.moved = false;
        if let Some(c) = self.current.as_mut() {
            c.hold = Some(hold);
            c.next = hold + 1;
        }
        let mut actions = Vec::new();
        if hold == 0 {
            self.set(Row::Stopped, RowState::Done);
        }
        let planned = &self.plan.changes[change];
        let measured_here = planned.measure.is_some() && (hold > 0 || planned.reference);
        if measured_here && self.contact.is_some() {
            self.set(Row::ProbeTouched, RowState::Done);
        }
        if measured_here && self.is_sensor() {
            actions = self.store_length();
        } else if measured_here && self.contact.is_none() && self.failure.is_none() {
            self.failure = Some(Failure::ProbeNoContact {
                text: "No contact was reported.".to_owned(),
            });
        }
        self.recompute();
        actions
    }

    fn new_current(&self, change: usize) -> Current {
        let planned = &self.plan.changes[change];
        let mut starts = Vec::new();
        let mut rows = Vec::new();
        for hold in &planned.holds {
            starts.push(rows.len());
            rows.extend(hold.rows.iter().map(|&r| (r, RowState::Waiting)));
        }
        Current {
            change,
            hold: None,
            next: 0,
            rows,
            starts,
        }
    }

    /// The sensor's offset: `G43.1 Z0` for the reference, else the contact less the reference.
    fn store_length(&mut self) -> Vec<GuideAction> {
        let reference = self.change().is_some_and(|c| c.reference) || self.zero_is_reference;
        let Some(contact) = self.contact else {
            self.failure = Some(Failure::ProbeNoContact {
                text: "No contact was reported.".to_owned(),
            });
            return Vec::new();
        };
        let offset = if reference {
            self.z_ref = Some(contact[2]);
            0.0
        } else if let Some(z_ref) = self.z_ref {
            contact[2] - z_ref
        } else {
            self.failure = Some(Failure::NoReference);
            return Vec::new();
        };
        self.sent = Some(offset);
        vec![
            GuideAction::Send(format!("G43.1 Z{}", short(offset))),
            GuideAction::ReadOffsets,
        ]
    }

    fn report(
        &mut self,
        mpos: Option<[f64; 3]>,
        wco: Option<[f64; 3]>,
        spindle_on: Option<bool>,
        probe_pin: Option<bool>,
    ) {
        if mpos.is_some() {
            self.mpos = mpos;
        }
        if spindle_on.is_some() {
            self.spindle_on = spindle_on;
        }
        if probe_pin.is_some() {
            self.probe_pin = probe_pin;
            if probe_pin == Some(false) && self.failure == Some(Failure::ProbeClosed) {
                self.failure = None;
            }
        }
        if let (
            Some(wco),
            Some(contact),
            Some(MeasureKind::Plate { thickness_mm } | MeasureKind::OnStock { thickness_mm }),
        ) = (
            wco,
            self.contact,
            self.change().and_then(|c| c.measure).map(|m| m.kind),
        ) && self.at_hold()
            && (wco[2] - (contact[2] - thickness_mm.0)).abs() <= POSITION_TOL
        {
            self.set(Row::ZSet, RowState::Done);
        }
        self.recompute();
    }

    /// The rows that are a function of the latest position.
    fn recompute(&mut self) {
        if !self.at_hold() {
            return;
        }
        let (Some(mpos), Some(change)) = (self.mpos, self.change().cloned()) else {
            return;
        };
        let safe = self.plan.safe_z.0;
        let near = |a: f64, b: f64| (a - b).abs() <= POSITION_TOL;
        let z_state = if near(mpos[2], safe) {
            RowState::Done
        } else {
            RowState::Waiting
        };
        self.set(Row::ZSafe, z_state);
        if let Some(at) = change.change_at {
            let state = if near(mpos[0], at[0].0) && near(mpos[1], at[1].0) && !self.moved {
                RowState::Done
            } else {
                RowState::Waiting
            };
            self.set(Row::AtChangePosition, state);
        }
    }

    /// An owner pressed `row`. A You row is confirmed; Measure or Release also resumes the job
    /// when every row before it stands.
    ///
    /// # Errors
    /// [`ChangeRefusal`] naming why nothing changed.
    pub fn confirm(&mut self, row: Row, who: &str) -> Result<Vec<GuideAction>, ChangeRefusal> {
        let c = self.current.as_ref().ok_or(ChangeRefusal::NotHere)?;
        let hold = c.hold.ok_or(ChangeRefusal::NotHere)?;
        let (from, to) = self.span(hold);
        if row.actor() != Actor::You || !c.rows[from..to].iter().any(|(r, _)| *r == row) {
            return Err(ChangeRefusal::NotHere);
        }
        if !self.offered() {
            return Err(ChangeRefusal::NotOffered);
        }
        if let Some(failure) = self.failure.clone() {
            return Err(ChangeRefusal::Failed(failure));
        }
        if row.resumes() {
            return self.release(who);
        }
        self.set(row, RowState::Confirmed);
        Ok(vec![GuideAction::Log(self.log_line(row, who))])
    }

    fn span(&self, hold: usize) -> (usize, usize) {
        let c = self.current.as_ref();
        let starts = c.map_or(&[][..], |c| &c.starts[..]);
        let rows = c.map_or(0, |c| c.rows.len());
        (
            starts.get(hold).copied().unwrap_or(0),
            starts.get(hold + 1).copied().unwrap_or(rows),
        )
    }

    fn log_line(&self, row: Row, who: &str) -> String {
        let c = self.current.as_ref();
        let change = c.map_or(0, |c| c.change);
        format!(
            "change-confirm {} {} {} {who}",
            change + 1,
            self.plan.changes.get(change).map_or(0, |p| p.tool),
            row.key()
        )
    }

    /// The first row before the last one of the hold that stands open, if any.
    fn first_open(&self, hold: usize) -> Option<Row> {
        let c = self.current.as_ref()?;
        let (from, to) = self.span(hold);
        let last = to.checked_sub(1)?;
        c.rows[from..last]
            .iter()
            .find(|(r, s)| match r.actor() {
                Actor::You => *s != RowState::Confirmed,
                Actor::Automatic => {
                    matches!(
                        r,
                        Row::Stopped | Row::ProbeTouched | Row::ZSet | Row::LengthStored
                    ) && *s != RowState::Done
                }
            })
            .map(|(r, _)| *r)
    }

    /// Whether the last row can be pressed now.
    #[must_use]
    pub fn ready(&self) -> bool {
        self.offered()
            && self.failure.is_none()
            && self
                .current
                .as_ref()
                .and_then(|c| c.hold)
                .is_some_and(|h| self.first_open(h).is_none())
    }

    fn release(&mut self, who: &str) -> Result<Vec<GuideAction>, ChangeRefusal> {
        let hold = self
            .current
            .as_ref()
            .and_then(|c| c.hold)
            .ok_or(ChangeRefusal::NotHere)?;
        if let Some(open) = self.first_open(hold) {
            return Err(ChangeRefusal::Open(open));
        }
        let change = self.change().cloned().ok_or(ChangeRefusal::NotHere)?;
        let (_, to) = self.span(hold);
        let row = self
            .current
            .as_ref()
            .and_then(|c| c.rows.get(to.checked_sub(1)?))
            .map(|(r, _)| *r)
            .ok_or(ChangeRefusal::NotHere)?;
        let first_measure = row == Row::Measure;
        if first_measure && self.probe_pin == Some(true) {
            self.failure = Some(Failure::ProbeClosed);
            return Err(ChangeRefusal::Failed(Failure::ProbeClosed));
        }
        self.set(row, RowState::Confirmed);
        self.contact = None;
        let mut actions = vec![GuideAction::Log(self.log_line(row, who))];
        let to_safe_z = self.moved.then_some(self.plan.safe_z.0);
        actions.push(GuideAction::Resume { to_safe_z });
        let more = hold + 1 < change.holds.len();
        if let Some(c) = self.current.as_mut() {
            c.hold = None;
        }
        if !more {
            self.current = None;
        }
        Ok(actions)
    }

    /// The Resume of the hold: presses its last row (Measure or Release).
    ///
    /// # Errors
    /// [`ChangeRefusal`] when a row before it stands open or the change stands for a failure.
    pub fn resume(&mut self, who: &str) -> Result<Vec<GuideAction>, ChangeRefusal> {
        if let Some(failure) = self.failure.clone() {
            return Err(ChangeRefusal::Failed(failure));
        }
        let c = self.current.as_ref().ok_or(ChangeRefusal::NotHere)?;
        let hold = c.hold.ok_or(ChangeRefusal::NotHere)?;
        let (_, to) = self.span(hold);
        let last = c
            .rows
            .get(to.checked_sub(1).ok_or(ChangeRefusal::NotHere)?)
            .map(|(r, _)| *r)
            .ok_or(ChangeRefusal::NotHere)?;
        self.confirm(last, who)
    }

    /// Retry after a probe that did not touch (owner): `$X`, the safe Z, the measuring lines again.
    ///
    /// # Errors
    /// [`ChangeRefusal::NotHere`] when no probe failure stands.
    pub fn retry(&mut self) -> Result<Vec<GuideAction>, ChangeRefusal> {
        if !matches!(self.failure, Some(Failure::ProbeNoContact { .. })) {
            return Err(ChangeRefusal::NotHere);
        }
        let (first, last) = self.measure_lines().ok_or(ChangeRefusal::NotHere)?;
        self.failure = None;
        self.contact = None;
        self.set(Row::ProbeTouched, RowState::Waiting);
        if let Some(c) = self.current.as_mut() {
            c.hold = None;
        }
        Ok(vec![GuideAction::Replay {
            first,
            last,
            safe_z: self.plan.safe_z.0,
        }])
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
