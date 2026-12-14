//! What the guide shows (`specs/3q0n` slice 7, ADR bnmk decision 1): one view per change, from the
//! same state machine for every client, and the same rows offline for the Play bar (S7-C18).

use serde::{Deserialize, Serialize};

use super::plan::ChangePlan;
use super::rows::Row;
use crate::millimetres::Millimetres;

/// How a row stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RowState {
    /// Not done yet.
    Waiting,
    /// An Automatic row the controller's report made true.
    Done,
    /// A You row an owner confirmed.
    Confirmed,
    /// The step failed (the probe).
    Failed,
}

/// Why a change cannot go on by itself; each has one string in the app's table (S9-C20).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum Failure {
    /// `ALARM:4`, `ALARM:5` or an `error:` on a measuring line: the probe did not touch.
    ProbeNoContact {
        /// The controller's text.
        text: String,
    },
    /// The changer's sensor did not touch within its travel (path 1, S9-C6).
    SensorNotTriggered {
        /// The controller's text.
        text: String,
        /// The sensor's machine X and Y.
        at: [Millimetres; 2],
    },
    /// The new tool's pocket is empty (S9-C10; the controller's macro, unverified).
    PocketEmpty {
        /// The tool.
        tool: u32,
    },
    /// The old tool did not leave the spindle (S9-C11; never retried).
    ToolNotReleased,
    /// The changer stopped for a reason no table entry names (S9-C20).
    ChangerStopped {
        /// The controller's text.
        text: String,
    },
    /// The probe was closed before the probe line (`Pn:P`).
    ProbeClosed,
    /// A sensor change without a measured reference tool.
    NoReference,
    /// The controller's `[TLO:]` does not equal the offset sent.
    LengthNotStored,
}

impl Failure {
    /// One of every failure code, for the test that every code has its string (S9-C20).
    #[must_use]
    pub fn every_code() -> Vec<Self> {
        let at = [Millimetres(0.0); 2];
        vec![
            Self::ProbeNoContact {
                text: String::new(),
            },
            Self::SensorNotTriggered {
                text: String::new(),
                at,
            },
            Self::PocketEmpty { tool: 1 },
            Self::ToolNotReleased,
            Self::ChangerStopped {
                text: String::new(),
            },
            Self::ProbeClosed,
            Self::NoReference,
            Self::LengthNotStored,
        ]
    }

    /// Whether Retry is offered: for a probe, a sensor and an empty pocket, never for a tool
    /// that did not leave the spindle (S9-C10, S9-C11).
    #[must_use]
    pub const fn retryable(&self) -> bool {
        matches!(
            self,
            Self::ProbeNoContact { .. }
                | Self::SensorNotTriggered { .. }
                | Self::PocketEmpty { .. }
        )
    }
}

/// One row with its state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RowView {
    /// The row.
    pub row: Row,
    /// How it stands.
    pub state: RowState,
}

/// The guide for one change.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GuideView {
    /// The index of the change in the plan.
    pub change: u32,
    /// The T number of its tool.
    pub tool: u32,
    /// Whether this is the reference run of scenario C.
    #[serde(default)]
    pub reference: bool,
    /// The hold the job stands at (0 is the change hold); `None` while the measuring lines run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hold: Option<u32>,
    /// The rows of the change in order, both holds.
    pub rows: Vec<RowView>,
    /// Whether the You rows of the hold are offered (the controller stopped and the spindle is
    /// not reported on).
    pub offered: bool,
    /// Whether the last row (Measure or Release) can be pressed now.
    pub ready: bool,
    /// Why the change stands still, if it does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure: Option<Failure>,
}

/// The views of every change of `plan` with every row Waiting, for the Play bar and the guide
/// before a connector runs it (S7-C18).
#[must_use]
pub fn offline(plan: &ChangePlan) -> Vec<GuideView> {
    plan.changes
        .iter()
        .enumerate()
        .map(|(i, change)| GuideView {
            change: u32::try_from(i).unwrap_or(u32::MAX),
            tool: change.tool,
            reference: change.reference,
            hold: None,
            rows: change
                .holds
                .iter()
                .flat_map(|h| h.rows.iter())
                .map(|&row| RowView {
                    row,
                    state: RowState::Waiting,
                })
                .collect(),
            offered: false,
            ready: false,
            failure: None,
        })
        .collect()
}
