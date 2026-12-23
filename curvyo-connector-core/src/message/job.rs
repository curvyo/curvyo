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
