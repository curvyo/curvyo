//! What a failed hook call does to the job (ADR gy9m decision 3, R6; criteria 51 to 54).

/// Why a call failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookCause {
    /// It exited with this code (or a signal ended it: `None`).
    Exit(Option<i32>),
    /// It was still running at the limit and was killed.
    TimedOut,
}

impl HookCause {
    /// The cause as `Status` and the logs carry it: "exit 1", "timed out".
    #[must_use]
    pub fn text(self) -> String {
        match self {
            Self::Exit(Some(code)) => format!("exit {code}"),
            Self::Exit(None) => "killed".to_owned(),
            Self::TimedOut => "timed out".to_owned(),
        }
    }
}

/// What the connector does after a failed call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureAction {
    /// Pause before the next line (a feed hold, as an owner's Pause); Resume retries the call.
    Pause,
    /// The job is over: keep its result, show a notice and log it.
    Notice,
}

/// The action after a failed `start` or `set` (`set` is `true` for both) while a job runs, or a
/// failed `end`.
#[must_use]
pub const fn on_failure(during_job: bool) -> FailureAction {
    if during_job {
        FailureAction::Pause
    } else {
        FailureAction::Notice
    }
}
