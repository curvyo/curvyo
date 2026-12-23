//! Mach4: as Mach3 without the dwell header note.

use super::Dialect;
use crate::gcode::rules::{
    ArcWords, ChangeStyle, CommentStyle, DrillStyle, DwellUnit, LengthOffset, RESET, Rules, UNITS,
};

pub(super) const FACTS: Dialect = Dialect {
    key: "mach4",
    database_key: Some("mach4"),
    label: "Mach4",
    file_type: "Mach4 G-code",
    extension: "tap",
    pick_detail: ".tap",
    can_send: false,
    manual_change: false,
    hardware: None,
    rules: Rules {
        preamble: &[UNITS, RESET, "G91.1", "G64"],
        change: ChangeStyle::M6(LengthOffset::Numbered),
        drill: DrillStyle::Canned,
        dwell: DwellUnit::SecondsWithPoint,
        note: None,
        comment: CommentStyle::Parens,
        end: &["M30"],
        arcs: ArcWords::FlatArcs,
    },
};
