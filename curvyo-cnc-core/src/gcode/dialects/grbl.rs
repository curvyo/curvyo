//! GRBL 1.1 (criterion 12): the manual tool change, a plain drill, no preamble reset.

use super::Dialect;
use crate::gcode::rules::{ChangeStyle, DrillStyle, DwellUnit, Rules, UNITS};

pub(super) const FACTS: Dialect = Dialect {
    key: "grbl",
    label: "GRBL",
    file_type: "GRBL G-code",
    extension: "nc",
    pick_detail: ".nc",
    can_send: true,
    manual_change: true,
    rules: Rules {
        preamble: &[UNITS],
        change: ChangeStyle::ManualPause,
        drill: DrillStyle::Plain,
        dwell: DwellUnit::Seconds,
        note: None,
    },
};
