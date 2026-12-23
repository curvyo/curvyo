//! The moves of a CNC job and what each operation made of its items (`specs/0161-cnc-output`
//! criteria 8, 12 and 88, `adrs.md` CN26, CN34): the move kinds, the job and its lengths.

use crate::arc_fit::arc_length;
use crate::tool_runs::ToolRun;
use crate::units::{Depth, FeedMmMin, Peck};
use crate::work::WorkPoint;

/// What a move is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveKind {
    /// `G0` at the machine's rates.
    Rapid,
    /// `G1` down into the material at the plunge feed.
    Plunge,
    /// `G1` along the loop at the cutting feed.
    Cut,
    /// `G1`, `G2` or `G3` with XY motion and a falling Z at the plunge feed: a ramp leg or a half
    /// turn of a helix (`specs/bn46-cnc-flat-and-round-operations` FR5).
    Ramp,
    /// `G1` down into the material at the plunge feed: the spot of a reference mark
    /// (`specs/x0k2-continue-job` criterion 39). It is no pass of an operation.
    Mark,
}

/// A cutting move's circular arc in the XY plane (criterion 88): written as `G2` or `G3`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArcTo {
    /// The centre in work coordinates, on the written 3-decimal numbers (`adrs.md` CN34).
    pub centre: WorkPoint,
    /// Clockwise in work coordinates (`G2`), else counter-clockwise (`G3`).
    pub clockwise: bool,
}

/// One move to a work point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Move {
    /// What it is.
    pub kind: MoveKind,
    /// Where it ends.
    pub to: WorkPoint,
    /// The feed of a `G1`; `None` for a rapid.
    pub feed: Option<FeedMmMin>,
    /// The operation's index in the job's list.
    pub operation: usize,
    /// The pass it belongs to, from 1; 0 for a rapid between passes.
    pub pass: u32,
    /// The arc it runs along from the move before; `None`: a straight line.
    pub arc: Option<ArcTo>,
}

impl Move {
    /// Its length in mm from `from`: along its arc, else straight.
    #[must_use]
    pub fn length_from(&self, from: WorkPoint) -> f64 {
        match self.arc {
            Some(arc) => arc_length(from, self.to, arc),
            None => from.distance(self.to),
        }
    }
}

/// What a Drill operation drills (criterion 87): written as a canned cycle where the dialect has
/// one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrillCycle {
    /// How deep each hole goes.
    pub depth: Depth,
    /// The peck; 0 drills in one plunge.
    pub peck: Peck,
}

/// Why a Face, Bore, Chamfer or Dogbone slot skips an item: a warn, never a block
/// (`specs/bn46-cnc-flat-and-round-operations` criterion 3, `adrs.md` FR1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Skip {
    /// The item has an open outline.
    OpenPath,
    /// A Bore's item is no circle.
    NotCircle,
    /// A Bore's circle is no wider than the tool and its Leave.
    NoRoom,
    /// A Chamfer's inner offset vanishes.
    TooSmall,
    /// A Dogbone slot's item is no rectangle.
    NotRectangle,
    /// A Dogbone slot is narrower than the tool.
    Narrow,
}

/// What one operation made of its items.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OperationReport {
    /// Items with an open outline, not milled.
    pub open: usize,
    /// Items too narrow for the tool.
    pub too_narrow: usize,
    /// Loops milled (a Drill: points drilled).
    pub loops: usize,
    /// Passes per loop (a Drill: pecks per point).
    pub passes: u32,
    /// A Drill's items larger than the drill, by index in the operation (criterion 37).
    pub larger: Vec<usize>,
    /// A V-carve's items wider than the bit reaches, by index in the operation (criterion 53).
    pub uncut: Vec<usize>,
    /// A Profile's tool paths whose tab lifts leave nothing to cut, one entry per path with its
    /// item's index in the operation (criterion 51, `0139` criterion 10).
    pub covered: Vec<usize>,
    /// A Pocket's items its Offset leaves nothing of, by index in the operation (criterion 147).
    pub gone: Vec<usize>,
    /// A Plunge Pocket's holes (criterion 140).
    pub holes: usize,
    /// A Plunge Pocket's largest finish engagement in whole percent of the diameter; `None`
    /// without a finish (criterion 140).
    pub finish_engagement: Option<u32>,
    /// Face, Bore, Chamfer and Dogbone slot items skipped, by index in the operation.
    pub skipped: Vec<(usize, Skip)>,
}

/// Where the two reference spots are in a job's moves and where their centres lie
/// (`specs/x0k2-continue-job` criterion 39, adrs X14).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JobMarks {
    /// The index of the first move of the first spot.
    pub first: usize,
    /// The index of the last move of the second spot.
    pub last: usize,
    /// The centres in work coordinates: mark 1, then mark 2.
    pub centres: [WorkPoint; 2],
}

/// The moves of a job and what each operation made of its items.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CncJob {
    /// The moves from the start, the head at work zero.
    pub moves: Vec<Move>,
    /// Per operation of the input.
    pub reports: Vec<OperationReport>,
    /// The runs of one tool in run order; a job of one tool has one run and no change
    /// (criterion 81), an empty job none.
    pub runs: Vec<ToolRun>,
    /// Per operation of the input, a Drill's cycle; `None` for the other kinds.
    pub drills: Vec<Option<DrillCycle>>,
    /// Per operation of the input, the spindle speed it runs at (`specs/hhhm-cnc-materials`
    /// `adrs.md` MR7): the writer sets it with `M3 S` where it differs from the speed running.
    pub speeds: Vec<crate::units::Rpm>,
    /// The two reference spots the job makes first, `None` for a job without marks.
    pub marks: Option<JobMarks>,
}

impl CncJob {
    /// How many tool changes the job makes.
    #[must_use]
    pub fn changes(&self) -> usize {
        self.runs.len().saturating_sub(1)
    }

    /// Whether nothing is milled or drilled.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        !self.moves.iter().any(|m| m.kind != MoveKind::Rapid)
    }

    /// The cutting (plunges included) and the rapid lengths in mm.
    #[must_use]
    pub fn lengths(&self) -> (f64, f64) {
        let mut from = WorkPoint::mm(0.0, 0.0, 0.0);
        let (mut cut, mut rapid) = (0.0, 0.0);
        for m in &self.moves {
            let d = m.length_from(from);
            if m.kind == MoveKind::Rapid {
                rapid += d;
            } else {
                cut += d;
            }
            from = m.to;
        }
        (cut, rapid)
    }
}
