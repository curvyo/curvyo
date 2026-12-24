//! Masso (docs.masso.com.au): `G04 P` is milliseconds, no `G43` and no `G49` (the controller
//! keeps the tool lengths), `T<n> M6`, canned drills, `M30` ends and rewinds; `G91.1` and `G64`
//! are not listed, so they are not written.

use super::super::rules::{
    ArcWords, ChangeStyle, CommentStyle, DrillStyle, DwellUnit, LengthOffset, Rules, UNITS, Words,
};

pub(super) const RULES: Rules = Rules {
    preamble: &[UNITS, "G40 G80"],
    change: ChangeStyle::M6(LengthOffset::None),
    drill: DrillStyle::Canned,
    dwell: DwellUnit::Milliseconds,
    note: None,
    comment: CommentStyle::Parens,
    end: &["M30"],
    arcs: ArcWords::FlatArcs,
    words: Words::ALL,
};
