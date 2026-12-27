//! The connector's configuration (`connector.toml`, `ApplyConfig`) and its validation, pure.

use core::net::SocketAddr;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::count::count;
use crate::settings_lock::{LockEntry, MAX_LOCK_AT, MAX_LOCK_BY, MAX_LOCKS};
use crate::settings_table::SettingKey;

/// The newest format this build reads and the newest it ever writes; it reads every format from 1
/// up to it. 2 since `specs/0159` slice 9 (the kinds `hpgl-serial` and `gpgl-usb`,
/// `flow_control`; adrs PL30), 3 since `specs/0173` (the kind `grbl-tcp`, the key `advertise`), 4
/// since `specs/qg91-machine-heads` slice 4 (`[[addons]]`, ADR gy9m R1), 5 since `specs/3q0n` slice 2
/// (`[locks]`, ADR xw54), 6 since `specs/3q0n` slice 4c (a point lock key, ADR sznq), 7 since
/// `specs/3q0n` slice 6 (`[[inputs]]`, ADR 2sak), 8 since `specs/3q0n` slice 10a (the kind
/// `linuxcnc-rsh`, an `ini:` lock key, ADR rgmg), 9 since `specs/3q0n` slices 10b and 10c (the
/// kinds `smoothie-serial`, `smoothie-tcp` and `duet-http`, a `smoothie:` or `duet:` lock key,
/// ADR xc9v), 10 since `specs/crx6` slice 2 (`fixed = true`, ADR crx6 C8; only a file that carries it), 11 since `specs/bkdk` slice 2 (an add-on of kind
/// `switch`, S2-C13).
/// A writer sets a file's format with [`ConnectorConfig::with_needed_format`], not to this.
pub const CONFIG_FORMAT: u32 = 11;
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

/// What one connector is set up as (ADR 0071 decision 5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConnectorConfig {
    /// Always [`CONFIG_FORMAT`].
    pub format: u32,
    /// The connector's name: what `Welcome` carries and `curvyoctl` calls it.
    pub name: String,
    /// The owner label ("Marc's workshop"), shown as "Belongs to".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    /// Where to listen, `addr:port`; counts from the next start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub listen: Option<String>,
    /// A job's `Start` and a restart from a line are refused until the controller has been
    /// homed since the connector identified it (ADR 0107 decision 7); left out when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub require_home: bool,
    /// How much of the stdout journal is printed; left out at `info`.
    #[serde(default, skip_serializing_if = "LogLevel::is_default")]
    pub log_level: LogLevel,
    /// Announce the connector on the local network (`specs/0173` Frage 535 A); absent means on,
    /// and only `false` is written.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub advertise: bool,
    /// The machine is fixed (`specs/crx6` slice 2, ADR crx6 C8): its name and controller table
    /// (except the homing timeout) no longer change, and the mark is set and lifted only on the
    /// connector's host; left out when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fixed: bool,
    /// The controller.
    pub controller: ControllerConfig,
    /// The add-ons driven by hooks (ADR gy9m); left out when none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub addons: Vec<crate::addon::AddonConfig>,
    /// The settings locked at the connector (ADR xw54), by key; left out when none. Written by
    /// `curvyoctl settings lock` and by hand; an app never changes them.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub locks: BTreeMap<SettingKey, LockEntry>,
    /// The input hook that jogs the machine (ADR 2sak), at most one; left out when none. Written
    /// by `curvyoctl hook add`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inputs: Vec<crate::input_config::InputConfig>,
}

fn yes() -> bool {
    true
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's `skip_serializing_if` passes a reference
fn is_true(value: &bool) -> bool {
    *value
}

/// The controller of a configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ControllerConfig {
    /// GRBL on a serial port.
    GrblSerial {
        /// The port path.
        port: String,
        /// Its baud rate.
        #[serde(default = "default_baud")]
        baud: u32,
        /// The machine drives a spindle (a CNC router): laser mode off is expected and jobs of
        /// spindle mode are taken (`specs/0161` criterion 101, the `--spindle` flag); left out
        /// when false.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        spindle: bool,
        /// Seconds the controller may take to answer a homing cycle before it counts as lost;
        /// left out at [`DEFAULT_HOMING_TIMEOUT_S`].
        #[serde(
            default = "default_homing_timeout",
            skip_serializing_if = "is_default_homing_timeout"
        )]
        homing_timeout_s: u32,
    },
    /// GRBL on a TCP socket, a raw line stream to `host:port` (`specs/0173` slice 1).
    GrblTcp {
        /// The machine's host name or address.
        host: String,
        /// Its TCP port; a number wide enough to carry a refused value to the check.
        port: u32,
        /// As for `grbl-serial`.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        spindle: bool,
        /// As for `grbl-serial`.
        #[serde(
            default = "default_homing_timeout",
            skip_serializing_if = "is_default_homing_timeout"
        )]
        homing_timeout_s: u32,
    },
    /// An HPGL cutter on a serial port (`specs/0159` criterion 93).
    HpglSerial {
        /// The port path.
        port: String,
        /// Its baud rate.
        #[serde(default = "default_hpgl_baud")]
        baud: u32,
        /// How the cutter holds the stream.
        #[serde(default)]
        flow_control: FlowControl,
    },
    /// A GP-GL cutter (Silhouette, Graphtec) on USB (`specs/0159` criterion 93).
    GpglUsb {
        /// The device as `vendor:product` in hex (`0b4d:1137`); absent: the first known one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        device: Option<String>,
    },
    /// `LinuxCNC` over `linuxcncrsh` (ADR rgmg): its settings are the INI file `ini` on this host,
    /// Stop is the only motion message it takes.
    LinuxcncRsh {
        /// The host `linuxcncrsh` listens on; the loopback address when left out.
        #[serde(
            default = "default_rsh_host",
            skip_serializing_if = "is_default_rsh_host"
        )]
        host: String,
        /// Its TCP port.
        port: u32,
        /// The machine's INI file on the connector's host; without it the settings stay unread.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ini: Option<String>,
    },
    /// Smoothieware on a serial port (ADR xc9v): its settings are its `config` file, read with
    /// `cat` and written per key with `config-set`; Stop is the only motion message it takes.
    SmoothieSerial {
        /// The port path.
        port: String,
        /// Its baud rate.
        #[serde(default = "default_baud")]
        baud: u32,
        /// The config file as the board's console names it.
        #[serde(
            default = "default_smoothie_config",
            skip_serializing_if = "is_default_smoothie_config"
        )]
        config_file: String,
    },
    /// Smoothieware on a TCP socket, its console over the network (ADR xc9v).
    SmoothieTcp {
        /// The board's host name or address.
        host: String,
        /// Its TCP port.
        port: u32,
        /// The config file as the board's console names it.
        #[serde(
            default = "default_smoothie_config",
            skip_serializing_if = "is_default_smoothie_config"
        )]
        config_file: String,
    },
    /// A Duet (ADR xc9v): its settings are the `config.g` file `config_g` on this host (the
    /// virtual SD of an SBC, or a mounted card); Stop is the only motion message it takes. The
    /// board's own HTTP file interface is not used by Curvyo yet.
    DuetHttp {
        /// The Duet's host name or address.
        host: String,
        /// Its TCP port.
        #[serde(default = "default_duet_port")]
        port: u32,
        /// The machine's `config.g` on the connector's host; without it the settings stay unread.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        config_g: Option<String>,
    },
    /// The fake controller: nothing moves.
    Fake {
        /// Its pace.
        #[serde(default = "default_pace")]
        lines_per_second: u32,
        /// The line at which it raises an alarm.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        alarm_at_line: Option<u32>,
    },
}

/// How a serial cutter holds the stream (`specs/0159` criterion 93).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FlowControl {
    /// The cutter sends XOFF (0x13) and XON (0x11).
    #[default]
    XonXoff,
    /// The cutter holds CTS low; the operating system waits.
    RtsCts,
}

impl FlowControl {
    /// Its name in `connector.toml`.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::XonXoff => "xon-xoff",
            Self::RtsCts => "rts-cts",
        }
    }
}

/// The USB vendor and product id of `device` (`0b4d:1137`), or `None` when it is not two
/// four-digit hex numbers.
#[must_use]
pub fn usb_ids(device: &str) -> Option<(u16, u16)> {
    let (vendor, product) = device.split_once(':')?;
    let hex = |part: &str| {
        (part.len() == 4)
            .then(|| u16::from_str_radix(part, 16).ok())
            .flatten()
    };
    Some((hex(vendor)?, hex(product)?))
}

/// `host:port`, an IPv6 literal in brackets: how a network machine is named in words.
#[must_use]
pub fn network_address(host: &str, port: u32) -> String {
    if host.contains(':') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    }
}

fn default_smoothie_config() -> String {
    DEFAULT_SMOOTHIE_CONFIG.to_owned()
}

#[allow(clippy::ptr_arg)] // serde's `skip_serializing_if` passes a reference to the field
fn is_default_smoothie_config(path: &String) -> bool {
    path == DEFAULT_SMOOTHIE_CONFIG
}

fn default_duet_port() -> u32 {
    80
}

fn default_rsh_host() -> String {
    "127.0.0.1".to_owned()
}

#[allow(clippy::ptr_arg)] // serde's `skip_serializing_if` passes a reference to the field
fn is_default_rsh_host(host: &String) -> bool {
    host == "127.0.0.1"
}

fn default_baud() -> u32 {
    DEFAULT_BAUD
}

fn default_hpgl_baud() -> u32 {
    DEFAULT_HPGL_BAUD
}

fn default_homing_timeout() -> u32 {
    DEFAULT_HOMING_TIMEOUT_S
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's `skip_serializing_if` passes a reference
fn is_default_homing_timeout(seconds: &u32) -> bool {
    *seconds == DEFAULT_HOMING_TIMEOUT_S
}

fn default_pace() -> u32 {
    DEFAULT_LINES_PER_SECOND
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
        self.controller.validate()?;
        crate::addon::check_addons(&self.addons)?;
        crate::input_config::check_inputs(&self.inputs)?;
        check_locks(&self.locks)
    }

    /// The lowest format that holds every key and kind this configuration uses (`specs/0173`
    /// adrs NT4): 11 for an add-on of kind `switch`, 10 for `fixed`, 7 for `[[inputs]]`, 5 for `[locks]`, 4 for `[[addons]]`, 3 for `grbl-tcp` or `advertise = false`, 2 for the cutter kinds, else 1. An older connector refuses a newer key anyway; the format makes its
    /// refusal read "written by a newer version".
    #[must_use]
    pub fn needed_format(&self) -> u32 {
        let by_controller = match self.controller {
            ControllerConfig::GrblTcp { .. } => 3,
            ControllerConfig::LinuxcncRsh { .. } => 8,
            ControllerConfig::SmoothieSerial { .. }
            | ControllerConfig::SmoothieTcp { .. }
            | ControllerConfig::DuetHttp { .. } => 9,
            ControllerConfig::HpglSerial { .. } | ControllerConfig::GpglUsb { .. } => 2,
            _ => 1,
        };
        let by_keys = if self.advertise { 1 } else { 3 };
        let by_addons = if crate::addon::has_switch(&self.addons) {
            11
        } else if self.addons.is_empty() {
            1
        } else {
            4
        };
        let by_locks = if self.locks.keys().any(|k| {
            matches!(
                k.kind(),
                crate::settings_source::KeyKind::Smoothie(_)
                    | crate::settings_source::KeyKind::Duet { .. }
            )
        }) {
            9
        } else if self
            .locks
            .keys()
            .any(|k| matches!(k.kind(), crate::settings_source::KeyKind::Ini { .. }))
        {
            8
        } else if self.locks.keys().any(SettingKey::is_point) {
            6
        } else if self.locks.is_empty() {
            1
        } else {
            5
        };
        let by_inputs = if self.inputs.is_empty() { 1 } else { 7 };
        let by_fixed = if self.fixed { 10 } else { 1 };
        by_controller
            .max(by_fixed)
            .max(by_keys)
            .max(by_addons)
            .max(by_locks)
            .max(by_inputs)
    }

    /// This configuration with its `format` raised to [`Self::needed_format`], never lowered:
    /// every writer of `connector.toml` applies it.
    #[must_use]
    pub fn with_needed_format(mut self) -> Self {
        self.format = self.format.max(self.needed_format());
        self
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

fn check_port(port: &str) -> Result<(), ConfigError> {
    if port.is_empty() {
        return Err(fault("controller.port", "is empty".to_owned()));
    }
    if port.len() > MAX_PORT_BYTES {
        return Err(fault(
            "controller.port",
            format!("has more than {MAX_PORT_BYTES} bytes"),
        ));
    }
    if port.chars().any(char::is_control) {
        return Err(fault(
            "controller.port",
            "has a control character".to_owned(),
        ));
    }
    Ok(())
}

/// Checks the INI path of a `linuxcnc-rsh` controller: absolute, no `..` part, no control
/// character, at most [`MAX_PORT_BYTES`] bytes (ADR rgmg decision 5: the one file the connector
/// may replace is the one configured here).
pub(crate) fn check_ini_path(path: &str) -> Result<(), ConfigError> {
    let field = "controller.ini";
    if path.len() > MAX_PORT_BYTES {
        return Err(fault(
            field,
            format!("has more than {MAX_PORT_BYTES} bytes"),
        ));
    }
    if path.chars().any(char::is_control) {
        return Err(fault(field, "has a control character".to_owned()));
    }
    if !path.starts_with('/') && !is_windows_absolute(path) {
        return Err(fault(field, "is not an absolute path".to_owned()));
    }
    if path.split(['/', '\\']).any(|part| part == "..") {
        return Err(fault(field, "has a .. part".to_owned()));
    }
    if path.ends_with(['/', '\\']) {
        return Err(fault(field, "names a folder, not a file".to_owned()));
    }
    Ok(())
}

fn is_windows_absolute(path: &str) -> bool {
    let b = path.as_bytes();
    b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')
}

/// Checks the config file name of a Smoothieware controller: it is sent in a `cat` line, so
/// only an absolute path of letters, digits, `_`, `.`, `-` and `/` of at most 96 bytes, with no
/// `..` part, is taken.
pub(crate) fn check_smoothie_file(path: &str) -> Result<(), ConfigError> {
    let field = "controller.config_file";
    let ok = path.starts_with('/')
        && path.len() <= 96
        && !path.ends_with('/')
        && path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-' | b'/'))
        && !path.split('/').any(|part| part == "..");
    if ok {
        Ok(())
    } else {
        Err(fault(
            field,
            "is not an absolute path of letters, digits, _ . - and /".to_owned(),
        ))
    }
}

/// Checks the host of a `grbl-tcp` controller: 1 to [`MAX_HOST_BYTES`] bytes, no whitespace or
/// control character, no `:port` suffix; a bare IPv6 literal is allowed, a zone id is not.
pub(crate) fn check_host(host: &str) -> Result<(), ConfigError> {
    let field = "controller.host";
    if host.is_empty() {
        return Err(fault(field, "is empty".to_owned()));
    }
    if host.len() > MAX_HOST_BYTES {
        return Err(fault(
            field,
            format!("has more than {MAX_HOST_BYTES} bytes"),
        ));
    }
    if host.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(fault(
            field,
            "has a space or a control character".to_owned(),
        ));
    }
    if host.contains('%') {
        return Err(fault(field, "has a zone id".to_owned()));
    }
    let bare_ipv6 = host.parse::<core::net::Ipv6Addr>().is_ok();
    if host.contains(':') && !bare_ipv6 {
        return Err(fault(
            field,
            "is not a host name or address (the port is its own key)".to_owned(),
        ));
    }
    Ok(())
}

impl ControllerConfig {
    /// Every kind, as the `kind` key spells it (`connector.toml`, ADR 0071).
    pub const KINDS: [&'static str; 9] = [
        "grbl-serial",
        "grbl-tcp",
        "hpgl-serial",
        "gpgl-usb",
        "fake",
        "linuxcnc-rsh",
        "smoothie-serial",
        "smoothie-tcp",
        "duet-http",
    ];

    /// This configuration's kind, as the `kind` key spells it: an exhaustive match, so a new
    /// variant must name its place in [`Self::KINDS`].
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        let at = match self {
            Self::GrblSerial { .. } => 0,
            Self::GrblTcp { .. } => 1,
            Self::HpglSerial { .. } => 2,
            Self::GpglUsb { .. } => 3,
            Self::Fake { .. } => 4,
            Self::LinuxcncRsh { .. } => 5,
            Self::SmoothieSerial { .. } => 6,
            Self::SmoothieTcp { .. } => 7,
            Self::DuetHttp { .. } => 8,
        };
        Self::KINDS[at]
    }

    fn validate(&self) -> Result<(), ConfigError> {
        match self {
            Self::GrblTcp {
                host,
                port,
                homing_timeout_s,
                ..
            } => {
                check_host(host)?;
                check_range("controller.port", *port, 1, 65_535)?;
                check_range(
                    "controller.homing_timeout_s",
                    *homing_timeout_s,
                    *HOMING_TIMEOUT_S.start(),
                    *HOMING_TIMEOUT_S.end(),
                )
            }
            Self::GrblSerial {
                port,
                baud,
                homing_timeout_s,
                ..
            } => {
                check_port(port)?;
                check_range("controller.baud", *baud, 1, MAX_BAUD)?;
                check_range(
                    "controller.homing_timeout_s",
                    *homing_timeout_s,
                    *HOMING_TIMEOUT_S.start(),
                    *HOMING_TIMEOUT_S.end(),
                )
            }
            Self::HpglSerial { port, baud, .. } => {
                check_port(port)?;
                check_range("controller.baud", *baud, 1, MAX_BAUD)
            }
            Self::LinuxcncRsh { host, port, ini } => {
                check_host(host)?;
                check_range("controller.port", *port, 1, 65_535)?;
                ini.as_deref().map_or(Ok(()), check_ini_path)
            }
            Self::SmoothieSerial {
                port,
                baud,
                config_file,
            } => {
                check_port(port)?;
                check_range("controller.baud", *baud, 1, MAX_BAUD)?;
                check_smoothie_file(config_file)
            }
            Self::SmoothieTcp {
                host,
                port,
                config_file,
            } => {
                check_host(host)?;
                check_range("controller.port", *port, 1, 65_535)?;
                check_smoothie_file(config_file)
            }
            Self::DuetHttp {
                host,
                port,
                config_g,
            } => {
                check_host(host)?;
                check_range("controller.port", *port, 1, 65_535)?;
                config_g.as_deref().map_or(Ok(()), check_ini_path)
            }
            Self::GpglUsb { device } => match device {
                Some(device) if usb_ids(device).is_none() => Err(fault(
                    "controller.device",
                    format!("{device} is not vendor:product in hex (0b4d:1137)"),
                )),
                _ => Ok(()),
            },
            Self::Fake {
                lines_per_second,
                alarm_at_line,
            } => {
                check_range(
                    "controller.lines_per_second",
                    *lines_per_second,
                    1,
                    MAX_LINES_PER_SECOND,
                )?;
                match alarm_at_line {
                    Some(0) => Err(fault(
                        "controller.alarm_at_line",
                        "0 is not at least 1".to_owned(),
                    )),
                    _ => Ok(()),
                }
            }
        }
    }

    /// The controller in words: "GRBL on /dev/ttyUSB0, 115200 baud" or "Fake controller:
    /// nothing moves" (UX notes 4.3).
    #[must_use]
    pub fn describe(&self) -> String {
        match self {
            Self::GrblSerial {
                port,
                baud,
                spindle: false,
                ..
            } => format!("GRBL on {port}, {baud} baud"),
            Self::GrblSerial { port, baud, .. } => {
                format!("GRBL on {port}, {baud} baud, spindle (CNC)")
            }
            Self::GrblTcp {
                host,
                port,
                spindle: false,
                ..
            } => format!("GRBL on {}", network_address(host, *port)),
            Self::GrblTcp { host, port, .. } => {
                format!("GRBL on {}, spindle (CNC)", network_address(host, *port))
            }
            Self::HpglSerial {
                port,
                baud,
                flow_control,
            } => format!("HPGL cutter on {port}, {baud} baud, {}", flow_control.key()),
            Self::GpglUsb { device: Some(d) } => format!("GP-GL cutter on USB {d}"),
            Self::GpglUsb { device: None } => "GP-GL cutter on USB".to_owned(),
            Self::LinuxcncRsh { host, port, .. } => {
                format!("LinuxCNC on {}", network_address(host, *port))
            }
            Self::SmoothieSerial { port, baud, .. } => {
                format!("Smoothieware on {port}, {baud} baud")
            }
            Self::SmoothieTcp { host, port, .. } => {
                format!("Smoothieware on {}", network_address(host, *port))
            }
            Self::DuetHttp { host, port, .. } => {
                format!("Duet on {}", network_address(host, *port))
            }
            Self::Fake { .. } => "Fake controller: nothing moves".to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake() -> ConnectorConfig {
        ConnectorConfig {
            format: 1,
            name: "workshop-laser".to_owned(),
            owner: Some("Marc".to_owned()),
            listen: None,
            require_home: false,
            log_level: LogLevel::Info,
            advertise: true,
            controller: ControllerConfig::Fake {
                lines_per_second: 20,
                alarm_at_line: None,
            },
            addons: Vec::new(),
            locks: std::collections::BTreeMap::new(),
            inputs: Vec::new(),
            fixed: false,
        }
    }

    fn tcp(host: &str, port: u32) -> ControllerConfig {
        ControllerConfig::GrblTcp {
            host: host.to_owned(),
            port,
            spindle: false,
            homing_timeout_s: 120,
        }
    }

    #[test]
    fn c7_grbl_tcp_rules_name_the_key() {
        let check = |controller| {
            let mut c = fake();
            c.controller = controller;
            c.validate()
        };
        assert_eq!(check(tcp("192.168.1.50", 23)), Ok(()));
        assert_eq!(check(tcp("ortur.local", 8080)), Ok(()));
        assert_eq!(check(tcp("fe80::1", 23)), Ok(()));
        for (controller, text) in [
            (tcp("", 23), "controller.host: is empty"),
            (
                tcp("a b", 23),
                "controller.host: has a space or a control character",
            ),
            (tcp("fe80::1%eth0", 23), "controller.host: has a zone id"),
            (
                tcp("host:23", 23),
                "controller.host: is not a host name or address (the port is its own key)",
            ),
            (tcp("h", 0), "controller.port: 0 is not from 1 to 65,535"),
            (
                tcp("h", 65_536),
                "controller.port: 65,536 is not from 1 to 65,535",
            ),
        ] {
            assert_eq!(check(controller).unwrap_err().to_string(), text);
        }
        assert!(check(tcp(&"h".repeat(254), 23)).is_err());
        // `baud` on grbl-tcp and `host` on grbl-serial are refused by name.
        let a = r#"{"format":3,"name":"a","controller":{"kind":"grbl-tcp","host":"h","port":1,"baud":9600}}"#;
        assert!(
            serde_json::from_str::<ConnectorConfig>(a)
                .unwrap_err()
                .to_string()
                .contains("baud")
        );
        let b = r#"{"format":3,"name":"a","controller":{"kind":"grbl-serial","port":"/dev/x","host":"h"}}"#;
        assert!(
            serde_json::from_str::<ConnectorConfig>(b)
                .unwrap_err()
                .to_string()
                .contains("host")
        );
    }

    #[test]
    fn c21_advertise_is_written_only_when_off_and_needs_format_three() {
        let mut c = fake();
        assert!(c.advertise);
        assert_eq!(c.needed_format(), 1);
        assert!(!serde_json::to_string(&c).unwrap().contains("advertise"));
        let text = r#"{"format":1,"name":"a","controller":{"kind":"fake"}}"#;
        assert!(
            serde_json::from_str::<ConnectorConfig>(text)
                .unwrap()
                .advertise
        );
        c.advertise = false;
        assert!(
            serde_json::to_string(&c)
                .unwrap()
                .contains(r#""advertise":false"#)
        );
        assert_eq!(c.needed_format(), 3);
        assert_eq!(c.with_needed_format().format, 3);
    }

    #[test]
    fn needed_format_is_the_lowest_that_holds_the_file_and_never_lowers() {
        let mut c = fake();
        assert_eq!(c.clone().with_needed_format().format, 1);
        c.format = 2;
        assert_eq!(c.clone().with_needed_format().format, 2);
        c.controller = tcp("h", 23);
        assert_eq!(c.needed_format(), 3);
        assert_eq!(c.clone().with_needed_format().format, 3);
        c.controller = ControllerConfig::GpglUsb { device: None };
        c.format = 1;
        assert_eq!(c.needed_format(), 2);
        // A hand-written format 2 file with `grbl-tcp` is read, not refused (customer prefers a result).
        c.format = 2;
        c.controller = tcp("h", 23);
        assert_eq!(c.validate(), Ok(()));
    }

    #[test]
    fn serde_refuses_an_unknown_field_inside_a_tagged_variant() {
        let text = r#"{"format":1,"name":"a","controller":{"kind":"fake","pace":3}}"#;
        assert!(serde_json::from_str::<ConnectorConfig>(text).is_err());
        let text = r#"{"format":1,"name":"a","colour":"red","controller":{"kind":"fake"}}"#;
        assert!(serde_json::from_str::<ConnectorConfig>(text).is_err());
        let text = r#"{"format":1,"name":"a","controller":{"kind":"fake"}}"#;
        let config: ConnectorConfig = serde_json::from_str(text).unwrap();
        assert_eq!(
            config.controller,
            ControllerConfig::Fake {
                lines_per_second: 20,
                alarm_at_line: None
            }
        );
    }

    #[test]
    fn the_rules_name_the_field_and_the_value() {
        assert_eq!(fake().validate(), Ok(()));
        let mut c = fake();
        c.controller = ControllerConfig::GrblSerial {
            port: "/dev/ttyUSB0".into(),
            baud: 0,
            spindle: false,
            homing_timeout_s: 120,
        };
        assert_eq!(
            c.validate().unwrap_err().to_string(),
            "controller.baud: 0 is not from 1 to 4,000,000"
        );
        let mut c = fake();
        c.name = "x".repeat(65);
        assert_eq!(
            c.validate().unwrap_err().to_string(),
            "name: has more than 64 characters"
        );
        c.name = "x".repeat(64);
        assert_eq!(c.validate(), Ok(()));
        let mut c = fake();
        c.listen = Some("nowhere".into());
        assert_eq!(c.validate().unwrap_err().field, "listen");
        c.listen = Some("[::]:7447".into());
        assert_eq!(c.validate(), Ok(()));
        assert_eq!(c.listen_addr().unwrap().port(), 7447);
    }

    #[test]
    fn format_two_adds_the_cutter_kinds_and_format_one_reads_unchanged() {
        let one = r#"{"format":1,"name":"a","controller":{"kind":"grbl-serial","port":"/dev/x"}}"#;
        let config: ConnectorConfig = serde_json::from_str(one).unwrap();
        assert_eq!(config.validate(), Ok(()));
        let hpgl = r#"{"format":2,"name":"a","controller":{"kind":"hpgl-serial","port":"/dev/x"}}"#;
        let config: ConnectorConfig = serde_json::from_str(hpgl).unwrap();
        assert_eq!(
            config.controller,
            ControllerConfig::HpglSerial {
                port: "/dev/x".into(),
                baud: 9_600,
                flow_control: FlowControl::XonXoff,
            }
        );
        let rts = r#"{"kind":"hpgl-serial","port":"/dev/x","flow_control":"rts-cts"}"#;
        assert!(matches!(
            serde_json::from_str::<ControllerConfig>(rts).unwrap(),
            ControllerConfig::HpglSerial {
                flow_control: FlowControl::RtsCts,
                ..
            }
        ));
        let usb =
            r#"{"format":2,"name":"a","controller":{"kind":"gpgl-usb","device":"0b4d:1137"}}"#;
        let config: ConnectorConfig = serde_json::from_str(usb).unwrap();
        assert_eq!(config.validate(), Ok(()));
        assert_eq!(usb_ids("0b4d:1137"), Some((0x0b4d, 0x1137)));
        assert_eq!(usb_ids("0b4d-1137"), None);
        let mut newer = config;
        newer.format = 12;
        assert_eq!(
            newer.validate().unwrap_err().to_string(),
            "format: 12 was written by a newer version (this one reads 1 to 11)"
        );
    }

    #[test]
    fn client_names_are_one_to_thirty_two_characters_without_control_characters() {
        assert!(check_client_name("Phone").is_ok());
        assert!(check_client_name(&"ä".repeat(32)).is_ok());
        assert!(check_client_name(&"a".repeat(33)).is_err());
        assert!(check_client_name("").is_err());
        assert!(check_client_name("a\tb").is_err());
    }

    #[test]
    fn the_controller_in_words() {
        let grbl = ControllerConfig::GrblSerial {
            port: "/dev/ttyUSB0".into(),
            baud: 115_200,
            spindle: false,
            homing_timeout_s: 120,
        };
        assert_eq!(grbl.describe(), "GRBL on /dev/ttyUSB0, 115200 baud");
        assert_eq!(
            fake().controller.describe(),
            "Fake controller: nothing moves"
        );
    }
}
