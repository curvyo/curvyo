//! Checks what an owner confirmed about the workpiece against the controller, then shifts the
//! job's lines by it (`specs/x0k2-continue-job` adrs X4, X6, X11).

use std::sync::Arc;

use super::Machine;
use super::entry_plan::Plan;
use super::restart::POSITION_UNKNOWN;
use crate::assembly::Job;
use crate::count::count;
use crate::job_list::Item;
use crate::millimetres::Millimetres;
use crate::restart::{self, SAME};
use crate::turn::{self, Rigid, Start, TextMap};

/// The refusal of a one-point or set-up confirm on an entry that holds a turn.
pub(super) const TURNED: &str = "The job is turned: confirm both reference points";

/// What `ContinueJob` carries besides the line.
#[derive(Debug, Clone, Default)]
pub(super) struct Confirmed {
    /// A mill: the work offset the owner confirmed.
    pub(super) workpiece: Option<[Millimetres; 3]>,
    /// A laser: the machine X and Y of the confirmed reference point.
    pub(super) references: Vec<[Millimetres; 2]>,
    /// A mill: `tool: measured` came with the press (adrs X7).
    pub(super) measured: bool,
}

/// The job as streamed after a continue moved its lines, and the map of the text's work XY.
#[derive(Debug, Clone)]
pub(super) struct Moved {
    pub(super) map: TextMap,
    pub(super) job: Job,
}

/// A reference confirm as `admin.log` records it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReferenceLog {
    /// The reference point, work X and Y as the job writes it.
    pub point: [Millimetres; 2],
    /// Where the head stood on the confirm, machine X and Y.
    pub machine: [Millimetres; 2],
    /// The shift of the workpiece in the machine's frame.
    pub shift: [Millimetres; 2],
}

/// Where a continue's two reference points came from (adrs X15: the job's marks or the owner's hand).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointSource {
    /// The centres of the two crosses the job burned.
    Marks,
    /// The two points the owner set before Start.
    Hand,
}

impl PointSource {
    /// The word `admin.log` writes.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Marks => "marks",
            Self::Hand => "hand",
        }
    }
}

/// Two reference points as `admin.log` records them (criterion 30): where the marks stood, where the head
/// stood on each confirm, how far apart the two pairs are, the turn and the shift of the midpoint.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PairLog {
    /// Whether they are the job's marks or the owner's points.
    pub source: PointSource,
    /// The reference points as the job ran, machine X and Y.
    pub then: [[Millimetres; 2]; 2],
    /// The head's machine X and Y on each confirm.
    pub now: [[Millimetres; 2]; 2],
    /// The distance of the confirmed points minus the distance of the reference points, mm.
    pub difference: Millimetres,
    /// The turn in degrees, counter-clockwise in the machine's frame.
    pub degrees: f64,
    /// The move of the midpoint between the two points.
    pub shift: [Millimetres; 2],
}

/// The confirmations a continue was given, for `admin.log` (adrs X4).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ConfirmLog {
    /// The work offset the job ran with and the controller's now, when it had changed.
    pub workpiece: Option<([Millimetres; 3], [Millimetres; 3])>,
    /// The reference point, when one was confirmed.
    pub reference: Option<ReferenceLog>,
    /// The two reference points, when both were confirmed (set by hand, adrs X15).
    pub pair: Option<PairLog>,
    /// Whose word the tool length rests on; absent for a laser job.
    pub tool: Option<super::tool::ToolLog>,
}

/// What a continue does to the workpiece's frame: kept with the entry and the held job.
pub(super) struct Applied {
    pub(super) run_offset: Option<[Millimetres; 2]>,
    pub(super) turn: Option<Rigid>,
    /// The shifted text and the shift, when the lines move.
    pub(super) shifted: Option<(Arc<str>, TextMap)>,
    pub(super) log: ConfirmLog,
}

fn xy(offset: [Millimetres; 3]) -> [Millimetres; 2] {
    [offset[0], offset[1]]
}

impl Machine {
    /// The job starts: its work offset's X and Y are where a reference point stands from now on.
    pub(super) fn fix_run_offset(&mut self) {
        let offset = self.wco.map(xy);
        if let Some(held) = self.held.as_mut()
            && held.run_offset.is_none()
            && held.from_line.is_none()
        {
            held.run_offset = offset;
        }
    }

    /// Whether the controller's work offset differs from the one the job ran with, per axis;
    /// `None` while either is unknown.
    pub(super) fn offset_change(&self, item: &Item) -> Option<Vec<crate::message::OffsetChange>> {
        restart::offset_change(item.entry.stop.as_ref(), self.wco)
    }

    /// Whether the offset changed and the entry at `line` runs in a work system other than G54:
    /// the controller reports the active system's offset (G54 after a Stop) while the entry
    /// writes the job's, so the change cannot be compared or set up (adrs X6, 2026-12-23).
    pub(super) fn other_work_system(&self, item: &Item, plan: &Plan, line: u32) -> bool {
        let changed = self.offset_change(item).is_some_and(|c| !c.is_empty());
        changed && plan.point(line).is_some_and(|p| p.1.modal.work != 54)
    }

    /// `ContinueJob` as the wire carries it: the owner's confirmations gathered into one value.
    pub(super) fn continue_confirmed(
        &mut self,
        job_id: uuid::Uuid,
        line: u32,
        (workpiece, references, tool): (
            Option<[crate::Millimetres; 3]>,
            Vec<[crate::Millimetres; 2]>,
            Option<crate::message::ToolChoice>,
        ),
        peer: &crate::Peer,
        out: &mut crate::Output,
    ) {
        let confirmed = Confirmed {
            workpiece,
            references,
            measured: tool.is_some(),
        };
        self.continue_job(job_id, line, &confirmed, peer, out);
    }

    /// Checks what the owner confirmed against the controller now and shifts the lines from
    /// `line` when the workpiece moved; the cause in words when the continue must not go out.
    pub(super) fn workpiece(
        &self,
        item: &Item,
        plan: &Plan,
        line: u32,
        confirmed: &Confirmed,
    ) -> Result<Applied, String> {
        let stopped_with = item.entry.stop.as_ref().and_then(|s| s.work_offset);
        let (Some(stored), Some(controller)) = (stopped_with, self.wco) else {
            return Err("No position from the machine".to_owned());
        };
        // A Z written by the tool's own measurement is the new Z reference, never a change of the
        // workpiece (adrs X6, X7; criterion 16).
        // On a sensor job the length is inside the offset (task 26), so a Z change is the owner's.
        let own_z = confirmed.measured && super::restart::mill(item) && !self.is_sensor(item);
        // A mill with two confirms sets Z again at the machine, so its Z change is no change of the
        // workpiece; on a sensor job the length is inside the offset, so Z stays the owner's
        // (criterion 40, adrs X16).
        let two_points = confirmed.references.len() == 2;
        let z_again = two_points && super::restart::mill(item) && !self.is_sensor(item);
        let changed = self.offset_change(item).is_some_and(|c| {
            c.iter()
                .any(|c| !((own_z || z_again) && c.axis == crate::message::OffsetAxis::Z))
        });
        if self.other_work_system(item, plan, line) {
            return Err("Work offset changed".to_owned());
        }
        let run = item.entry.run_offset.unwrap_or_else(|| xy(stored));
        // A machine that cannot home has lost its position: the owner's confirm is its proof
        // (criteria 20, 21), asked for even when the offset is unchanged.
        let unknown = self.position_unknown(item);
        let mill = super::restart::mill(item);
        let mut log = ConfirmLog {
            workpiece: (changed || (unknown && mill)).then_some((stored, controller)),
            reference: None,
            pair: None,
            tool: None,
        };
        // A mill with two reference points is found by them for X and Y.
        let pair = mill && confirmed.references.len() == 2;
        if mill && !pair {
            Self::mill_checks(confirmed, controller, (changed, unknown))?;
        } else if confirmed.workpiece.is_some() && !pair {
            return Err("A laser job is set up again with its reference point".to_owned());
        }
        // One point or a set-up zero moves nothing but the shift: on an entry that holds a turn (an angle, not just a shift) every
        // line but the confirmed point would then lie off by the angle. Only "in place" (the stored
        // turn again) and two confirms (a new map) are right (review round 2026-12-24).
        let turned_entry = item.entry.turn.is_some_and(|t| !t.turn.is_identity());
        if turned_entry && (confirmed.references.len() == 1 || confirmed.workpiece.is_some()) {
            return Err(TURNED.to_owned());
        }
        let rigid = match confirmed.references.as_slice() {
            // A mill's change or lost position was answered by `mill_checks`.
            [] if changed && !mill => return Err("Work offset changed".to_owned()),
            [] if unknown && !mill => return Err(POSITION_UNKNOWN.to_owned()),
            // Workpiece is set up shifts by the new zero and turns nothing (adrs X16); on a turned
            // entry it was refused above. With no confirm the stored map stands again (adrs X12).
            [] if confirmed.workpiece.is_some() => None,
            [] => item.entry.turn,
            [machine] => Some(self.reference_rigid(*machine, plan, line, run, &mut log)?),
            [first, second] => {
                let (points, source) = self.entry_references(item, line);
                let radius = Self::radius(item, plan, line, run, points);
                Some(self.pair_rigid(points, source, [*first, *second], radius, &mut log)?)
            }
            _ => return Err("A job has at most two reference points".to_owned()),
        };
        let map = rigid
            .map(|r| r.text_map(run, xy(controller)))
            .filter(TextMap::moves);
        let shifted = map
            .map(|map| {
                self.moved_text(item, plan, line, &map, xy(controller))
                    .map(|text| (text, map))
            })
            .transpose()?;
        // A shift within the tolerance is nothing to keep (adrs X11).
        Ok(Applied {
            run_offset: Some(run),
            turn: rigid.filter(|_| shifted.is_some()),
            shifted,
            log,
        })
    }

    /// A mill without two confirms: a changed offset or a lost position needs the owner's confirm of
    /// the work offset.
    fn mill_checks(
        confirmed: &Confirmed,
        controller: [Millimetres; 3],
        (changed, unknown): (bool, bool),
    ) -> Result<(), String> {
        if !confirmed.references.is_empty() {
            return Err("A mill is set up again with its work zero".to_owned());
        }
        let confirmed_now = confirmed.workpiece.is_some_and(|c| {
            c.iter()
                .zip(controller)
                .all(|(a, b)| (a.0 - b.0).abs() <= SAME)
        });
        if changed && !confirmed_now {
            return Err("Work offset changed".to_owned());
        }
        if unknown && !confirmed_now {
            return Err(POSITION_UNKNOWN.to_owned());
        }
        Ok(())
    }

    /// A laser: the shift the head's `machine` XY on the reference point makes, when the head is
    /// still there.
    fn reference_rigid(
        &self,
        machine: [Millimetres; 2],
        plan: &Plan,
        line: u32,
        run: [Millimetres; 2],
        log: &mut ConfirmLog,
    ) -> Result<Rigid, String> {
        let there = self.mpos.is_some_and(|h| {
            (h[0].0 - machine[0].0).abs() <= SAME && (h[1].0 - machine[1].0).abs() <= SAME
        });
        if !there {
            return Err("Head moved from the reference point".to_owned());
        }
        let point = plan
            .reference_point(line)
            .ok_or("No reference point in the job")?;
        let rigid = Rigid::shift_of(machine, point, run);
        log.reference = Some(ReferenceLog {
            point: point.map(Millimetres),
            machine,
            shift: rigid.shift,
        });
        Ok(rigid)
    }

    /// How far from the midpoint of the reference points the remainder from `line` reaches, in
    /// millimetres (its bounding box's corners, machine X and Y as the job ran): a turn too small to
    /// move the points may still move the lines far from them.
    fn radius(
        item: &Item,
        plan: &Plan,
        line: u32,
        run: [Millimetres; 2],
        points: crate::job_list::HandPoints,
    ) -> f64 {
        let ([Some(a), Some(b)], Some(point)) = (points, plan.point(line)) else {
            return 0.0;
        };
        let seen = turn::reach(&item.text, line, Start::of(&point.1.modal));
        if !seen.any() {
            return 0.0;
        }
        let mid = [f64::midpoint(a[0].0, b[0].0), f64::midpoint(a[1].0, b[1].0)];
        [seen.min[0], seen.max[0]]
            .into_iter()
            .flat_map(|x| [seen.min[1], seen.max[1]].map(|y| [x, y]))
            .map(|c| libm::hypot(c[0] + run[0].0 - mid[0], c[1] + run[1].0 - mid[1]))
            .fold(0.0, f64::max)
    }

    /// Two reference points: the head stands on the second one, the confirmed distance matches the
    /// reference points', and the map takes the one pair to the other (adrs X13).
    fn pair_rigid(
        &self,
        points: crate::job_list::HandPoints,
        source: PointSource,
        confirmed: [[Millimetres; 2]; 2],
        radius: f64,
        log: &mut ConfirmLog,
    ) -> Result<Rigid, String> {
        let [Some(first), Some(second)] = points else {
            return Err("The job has one reference point".to_owned());
        };
        let on_second = self.mpos.is_some_and(|h| {
            (h[0].0 - confirmed[1][0].0).abs() <= SAME && (h[1].0 - confirmed[1][1].0).abs() <= SAME
        });
        if !on_second {
            return Err("Head moved from the reference point".to_owned());
        }
        let rigid = Rigid::from_points_reaching([first, second], confirmed, radius)
            .map_err(turn::PointsError::text)?;
        let length =
            |p: [[Millimetres; 2]; 2]| libm::hypot(p[1][0].0 - p[0][0].0, p[1][1].0 - p[0][1].0);
        let mid = |p: [[Millimetres; 2]; 2], i: usize| f64::midpoint(p[0][i].0, p[1][i].0);
        log.pair = Some(PairLog {
            source,
            then: [first, second],
            now: confirmed,
            difference: Millimetres(length(confirmed) - length([first, second])),
            degrees: rigid.turn.degrees(),
            shift: std::array::from_fn(|i| {
                Millimetres(mid(confirmed, i) - mid([first, second], i))
            }),
        });
        Ok(rigid)
    }

    /// `item`'s text with the lines from `line` written through `map`, every line still sendable
    /// and the whole remainder inside the machine's travel when it is known.
    fn moved_text(
        &self,
        item: &Item,
        plan: &Plan,
        line: u32,
        map: &TextMap,
        live_offset: [Millimetres; 2],
    ) -> Result<Arc<str>, String> {
        let modal = &plan.point(line).ok_or("No entry at this line")?.1.modal;
        let start = Start::of(modal);
        let verb = if map.turn().is_identity() {
            "shift"
        } else {
            "turn"
        };
        if modal.work != 54 {
            return Err(format!(
                "Cannot {verb} line {}: G{}",
                count(line),
                modal.work
            ));
        }
        let text = turn::move_text(&item.text, line, start, map).map_err(|c| c.text())?;
        if let Err(refused) = crate::gcode_line::prepare(&text) {
            return Err(format!(
                "Cannot {verb} line {}: {}",
                count(refused.line),
                refused.cause.text()
            ));
        }
        if let (Some(travel), true) = (self.travel, self.homed) {
            let mut end = start;
            end.position = start.position.map(|_| None);
            if let [Some(x), Some(y)] = start.position {
                end.position = map.point([x, y]).map(Some);
            }
            if let Some(axis) = leaves(&turn::reach(&text, line, end), live_offset, &travel) {
                return Err(format!("The {verb}ed job leaves the travel on {axis}"));
            }
        }
        Ok(Arc::from(text))
    }
}

/// The axis on which the remainder's `reach` (work XY, live frame) leaves `travel` (machine
/// coordinates) once the work offset is added; `None` when it stays inside, within `SAME`.
fn leaves(
    reach: &turn::Reach,
    live_offset: [Millimetres; 2],
    travel: &crate::jog::TravelBox,
) -> Option<char> {
    if !reach.any() {
        return None;
    }
    ['X', 'Y'].into_iter().enumerate().find_map(|(i, axis)| {
        let (low, high) = (
            reach.min[i] + live_offset[i].0,
            reach.max[i] + live_offset[i].0,
        );
        (low < travel.min[i] - SAME || high > travel.max[i] + SAME).then_some(axis)
    })
}
