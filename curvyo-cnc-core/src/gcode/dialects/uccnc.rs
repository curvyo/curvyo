//! UCCNC (user manual, section 4): `T<n> M6` and `G43 H<n>`, canned drills `G81`/`G83` with `G98`,
//! `M30` ends and rewinds. `G4 P` is milliseconds unless the setting "Measure dwell in seconds
//! instead of msec" is ticked, so the file writes milliseconds and says so in its header.

use super::Dialect;
use crate::gcode::rules::{
    ArcWords, ChangeStyle, CommentStyle, DrillStyle, DwellUnit, LengthOffset, RESET, Rules, UNITS,
};

pub(super) const FACTS: Dialect = Dialect {
    key: "uccnc",
    database_key: None,
    label: "UCCNC",
    file_type: "UCCNC G-code",
    extension: "nc",
    pick_detail: ".nc",
    can_send: false,
    manual_change: false,
    hardware: None,
    rules: Rules {
        preamble: &[UNITS, RESET],
        change: ChangeStyle::M6(LengthOffset::Numbered),
        drill: DrillStyle::Canned,
        dwell: DwellUnit::Milliseconds,
        note: Some("Dwell P in milliseconds: UCCNC's default (Dwell in seconds unticked)"),
        comment: CommentStyle::Parens,
        end: &["M30"],
        arcs: ArcWords::FlatArcs,
    },
};
