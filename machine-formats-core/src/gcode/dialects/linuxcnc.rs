//! `LinuxCNC`: `G43` after `M6` and blending within the flattening tolerance.

use super::super::rules::{
    ArcWords, ChangeStyle, CommentStyle, DrillStyle, DwellUnit, LengthOffset, RESET, Rules, UNITS,
    Words,
};

pub(super) const RULES: Rules = Rules {
    preamble: &[UNITS, RESET, "G64 P0.01"],
    change: ChangeStyle::M6(LengthOffset::Loaded),
    drill: DrillStyle::Canned,
    dwell: DwellUnit::Seconds,
    note: None,
    comment: CommentStyle::Parens,
    end: &["M30"],
    arcs: ArcWords::Helical,
    words: Words::ALL,
};
