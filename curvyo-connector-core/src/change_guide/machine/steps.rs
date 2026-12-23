//! Applies the controller side's events to the tool-change guide.

use super::events::{GuideAction, GuideEvent};
use super::{Current, Failure, Guide, POSITION_TOL, Row, RowState, TLO_TOL, short};
use crate::change_guide::plan::MeasureKind;
use crate::job_list::ToolLength;
use crate::millimetres::Millimetres;

impl Guide {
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
                    self.failure = Some(self.probe_failure(text));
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
                    self.reset_pockets();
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
    pub(super) fn zero_z(&mut self) -> Vec<GuideAction> {
        if !self.at_hold() || !self.is_sensor() || self.changer_change() {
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

    pub(super) fn changer_change(&self) -> bool {
        self.change()
            .and_then(|c| c.measure)
            .is_some_and(|m| matches!(m.kind, MeasureKind::ChangerSensor { .. }))
    }

    pub(super) fn is_sensor(&self) -> bool {
        self.change()
            .and_then(|c| c.measure)
            .is_some_and(|m| m.kind.is_sensor())
    }

    pub(super) fn hold_reached(&mut self, line: u32) -> Vec<GuideAction> {
        let Some((change, hold)) = self.plan.locate(line) else {
            return Vec::new();
        };
        let same = self.current.as_ref().is_some_and(|c| c.change == change);
        if !same {
            self.stopped = None;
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
        // The measure hold is the last of the change (a changer has two holds before it).
        let measured_here = planned.measure.is_some() && hold + 1 == planned.holds.len();
        if measured_here && self.contact.is_some() {
            self.set(Row::ProbeTouched, RowState::Done);
        }
        if measured_here && self.is_sensor() {
            actions = self.store_length();
        } else if measured_here && self.contact.is_none() && self.failure.is_none() {
            self.failure = Some(self.probe_failure("No contact was reported.".to_owned()));
        }
        self.recompute();
        actions
    }

    pub(super) fn new_current(&self, change: usize) -> Current {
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
    pub(super) fn store_length(&mut self) -> Vec<GuideAction> {
        let reference = self.change().is_some_and(|c| c.reference) || self.zero_is_reference;
        let Some(contact) = self.contact else {
            self.failure = Some(self.probe_failure("No contact was reported.".to_owned()));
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
        self.length = self.z_ref.map(|reference| ToolLength {
            reference_z: Millimetres(reference),
            offset: Millimetres(offset),
        });
        vec![
            GuideAction::Send(format!("G43.1 Z{}", short(offset))),
            GuideAction::ReadOffsets,
        ]
    }

    pub(super) fn report(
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
    pub(super) fn recompute(&mut self) {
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
        self.recompute_pockets();
    }
}
