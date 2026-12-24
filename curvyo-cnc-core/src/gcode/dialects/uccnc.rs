//! UCCNC (user manual, section 4): `T<n> M6` and `G43 H<n>`, canned drills `G81`/`G83` with `G98`,
//! `M30` ends and rewinds. `G4 P` is milliseconds unless the setting "Measure dwell in seconds
//! instead of msec" is ticked, so the file writes milliseconds and says so in its header.

use super::Dialect;
use machine_formats_core::gcode::Dialect as Key;

pub(super) const FACTS: Dialect = Dialect {
    key: "uccnc",
    database_key: None,
    label: "UCCNC",
    file_type: "UCCNC G-code",
    extension: "nc",
    pick_detail: ".nc",
    can_send: false,
    manual_change: false,
    controller_changes: false,
    hardware: None,
    spelling: Key::Uccnc,
};
