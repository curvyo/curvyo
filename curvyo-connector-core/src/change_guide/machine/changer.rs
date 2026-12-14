//! The changer's part of the guide (`specs/3q0n` slice 9, ADR qyhc): the pocket rows that follow
//! the reported position, the sensor failure of path 1 and the record of where a change stopped
//! (S9-C15, S9-C6, S9-C19).

use super::{Guide, POSITION_TOL};
use crate::change_guide::plan::MeasureKind;
use crate::change_guide::rows::Row;
use crate::change_guide::view::{Failure, RowState};
use crate::millimetres::Millimetres;

/// Where a change stood when it ended: Stop, a lost connection, an alarm, a door or an e-stop.
/// Kept after [`Guide::end`] so the pane can say "Stopped at ..." (S9-C19).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct StopRecord {
    /// The T number of the tool.
    pub tool: u32,
    /// The index of the change in the plan.
    pub change: u32,
    /// The first row that was not done or confirmed.
    pub row: Option<Row>,
    /// The last reported machine position.
    pub mpos: Option<[f64; 3]>,
}

impl Guide {
    /// The changer's positions of the change shown: the old pocket, the new one and the sensor.
    fn changer_stops(&self) -> Option<[[Millimetres; 2]; 3]> {
        match self.change()?.measure?.kind {
            MeasureKind::ChangerSensor { out, into, sensor } => Some([out, into, sensor]),
            _ => None,
        }
    }

    /// The failure of a measuring line that did not touch: the sensor's, with its position, for a
    /// changer; the probe's otherwise.
    pub(super) fn probe_failure(&self, text: String) -> Failure {
        match self.changer_stops() {
            Some([_, _, at]) => Failure::SensorNotTriggered { text, at },
            None => Failure::ProbeNoContact { text },
        }
    }

    /// The pocket rows are a function of the latest position, one hold each (S9-C15): done only
    /// when the report puts the head within 0.05 mm of the pocket.
    pub(super) fn recompute_pockets(&mut self) {
        let (Some(mpos), Some([out, into, _]), Some(hold)) = (
            self.mpos,
            self.changer_stops(),
            self.current.as_ref().and_then(|c| c.hold),
        ) else {
            return;
        };
        let (row, at) = match hold {
            0 => (Row::AtPocketOut, out),
            1 => (Row::AtPocketIn, into),
            _ => return,
        };
        let near = (mpos[0] - at[0].0).abs() <= POSITION_TOL
            && (mpos[1] - at[1].0).abs() <= POSITION_TOL
            && !self.moved;
        self.set(
            row,
            if near {
                RowState::Done
            } else {
                RowState::Waiting
            },
        );
    }

    /// A jog or Home moved the head: the pocket rows stand open again.
    pub(super) fn reset_pockets(&mut self) {
        for row in [Row::AtPocketOut, Row::AtPocketIn] {
            if self.state_of(row) == Some(RowState::Done) {
                self.set(row, RowState::Waiting);
            }
        }
    }

    /// The change at the moment it ended.
    pub(super) fn stop_record(&self) -> Option<StopRecord> {
        let c = self.current.as_ref()?;
        let row = c
            .rows
            .iter()
            .find(|(_, s)| !matches!(s, RowState::Done | RowState::Confirmed))
            .map(|(r, _)| *r);
        Some(StopRecord {
            tool: self.plan.changes[c.change].tool,
            change: u32::try_from(c.change).unwrap_or(u32::MAX),
            row,
            mpos: self.mpos,
        })
    }

    /// Where the last change ended; `None` until one ended and again once the next begins.
    #[must_use]
    pub fn stopped_at(&self) -> Option<&StopRecord> {
        self.stopped.as_ref()
    }
}
