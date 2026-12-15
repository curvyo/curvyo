//! The correction step as the panel reads it: the one result shape that the steps per mm of
//! Calibrate, the power scale of Power and the work offset of Probe all end in (`specs/3q0n`
//! slice 14, UX 14). The numbers and words of a proposal come from `curvyo-library-core`'s
//! `correct`; this file only lays them out, so no step words a proposal of its own (S14-C1).

use serde::Serialize;

use super::view::Control;

/// One proposed correction as a row (UX 14.2).
#[derive(Debug, Serialize)]
pub(super) struct Row {
    pub(super) name: String,
    pub(super) key: String,
    pub(super) was: String,
    pub(super) new: String,
    pub(super) change: String,
    pub(super) source: String,
    pub(super) aria: String,
    pub(super) far: Option<String>,
    /// The lock sentence: the press is replaced by the lock glyph (UX 14.8).
    pub(super) locked: Option<String>,
    pub(super) press: Control,
    pub(super) press_name: String,
}

/// What a measurement came to: nothing yet, within tolerance, a proposal, two measurements that
/// differ, or a position that was lost between two (UX 14.4 to 14.7).
#[derive(Debug, Serialize)]
pub(super) struct Outcome {
    pub(super) kind: &'static str,
    pub(super) measured_line: Option<String>,
    pub(super) row: Option<Row>,
    pub(super) differ_line: Option<String>,
    pub(super) announce: Option<String>,
}

impl Outcome {
    pub(super) fn empty() -> Self {
        Self {
            kind: "empty",
            measured_line: None,
            row: None,
            differ_line: None,
            announce: None,
        }
    }

    pub(super) fn within(measured_line: Option<String>) -> Self {
        Self {
            kind: "within",
            measured_line,
            ..Self::empty()
        }
    }

    /// Two measurements of one reference differ with nothing changed: no value, Home offered.
    pub(super) fn lost() -> Self {
        Self {
            kind: "lost",
            ..Self::empty()
        }
    }

    pub(super) fn differ(line: String) -> Self {
        Self {
            kind: "differ",
            differ_line: Some(line),
            ..Self::empty()
        }
    }
}

/// "+1.42 %" spoken: "plus 1.42 percent".
pub(super) fn spoken(change: &str) -> String {
    change
        .replace('\u{2212}', "minus ")
        .replace('+', "plus ")
        .replace(" %", " percent")
}
