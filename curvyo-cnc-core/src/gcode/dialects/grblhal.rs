//! grblHAL (criteria 84, 86): `M6` handled by the controller, no length offset.

use super::Dialect;
use machine_formats_core::gcode::Dialect as Key;

pub(super) const FACTS: Dialect = Dialect {
    key: "grblhal",
    database_key: Some("grblhal"),
    label: "grblHAL",
    file_type: "grblHAL G-code",
    extension: "nc",
    pick_detail: ".nc",
    can_send: true,
    manual_change: false,
    controller_changes: false,
    hardware: None,
    spelling: Key::GrblHal,
};
