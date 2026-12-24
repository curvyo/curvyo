//! The wire types of one job-list entry, with the notes of a source table.

use crate::millimetres::Millimetres;
use crate::settings_table::SettingKey;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Why a started job was interrupted (`specs/yccg-cloud` criterion 119, adrs §d.7 A2). Nothing
/// of the network, the cloud, an app, a token or a log is a cause: none exists to name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InterruptCause {
    /// A Stop of a client, of the terminal, or of an owner's shutdown that agreed to stop it.
    Stop,
    /// The operator's second termination signal stopped it (criterion 124 b).
    Signal,
    /// It was found running at a start: SIGKILL, a crash or the host's power (criterion 124 d).
    Unclean,
}

/// One job of the connector's job list (`specs/0132`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ListEntry {
    /// The job.
    pub job_id: Uuid,
    /// The name sent with it.
    pub name: String,
    /// Its lines.
    pub lines: u32,
    /// Its size in bytes.
    pub bytes: u64,
    /// The client that sent it.
    pub sent_by: String,
    /// 1-based place among the waiting jobs; 0 for the current job and an interrupted one.
    pub position: u32,
    /// Marked "Run next automatically"; left out when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub run_next: bool,
    /// A job that ran when the connector stopped: the line it had reached.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interrupted_at: Option<u32>,
    /// Why an interrupted job ended (`specs/yccg-cloud` criterion 119, adrs §d.7 A2); absent
    /// for an alarm or a lost controller and from a connector before slice d.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interrupt_cause: Option<InterruptCause>,
    /// An interrupted job: the line a restart begins at (`specs/0118` 39); absent when none can.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restart_line: Option<u32>,
    /// An interrupted job: why a restart is refused now; absent when it would run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restart_cause: Option<String>,
    /// An interrupted job's line was stored up to a second before a crash; left out when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub line_approximate: bool,
    /// An interrupted job: the entry points a continue may begin at, the proposed one first, then
    /// each earlier one (`specs/x0k2-continue-job` adrs X2); absent when none can.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entry_points: Vec<EntryPoint>,
    /// An interrupted job: the axes whose work offset differs from the one the job ran with, old
    /// and new, updated with the controller's offset; absent while either offset is unknown and
    /// when none differs (`specs/x0k2-continue-job` adrs X6, criterion 11).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub offset_change: Vec<OffsetChange>,
    /// A laser job: the work X and Y of the start of its first burning move, the point the
    /// operator jogs the head to when the workpiece moved (`specs/x0k2-continue-job` adrs X11);
    /// absent for a job that does not burn and for a mill.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<[Millimetres; 2]>,
    /// A laser job: the work offset's X and Y the job ran with, the frame a stored shift is
    /// measured in (`specs/x0k2-continue-job` adrs X11); absent when unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_offset: Option<[Millimetres; 2]>,
    /// A job continued with a reference confirm: the shift of the workpiece in the machine's
    /// frame, kept with the entry (`specs/x0k2-continue-job` criterion 26).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn: Option<crate::turn::Rigid>,
    /// The two reference points set by hand, machine X and Y as the connector stored them;
    /// absent while none is set (`specs/x0k2-continue-job` adrs X15, criterion 27). The entry's
    /// reference markers stand at these minus `run_offset`.
    #[serde(default, skip_serializing_if = "no_points")]
    pub references: crate::job_list::HandPoints,
    /// A mill job: why its Tool step opens by itself instead of as "Same tool"; absent for every
    /// other entry (`specs/x0k2-continue-job` adrs X7, 2026-12-22).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_need: Option<ToolNeed>,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde passes a reference
fn no_points(points: &crate::job_list::HandPoints) -> bool {
    points.iter().all(Option::is_none)
}

/// Why the Tool step of a continue opens with a measurement (closed: a later need is a new field).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolNeed {
    /// A tool change lies between the entry's ceiling and the line the controller reached: the
    /// spindle may hold either tool.
    StoppedAtChange,
    /// A sensor job whose interruption stored no tool length.
    LengthMissing,
}

/// What `ContinueJob` says about the tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolChoice {
    /// New tool was pressed and its measurement finished; absent means the same tool.
    Measured,
}

/// An axis of a work offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OffsetAxis {
    /// X.
    X,
    /// Y.
    Y,
    /// Z.
    Z,
}

/// One axis whose work offset is not the one the job ran with (`specs/x0k2-continue-job` adrs X6).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct OffsetChange {
    /// The axis.
    pub axis: OffsetAxis,
    /// The offset the job ran with, in millimetres.
    pub old: Millimetres,
    /// The controller's offset now, in millimetres.
    pub new: Millimetres,
}

/// One place an interrupted job may be continued at.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EntryPoint {
    /// The job line it begins at.
    pub line: u32,
    /// The work X and Y of the move to it, in the text's coordinates.
    pub at: [crate::millimetres::Millimetres; 2],
    /// The operation's name, for a point the job map names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operation: Option<String>,
    /// Which pass of the operation it starts, from 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pass: Option<u32>,
    /// How many passes the operation has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub passes: Option<u32>,
    /// Set on the earliest point only: a tool change precedes it, so Earlier ends at the first
    /// cut of this tool and not at the start of the job; left out when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub after_change: bool,
    /// The canonical line of the block the point starts, for a canonical job (`specs/bkdk`
    /// S1-C23, ADR 3vpj decision 6); left out for a job of dialect text. `line` stays an output
    /// line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block: Option<u32>,
}

/// A line of detail under one row of a file source's table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RowNote {
    /// The row.
    pub key: SettingKey,
    /// The words.
    pub text: String,
}
