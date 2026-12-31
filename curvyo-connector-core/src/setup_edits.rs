//! The edits a setup form sends: what it read, against what it holds now (`specs/0177` MM17).

use serde::{Deserialize, Serialize};

use crate::config::{ConfigEdit, ConnectorConfig, ConnectorFields, MachineFields};
use crate::local_settings::LocalSettings;
use crate::machine_id::MachineId;

/// What a form read of a connector and of the machine it is for. The form hands it back with its
/// Apply, so a change somebody else made in between is seen (criterion 50).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetupRead {
    /// The connector's keys.
    pub connector: ConnectorFields,
    /// The machine the form is for; none on a connector where it has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<MachineRead>,
}

/// What a form read of its machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MachineRead {
    /// Its id.
    pub id: MachineId,
    /// Its keys.
    pub fields: MachineFields,
}

impl SetupRead {
    /// What `config` holds for a form about the machine `id`.
    #[must_use]
    pub fn of(config: &ConnectorConfig, id: Option<MachineId>) -> Self {
        let machine = id.and_then(|id| {
            let fields = MachineFields::of(config.machine(id)?);
            Some(MachineRead { id, fields })
        });
        Self {
            connector: ConnectorFields::of(config),
            machine,
        }
    }

    /// The rows the form shows for it.
    #[must_use]
    pub fn settings(&self) -> LocalSettings {
        let fields = self.machine.as_ref().map(|m| &m.fields);
        LocalSettings::of_fields(&self.connector, fields)
    }

    /// The edits that bring what was read to `wanted`: one for the connector's keys, one for the
    /// machine's, each only when a row of it differs from the row that was read. A key without a
    /// touched row keeps its value to the letter: a file without `listen` gets none.
    #[must_use]
    pub fn edits(&self, wanted: &LocalSettings) -> Vec<ConfigEdit> {
        let shown = self.settings();
        let mut edits = Vec::new();
        let from = &self.connector;
        let to = wanted.connector_fields(&shown, from);
        if to != *from {
            let from = from.clone();
            edits.push(ConfigEdit::Connector { from, to });
        }
        if let Some(MachineRead { id, fields }) = &self.machine {
            let to = wanted.machine_fields(&shown, fields);
            if to != *fields {
                let (id, from) = (*id, fields.clone());
                edits.push(ConfigEdit::Set { id, from, to });
            }
        }
        edits
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ControllerConfig, LogLevel};

    fn config(listen: Option<&str>) -> ConnectorConfig {
        let settings = LocalSettings {
            port: Some("/dev/ttyUSB0".into()),
            ..LocalSettings::default()
        };
        let mut config = settings.apply(None, "Shop");
        config.listen = listen.map(str::to_owned);
        let second = config.machines[0].clone();
        config.machines.push(second);
        "Router".clone_into(&mut config.machines[1].name);
        for (machine, digit) in config.machines.iter_mut().zip(["1", "2"]) {
            machine.id = format!("0b9a4c1e-8f4d-4e1b-9c55-2f6d7a3b1c0{digit}")
                .parse()
                .ok();
        }
        config
    }

    #[test]
    fn c50_only_the_part_with_a_touched_row_is_edited_and_only_that_row() {
        let config = config(None);
        let id = config.machines[1].id;
        let read = SetupRead::of(&config, id);
        let shown = read.settings();
        assert_eq!(read.edits(&shown), [], "nothing touched");

        let level = LocalSettings {
            log_level: LogLevel::Debug,
            ..shown.clone()
        };
        let [ConfigEdit::Connector { from, to }] = &read.edits(&level)[..] else {
            panic!("the connector's part only");
        };
        assert_eq!(*from, read.connector);
        let want = ConnectorFields {
            log_level: LogLevel::Debug,
            ..read.connector.clone()
        };
        assert_eq!(*to, want, "no `listen` is written");

        let baud = LocalSettings {
            baud: 9_600,
            ..shown
        };
        let [ConfigEdit::Set { id: of, to, .. }] = &read.edits(&baud)[..] else {
            panic!("the machine's part only");
        };
        assert_eq!(Some(*of), id);
        assert!(matches!(
            to.controller,
            ControllerConfig::GrblSerial { baud: 9_600, .. }
        ));
    }

    #[test]
    fn c59_a_changed_listen_row_writes_the_address() {
        // The address of one network card reads as reachable and stays until its row is touched.
        let config = config(Some("192.168.1.5:7447"));
        let read = SetupRead::of(&config, None);
        let shown = read.settings();
        assert!(shown.reachable);
        assert_eq!(read.edits(&shown), []);
        let port = LocalSettings {
            listen_port: 7450,
            reachable: false,
            ..shown
        };
        let [ConfigEdit::Connector { to, .. }] = &read.edits(&port)[..] else {
            panic!("the connector's part only");
        };
        assert_eq!(to.listen.as_deref(), Some("127.0.0.1:7450"));
    }
}
