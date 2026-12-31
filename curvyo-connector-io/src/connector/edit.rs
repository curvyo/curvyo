//! A change of the held configuration, whole or by `EditConfig`: only the machines it changes are
//! touched, and only they must not be busy (`specs/0177` MM6, criteria 42, 53, 56).

use std::sync::Arc;

use curvyo_connector_core::{
    AddedMachine, ConfigEdit, ConnectorConfig, ConnectorFields, ConnectorMachine, EditRefused,
    ErrorCode, LogLevel, MachineId, Peer, Role, State, apply_edits, match_machines,
};

use super::change_rules::{
    change_events, changes_setup, refuse_removal, refuse_while_busy, removed,
};
use super::fixed::{check_fixed, check_locks};
use super::port_names::PortNames;
use super::setup::{error, not_written};
use super::{Closing, Connector, HubMode};
use crate::hub::{Hub, Origin, Refused};
use crate::machine_dir::new_id;
use crate::ports::Devices;

/// What a change did, for `ConfigApplied`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Applied {
    /// The token of the new owner after a first setup.
    pub token: Option<String>,
    /// The machines it added, with the ids they got.
    pub added: Vec<AddedMachine>,
}

fn refused(refusal: &EditRefused) -> Refused {
    let code = match refusal {
        EditRefused::Changed => ErrorCode::ConfigChanged,
        EditRefused::UnknownMachine => ErrorCode::UnknownMachine,
        EditRefused::Fixed { .. } | EditRefused::Invalid(_) => ErrorCode::InvalidConfig,
    };
    error(code, refusal.to_string())
}

fn invalid(fault: &curvyo_connector_core::ConfigError) -> Refused {
    error(ErrorCode::InvalidConfig, fault.to_string())
}

/// A machine that stays, with its entry before and after a change.
pub(super) struct Change {
    pub(super) hub: Arc<Hub>,
    was: ConnectorMachine,
    is: ConnectorMachine,
    /// More than its name changes: its job or motion must have ended.
    disturbs: bool,
    /// It drives another device or in another way: its link starts again.
    relinks: bool,
}

/// What a change does to the machines.
struct Plan {
    changes: Vec<Change>,
    removed: Vec<(Arc<Hub>, ConnectorMachine)>,
    added: Vec<ConnectorMachine>,
}

impl Connector {
    /// The edits of the owner `by`, all or none.
    ///
    /// # Errors
    /// The `Error` to answer.
    pub fn edit_config(
        &self,
        edits: &[ConfigEdit],
        by: &Peer,
        origin: Origin,
    ) -> Result<Applied, Refused> {
        let _one_at_a_time = self.common.begin_change()?;
        let Some(old) = self.config() else {
            return Err(Refused::fixed(ErrorCode::OwnerRequired));
        };
        let (new, names) = edited(&self.common.devices, &old, edits)?;
        self.change_config(&old, &new, &names, by, origin)
    }

    /// The whole configuration `new` in place of `old`: an entry it leaves out is a removal, one
    /// more is an addition (criterion 56). The caller holds `Common::change`.
    pub(super) fn replace_config(
        &self,
        old: &ConnectorConfig,
        mut new: ConnectorConfig,
        by: &Peer,
        origin: Origin,
    ) -> Result<Applied, Refused> {
        match_machines(old, &mut new).map_err(|e| refused(&e))?;
        let mut names = PortNames::new(&self.common.devices);
        for machine in &mut new.machines {
            match machine.id {
                Some(id) => names.judge(old, id, &mut machine.controller),
                None => machine.id = Some(new_id().map_err(|_| no_id())?),
            }
        }
        self.change_config(old, &new, &names, by, origin)
    }

    /// Takes `new` in place of `old`: every entry has its id.
    fn change_config(
        &self,
        old: &ConnectorConfig,
        new: &ConnectorConfig,
        names: &PortNames<'_>,
        by: &Peer,
        origin: Origin,
    ) -> Result<Applied, Refused> {
        check_locks(Some(old), new, Some(by.role), origin)?;
        check_fixed(Some(old), new, Some(by.role), origin)?;
        new.validate().map_err(|e| invalid(&e))?;
        let mut stored = names.stored(old, new);
        // Nothing changes: the file stays as the maker wrote it, comments and all.
        if stored == *old {
            return Ok(Applied::default());
        }
        check_devices(&self.common.devices, &stored)?;
        let events = change_events(old, &stored);
        let mut plan = self.plan(old, new);
        // Closed first, asked then: no job starts on them until the change is through.
        let disturbed = plan.changes.iter().filter(|c| c.disturbs);
        let _closing = Closing::of(disturbed.map(|c| Arc::clone(&c.hub)).collect());
        let going = Closing::of(
            plan.removed
                .iter()
                .map(|(hub, _)| Arc::clone(hub))
                .collect(),
        );
        self.check_plan(&plan, old.machines.len() > 1)?;
        self.store_without(&plan.removed, &mut stored)?;
        going.keep();
        plan.follow(&stored);
        self.common
            .set_mode(HubMode::Configured(Box::new(stored.clone())));
        self.notice(format!("Configuration changed by {}", by.name));
        for (hub, was) in &plan.removed {
            self.retire(hub, was, &by.name);
        }
        for event in &events {
            self.common.append_admin(&by.name, event);
        }
        for change in plan.changes.iter().filter(|c| c.was != c.is) {
            change.hub.describe(&change.is);
            change
                .hub
                .take_setup(Some(&change.was), &change.is, &by.name);
        }
        let own_keys =
            ConnectorFields::of(old) != ConnectorFields::of(&stored) || old.owner != stored.owner;
        carry_out(plan.changes, own_keys);
        let added = self.add_machines(&plan.added, &by.name);
        self.order_machines(&stored);
        Ok(Applied { token: None, added })
    }

    /// What `new`, judged by the machines' devices, does to the machines of `old`.
    fn plan(&self, old: &ConnectorConfig, new: &ConnectorConfig) -> Plan {
        let mut plan = Plan {
            changes: Vec::new(),
            removed: Vec::new(),
            added: Vec::new(),
        };
        for is in &new.machines {
            let was = old.machines.iter().find(|m| m.id == is.id);
            let hub = is.id.and_then(|id| self.hub(id));
            let (Some(was), Some(hub)) = (was, hub) else {
                plan.added.push(is.clone());
                continue;
            };
            plan.changes.push(Change {
                hub,
                disturbs: changes_setup(was, is),
                relinks: was.controller != is.controller,
                was: was.clone(),
                is: is.clone(),
            });
        }
        for was in &old.machines {
            if new.machines.iter().all(|m| m.id != was.id)
                && let Some(hub) = was.id.and_then(|id| self.hub(id))
            {
                plan.removed.push((hub, was.clone()));
            }
        }
        plan
    }

    /// Whether every machine lets go now, and the hooks of the new entries can run; `several`
    /// machines are named in the refusal.
    fn check_plan(&self, plan: &Plan, several: bool) -> Result<(), Refused> {
        for (hub, was) in &plan.removed {
            refuse_removal(was, hub.load(), several)?;
        }
        for change in plan.changes.iter().filter(|c| c.disturbs) {
            let name = several.then_some(change.was.name.as_str());
            refuse_while_busy(change.hub.state(), name)?;
            change.hub.check_setup_hooks(&change.is)?;
        }
        let folders = self.hook_folders();
        for entry in &plan.added {
            Hub::check_hooks_in(folders.as_ref(), entry)?;
        }
        Ok(())
    }

    /// Ends the links of the `removed` machines, then writes `stored`; a failed write starts
    /// them again.
    fn store_without(
        &self,
        removed: &[(Arc<Hub>, ConnectorMachine)],
        stored: &mut ConnectorConfig,
    ) -> Result<(), Refused> {
        for (hub, _) in removed {
            self.stop_machine(hub.machine_id());
        }
        let Err(e) = self.common.store(stored) else {
            return Ok(());
        };
        let line = format!("Cannot change the configuration: {e}");
        let _ = self.common.notices.send_at(LogLevel::Error, line);
        for (hub, was) in removed {
            let choice = crate::controllers::controller_for(&was.controller, self.timing());
            self.start_machine(hub, choice);
        }
        Err(not_written())
    }
}

/// `old` with `edits`, checked as a whole, and the port names they give: what a change of the
/// running connector and one of a stopped connector's file have in common.
fn edited<'a>(
    devices: &'a Devices,
    old: &ConnectorConfig,
    edits: &[ConfigEdit],
) -> Result<(ConnectorConfig, PortNames<'a>), Refused> {
    let mut names = PortNames::new(devices);
    let mut edits = edits.to_vec();
    for edit in &mut edits {
        match edit {
            // The id is this computer's to give, whatever the message says.
            ConfigEdit::Add { machine } => machine.id = Some(new_id().map_err(|_| no_id())?),
            ConfigEdit::Set { id, to, .. } => names.judge(old, *id, &mut to.controller),
            _ => {}
        }
    }
    let new = apply_edits(old, &edits).map_err(|e| refused(&e))?;
    Ok((new, names))
}

fn check_devices(devices: &Devices, config: &ConnectorConfig) -> Result<(), Refused> {
    config
        .check_devices(|port| devices.resolve(port))
        .map_err(|e| invalid(&e))
}

/// What `edits` make of the file `old` of a stopped connector, whose machines have their ids:
/// the rules of the running one, with `waiting` the jobs in a machine's list. The configuration
/// to store, `None` when nothing changes.
pub(crate) fn edited_file(
    devices: &Devices,
    old: &ConnectorConfig,
    edits: &[ConfigEdit],
    waiting: impl Fn(MachineId) -> usize,
) -> Result<Option<ConnectorConfig>, Refused> {
    let (new, names) = edited(devices, old, edits)?;
    // The app edits the file: what it may not ask of a running connector it may not write.
    let (role, origin) = (Some(Role::Owner), Origin::default());
    check_locks(Some(old), &new, role, origin)?;
    check_fixed(Some(old), &new, role, origin)?;
    let stored = names.stored(old, &new);
    if stored == *old {
        return Ok(None);
    }
    check_devices(devices, &stored)?;
    let several = old.machines.len() > 1;
    for was in removed(old, &stored) {
        let jobs = was.id.map_or(0, &waiting);
        refuse_removal(was, (State::Idle, jobs), several)?;
    }
    Ok(Some(stored))
}

/// Restarts the links whose controller changed and tells the followers of the others.
fn carry_out(changes: Vec<Change>, own_keys: bool) {
    for change in changes {
        if change.relinks {
            let what = change.is.controller.describe();
            change.hub.notice(format!("Controller: {what}"));
            change.hub.install(change.is.controller);
        } else if own_keys || change.was != change.is {
            change.hub.tell_welcome();
        }
    }
}

impl Plan {
    /// Takes the entries as they were stored: a port may have another name of the same device.
    fn follow(&mut self, stored: &ConnectorConfig) {
        let entry = |id| stored.machines.iter().find(|m| m.id == id).cloned();
        for change in &mut self.changes {
            if let Some(is) = entry(change.is.id) {
                change.is = is;
            }
        }
        for added in &mut self.added {
            if let Some(is) = entry(added.id) {
                *added = is;
            }
        }
    }
}

fn no_id() -> Refused {
    error(ErrorCode::WrongState, "The system has no random numbers.")
}
