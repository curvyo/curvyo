//! Mach4: as Mach3 without the dwell header note.

use super::Dialect;
use machine_formats_core::gcode::Dialect as Key;

pub(super) const FACTS: Dialect = Dialect {
    key: "mach4",
    database_key: Some("mach4"),
    label: "Mach4",
    file_type: "Mach4 G-code",
    extension: "tap",
    pick_detail: ".tap",
    can_send: false,
    manual_change: false,
    controller_changes: false,
    hardware: None,
    spelling: Key::Mach4,
};
