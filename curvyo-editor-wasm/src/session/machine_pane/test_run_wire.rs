//! The words between the app and the test run: its events, its endings, the machine's facts.
//!
//! The app speaks JSON; the run speaks `curvyo-library-core`'s events. Nothing here has a rule.

use curvyo_connector_core::{SettingResult, WriteOutcome};
use curvyo_library_core::{CheckLine, Ending, Fact, WriteResult};
use serde::Deserialize;
use serde_json::Value;

use super::enabling::Link;
use super::test_run::Head;

/// The event words of the app.
#[derive(Debug, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub(super) enum Wire {
    Confirm { line: String, on: bool },
    Run,
    Return { answer: String },
    Answer { choice: String },
    Stop,
    FocusLost,
    PathEnded,
    PathStopped { text: Option<String> },
    Restore,
    Written { answer: Value },
    Direction { axis: String, yes: bool },
    Axes { z: bool },
    Size { text: String },
    Skip,
}

pub(super) fn line_of(word: &str) -> Option<CheckLine> {
    Some(match word {
        "clear" => CheckLine::Clear,
        "spindle_off" => CheckLine::SpindleOff,
        "hand_on_stop" => CheckLine::HandOnStop,
        "marked" => CheckLine::Marked,
        "fits" => CheckLine::Fits,
        _ => return None,
    })
}

pub(super) fn fact_of(link: &Link, head: &Head) -> Fact {
    match link.state.as_deref() {
        Some("Alarm") => Fact::Alarm,
        _ if head.hold => Fact::Hold,
        Some("Idle" | "Ready" | "Done") => Fact::Ready,
        _ => Fact::Busy,
    }
}

pub(super) fn ending_word(ending: Ending) -> &'static str {
    match ending {
        Ending::Kept => "kept",
        Ending::Slower => "slower",
        Ending::LostStep => "lost_step",
        Ending::Stopped => "stopped",
        Ending::Locked => "locked",
        Ending::Refused => "refused",
        Ending::Lost => "lost",
        Ending::Restored => "restored",
        Ending::RestoreFailed => "restore_failed",
    }
}

/// How the app's answer of a write reads to the run.
pub(super) fn classified(results: &[SettingResult]) -> WriteResult {
    let went = results
        .iter()
        .any(|r| matches!(r.outcome, WriteOutcome::Written | WriteOutcome::Unchanged));
    if results.iter().any(|r| r.outcome == WriteOutcome::Locked) {
        return WriteResult::Locked { any_written: went };
    }
    let refused = results.iter().any(|r| {
        matches!(
            r.outcome,
            WriteOutcome::Refused { .. } | WriteOutcome::Changed | WriteOutcome::NotSent
        )
    });
    if refused {
        WriteResult::Refused { any_written: went }
    } else {
        WriteResult::Ok
    }
}
