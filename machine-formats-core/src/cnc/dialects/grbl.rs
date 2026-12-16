//! GRBL 1.1 (criterion 12): the manual tool change, a plain drill, no preamble reset.

use super::Dialect;
use crate::cnc::rules::{
    ArcWords, CommentStyle, DrillStyle, DwellUnit, LengthOffset, Rules, UNITS,
};

pub(super) const FACTS: Dialect = Dialect {
    key: "grbl",
    label: "GRBL",
    file_type: "GRBL G-code",
    extension: "nc",
    pick_detail: ".nc",
    can_send: true,
    manual_change: true,
    hardware: None,
    rules: Rules {
        preamble: &[UNITS],
        pause: "M0",
        probe: true,
        length_offset: LengthOffset::None,
        drill: DrillStyle::Plain,
        dwell: DwellUnit::Seconds,
        note: None,
        comment: CommentStyle::Parens,
        end: &["M30"],
        arcs: ArcWords::Helical,
    },
};
