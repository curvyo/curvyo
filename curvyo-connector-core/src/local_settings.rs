//! The setup form's settings as pure data, with the `connector.toml` they make (`specs/0169`, ADR 0107).

use serde::{Deserialize, Serialize};

use crate::config::{
    CONFIG_FORMAT, ConnectorConfig, ConnectorFields, ConnectorMachine, ControllerConfig,
    DEFAULT_BAUD, DEFAULT_HOMING_TIMEOUT_S, DEFAULT_LINES_PER_SECOND, HOMING_TIMEOUT_S, LogLevel,
    MAX_BAUD, MAX_LABEL, MachineFields, check_host, check_text,
};
use crate::launch::{DEFAULT_LISTEN_PORT, file_name_for};
use crate::setup_form::edits_controller;

/// A setting the form refuses, in the order the form shows them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SettingsIssue {
    /// The connector's name is empty, too long or has a control character (another computer's
    /// connector only: this computer's name stays the machine's).
    Name,
    /// The listen port is not from 1 to 65535.
    ListenPort,
    /// No controller is chosen, or the serial port's path is empty.
    SerialPort,
    /// The network machine's host is empty or not a host name or address.
    NetworkHost,
    /// The network machine's port is not from 1 to 65535.
    NetworkPort,
    /// The baud rate is not from 1 to 4,000,000.
    Baud,
    /// The homing timeout is not from 10 to 3600 seconds.
    HomingTimeout,
}

impl SettingsIssue {
    /// Why Start is greyed (the tooltip's second line).
    #[must_use]
    pub fn start_cause(self) -> &'static str {
        match self {
            Self::Name => "Name is invalid",
            Self::ListenPort => "Listen port is invalid",
            Self::SerialPort => "No controller",
            Self::NetworkHost => "No host",
            Self::NetworkPort => "Port is invalid",
            Self::Baud => "Baud rate is invalid",
            Self::HomingTimeout => "Homing timeout is invalid",
        }
    }

    /// What the field says in place: the allowed range.
    #[must_use]
    pub fn range_text(self) -> &'static str {
        match self {
            Self::Name => "1 to 64 characters",
            Self::ListenPort | Self::NetworkPort => "1 to 65535",
            Self::SerialPort => "Choose a controller",
            Self::NetworkHost => "Enter a host name or IP address",
            Self::Baud => "1 to 4,000,000",
            Self::HomingTimeout => "10 to 3600 seconds",
        }
    }
}

/// A GRBL machine on the network, the `grbl-tcp` controller (`specs/0173` slice 1b).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NetworkMachine {
    /// The machine's host name or address.
    pub host: String,
    /// Its TCP port; a number wide enough to carry a refused value to the check.
    pub port: u32,
}

fn yes() -> bool {
    true
}

/// What the form holds and the app writes: the keys it owns in `connector.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[allow(clippy::struct_excessive_bools)] // one flag per row of the form
pub struct LocalSettings {
    /// The connector's name; `None` keeps the file's name, or the profile's for a fresh file. Only
    /// the form of a connector on another computer sets it.
    #[serde(default)]
    pub name: Option<String>,
    /// The machine drives a spindle (a Mill), not a laser: `spindle = true`, written for
    /// `grbl-serial`, `grbl-tcp` and the fake controller (`specs/crx6` criterion 4).
    #[serde(default)]
    pub spindle: bool,
    /// The serial port path; `None` with no `network` is the fake controller.
    pub port: Option<String>,
    /// A network machine; it wins over `port`.
    #[serde(default)]
    pub network: Option<NetworkMachine>,
    /// Announce the connector on the local network; only `false` is written (`specs/0173`).
    #[serde(default = "yes")]
    pub advertise: bool,
    /// The baud rate of a serial port.
    pub baud: u32,
    /// The port to listen on; a number wide enough to carry a refused value to the check.
    pub listen_port: u32,
    /// Listen on every network interface, not on this computer only.
    pub reachable: bool,
    /// Refuse a job's Start until the machine has been homed.
    pub require_home: bool,
    /// How much the connector prints.
    pub log_level: LogLevel,
    /// Seconds a homing cycle may take, serial port only.
    pub homing_timeout_s: u32,
}

impl Default for LocalSettings {
    fn default() -> Self {
        Self {
            name: None,
            spindle: false,
            port: None,
            network: None,
            advertise: true,
            baud: DEFAULT_BAUD,
            listen_port: u32::from(DEFAULT_LISTEN_PORT),
            reachable: false,
            require_home: false,
            log_level: LogLevel::Info,
            homing_timeout_s: DEFAULT_HOMING_TIMEOUT_S,
        }
    }
}

impl LocalSettings {
    /// The first setting the connector would refuse, `None` when all are fine.
    #[must_use]
    pub fn issue(&self) -> Option<SettingsIssue> {
        if let Some(name) = &self.name
            && check_text(name, MAX_LABEL).is_err()
        {
            return Some(SettingsIssue::Name);
        }
        if !(1..=65_535).contains(&self.listen_port) {
            return Some(SettingsIssue::ListenPort);
        }
        if let Some(machine) = &self.network {
            if check_host(&machine.host).is_err() {
                return Some(SettingsIssue::NetworkHost);
            }
            if !(1..=65_535).contains(&machine.port) {
                return Some(SettingsIssue::NetworkPort);
            }
            return (!HOMING_TIMEOUT_S.contains(&self.homing_timeout_s))
                .then_some(SettingsIssue::HomingTimeout);
        }
        let Some(port) = &self.port else {
            return None;
        };
        if port.is_empty() {
            return Some(SettingsIssue::SerialPort);
        }
        if !(1..=MAX_BAUD).contains(&self.baud) {
            return Some(SettingsIssue::Baud);
        }
        if !HOMING_TIMEOUT_S.contains(&self.homing_timeout_s) {
            return Some(SettingsIssue::HomingTimeout);
        }
        None
    }

    /// The configuration these settings make for the machine: the name (when set), the
    /// controller with its Laser or Mill flag, the homing timeout, Require Home and the log level
    /// replaced; `listen`, `advertise`, `owner`, the locks, add-ons and inputs kept from
    /// `existing`. A controller of another family (HPGL, GP-GL, Smoothieware, Duet, `LinuxCNC`) is
    /// kept whatever the settings name, and so is a fake controller's pace and alarm line. `fresh_name` names a configuration that did not exist. The carrier of
    /// another computer's connector uses this one, so it never rewrites where the connector listens.
    #[must_use]
    pub fn apply_machine(
        &self,
        existing: Option<ConnectorConfig>,
        fresh_name: &str,
    ) -> ConnectorConfig {
        let mut config = existing.unwrap_or_else(|| ConnectorConfig {
            format: CONFIG_FORMAT,
            name: file_name_for(fresh_name),
            owner: None,
            listen: None,
            log_level: LogLevel::Info,
            advertise: true,
            machines: Vec::new(),
        });
        if let Some(name) = &self.name {
            config.name.clone_from(name);
        }
        config.log_level = self.log_level;
        if let Some(machine) = config.machines.first_mut() {
            machine.require_home = self.require_home;
            machine.controller = self.controller_for(&machine.controller);
        } else {
            let first = self.new_machine(&file_name_for(fresh_name));
            config.machines.push(first);
        }
        config
    }

    /// A new machine called `name` with the rows of these settings that belong to one.
    #[must_use]
    pub fn new_machine(&self, name: &str) -> ConnectorMachine {
        ConnectorMachine {
            id: None,
            name: name.to_owned(),
            require_home: self.require_home,
            fixed: false,
            controller: self.controller_for(&ControllerConfig::Fake {
                lines_per_second: DEFAULT_LINES_PER_SECOND,
                alarm_at_line: None,
                spindle: false,
            }),
            addons: Vec::new(),
            locks: std::collections::BTreeMap::new(),
            inputs: Vec::new(),
        }
    }

    /// The connector's rows of these settings; those of the machine are the defaults, which no
    /// rule refuses. For a profile that has no machine there.
    #[must_use]
    pub fn connector_part(&self) -> Self {
        Self {
            name: self.name.clone(),
            advertise: self.advertise,
            listen_port: self.listen_port,
            reachable: self.reachable,
            log_level: self.log_level,
            ..Self::default()
        }
    }

    /// The controller these settings make of `kept`: a kind the form does not edit stays.
    fn controller_for(&self, kept: &ControllerConfig) -> ControllerConfig {
        match (&self.network, &self.port) {
            _ if !edits_controller(kept) => kept.clone(),
            (Some(machine), _) => ControllerConfig::GrblTcp {
                host: machine.host.clone(),
                port: machine.port,
                spindle: self.spindle,
                homing_timeout_s: self.homing_timeout_s,
            },
            (None, Some(port)) => ControllerConfig::GrblSerial {
                port: port.clone(),
                baud: self.baud,
                spindle: self.spindle,
                homing_timeout_s: self.homing_timeout_s,
            },
            (None, None) => {
                let (lines_per_second, alarm_at_line) = match kept {
                    ControllerConfig::Fake {
                        lines_per_second,
                        alarm_at_line,
                        ..
                    } => (*lines_per_second, *alarm_at_line),
                    _ => (DEFAULT_LINES_PER_SECOND, None),
                };
                ControllerConfig::Fake {
                    lines_per_second,
                    alarm_at_line,
                    spindle: self.spindle,
                }
            }
        }
    }

    /// [`Self::apply_machine`] and the launch keys of this computer's file: `listen` and
    /// `advertise`. Only the file the app writes next to the connector it starts uses this one.
    #[must_use]
    pub fn apply(&self, existing: Option<ConnectorConfig>, fresh_name: &str) -> ConnectorConfig {
        let mut config = self.apply_machine(existing, fresh_name);
        config.listen = Some(self.listen());
        config.advertise = self.advertise;
        config
    }

    /// The `listen` key of the rows Listen port and Reachable.
    fn listen(&self) -> String {
        let host = if self.reachable {
            "0.0.0.0"
        } else {
            "127.0.0.1"
        };
        format!("{host}:{}", self.listen_port)
    }

    /// The connector's keys `from` with the rows that differ from the `shown` ones.
    pub(crate) fn connector_fields(&self, shown: &Self, from: &ConnectorFields) -> ConnectorFields {
        let moved = (self.listen_port, self.reachable) != (shown.listen_port, shown.reachable);
        ConnectorFields {
            name: self.name.clone().unwrap_or_else(|| from.name.clone()),
            log_level: self.log_level,
            listen: if moved {
                Some(self.listen())
            } else {
                from.listen.clone()
            },
            advertise: self.advertise,
        }
    }

    /// The machine's keys `from` with the rows that differ from the `shown` ones.
    pub(crate) fn machine_fields(&self, shown: &Self, from: &MachineFields) -> MachineFields {
        let wanted = self.controller_for(&from.controller);
        MachineFields {
            controller: if wanted == shown.controller_for(&from.controller) {
                from.controller.clone()
            } else {
                wanted
            },
            require_home: self.require_home,
        }
    }

    /// The settings a configuration holds. A file without `listen` listens on every interface
    /// (the connector's default), so it reads as reachable on the default port.
    #[must_use]
    pub fn from_config(config: &ConnectorConfig) -> Self {
        Self::of_machine(config, config.machines.first())
    }

    /// [`Self::from_config`] with the rows of `machine` of it; without one they are the defaults.
    #[must_use]
    pub fn of_machine(config: &ConnectorConfig, machine: Option<&ConnectorMachine>) -> Self {
        let fields = machine.map(MachineFields::of);
        Self::of_fields(&ConnectorFields::of(config), fields.as_ref())
    }

    /// The rows for a connector's keys and those of one of its machines; the name is the caller's
    /// to show.
    pub(crate) fn of_fields(connector: &ConnectorFields, machine: Option<&MachineFields>) -> Self {
        let listen = connector.listen.as_deref();
        let listen = listen.and_then(|l| l.parse::<core::net::SocketAddr>().ok());
        let (reachable, listen_port) = match listen {
            Some(addr) => (!addr.ip().is_loopback(), u32::from(addr.port())),
            None => (true, u32::from(DEFAULT_LISTEN_PORT)),
        };
        let mut settings = Self {
            reachable,
            listen_port,
            require_home: machine.is_some_and(|m| m.require_home),
            log_level: connector.log_level,
            advertise: connector.advertise,
            ..Self::default()
        };
        match machine.map(|m| &m.controller) {
            Some(ControllerConfig::GrblSerial {
                port,
                baud,
                spindle,
                homing_timeout_s,
            }) => {
                settings.port = Some(port.clone());
                settings.baud = *baud;
                settings.spindle = *spindle;
                settings.homing_timeout_s = *homing_timeout_s;
            }
            Some(ControllerConfig::GrblTcp {
                host,
                port,
                spindle,
                homing_timeout_s,
            }) => {
                settings.spindle = *spindle;
                settings.network = Some(NetworkMachine {
                    host: host.clone(),
                    port: *port,
                });
                settings.homing_timeout_s = *homing_timeout_s;
            }
            Some(ControllerConfig::Fake { spindle, .. }) => settings.spindle = *spindle,
            _ => {}
        }
        settings
    }
}

#[cfg(test)]
mod tests;
