//! The plan the app sends with a job that has tool changes (`specs/3q0n` slice 7, ADR bnmk
//! decision 1): which `M0` lines are holds, which rows each shows and which lines a retry
//! writes again. All positions are machine coordinates.

use serde::{Deserialize, Serialize};

use super::rows::Row;
use crate::millimetres::Millimetres;

/// How the length is learned in a change.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MeasureKind {
    /// A plate of known thickness at a position (scenario B).
    Plate {
        /// The thickness in mm.
        thickness_mm: Millimetres,
    },
    /// The fixed tool length sensor (scenario C).
    Sensor,
    /// The fixed sensor of a changer on the written moves (slice 9): the same measuring as
    /// [`Self::Sensor`], with the pockets and the sensor the head stands at.
    ChangerSensor {
        /// The old tool's pocket, in machine X and Y.
        out: [Millimetres; 2],
        /// The new tool's pocket.
        into: [Millimetres; 2],
        /// The sensor.
        sensor: [Millimetres; 2],
    },
    /// A plate on the stock (scenario D).
    OnStock {
        /// The thickness in mm.
        thickness_mm: Millimetres,
    },
}

impl MeasureKind {
    /// Whether the length comes from the fixed sensor (a manual one or a changer's).
    #[must_use]
    pub const fn is_sensor(self) -> bool {
        matches!(self, Self::Sensor | Self::ChangerSensor { .. })
    }
}

/// The lines of the measuring, which a retry writes again.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MeasurePlan {
    /// The first line (1-based, as the job text counts).
    pub first: u32,
    /// The last line, inclusive.
    pub last: u32,
    /// How it measures.
    pub kind: MeasureKind,
}

/// One `M0` of a change.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlannedHold {
    /// The 1-based line of the `M0`.
    pub line: u32,
    /// The rows of the hold, in order; the last is Measure or Release.
    pub rows: Vec<Row>,
}

/// One tool change (or the reference run before the first cut).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlannedChange {
    /// The T number of the tool.
    pub tool: u32,
    /// Whether this is the reference run of scenario C.
    #[serde(default)]
    pub reference: bool,
    /// Where the head stops, in machine X and Y.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change_at: Option<[Millimetres; 2]>,
    /// The holds: the change hold, then the measure hold if the change measures.
    pub holds: Vec<PlannedHold>,
    /// The measuring lines, when the change measures.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measure: Option<MeasurePlan>,
}

/// The plan of a job.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChangePlan {
    /// The safe Z in machine mm: the resume after a jog goes there.
    pub safe_z: Millimetres,
    /// The changes in file order.
    pub changes: Vec<PlannedChange>,
}

impl ChangePlan {
    /// Whether the plan is fit for `job`: every hold names an `M0` line and the measuring lines
    /// lie in the job; the connector answers `Malformed` otherwise.
    #[must_use]
    pub fn fits(&self, job: &str) -> bool {
        let lines: Vec<&str> = job.lines().collect();
        let m0 = |line: u32| {
            usize::try_from(line)
                .ok()
                .and_then(|l| l.checked_sub(1))
                .and_then(|l| lines.get(l))
                .is_some_and(|text| text.trim().eq_ignore_ascii_case("M0"))
        };
        let in_job = |line: u32| (1..=lines.len()).any(|l| u32::try_from(l) == Ok(line));
        self.changes.iter().all(|c| {
            !c.holds.is_empty()
                && c.holds
                    .iter()
                    .all(|h| m0(h.line) && h.rows.last().is_some_and(|r| r.resumes()))
                && c.measure
                    .is_none_or(|m| in_job(m.first) && in_job(m.last) && m.first <= m.last)
        })
    }

    /// Why a restart at `line` is not offered, `None` when it is (S7-C6, Proposal): a tool length
    /// sensor measures its offset into the controller at the change and a restart cannot assume
    /// it, so such a job starts over; any other restart must not land inside a change, between
    /// its first hold or measuring line and its last.
    #[must_use]
    pub fn restart_refusal(&self, line: u32) -> Option<&'static str> {
        let sensor =
            |c: &PlannedChange| c.reference || c.measure.is_some_and(|m| m.kind.is_sensor());
        if self.changes.iter().any(sensor) {
            return Some("The tool length is measured again at the change: start the job over");
        }
        let inside = self
            .spans()
            .any(|(first, last)| (first..=last).contains(&line));
        inside.then_some("The restart line lies inside a tool change")
    }

    /// The lines of each change, first to last: its holds and measuring lines.
    pub(crate) fn spans(&self) -> impl Iterator<Item = (u32, u32)> + '_ {
        self.changes.iter().map(|c| {
            let holds = c.holds.iter().map(|h| h.line);
            let measure = c.measure.iter().flat_map(|m| [m.first, m.last]);
            holds
                .chain(measure)
                .fold((u32::MAX, 0), |(lo, hi), l| (lo.min(l), hi.max(l)))
        })
    }

    /// The change and hold whose `M0` is `line`.
    #[must_use]
    pub fn locate(&self, line: u32) -> Option<(usize, usize)> {
        self.changes.iter().enumerate().find_map(|(c, change)| {
            change
                .holds
                .iter()
                .position(|h| h.line == line)
                .map(|h| (c, h))
        })
    }
}
