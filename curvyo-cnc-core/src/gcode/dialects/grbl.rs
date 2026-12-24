//! GRBL 1.1 (criterion 12): the manual tool change, a plain drill, no preamble reset.

use super::Dialect;
use machine_formats_core::gcode::Dialect as Key;

pub(super) const FACTS: Dialect = Dialect {
    key: "grbl",
    database_key: Some("grbl"),
    label: "GRBL",
    file_type: "GRBL G-code",
    extension: "nc",
    pick_detail: ".nc",
    can_send: true,
    manual_change: true,
    controller_changes: false,
    hardware: None,
    spelling: Key::Grbl,
};
