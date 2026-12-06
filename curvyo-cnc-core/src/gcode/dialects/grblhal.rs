//! grblHAL (criteria 84, 86): `M6` handled by the controller, no length offset.

use super::Dialect;
use crate::gcode::rules::{ChangeStyle, DrillStyle, DwellUnit, LengthOffset, RESET, Rules, UNITS};

pub(super) const FACTS: Dialect = Dialect {
    key: "grblhal",
    label: "grblHAL",
    file_type: "grblHAL G-code",
    extension: "nc",
    pick_detail: ".nc",
    can_send: true,
    manual_change: false,
    rules: Rules {
        preamble: &[UNITS, RESET],
        change: ChangeStyle::M6(LengthOffset::None),
        drill: DrillStyle::Canned,
        dwell: DwellUnit::Seconds,
        note: None,
    },
};
