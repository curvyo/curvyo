//! The configuration a connector is set up with, validated purely.

mod controller;
mod device;
mod edit;
mod legacy;
mod machines;

use core::net::SocketAddr;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub(crate) use controller::check_host;
pub use controller::{ControllerConfig, FlowControl, network_address, usb_ids};
pub use device::{DeviceKey, device_holder, device_key};
pub use edit::{
    BusyCause, ConfigEdit, ConnectorFields, EditRefused, MachineFields, apply_edits, busy_cause,
    busy_state, match_machines,
};
pub use machines::ConnectorMachine;

use crate::count::count;
use crate::machine_id::MachineId;
use crate::settings_lock::{LockEntry, MAX_LOCK_AT, MAX_LOCK_BY, MAX_LOCKS};
use crate::settings_table::SettingKey;

/// The newest format this build reads and the only one it writes; it reads every format from 1
/// up to it. Formats 1 to 11 hold one machine in the top level (`config/legacy.rs`); 12 since
/// `specs/0177-connector-multi-machine` holds the list `[[machines]]` (ADR r7rs).
pub const CONFIG_FORMAT: u32 = 12;
/// Where Smoothieware keeps its config on the SD card, as its console names it (ADR xc9v,
/// **unverified**: a board may call it `/sd/config.txt`).
pub const DEFAULT_SMOOTHIE_CONFIG: &str = "/sd/config";
/// The longest host name or address of a `grbl-tcp` controller, in bytes (RFC 1035).
pub const MAX_HOST_BYTES: usize = 253;
/// The longest connector name and owner label, in characters (A16).
pub const MAX_LABEL: usize = 64;
/// The longest client name, in characters (A16).
pub const MAX_CLIENT_NAME: usize = 32;
/// The longest serial port path, in bytes.
pub const MAX_PORT_BYTES: usize = 255;
/// The highest baud rate (`specs/0127` G1).
pub const MAX_BAUD: u32 = 4_000_000;
/// The highest pace of the fake controller.
pub const MAX_LINES_PER_SECOND: u32 = 10_000;
/// The baud rate a `grbl-serial` controller without `baud` gets.
pub const DEFAULT_BAUD: u32 = 115_200;
/// The baud rate an `hpgl-serial` controller without `baud` gets (`specs/0159` criterion 93).
pub const DEFAULT_HPGL_BAUD: u32 = 9_600;
/// The pace a fake controller without `lines_per_second` gets.
pub const DEFAULT_LINES_PER_SECOND: u32 = 20;
/// The homing timeout a `grbl-serial` controller without `homing_timeout_s` gets, in seconds
/// (`specs/0142` HC2).
pub const DEFAULT_HOMING_TIMEOUT_S: u32 = 120;
/// The range of `controller.homing_timeout_s` in seconds: 0 is refused, a cap that can never
/// fire is as bad as none (`specs/0142` HC2).
pub const HOMING_TIMEOUT_S: core::ops::RangeInclusive<u32> = 10..=3600;

/// How much of the connector's stdout journal is printed (ADR 0107 decision 8).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    /// Only what went wrong.
    Error,
    /// Also what was refused or is not as expected.
    Warn,
    /// Today's output, byte for byte.
    #[default]
    Info,
    /// Also each connection and the controller's exchange outside a job.
    Debug,
}

impl LogLevel {
    /// Whether a line of level `line` is printed at this level.
    #[must_use]
    pub fn shows(self, line: LogLevel) -> bool {
        line <= self
    }

    #[allow(clippy::trivially_copy_pass_by_ref)] // serde's `skip_serializing_if` passes a reference
    fn is_default(&self) -> bool {
        *self == Self::Info
    }
}

/// What one connector is set up as (ADR 0071 decision 5): the computer's keys and its machines.
#[derive(Debug, Clone, Eq, Serialize, Deserialize)]
#[serde(try_from = "legacy::Shape")]
pub struct ConnectorConfig {
    /// The format read; what is written is always [`CONFIG_FORMAT`], and two configurations
    /// that set up the same are equal whatever this says.
    #[serde(serialize_with = "written_format")]
    pub format: u32,
    /// The connector's name: what `Welcome` carries and `curvyoctl` calls it.
    pub name: String,
    /// The owner label ("Marc's workshop"), shown as "Belongs to".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    /// Where to listen, `addr:port`; counts from the next start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub listen: Option<String>,
    /// How much of the stdout journal is printed; left out at `info`.
    #[serde(default, skip_serializing_if = "LogLevel::is_default")]
    pub log_level: LogLevel,
    /// Announce the connector on the local network (`specs/0173` Frage 535 A); absent means on,
    /// and only `false` is written.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub advertise: bool,
    /// The machines this computer drives, in the order added; empty is configured too.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub machines: Vec<ConnectorMachine>,
}

impl PartialEq for ConnectorConfig {
    fn eq(&self, other: &Self) -> bool {
        let Self {
            format: _,
            name,
            owner,
            listen,
            log_level,
            advertise,
            machines,
        } = self;
        *name == other.name
            && *owner == other.owner
            && *listen == other.listen
            && *log_level == other.log_level
            && *advertise == other.advertise
            && *machines == other.machines
    }
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's `serialize_with` passes a reference
fn written_format<S: serde::Serializer>(_read: &u32, out: S) -> Result<S::Ok, S::Error> {
    out.serialize_u32(CONFIG_FORMAT)
}

fn yes() -> bool {
    true
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's `skip_serializing_if` passes a reference
fn is_true(value: &bool) -> bool {
    *value
}

/// A field of a configuration that breaks a rule; `field` is a dotted path (`controller.baud`).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{field}: {reason}")]
pub struct ConfigError {
    /// The dotted path of the field.
    pub field: String,
    /// The rule, as a fact ("0 is not from 1 to 4,000,000").
    pub reason: String,
}

fn fault(field: &str, reason: String) -> ConfigError {
    ConfigError {
        field: field.to_owned(),
        reason,
    }
}

/// Checks a label or name: 1 to `max` characters, no control character.
///
/// # Errors
/// The broken rule, as a fact.
pub fn check_text(value: &str, max: usize) -> Result<(), String> {
    if value.is_empty() {
        return Err("is empty".to_owned());
    }
    if value.chars().count() > max {
        return Err(format!("has more than {max} characters"));
    }
    if value.chars().any(char::is_control) {
        return Err("has a control character".to_owned());
    }
    Ok(())
}

/// Checks a client name: 1 to [`MAX_CLIENT_NAME`] characters, no control character.
///
/// # Errors
/// The broken rule, as a fact.
pub fn check_client_name(name: &str) -> Result<(), String> {
    check_text(name, MAX_CLIENT_NAME)
}

fn check_range(field: &str, value: u32, low: u32, high: u32) -> Result<(), ConfigError> {
    if (low..=high).contains(&value) {
        Ok(())
    } else {
        Err(fault(
            field,
            format!(
                "{} is not from {} to {}",
                count(value),
                count(low),
                count(high)
            ),
        ))
    }
}

impl ConnectorConfig {
    /// Checks every rule of A16.
    ///
    /// # Errors
    /// The first field that breaks a rule.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.format > CONFIG_FORMAT {
            return Err(fault(
                "format",
                format!(
                    "{} was written by a newer version (this one reads 1 to {CONFIG_FORMAT})",
                    self.format
                ),
            ));
        }
        if self.format == 0 {
            return Err(fault(
                "format",
                format!("0 is not from 1 to {CONFIG_FORMAT}"),
            ));
        }
        check_text(&self.name, MAX_LABEL).map_err(|r| fault("name", r))?;
        if let Some(owner) = &self.owner {
            check_text(owner, MAX_LABEL).map_err(|r| fault("owner", r))?;
        }
        if let Some(listen) = &self.listen
            && listen.parse::<SocketAddr>().is_err()
        {
            return Err(fault(
                "listen",
                format!("{listen} is not an address and port"),
            ));
        }
        self.check_machines()?;
        self.check_devices(str::to_owned)
    }

    /// The one machine of a connector that has exactly one.
    #[must_use]
    pub fn sole_machine(&self) -> Option<&ConnectorMachine> {
        match self.machines.as_slice() {
            [machine] => Some(machine),
            _ => None,
        }
    }

    /// The machine with this id.
    #[must_use]
    pub fn machine(&self, id: MachineId) -> Option<&ConnectorMachine> {
        self.machines.iter().find(|m| m.id == Some(id))
    }

    /// The listen address, when the configuration names a valid one.
    #[must_use]
    pub fn listen_addr(&self) -> Option<SocketAddr> {
        self.listen.as_deref().and_then(|l| l.parse().ok())
    }
}

/// Checks `[locks]`: at most [`MAX_LOCKS`] entries, `by` and `at` plain text when present.
fn check_locks(locks: &BTreeMap<SettingKey, LockEntry>) -> Result<(), ConfigError> {
    if locks.len() > MAX_LOCKS {
        return Err(fault(
            "locks",
            format!(
                "has more than {} entries",
                count(u32::try_from(MAX_LOCKS).unwrap_or(u32::MAX))
            ),
        ));
    }
    for (key, entry) in locks {
        let field = format!("locks.{key}");
        if let Some(by) = &entry.by {
            check_text(by, MAX_LOCK_BY).map_err(|r| fault(&format!("{field}.by"), r))?;
        }
        if let Some(at) = &entry.at {
            check_text(at, MAX_LOCK_AT).map_err(|r| fault(&format!("{field}.at"), r))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
