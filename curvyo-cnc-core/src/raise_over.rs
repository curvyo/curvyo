//! Raise over fixtures (`specs/3q0n` slice 15, ADR eaet decision 6): every rapid of a job that
//! the keep-out check says crosses a fixture below its top plus the clearance is split into a hop
//! up, the XY move at the hop's height and the way down. Only rapids are touched, never a cut;
//! a hop goes no higher than the top of the Z travel, and a job nothing crosses is returned as it
//! was, byte for byte once written.

use crate::job_moves::{CncJob, Move, MoveKind};
use crate::keep_out::{
    Clearance, CrossKind, KeepOut, LegArc, Level, PathLeg, Tolerance, Top, Xyz, crossings,
};
use crate::work::WorkPoint;

/// What the raise reads, all in work coordinates (Z 0 on the stock's top).
#[derive(Debug, Clone, Copy)]
pub struct RaiseOver<'a> {
    /// The fixtures' keep-outs; the footprints are in work X and Y.
    pub keep_out: &'a [KeepOut],
    /// The tool's side clearance and the 5 mm above a top.
    pub clearance: Clearance,
    /// The global retract: no hop is lower.
    pub retract: Level,
    /// A Drill written as a canned cycle: its rapids between the holes are the controller's and
    /// are not written, so they are left as they are (and stay flagged where they cross).
    pub leave_drills: bool,
    /// The top of the machine's Z travel in work Z; `None` when it is not known, which leaves a
    /// rapid over an unknown height as it is (a height is never guessed).
    pub z_top: Option<Level>,
}

fn point(p: WorkPoint) -> Option<Xyz> {
    Xyz::new(p.x(), p.y(), p.z())
}

/// The moves of `job` as legs of the keep-out check, work coordinates: the head starts at work
/// zero, and the first move of a tool run is made from where it ends (the change brings the head
/// there, which the route check covers).
#[must_use]
pub fn toolpath_legs(job: &CncJob) -> Vec<PathLeg> {
    let starts: Vec<usize> = job.runs.iter().skip(1).map(|r| r.first_move).collect();
    let mut at = WorkPoint::mm(0.0, 0.0, 0.0);
    let mut out = Vec::with_capacity(job.moves.len());
    for (i, m) in job.moves.iter().enumerate() {
        let from = if starts.contains(&i) { m.to } else { at };
        if let (Some(from), Some(to)) = (point(from), point(m.to)) {
            out.push(PathLeg {
                from,
                to,
                arc: m.arc.map(|a| LegArc {
                    centre: [a.centre.x(), a.centre.y()],
                    clockwise: a.clockwise,
                }),
                kind: if m.kind == MoveKind::Rapid {
                    CrossKind::Rapid
                } else {
                    CrossKind::Cut
                },
            });
        } else {
            // A point that is not finite is a zero leg at work zero.
            out.push(PathLeg {
                from: Xyz::ORIGIN,
                to: Xyz::ORIGIN,
                arc: None,
                kind: CrossKind::Cut,
            });
        }
        at = m.to;
    }
    out
}

/// The height the rapid `leg` has to be made at, `None` when nothing crosses or it cannot go
/// high enough.
fn hop_height(leg: &PathLeg, raise: &RaiseOver<'_>) -> Option<f64> {
    let found = crossings(
        std::slice::from_ref(leg),
        raise.keep_out,
        raise.clearance,
        Tolerance::DEFAULT,
    );
    if found.is_empty() {
        return None;
    }
    let above = raise.clearance.above.get();
    let mut hop = raise
        .retract
        .get()
        .max(leg.from.z().get())
        .max(leg.to.z().get());
    for c in &found {
        match c.top {
            Top::Known(top) => hop = hop.max(top.get() + above),
            Top::Unknown => hop = hop.max(raise.z_top?.get()),
        }
    }
    let hop = raise.z_top.map_or(hop, |top| hop.min(top.get()));
    let low = leg.from.z().get().max(leg.to.z().get());
    (hop > low + Tolerance::DEFAULT.get()).then_some(hop)
}

/// `job` with the rapids that cross a keep-out lifted over it (S15-C7). Cuts, plunges and the
/// rapids nothing crosses stay as they are; a rapid that begins a tool run is not touched either
/// (the head comes back to its cut at the safe height).
#[must_use]
pub fn raise_over_fixtures(job: &CncJob, raise: &RaiseOver<'_>) -> CncJob {
    let starts: Vec<usize> = job.runs.iter().skip(1).map(|r| r.first_move).collect();
    let mut moves: Vec<Move> = Vec::with_capacity(job.moves.len());
    let mut new_index = Vec::with_capacity(job.moves.len());
    let mut at = WorkPoint::mm(0.0, 0.0, 0.0);
    for (i, m) in job.moves.iter().enumerate() {
        let flat = libm::hypot(m.to.x() - at.x(), m.to.y() - at.y()) > Tolerance::DEFAULT.get();
        // The start and the spots of the reference marks are written as plain moves, whatever the
        // first operation is (the gcode writer's `in_marks`), so they are lifted like any rapid.
        let in_marks = job.marks.is_some_and(|k| i <= k.last);
        let canned = raise.leave_drills
            && !in_marks
            && job.drills.get(m.operation).is_some_and(Option::is_some);
        let hop = (m.kind == MoveKind::Rapid
            && m.arc.is_none()
            && flat
            && !canned
            && !starts.contains(&i))
        .then(|| {
            let leg = PathLeg {
                from: point(at)?,
                to: point(m.to)?,
                arc: None,
                kind: CrossKind::Rapid,
            };
            hop_height(&leg, raise)
        })
        .flatten();
        if let Some(z) = hop {
            let rapid = |to: WorkPoint| Move {
                to,
                feed: None,
                pass: 0,
                arc: None,
                ..*m
            };
            if (z - at.z()).abs() > Tolerance::DEFAULT.get() {
                moves.push(rapid(at.at_z(z)));
            }
            if (z - m.to.z()).abs() > Tolerance::DEFAULT.get() {
                moves.push(rapid(m.to.at_z(z)));
            }
        }
        new_index.push(moves.len());
        moves.push(*m);
        at = m.to;
    }
    let mut out = job.clone();
    for run in &mut out.runs {
        run.first_move = new_index
            .get(run.first_move)
            .copied()
            .unwrap_or(moves.len());
    }
    if let Some(marks) = out.marks.as_mut() {
        marks.first = new_index.get(marks.first).copied().unwrap_or(marks.first);
        marks.last = new_index.get(marks.last).copied().unwrap_or(marks.last);
    }
    out.moves = moves;
    out
}
