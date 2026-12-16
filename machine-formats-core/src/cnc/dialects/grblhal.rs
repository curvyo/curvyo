//! grblHAL (criteria 84, 86): `M6` handled by the controller, no length offset.

use super::Dialect;
use crate::cnc::rules::{
    ArcWords, CommentStyle, DrillStyle, DwellUnit, LengthOffset, RESET, Rules, UNITS,
};

pub(super) const FACTS: Dialect = Dialect {
    key: "grblhal",
    label: "grblHAL",
    file_type: "grblHAL G-code",
    extension: "nc",
    pick_detail: ".nc",
    can_send: true,
    manual_change: false,
    hardware: None,
    rules: Rules {
        preamble: &[UNITS, RESET],
        pause: "M0",
        probe: false,
        length_offset: LengthOffset::None,
        drill: DrillStyle::Canned,
        dwell: DwellUnit::Seconds,
        note: None,
        comment: CommentStyle::Parens,
        end: &["M30"],
        arcs: ArcWords::Helical,
    },
};
