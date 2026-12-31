//! "Add to my machines": a connector's machine as the maker's own, named and bound in one step
//! (`specs/0177` MM18, criteria 61 and 62).

use curvyo_connector_core::MachineKind;
use curvyo_laser_core::{Connection, clamp_address, clamp_name, save_as_name};
use curvyo_library_core::is_machine_id;

use super::super::Session;
use super::Family;
use super::hidden::Predefined;

/// What a connector's list says of the machine.
pub struct Listed<'a> {
    /// Its id there.
    pub id: &'a str,
    /// Its name there.
    pub name: &'a str,
    /// What it is.
    pub kind: MachineKind,
}

impl Session {
    /// The Blank machine of the family of `machine` under its name ("`name` copy" when a machine
    /// of that family has it), bound to it on the connector at `address`; an empty one is reached
    /// by its room. One step "Add machine"; the new id. `None` for an id that is none.
    pub fn add_connector_machine(
        &mut self,
        machine: &Listed<'_>,
        address: &str,
        random: [u8; 16],
        now_ms: i64,
    ) -> Option<String> {
        if !is_machine_id(machine.id) {
            return None;
        }
        let family = match machine.kind {
            MachineKind::Laser => Family::Laser,
            MachineKind::Mill => Family::Cnc,
            MachineKind::Plotter => Family::Plotter,
        };
        let rows = self.machine_rows(family);
        let taken = |name: &str| rows.iter().any(|row| row.name == name);
        let name = clamp_name(machine.name)?.value;
        let name = save_as_name(&name, taken);
        let connection = Connection {
            connector_address: clamp_address(address).value,
            machine_id: Some(machine.id.to_owned()),
            ..Connection::default()
        };
        let blank = Predefined::blank(family, name)?.connected(connection);
        let (id, own) = self.new_own_machine(family, blank, random, now_ms)?;
        self.machine_step(curvyo_document_core::MachineStep::Add, None, |this| {
            this.store_machine(own);
        });
        Some(id)
    }
}
