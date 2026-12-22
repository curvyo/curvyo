//! The setup form's settings as pure data, with the `connector.toml` they make (`specs/0169`, ADR 0107).

use serde::{Deserialize, Serialize};

use crate::config::{
    ConnectorConfig, ControllerConfig, DEFAULT_BAUD, DEFAULT_HOMING_TIMEOUT_S,
    DEFAULT_LINES_PER_SECOND, HOMING_TIMEOUT_S, LogLevel, MAX_BAUD, MAX_LABEL, check_host,
    check_text,
};
use crate::launch::{DEFAULT_LISTEN_PORT, LAUNCH_FORMAT, file_name_for};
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
    /// `grbl-serial` and `grbl-tcp` only (`specs/crx6` criterion 4).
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
            format: LAUNCH_FORMAT,
            name: file_name_for(fresh_name),
            owner: None,
            listen: None,
            require_home: false,
            log_level: LogLevel::Info,
            advertise: true,
            controller: ControllerConfig::Fake {
                lines_per_second: DEFAULT_LINES_PER_SECOND,
                alarm_at_line: None,
            },
            addons: Vec::new(),
            locks: std::collections::BTreeMap::new(),
            inputs: Vec::new(),
            fixed: false,
        });
        if let Some(name) = &self.name {
            config.name.clone_from(name);
        }
        config.require_home = self.require_home;
        config.log_level = self.log_level;
        config.controller = match (&self.network, &self.port, config.controller) {
            (_, _, kept) if !edits_controller(&kept) => kept,
            (Some(machine), _, _) => ControllerConfig::GrblTcp {
                host: machine.host.clone(),
                port: machine.port,
                spindle: self.spindle,
                homing_timeout_s: self.homing_timeout_s,
            },
            (None, Some(port), _) => ControllerConfig::GrblSerial {
                port: port.clone(),
                baud: self.baud,
                spindle: self.spindle,
                homing_timeout_s: self.homing_timeout_s,
            },
            (None, None, kept @ ControllerConfig::Fake { .. }) => kept,
            (None, None, _) => ControllerConfig::Fake {
                lines_per_second: DEFAULT_LINES_PER_SECOND,
                alarm_at_line: None,
            },
        };
        config.with_needed_format()
    }

    /// [`Self::apply_machine`] and the launch keys of this computer's file: `listen` and
    /// `advertise`. Only the file the app writes next to the connector it starts uses this one.
    #[must_use]
    pub fn apply(&self, existing: Option<ConnectorConfig>, fresh_name: &str) -> ConnectorConfig {
        let mut config = self.apply_machine(existing, fresh_name);
        let host = if self.reachable {
            "0.0.0.0"
        } else {
            "127.0.0.1"
        };
        config.listen = Some(format!("{host}:{}", self.listen_port));
        config.advertise = self.advertise;
        config.with_needed_format()
    }

    /// The settings a configuration holds. A file without `listen` listens on every interface
    /// (the connector's default), so it reads as reachable on the default port.
    #[must_use]
    pub fn from_config(config: &ConnectorConfig) -> Self {
        let (reachable, listen_port) = match config.listen_addr() {
            Some(addr) => (!addr.ip().is_loopback(), u32::from(addr.port())),
            None => (true, u32::from(DEFAULT_LISTEN_PORT)),
        };
        let mut settings = Self {
            reachable,
            listen_port,
            require_home: config.require_home,
            log_level: config.log_level,
            advertise: config.advertise,
            ..Self::default()
        };
        match &config.controller {
            ControllerConfig::GrblSerial {
                port,
                baud,
                spindle,
                homing_timeout_s,
            } => {
                settings.port = Some(port.clone());
                settings.baud = *baud;
                settings.spindle = *spindle;
                settings.homing_timeout_s = *homing_timeout_s;
            }
            ControllerConfig::GrblTcp {
                host,
                port,
                spindle,
                homing_timeout_s,
            } => {
                settings.spindle = *spindle;
                settings.network = Some(NetworkMachine {
                    host: host.clone(),
                    port: *port,
                });
                settings.homing_timeout_s = *homing_timeout_s;
            }
            _ => {}
        }
        settings
    }
}

#[cfg(test)]
mod tests;
