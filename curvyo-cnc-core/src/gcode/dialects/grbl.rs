//! GRBL 1.1 (criterion 12): the manual tool change, a plain drill, no preamble reset.

use super::Dialect;
use crate::gcode::rules::{
    ArcWords, ChangeStyle, CommentStyle, DrillStyle, DwellUnit, Rules, UNITS,
};

pub(super) const FACTS: Dialect = Dialect {
    key: "grbl",
    database_key: Some("grbl"),
    label: "GRBL",
    file_type: "GRBL G-code",
    extension: "nc",
    pick_detail: ".nc",
    can_send: true,
    manual_change: true,
    hardware: None,
    rules: Rules {
        preamble: &[UNITS],
        change: ChangeStyle::ManualPause {
            stop: "M0",
            probe: true,
        },
        drill: DrillStyle::Plain,
        dwell: DwellUnit::Seconds,
        note: None,
        comment: CommentStyle::Parens,
        end: &["M30"],
        arcs: ArcWords::Helical,
    },
};
