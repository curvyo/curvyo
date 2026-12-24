//! Duet in CNC mode, from the vendor G-code dictionary: `M453` first, `;`
//! comments (`( )` only after `M453`), `G4 P` milliseconds, no `M6`, a pause is `M226`
//! (`M0` stops the job, `M30` deletes a file, so the file just ends), plain drills, no probe
//! (`G38.2` uses the probe's own feed, `G10 L20 P0` is not documented).

use super::Dialect;
use machine_formats_core::gcode::Dialect as Key;

pub(super) const FACTS: Dialect = Dialect {
    key: "duet",
    database_key: None,
    label: "Duet / RRF",
    file_type: "Duet / RRF G-code",
    extension: "g",
    pick_detail: ".g",
    can_send: false,
    manual_change: true,
    controller_changes: false,
    hardware: None,
    spelling: Key::Duet,
};
