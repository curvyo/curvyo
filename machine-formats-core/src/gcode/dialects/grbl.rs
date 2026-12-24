//! GRBL 1.1 (criterion 12): the manual tool change, a plain drill, no preamble reset.

use super::super::rules::{
    ArcWords, ChangeStyle, CommentStyle, DrillStyle, DwellUnit, Rules, UNITS, Words,
};

pub(super) const RULES: Rules = Rules {
    preamble: &[UNITS],
    change: ChangeStyle::ManualPause {
        stop: "M0",
        probe: true,
    },
    drill: DrillStyle::Plain,
    dwell: DwellUnit::Seconds,
    note: None,
    comment: CommentStyle::Parens,
    end: &["M30"],
    arcs: ArcWords::Helical,
    words: Words::ALL,
};
