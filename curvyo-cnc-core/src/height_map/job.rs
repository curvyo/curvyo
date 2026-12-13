//! What the height map is built from (`specs/0161-cnc-output` criteria 108, 112, `adrs.md`
//! CN44): the virtual GRBL's executed segments with their move and tool, and a play position on
//! them.

use super::grid::{CellZ, Grid};
use super::shape::ToolShape;
use crate::drill::PECK_CLEAR_MM;
use crate::job_moves::{CncJob, Move, MoveKind};
use crate::tools::{Tool, ToolKind};
use crate::units::StepDown;
use crate::work::WorkPoint;

/// One straight piece the machine runs: a move, or a chord of an arc.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MapSegment {
    /// Where it starts, work mm.
    pub from: WorkPoint,
    /// Where it ends, work mm.
    pub to: WorkPoint,
    /// A `G0`.
    pub rapid: bool,
    /// The tool in the job's [`MapTool`] list.
    pub tool: usize,
    /// The move of the job it belongs to; the segments of one move follow each other.
    pub move_index: usize,
    /// The job operation of that move.
    pub operation: usize,
    /// A hole's plunge: a straight `G1 Z` from the peck clearance, the depth of a Plunge pocket's
    /// holes and a drill's pecks by design, so it keeps to no step-down (criterion 110).
    pub drilled: bool,
}

/// A tool as the map sweeps it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MapTool {
    /// Its shape.
    pub shape: ToolShape,
    /// The step-down its cuts keep to; `None` exempts it (V-bits and drills, criterion 110).
    pub step_down: Option<StepDown>,
}

impl MapTool {
    /// `tool` as the map sweeps it: a V-bit's and a drill's depth is by design, so neither keeps
    /// to a step-down (criterion 110).
    #[must_use]
    pub fn of(tool: &Tool) -> Self {
        Self {
            shape: ToolShape::of(tool),
            step_down: matches!(tool.kind, ToolKind::Flat | ToolKind::Ball)
                .then_some(tool.step_down),
        }
    }
}

/// The segments of `job` from work zero: each move as the points `chords` gives (an arc's
/// chords, else its end), with the tool `tool_of[operation]` (criterion 112: the same chords
/// that time the job and place the tool marker).
pub fn segments_of(
    job: &CncJob,
    tool_of: &[usize],
    mut chords: impl FnMut(WorkPoint, &Move) -> Vec<WorkPoint>,
) -> Vec<MapSegment> {
    let mut out = Vec::with_capacity(job.moves.len());
    let mut at = WorkPoint::mm(0.0, 0.0, 0.0);
    for (move_index, m) in job.moves.iter().enumerate() {
        let tool = tool_of.get(m.operation).copied().unwrap_or(0);
        let drilled = m.kind == MoveKind::Plunge
            && m.arc.is_none()
            && (at.z() - PECK_CLEAR_MM).abs() < 1e-9
            && at.distance(WorkPoint::mm(m.to.x(), m.to.y(), at.z())) < 1e-9;
        for to in chords(at, m) {
            out.push(MapSegment {
                from: at,
                to,
                rapid: m.kind == MoveKind::Rapid,
                tool,
                move_index,
                operation: m.operation,
                drilled,
            });
            at = to;
        }
        at = m.to;
    }
    out
}

/// Where on the segments a play position is: segment `segment`, `fraction` of the way along.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MapAt {
    /// The segment the head is on.
    pub segment: usize,
    /// How far along it, 0 to 1.
    pub fraction: f64,
}

/// The segments of a job over a work area's grid.
#[derive(Debug, Clone, PartialEq)]
pub struct MapJob {
    grid: Grid,
    tools: Vec<MapTool>,
    segments: Vec<MapSegment>,
    /// Per move, its first segment; one more entry for the end.
    first: Vec<usize>,
}

impl MapJob {
    /// The job of `segments` (in run order, ascending moves) with `tools` over `grid`.
    #[must_use]
    pub fn new(grid: Grid, tools: Vec<MapTool>, segments: Vec<MapSegment>) -> Self {
        let moves = segments.last().map_or(0, |s| s.move_index + 1);
        let mut first = Vec::with_capacity(moves + 1);
        for (k, s) in segments.iter().enumerate() {
            while first.len() <= s.move_index {
                first.push(k);
            }
        }
        first.push(segments.len());
        Self {
            grid,
            tools,
            segments,
            first,
        }
    }

    /// The grid.
    #[must_use]
    pub fn grid(&self) -> Grid {
        self.grid.clone()
    }

    /// The segments.
    #[must_use]
    pub fn segments(&self) -> &[MapSegment] {
        &self.segments
    }

    /// The tools.
    #[must_use]
    pub fn tools(&self) -> &[MapTool] {
        &self.tools
    }

    /// The lowest the tip goes inside the material: the deepest cell of the finished job (UX
    /// N47), the top for a job that does not cut.
    #[must_use]
    pub fn deepest(&self) -> CellZ {
        let low = self
            .segments
            .iter()
            .map(|s| s.from.z().min(s.to.z()))
            .fold(CellZ::TOP.get(), f64::min);
        CellZ::mm(low)
    }

    /// The position `fraction` (0 to 1) along move `move_index` by length, as the tool marker
    /// places it; the end of the job past the last move.
    #[must_use]
    pub fn at(&self, move_index: usize, fraction: f64) -> MapAt {
        let end = MapAt {
            segment: self.segments.len(),
            fraction: 0.0,
        };
        let Some((&a, &b)) = self
            .first
            .get(move_index)
            .zip(self.first.get(move_index.saturating_add(1)))
        else {
            return end;
        };
        let pieces = &self.segments[a..b];
        let total: f64 = pieces.iter().map(|s| s.from.distance(s.to)).sum();
        let mut left = fraction.clamp(0.0, 1.0) * total;
        for (k, s) in pieces.iter().enumerate() {
            let d = s.from.distance(s.to);
            if d >= left && d > 0.0 {
                return MapAt {
                    segment: a + k,
                    fraction: left / d,
                };
            }
            left -= d;
        }
        MapAt {
            segment: b,
            fraction: 0.0,
        }
    }
}
