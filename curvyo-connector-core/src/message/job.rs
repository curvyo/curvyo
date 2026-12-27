//! The wire types that say what a job is, how far it has come, how it ends.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// What a job is: the work itself or its outline traced with the laser off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum JobKind {
    /// The job's G-code.
    Job,
    /// The frame: the job's outline, the laser off (`specs/0118` 2b).
    Frame,
}

/// What a G-code machine drives (`specs/0161` criterion 101, adrs PL29).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JobMode {
    /// A laser: GRBL's laser mode on.
    Laser,
    /// A spindle or a knife: GRBL's laser mode off.
    Spindle,
}

/// How a job ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum JobResult {
    /// The controller ran all lines.
    Completed,
    /// The maker stopped it.
    Stopped,
    /// The controller reported an error.
    Failed,
}

/// Progress of the held job.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Progress {
    /// The job.
    pub job_id: Uuid,
    /// Lines GRBL answered so far, counted in the job file's lines (comments and empty lines
    /// included); a line GRBL holds before answering, such as `M0`, is `line + 1`.
    pub line: u32,
    /// Lines in the job.
    pub lines: u32,
    /// Milliseconds since the start, counted by the caller.
    pub elapsed_ms: u64,
    /// A restart from a line: the line it began at, through its wait, its run and its `Done`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_line: Option<u32>,
    /// A restart moves the head to its line with the laser off; left out when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub entering: bool,
}

/// What a paused job waits for at the controller (`specs/bkdk` S1-C31, ADR 3vpj decision 9): not
/// an operator's pause, so Curvyo's Resume does not end it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Wait {
    /// `M6` stands until the changer at the controller answers (`LinuxCNC`'s HAL pin
    /// `iocontrol.0.tool-change`).
    ToolChange,
    /// A `pause_pending` Running job waits for the controller to hold, not for homing: Smoothieware
    /// works off its queue, a Duet is pausing or still uploading (`specs/bkdk` UX 8.5).
    Draining,
    /// A wait a newer connector names that this app does not know: shown as a plain pause.
    #[serde(other)]
    Other,
}

/// Where a canonical job broke a rule: the line, the word and the sentence (`specs/bkdk` S1-C21,
/// ADR 3vpj decision 3). Line 0 means no line (a refusal of the whole job).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RejectDetail {
    /// The 1-based line of the canonical text.
    pub line: u32,
    /// The word that broke the rule; empty when no word did.
    pub word: String,
    /// The sentence, in the words of ADR bw87 decision 9 or of the translation.
    pub text: String,
}

/// A word of a canonical job that was read and dropped, with its line (`JobAccepted.warnings`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DroppedWord {
    /// The 1-based line of the canonical text.
    pub line: u32,
    /// The word (`G40`, `G43`, `G49`, `G64` or `G80`).
    pub word: String,
}

/// One tool of a canonical job's table (`SubmitJob.tools`, ADR x7wr decision 5): what the header
/// and the change pause say of it. A tool the table does not list is named `T<n>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobTool {
    /// The T number.
    pub number: u32,
    /// The name the change pause words ("Tool change: T2 Flat 3.175 mm"); left out when none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The description the header words ("T2: Flat 3.175 mm, 2 flutes"); left out when none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The speed the maker meant, in rpm; left out when none. The program's own `M3 S` words
    /// decide what is written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rpm: Option<u32>,
}
