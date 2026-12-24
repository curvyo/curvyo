//! `LinuxCNC`: `G43` after `M6` and blending within the flattening tolerance.

use super::Dialect;
use machine_formats_core::gcode::Dialect as Key;

pub(super) const FACTS: Dialect = Dialect {
    key: "linuxcnc",
    database_key: Some("linuxcnc"),
    label: "LinuxCNC",
    file_type: "LinuxCNC G-code",
    extension: "ngc",
    pick_detail: ".ngc",
    can_send: true,
    manual_change: false,
    controller_changes: true,
    hardware: None,
    spelling: Key::LinuxCnc,
};
