//! GRBL M3 (Frage 58ma A): GRBL with the spindle always started as `M3 S<rpm>`, which is what
//! GRBL already writes for a mill; it takes GRBL's rules so the two cannot drift.

use super::Dialect;
use machine_formats_core::gcode::Dialect as Key;

pub(super) const FACTS: Dialect = Dialect {
    key: "grblm3",
    database_key: None,
    label: "GRBL M3",
    file_type: "GRBL M3 G-code",
    extension: "nc",
    pick_detail: ".nc",
    can_send: true,
    manual_change: true,
    controller_changes: false,
    hardware: None,
    spelling: Key::GrblM3,
};
