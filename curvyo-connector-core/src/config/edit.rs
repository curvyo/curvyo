//! The small edits of a configuration, applied all or none (ADR r7rs, `specs/0177` MM6), pure.

use serde::{Deserialize, Serialize};

use super::{ConfigError, ConnectorConfig, ConnectorMachine, ControllerConfig, LogLevel};
use crate::fixed_machine::{FIXED_REASON, identity_change};
use crate::machine_id::MachineId;
use crate::message::State;

/// The connector's keys a form edits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConnectorFields {
    /// The connector's name.
    pub name: String,
    /// The journal's level.
    pub log_level: LogLevel,
    /// Where to listen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub listen: Option<String>,
    /// Announced on the local network.
    pub advertise: bool,
}

impl ConnectorFields {
    /// The fields as `config` holds them.
    #[must_use]
    pub fn of(config: &ConnectorConfig) -> Self {
        Self {
            name: config.name.clone(),
            log_level: config.log_level,
            listen: config.listen.clone(),
            advertise: config.advertise,
        }
    }
}

/// The keys of one machine a form edits; its locks, add-ons, inputs and fixed mark are never
/// touched by an edit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MachineFields {
    /// The controller.
    pub controller: ControllerConfig,
    /// Require Home.
    pub require_home: bool,
}

impl MachineFields {
    /// The fields as `machine` holds them.
    #[must_use]
    pub fn of(machine: &ConnectorMachine) -> Self {
        Self {
            controller: machine.controller.clone(),
            require_home: machine.require_home,
        }
    }
}

/// One change. An edit that carries `from` is refused when that no longer is the current value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "edit", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ConfigEdit {
    /// The connector's own keys.
    Connector {
        /// What the form read.
        from: ConnectorFields,
        /// What it wants.
        to: ConnectorFields,
    },
    /// One more machine; its id is made on the connector's computer before the edit is applied.
    Add {
        /// The machine.
        machine: ConnectorMachine,
    },
    /// A machine's controller and Require Home.
    Set {
        /// The machine.
        id: MachineId,
        /// What the form read.
        from: MachineFields,
        /// What it wants.
        to: MachineFields,
    },
    /// A machine's display name; the id stays.
    Rename {
        /// The machine.
        id: MachineId,
        /// The name the list showed.
        from: String,
        /// The new one.
        to: String,
    },
    /// The machine goes.
    Remove {
        /// The machine.
        id: MachineId,
    },
}

impl ConfigEdit {
    /// The machine whose running work the edit would disturb: a change or a removal.
    #[must_use]
    pub fn disturbs(&self) -> Option<MachineId> {
        match self {
            Self::Set { id, .. } | Self::Remove { id } => Some(*id),
            Self::Connector { .. } | Self::Add { .. } | Self::Rename { .. } => None,
        }
    }
}

/// Why nothing was changed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EditRefused {
    /// The values the edit started from are no longer current.
    #[error("The configuration changed meanwhile.")]
    Changed,
    /// No machine has that id.
    #[error("Unknown machine.")]
    UnknownMachine,
    /// The machine is fixed and the edit changes what it is.
    #[error("{field}: {FIXED_REASON}")]
    Fixed {
        /// `name`, `machines` or a `controller.` key.
        field: String,
    },
    /// The result breaks a rule.
    #[error(transparent)]
    Invalid(#[from] ConfigError),
}

/// Why a machine cannot be changed or removed now (`specs/0177` criteria 29 and 42).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BusyCause {
    /// A job is received, ready, running, paused or waits for its start.
    Job,
    /// Jobs wait in the list (a removal only).
    Waiting,
    /// It homes, jogs, frames, focuses or pulses.
    Moving,
}

impl BusyCause {
    /// The cause in words (criterion 29).
    #[must_use]
    pub const fn text(self) -> &'static str {
        match self {
            Self::Job => "A job is running on this machine",
            Self::Waiting => "Jobs are waiting on this machine",
            Self::Moving => "The machine is moving",
        }
    }

    /// The cause a removal's refusal names, with or without the machine's name in front.
    #[must_use]
    pub fn named_in(refusal: &str) -> Option<Self> {
        [Self::Job, Self::Waiting, Self::Moving]
            .into_iter()
            .find(|cause| refusal.contains(cause.text()))
    }
}

/// What a machine in `state` is busy with, its waiting jobs apart.
#[must_use]
pub const fn busy_state(state: State) -> Option<BusyCause> {
    match state {
        State::Receiving
        | State::Ready
        | State::AwaitingLocalStart
        | State::Running
        | State::Paused => Some(BusyCause::Job),
        State::Homing | State::Jogging | State::Framing | State::Focusing | State::Pulsing => {
            Some(BusyCause::Moving)
        }
        _ => None,
    }
}

/// What keeps `edit` from a machine in `state` with `waiting` jobs in its list; the caller passes
/// the state of the machine [`ConfigEdit::disturbs`] names.
#[must_use]
pub fn busy_cause(edit: &ConfigEdit, state: State, waiting: usize) -> Option<BusyCause> {
    edit.disturbs()?;
    let queued = waiting > 0 && matches!(edit, ConfigEdit::Remove { .. });
    busy_state(state).or(queued.then_some(BusyCause::Waiting))
}

/// `config` with `edits` applied in order, checked as a whole.
///
/// # Errors
/// [`EditRefused`]; nothing is changed then.
pub fn apply_edits(
    config: &ConnectorConfig,
    edits: &[ConfigEdit],
) -> Result<ConnectorConfig, EditRefused> {
    let mut result = config.clone();
    for edit in edits {
        apply_one(&mut result, edit)?;
    }
    result.validate()?;
    Ok(result)
}

fn position(config: &ConnectorConfig, id: MachineId) -> Result<usize, EditRefused> {
    config
        .machines
        .iter()
        .position(|m| m.id == Some(id))
        .ok_or(EditRefused::UnknownMachine)
}

fn fixed(field: &str) -> EditRefused {
    EditRefused::Fixed {
        field: field.to_owned(),
    }
}

fn apply_one(config: &mut ConnectorConfig, edit: &ConfigEdit) -> Result<(), EditRefused> {
    match edit {
        ConfigEdit::Connector { from, to } => {
            if ConnectorFields::of(config) != *from {
                return Err(EditRefused::Changed);
            }
            config.name.clone_from(&to.name);
            config.log_level = to.log_level;
            config.listen.clone_from(&to.listen);
            config.advertise = to.advertise;
        }
        ConfigEdit::Add { machine } => config.machines.push(machine.clone()),
        ConfigEdit::Set { id, from, to } => {
            let at = position(config, *id)?;
            let machine = &mut config.machines[at];
            if MachineFields::of(machine) != *from {
                return Err(EditRefused::Changed);
            }
            let mut changed = machine.clone();
            changed.controller = to.controller.clone();
            changed.require_home = to.require_home;
            if machine.fixed
                && let Some(field) = identity_change(machine, &changed)
            {
                return Err(fixed(&field));
            }
            *machine = changed;
        }
        ConfigEdit::Rename { id, from, to } => {
            let at = position(config, *id)?;
            let machine = &mut config.machines[at];
            if machine.name != *from {
                return Err(EditRefused::Changed);
            }
            if machine.fixed && from != to {
                return Err(fixed("name"));
            }
            machine.name.clone_from(to);
        }
        ConfigEdit::Remove { id } => {
            let at = position(config, *id)?;
            if config.machines[at].fixed {
                return Err(fixed("machines"));
            }
            config.machines.remove(at);
        }
    }
    Ok(())
}

/// Gives the entries of a whole file the ids of the machines they mean (`specs/0177` criterion
/// 56): by id, without one by name, and a file with one machine sent to a connector with one
/// machine means that machine. An entry left without an id is a new machine.
///
/// # Errors
/// [`EditRefused::UnknownMachine`] for an id `current` does not hold.
pub fn match_machines(
    current: &ConnectorConfig,
    file: &mut ConnectorConfig,
) -> Result<(), EditRefused> {
    let mut claimed = Vec::new();
    for id in file.machines.iter().filter_map(|m| m.id) {
        position(current, id)?;
        claimed.push(id);
    }
    let only = current.sole_machine().filter(|_| file.machines.len() == 1);
    for entry in file.machines.iter_mut().filter(|m| m.id.is_none()) {
        let name = entry.name.to_lowercase();
        let found = current
            .machines
            .iter()
            .find(|m| m.name.to_lowercase() == name)
            .or(only)
            .and_then(|m| m.id)
            .filter(|id| !claimed.contains(id));
        entry.id = found;
        claimed.extend(found);
    }
    Ok(())
}
