//! GRBL-STM: the STM32 ports of GRBL 1.1 take GRBL's G-code (`usbcnc/grbl`, `thomast777/grbl32`,
//! `specs/t049-cnc-controllers/plan.md`); it takes GRBL's rules so the two cannot drift.

use super::Dialect;
use machine_formats_core::gcode::Dialect as Key;

pub(super) const FACTS: Dialect = Dialect {
    key: "grblstm",
    database_key: None,
    label: "GRBL-STM",
    file_type: "GRBL-STM G-code",
    extension: "nc",
    pick_detail: ".nc",
    can_send: true,
    manual_change: true,
    controller_changes: false,
    hardware: None,
    spelling: Key::GrblStm,
};
