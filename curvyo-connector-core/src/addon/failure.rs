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

/// The words of a hook's cause as a predicate ("missing", "not owned by root"), the one table the
/// refusal of a job ("Hook not owned by root") and the Machine pane ("Not owned by root") both
/// read; `None` for a cause the connector sent that is not one of these.
#[must_use]
pub fn cause_phrase(cause: &str) -> Option<&'static str> {
    match cause {
        "missing" => Some("missing"),
        "not-root-owned" => Some("not owned by root"),
        "writable" => Some("writable by others"),
        "not-executable" => Some("not executable"),
        "timed out" => Some("timed out"),
        _ => None,
    }
}
