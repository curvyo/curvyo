//! Mach4: as Mach3 without the dwell header note.

use super::super::rules::{
    ArcWords, ChangeStyle, CommentStyle, DrillStyle, DwellUnit, LengthOffset, RESET, Rules, UNITS,
    Words,
};

pub(super) const RULES: Rules = Rules {
    preamble: &[UNITS, RESET, "G91.1", "G64"],
    change: ChangeStyle::M6(LengthOffset::Numbered),
    drill: DrillStyle::Canned,
    dwell: DwellUnit::SecondsWithPoint,
    note: None,
    comment: CommentStyle::Parens,
    end: &["M30"],
    arcs: ArcWords::FlatArcs,
    words: Words::ALL,
};
