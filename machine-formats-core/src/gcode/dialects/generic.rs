//! Generic (criterion 26): the words every controller reads. Arcs are `G1` chords, a tool change
//! is an `M0` pause without probe, a Drill is plain moves, `G4 P` seconds with a decimal point.

use super::super::rules::{
    ArcWords, ChangeStyle, CommentStyle, DrillStyle, DwellUnit, Rules, UNITS, Words,
};

pub(super) const RULES: Rules = Rules {
    preamble: &[UNITS],
    change: ChangeStyle::ManualPause {
        stop: "M0",
        probe: false,
    },
    drill: DrillStyle::Plain,
    dwell: DwellUnit::SecondsWithPoint,
    note: None,
    comment: CommentStyle::Parens,
    end: &["M30"],
    arcs: ArcWords::Chords,
    words: Words::ALL,
};
