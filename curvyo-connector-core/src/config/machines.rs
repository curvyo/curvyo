//! One `[[machines]]` entry with the rules of the list it stands in.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::{
    ConfigError, ConnectorConfig, ControllerConfig, MAX_LABEL, check_locks, check_text, fault,
};
use crate::addon::AddonConfig;
use crate::input_config::InputConfig;
use crate::machine_id::MachineId;
use crate::settings_lock::LockEntry;
use crate::settings_table::SettingKey;

/// One machine of a connector.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConnectorMachine {
    /// Assigned on the connector's computer when the machine is added; absent in a file written
    /// by hand and in one read from an older format.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<MachineId>,
    /// The display name, unique on the connector without regard to case.
    pub name: String,
    /// A job's `Start` and a restart from a line are refused until the controller has been
    /// homed since the connector identified it (ADR 0107 decision 7); left out when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub require_home: bool,
    /// The machine is fixed (`specs/crx6` slice 2, ADR crx6 C8): its name and controller table
    /// (except the homing timeout) no longer change, and the mark is set and lifted only on the
    /// connector's host; left out when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fixed: bool,
    /// The controller.
    pub controller: ControllerConfig,
    /// The add-ons driven by hooks (ADR gy9m); left out when none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub addons: Vec<AddonConfig>,
    /// The settings locked at the connector (ADR xw54), by key; left out when none. Written by
    /// `curvyoctl settings lock` and by hand; an app never changes them.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub locks: BTreeMap<SettingKey, LockEntry>,
    /// The input hook that jogs the machine (ADR 2sak), at most one; left out when none. Written
    /// by `curvyoctl hook add`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inputs: Vec<InputConfig>,
}

impl ConnectorMachine {
    /// Checks the rules of this machine alone.
    ///
    /// # Errors
    /// The first field that breaks a rule, without the machine's name in front.
    pub fn validate(&self) -> Result<(), ConfigError> {
        check_text(&self.name, MAX_LABEL).map_err(|r| fault("name", r))?;
        if MachineId::has_id_form(&self.name) {
            return Err(fault("name", "has the form of a machine id".to_owned()));
        }
        self.controller.validate()?;
        crate::addon::check_addons(&self.addons)?;
        crate::input_config::check_inputs(&self.inputs)?;
        check_locks(&self.locks)
    }
}

impl ConfigError {
    /// The key inside its machine (`controller.baud`), without the `machines[<name>].` in front.
    #[must_use]
    pub fn key(&self) -> &str {
        match self.field.rsplit_once("].") {
            Some((head, key)) if head.starts_with("machines[") => key,
            _ => &self.field,
        }
    }
}

impl ConnectorConfig {
    /// Gives the only machine the id `id` when the file says none: it can mean no other.
    pub fn name_sole(&mut self, id: MachineId) {
        if let [only] = self.machines.as_mut_slice() {
            only.id.get_or_insert(id);
        }
    }

    /// The rules of the list: each machine's own, then what must be unique across them. With
    /// several machines a fault names its machine.
    pub(super) fn check_machines(&self) -> Result<(), ConfigError> {
        let several = self.machines.len() > 1;
        let mut taken = BTreeSet::new();
        let (mut ids, mut hooks) = (BTreeSet::new(), BTreeSet::new());
        for machine in &self.machines {
            let name = &machine.name;
            let named = |mut e: ConfigError| {
                if several {
                    e.field = format!("machines[{name}].{}", e.field);
                }
                e
            };
            machine.validate().map_err(named)?;
            if !taken.insert(name.to_lowercase()) {
                return Err(fault("machines", format!("two machines are named {name}")));
            }
            if let Some(id) = machine.id
                && !ids.insert(id)
            {
                return Err(fault("machines", format!("two machines have the id {id}")));
            }
            for input in &machine.inputs {
                if !hooks.insert(input.id.as_str()) {
                    return Err(named(fault(
                        "inputs",
                        format!("two machines have the input {}", input.id),
                    )));
                }
            }
        }
        Ok(())
    }
}
