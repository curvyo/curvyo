//! Masso (docs.masso.com.au): `G04 P` is milliseconds, no `G43` and no `G49` (the controller
//! keeps the tool lengths), `T<n> M6`, canned drills, `M30` ends and rewinds; `G91.1` and `G64`
//! are not listed, so they are not written.

use super::Dialect;
use machine_formats_core::gcode::Dialect as Key;

pub(super) const FACTS: Dialect = Dialect {
    key: "masso",
    database_key: Some("masso"),
    label: "Masso",
    file_type: "Masso G-code",
    extension: "nc",
    pick_detail: ".nc",
    can_send: false,
    manual_change: false,
    controller_changes: false,
    hardware: None,
    spelling: Key::Masso,
};
