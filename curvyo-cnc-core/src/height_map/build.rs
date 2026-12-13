//! The height map of a whole job built in steps, with its checkpoints and the warnings found on
//! the way (`specs/0161-cnc-output` criteria 110, 115, `adrs.md` CN44, CN45).

use std::sync::Arc;

use super::checkpoints::{COPIES_CAP_BYTES, Checkpoints};
use super::job::{MapJob, MapSegment};
use super::map::HeightMap;
use super::sweep::{Stamp, sweep};
use crate::work::WorkPoint;

/// A cell lowered by at most this much is not a warning (criterion 110).
pub const WARN_TOLERANCE_MM: f64 = 0.01;
/// The cell visits of one tick of a build in the editor: about 4 ms of a release build, so the
/// slowest tick stays under the 8 ms of CN45 (6.2 ms average, 7.8 ms worst at 1.2 million).
pub const TICK_VISITS: usize = 800_000;
/// The most warnings of each kind a build keeps (Proposal).
pub const MAX_WARNINGS: usize = 1_000;

/// What a warning says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WarningKind {
    /// A `G0` whose tool lowers material.
    RapidIntoMaterial,
    /// A flat or ball end mill's cut deeper than its step-down below the material it meets.
    DeeperThanStepDown,
    /// A cutting move below the stock's bottom minus Into the bed (criterion 128), once per
    /// operation.
    CutIntoBed,
}

/// One warning found on the map.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MapWarning {
    /// What it says.
    pub kind: WarningKind,
    /// The move of the job.
    pub move_index: usize,
    /// Where on the work area (Z of the move's end), work mm.
    pub at: WorkPoint,
}

impl MapWarning {
    /// The check text with the move's G-code line (criterion 110, at most 70 characters).
    #[must_use]
    pub fn text(&self, line: usize) -> String {
        match self.kind {
            WarningKind::RapidIntoMaterial => format!("Rapid into material at line {line}"),
            WarningKind::DeeperThanStepDown => {
                format!("Cut deeper than the step-down at line {line}")
            }
            WarningKind::CutIntoBed => format!("Cut into the bed at line {line}"),
        }
    }
}

/// Stamps segment `s` of `job` into `map`.
pub(crate) fn stamp(map: &mut HeightMap, job: &MapJob, s: &MapSegment) -> Stamp {
    let shape = job.tools()[s.tool].shape;
    let p = |w: WorkPoint| [w.x(), w.y(), w.z()];
    sweep(map, p(s.from), p(s.to), shape)
}

/// A job's map as far as it is built.
#[derive(Debug, Clone)]
pub struct MapBuild {
    job: Arc<MapJob>,
    map: HeightMap,
    /// The segments swept.
    next: usize,
    pub(crate) checkpoints: Checkpoints,
    warnings: Vec<MapWarning>,
    /// The operations warned for cutting into the bed.
    into_bed: Vec<usize>,
}

impl MapBuild {
    /// The start of the build of `job`.
    #[must_use]
    pub fn new(job: Arc<MapJob>) -> Self {
        Self::with_cap(job, COPIES_CAP_BYTES)
    }

    /// The start of the build of `job` with its checkpoint copies capped at `cap` bytes.
    #[must_use]
    pub fn with_cap(job: Arc<MapJob>, cap: usize) -> Self {
        let mut map = HeightMap::new(job.grid());
        let checkpoints = Checkpoints::new(&map, cap);
        // The first cuts take a stamp of their own: a tile that starts off the stock in part is
        // stamped 1 already, and a cut of it before the first checkpoint must read as a change.
        map.next_stamp();
        Self {
            job,
            map,
            next: 0,
            checkpoints,
            warnings: Vec::new(),
            into_bed: Vec::new(),
        }
    }

    /// Sweeps segments until about `visits` cells were visited (at least one segment); whether
    /// the build is done.
    pub fn step(&mut self, visits: usize) -> bool {
        let job = Arc::clone(&self.job);
        let mut spent = 0;
        while self.next < job.segments().len() && (spent < visits || spent == 0) {
            let s = &job.segments()[self.next];
            let done = stamp(&mut self.map, &job, s);
            self.next += 1;
            spent += done.visits.max(1);
            self.warn(s, done);
            self.checkpoints
                .count(&mut self.map, done.visits, self.next);
        }
        self.is_done()
    }

    /// "Cut into the bed" (criterion 128, CN48): a cutting move more than [`WARN_TOLERANCE_MM`]
    /// below the stock's bottom minus Into the bed, the first of each operation; a through-cut
    /// within Into the bed does not warn.
    fn warn_bed(&mut self, s: &MapSegment) {
        let Some(floor) = self.job.grid().stock_floor() else {
            return;
        };
        let low = if s.from.z() < s.to.z() { s.from } else { s.to };
        if s.rapid
            || low.z() >= floor - WARN_TOLERANCE_MM
            || self.into_bed.contains(&s.operation)
            || self.into_bed.len() >= MAX_WARNINGS
        {
            return;
        }
        self.into_bed.push(s.operation);
        self.warnings.push(MapWarning {
            kind: WarningKind::CutIntoBed,
            move_index: s.move_index,
            at: low,
        });
    }

    fn warn(&mut self, s: &MapSegment, stamp: Stamp) {
        self.warn_bed(s);
        let Some((by, (x, y))) = stamp.deepest else {
            return;
        };
        let kind = if s.rapid {
            (by > WARN_TOLERANCE_MM).then_some(WarningKind::RapidIntoMaterial)
        } else {
            self.job.tools()[s.tool]
                .step_down
                .filter(|step| !s.drilled && by > step.get() + WARN_TOLERANCE_MM)
                .map(|_| WarningKind::DeeperThanStepDown)
        };
        let Some(kind) = kind else {
            return;
        };
        let last = self.warnings.iter().rev().find(|w| w.kind == kind);
        if last.is_some_and(|w| w.move_index == s.move_index)
            || self.warnings.iter().filter(|w| w.kind == kind).count() >= MAX_WARNINGS
        {
            return;
        }
        self.warnings.push(MapWarning {
            kind,
            move_index: s.move_index,
            at: WorkPoint::mm(x, y, s.to.z()),
        });
    }

    /// Whether every segment is swept.
    #[must_use]
    pub fn is_done(&self) -> bool {
        self.next >= self.job.segments().len()
    }

    /// The segments swept.
    #[must_use]
    pub const fn built_to(&self) -> usize {
        self.next
    }

    /// The map as far as it is built.
    #[must_use]
    pub const fn map(&self) -> &HeightMap {
        &self.map
    }

    /// The job.
    #[must_use]
    pub const fn job(&self) -> &Arc<MapJob> {
        &self.job
    }

    /// The warnings found so far, in run order.
    #[must_use]
    pub fn warnings(&self) -> &[MapWarning] {
        &self.warnings
    }
}
