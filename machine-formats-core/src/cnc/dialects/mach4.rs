//! Mach4: as Mach3 without the dwell header note.

use super::Dialect;
use crate::cnc::rules::{
    ArcWords, CommentStyle, DrillStyle, DwellUnit, LengthOffset, RESET, Rules, UNITS,
};

pub(super) const FACTS: Dialect = Dialect {
    key: "mach4",
    label: "Mach4",
    file_type: "Mach4 G-code",
    extension: "tap",
    pick_detail: ".tap",
    can_send: false,
    manual_change: false,
    hardware: None,
    rules: Rules {
        preamble: &[UNITS, RESET, "G91.1", "G64"],
        pause: "M0",
        probe: false,
        length_offset: LengthOffset::Numbered,
        drill: DrillStyle::Canned,
        dwell: DwellUnit::SecondsWithPoint,
        note: None,
        comment: CommentStyle::Parens,
        end: &["M30"],
        arcs: ArcWords::FlatArcs,
    },
};
