//! Generic (criterion 26): the words every controller reads. Arcs are `G1` chords, a tool change
//! is an `M0` pause without probe, a Drill is plain moves, `G4 P` seconds with a decimal point.

use super::Dialect;
use machine_formats_core::gcode::Dialect as Key;

pub(super) const FACTS: Dialect = Dialect {
    key: "generic",
    database_key: None,
    label: "Generic",
    file_type: "Generic G-code",
    extension: "nc",
    pick_detail: ".nc",
    can_send: false,
    manual_change: true,
    controller_changes: false,
    hardware: None,
    spelling: Key::Generic,
};
