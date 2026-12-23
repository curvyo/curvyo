//! What a continue asks of the tool on a mill: the length a sensor job keeps, the Z write or
//! contact since the stop that "New tool" rests on, and the causes each need gives
//! (`specs/x0k2-continue-job` adrs X7, criteria 16 to 19).

use super::Machine;
use super::entry_plan::{Plan, STOPPED_AT_CHANGE};
use super::restart::mill;
use crate::job_list::{Item, ToolLength};
use crate::message::ToolNeed;
use crate::millimetres::Millimetres;

/// The cause of a sensor job whose stop stored no tool length.
pub(super) const NOT_MEASURED: &str = "Tool not measured";

/// The cause of a measured tool without a Z write or a contact since the stop.
const Z_NOT_SET: &str = "Z not set since the stop";

/// Whose word the tool length of a continue rests on, as `admin.log` records it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolLog {
    /// New tool was not pressed: the owner says the cutter is the one that ran (Frage d3et B).
    Same,
    /// A new tool was measured since the stop.
    Measured,
}

/// What the Tool step of one continue comes to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ToolRun {
    /// Who said so; `None` for a laser, which has no tool step.
    pub(super) log: Option<ToolLog>,
    /// The `G43.1` length the entry writes before it moves, for a sensor job.
    pub(super) length: Option<ToolLength>,
}

/// A Z write or a probe contact since the stop, valid while nothing broke since. Each carries
/// the order it came in, so a contact before a later Z write is told from one after it.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Measure {
    /// How many notes were made: the order of the two below.
    count: u64,
    /// The break count and order of the last Z write (`SetZero` Z, a written Z).
    z_written: Option<(u64, u64)>,
    /// The last contact of a probe leg: the break count, the order and the machine position.
    contact: Option<(u64, u64, [Millimetres; 3])>,
    /// The orders of the Z write and the contact the plans were last computed with.
    planned_with: (Option<u64>, Option<u64>),
}

impl Machine {
    /// A Z offset was written (`SetZero` Z, `SetPoint` with a Z) and the controller took it.
    pub(super) fn note_z_write(&mut self) {
        self.measure.count += 1;
        self.measure.z_written = Some((self.breaks, self.measure.count));
    }

    /// A point row was written: a `G10` line with a Z word is a Z write.
    pub(super) fn note_point_written(&mut self, line: &str) {
        let mut words = line.split_whitespace();
        let g10 = words.next().is_some_and(|w| w.eq_ignore_ascii_case("G10"));
        if g10 && words.any(|w| w.starts_with(['Z', 'z'])) {
            self.note_z_write();
        }
    }

    /// A probe leg touched at `at` (machine position). Only a sensor job takes it as proof; a
    /// plate needs the Z write that follows (adrs X7).
    pub(super) fn note_contact(&mut self, at: [Millimetres; 3]) {
        self.measure.count += 1;
        self.measure.contact = Some((self.breaks, self.measure.count, at));
    }

    /// A new interruption, a start or a Stop: only what comes after it counts.
    pub(super) fn forget_measure(&mut self) {
        self.measure.z_written = None;
        self.measure.contact = None;
    }

    /// The order of the Z write since the stop, if nothing broke since.
    fn z_seq(&self) -> Option<u64> {
        self.measure
            .z_written
            .filter(|(breaks, _)| *breaks == self.breaks)
            .map(|(_, seq)| seq)
    }

    /// The order and place of the contact since the stop, if nothing broke since.
    fn contact_now(&self) -> Option<(u64, [Millimetres; 3])> {
        self.measure
            .contact
            .filter(|(breaks, _, _)| *breaks == self.breaks)
            .map(|(_, seq, at)| (seq, at))
    }

    /// Whether the proof a new tool of `item` needs came since the stop and nothing broke since.
    /// A sensor job needs a contact after any Z write (a Z set by hand makes the cutter in the
    /// spindle the reference), and a Z write at all when it stored no length. Anything else needs a
    /// written Z.
    pub(super) fn measured_for(&self, item: &Item) -> bool {
        self.proof(item).is_ok()
    }

    /// [`Self::measured_for`] with the cause when the proof is missing.
    fn proof(&self, item: &Item) -> Result<(), &'static str> {
        let z = self.z_seq();
        if !self.is_sensor(item) {
            return z.map(|_| ()).ok_or(Z_NOT_SET);
        }
        let stored = item.entry.stop.as_ref().and_then(|s| s.length);
        if z.is_none() && stored.is_none() {
            return Err(Z_NOT_SET);
        }
        match self.contact_now() {
            Some((contact, _)) if z.is_none_or(|z| z < contact) => Ok(()),
            _ => Err(NOT_MEASURED),
        }
    }

    pub(super) fn is_sensor(&self, item: &Item) -> bool {
        self.change_plans
            .get(&item.entry.job_id)
            .is_some_and(crate::change_guide::ChangePlan::has_sensor)
    }

    /// Computes the plans again when the proof came or went since they were made (a break
    /// takes it without an event of its own).
    pub(super) fn sync_measure(&mut self) {
        let now = (self.z_seq(), self.contact_now().map(|(seq, _)| seq));
        if self.measure.planned_with != now {
            self.measure.planned_with = now;
            self.plan_all();
        }
    }

    /// Why the Tool step of `item` opens by itself, from the plan and the stored entry.
    pub(super) fn tool_need(&self, item: &Item, plan: &Plan) -> Option<ToolNeed> {
        if !mill(item) {
            return None;
        }
        if plan.stopped_at_change {
            return Some(ToolNeed::StoppedAtChange);
        }
        let stored = item.entry.stop.as_ref().and_then(|s| s.length);
        (self.is_sensor(item) && stored.is_none()).then_some(ToolNeed::LengthMissing)
    }

    /// The cause an older app greys its button with until a measurement passed: the words of
    /// the need (adrs X7); the plan's own cause comes first for a stop at a change.
    pub(super) fn tool_cause(&self, item: &Item, plan: &Plan) -> Option<String> {
        match self.tool_need(item, plan)? {
            ToolNeed::StoppedAtChange if !self.measured_for(item) => {
                Some(STOPPED_AT_CHANGE.to_owned())
            }
            ToolNeed::LengthMissing if !self.measured_for(item) => Some(NOT_MEASURED.to_owned()),
            _ => None,
        }
    }

    /// The Tool step of a continue: what it needs, what the owner said, and the length the entry
    /// writes; the cause in words when the press must not go out.
    pub(super) fn tool_run(
        &self,
        item: &Item,
        plan: &Plan,
        measured: bool,
    ) -> Result<ToolRun, String> {
        if !mill(item) {
            if measured {
                return Err("A laser job has no tool".to_owned());
            }
            return Ok(ToolRun {
                log: None,
                length: None,
            });
        }
        let need = self.tool_need(item, plan);
        if !measured {
            return match need {
                Some(ToolNeed::StoppedAtChange) => Err(STOPPED_AT_CHANGE.to_owned()),
                Some(ToolNeed::LengthMissing) => Err(NOT_MEASURED.to_owned()),
                None => Ok(ToolRun {
                    log: Some(ToolLog::Same),
                    length: item.entry.stop.as_ref().and_then(|s| s.length),
                }),
            };
        }
        self.proof(item).map_err(str::to_owned)?;
        let length = if self.is_sensor(item) {
            Some(self.measured_length(item)?)
        } else {
            None
        };
        Ok(ToolRun {
            log: Some(ToolLog::Measured),
            length,
        })
    }

    /// The sensor's new length: the last contact less the stored reference. After a Z written
    /// since the stop (set by hand, or the first measurement of a job that stored no length) the
    /// cutter in the spindle is the reference, so the contact is the reference and the offset is 0
    /// (Proposal, adrs X7 note of 2026-12-23).
    fn measured_length(&self, item: &Item) -> Result<ToolLength, String> {
        let (_, contact) = self.contact_now().ok_or_else(|| NOT_MEASURED.to_owned())?;
        let stored = item.entry.stop.as_ref().and_then(|s| s.length);
        let reference = match stored {
            Some(l) if self.z_seq().is_none() => l.reference_z,
            _ => contact[2],
        };
        Ok(ToolLength {
            reference_z: reference,
            offset: Millimetres(contact[2].0 - reference.0),
        })
    }

    /// The tool length the running job holds now: the guide's, else the one its last guide
    /// ended with, else the one the continue wrote at its Start.
    pub(super) fn run_length(&self) -> Option<ToolLength> {
        self.guide
            .as_ref()
            .and_then(crate::change_guide::Guide::length)
            .or(self.ended_length)
            .or_else(|| self.held.as_ref().and_then(|h| h.length))
    }
}
