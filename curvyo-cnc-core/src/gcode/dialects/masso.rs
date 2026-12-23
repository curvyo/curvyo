//! Masso (docs.masso.com.au): `G04 P` is milliseconds, no `G43` and no `G49` (the controller
//! keeps the tool lengths), `T<n> M6`, canned drills, `M30` ends and rewinds; `G91.1` and `G64`
//! are not listed, so they are not written.

use super::Dialect;
use crate::gcode::rules::{
    ArcWords, ChangeStyle, CommentStyle, DrillStyle, DwellUnit, LengthOffset, Rules, UNITS,
};

pub(super) const FACTS: Dialect = Dialect {
    key: "masso",
    database_key: Some("masso"),
    label: "Masso",
    file_type: "Masso G-code",
    extension: "nc",
    pick_detail: ".nc",
    can_send: false,
    manual_change: false,
    hardware: None,
    rules: Rules {
        preamble: &[UNITS, "G40 G80"],
        change: ChangeStyle::M6(LengthOffset::None),
        drill: DrillStyle::Canned,
        dwell: DwellUnit::Milliseconds,
        note: None,
        comment: CommentStyle::Parens,
        end: &["M30"],
        arcs: ArcWords::FlatArcs,
    },
};
