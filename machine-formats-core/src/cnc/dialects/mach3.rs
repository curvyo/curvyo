//! Mach3: `G43 H<n>` after `M6`, a dwell with a decimal point, and a header note on it.

use super::Dialect;
use crate::cnc::rules::{
    ArcWords, CommentStyle, DrillStyle, DwellUnit, LengthOffset, RESET, Rules, UNITS,
};

// `G91.1`: Mach's arc centre mode is a setting; the file sets incremental I J (Proposal).
// `G64`: constant velocity.
pub(super) const FACTS: Dialect = Dialect {
    key: "mach3",
    label: "Mach3",
    file_type: "Mach3 G-code",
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
        note: Some("Dwell P in seconds: Mach3's default setting"),
        comment: CommentStyle::Parens,
        end: &["M30"],
        arcs: ArcWords::FlatArcs,
    },
};
