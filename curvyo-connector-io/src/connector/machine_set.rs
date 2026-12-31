//! Machines that come and go while the connector runs: each with its folder, its hub and its
//! threads, without a word to the others (`specs/0177` MM6, MM10, criteria 53, 55).

use std::sync::Arc;
use std::time::Instant;

use curvyo_connector_core::{AddedMachine, ConnectorConfig, ConnectorMachine, LogLevel};

use super::{Connector, locked};
use crate::admin_log::AdminEvent;
use crate::controllers::controller_for;
use crate::hub::Hub;
use crate::machine_dir::{self, MachineDir};

impl Connector {
    /// Starts the machines `entries`, which are stored already, for `by`.
    pub(super) fn add_machines(&self, entries: &[ConnectorMachine], by: &str) -> Vec<AddedMachine> {
        let state_dir = &self.common.state_dir;
        if let Err(e) = machine_dir::settle(state_dir, entries) {
            let line = format!("Cannot make the folder of a machine: {e}");
            let _ = self.common.notices.send_at(LogLevel::Error, line);
        }
        let mut added = Vec::new();
        for entry in entries {
            // invariant: every entry got its id before it was stored.
            let Some(id) = entry.id else { continue };
            let choice = controller_for(&entry.controller, self.timing());
            let folder = MachineDir::of(state_dir, id);
            let hub = Hub::in_folder(&self.common, choice.clone(), folder, Instant::now());
            let hub = Arc::new(hub);
            // Before its entry, so that the hooks it brings are told to the log.
            self.give_hooks(&hub);
            hub.set_up(entry.clone());
            hub.take_setup(None, entry, by);
            hub.notice(format!("Controller: {}", entry.controller.describe()));
            locked(&self.machines).push(Arc::clone(&hub));
            self.start_machine(&hub, choice);
            added.push(AddedMachine {
                id,
                name: entry.name.clone(),
            });
        }
        added
    }

    /// Takes `hub`, whose threads have ended and which `connector.toml` no longer names, off the
    /// list; its records and backups are set aside, the rest is deleted. What fails here is
    /// finished at the next start.
    pub(super) fn retire(&self, hub: &Arc<Hub>, was: &ConnectorMachine, by: &str) {
        // While it is listed: a connection drops its part in a machine that is not, and with it
        // the answers it waits for.
        hub.let_go();
        locked(&self.machines).retain(|h| !Arc::ptr_eq(h, hub));
        let folder = MachineDir::of(&self.common.state_dir, hub.machine_id());
        let event = AdminEvent::MachineRemoved {
            id: folder.id,
            name: was.name.clone(),
            head: hub.log_head(),
            local_file: false,
        };
        self.common.append_admin(by, &event);
        hub.retire();
        if let Err(e) = machine_dir::set_aside(&self.common.state_dir, &folder) {
            let line = format!("Cannot delete the files of {}: {e}", was.name);
            let _ = self.common.notices.send_at(LogLevel::Error, line);
        }
    }

    /// Puts the machines in the order of `config`.
    pub(super) fn order_machines(&self, config: &ConnectorConfig) {
        let at = |hub: &Arc<Hub>| {
            let id = Some(hub.machine_id());
            config.machines.iter().position(|m| m.id == id)
        };
        locked(&self.machines).sort_by_key(at);
    }
}
