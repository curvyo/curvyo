//! Mach3: `G43 H<n>` after `M6`, a dwell with a decimal point, and a header note on it.

use super::super::rules::{
    ArcWords, ChangeStyle, CommentStyle, DrillStyle, DwellUnit, LengthOffset, RESET, Rules, UNITS,
    Words,
};

pub(super) const RULES: Rules = Rules {
    preamble: &[UNITS, RESET, "G91.1", "G64"],
    change: ChangeStyle::M6(LengthOffset::Numbered),
    drill: DrillStyle::Canned,
    dwell: DwellUnit::SecondsWithPoint,
    note: Some("Dwell P in seconds: Mach3's default setting"),
    comment: CommentStyle::Parens,
    end: &["M30"],
    arcs: ArcWords::FlatArcs,
    words: Words::ALL,
};
