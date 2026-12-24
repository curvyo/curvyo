//! Mach3: `G43 H<n>` after `M6`, a dwell with a decimal point, and a header note on it.

use super::Dialect;
use machine_formats_core::gcode::Dialect as Key;

pub(super) const FACTS: Dialect = Dialect {
    key: "mach3",
    database_key: Some("mach3"),
    label: "Mach3",
    file_type: "Mach3 G-code",
    extension: "tap",
    pick_detail: ".tap",
    can_send: false,
    manual_change: false,
    controller_changes: false,
    hardware: None,
    spelling: Key::Mach3,
};
