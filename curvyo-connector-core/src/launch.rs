//! The rules of a connector the desktop app runs from `connector.toml` (`specs/0169`, ADR 0107),
//! as pure data: no process, file or socket.

use core::net::{IpAddr, SocketAddr};
use std::ffi::OsString;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::config::{
    ConnectorConfig, ControllerConfig, DEFAULT_BAUD, DEFAULT_HOMING_TIMEOUT_S,
    DEFAULT_LINES_PER_SECOND, HOMING_TIMEOUT_S, LogLevel, MAX_BAUD, MAX_LABEL, check_host,
};

/// The format of a file the app writes fresh: 2, the keys of `0169`; `apply` raises it with
/// `ConnectorConfig::with_needed_format` when a key of a later format is used (`specs/0173` NT4).
const LAUNCH_FORMAT: u32 = 2;
/// The port a connector listens on unless told otherwise (ADR 0035).
pub const DEFAULT_LISTEN_PORT: u16 = 7447;
/// The name a fresh `connector.toml` gets when the profile has none the rules allow.
pub const FALLBACK_NAME: &str = "curvyo-connector";
/// Seconds the app waits for the connector to answer after a start, and to end after a stop.
pub const WAIT_SECONDS: u64 = 10;

/// The state at the start: no file, nothing started.
pub const NOT_RUNNING: &str = "Not running";
/// After Start until the connector answers.
pub const STARTING: &str = "Starting";
/// After Stop until the process has ended.
pub const STOPPING: &str = "Stopping";
/// Under the rows while a shown value differs from what the running connector started with.
pub const APPLIES_AT_NEXT_START: &str = "Applies at the next start";

/// A setting the form refuses, in the order the form shows them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SettingsIssue {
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
pub struct LocalSettings {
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

    /// The configuration these settings make: the keys the app owns replaced, `name` and `owner`
    /// (and a fake controller's pace and alarm line) kept from `existing`. `fresh_name` names a
    /// configuration that did not exist.
    #[must_use]
    pub fn apply(&self, existing: Option<ConnectorConfig>, fresh_name: &str) -> ConnectorConfig {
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
        });
        let host = if self.reachable {
            "0.0.0.0"
        } else {
            "127.0.0.1"
        };
        config.listen = Some(format!("{host}:{}", self.listen_port));
        config.require_home = self.require_home;
        config.log_level = self.log_level;
        config.advertise = self.advertise;
        // The launch settings do not name the spindle flag: a router's file keeps it.
        let spindle = matches!(
            config.controller,
            ControllerConfig::GrblSerial { spindle: true, .. }
                | ControllerConfig::GrblTcp { spindle: true, .. }
        );
        config.controller = match (&self.network, &self.port, config.controller) {
            (Some(machine), _, _) => ControllerConfig::GrblTcp {
                host: machine.host.clone(),
                port: machine.port,
                spindle,
                homing_timeout_s: self.homing_timeout_s,
            },
            (None, Some(port), _) => ControllerConfig::GrblSerial {
                port: port.clone(),
                baud: self.baud,
                spindle,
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
                homing_timeout_s,
                ..
            } => {
                settings.port = Some(port.clone());
                settings.baud = *baud;
                settings.homing_timeout_s = *homing_timeout_s;
            }
            ControllerConfig::GrblTcp {
                host,
                port,
                homing_timeout_s,
                ..
            } => {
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

/// The profile's name as a connector name: control characters dropped, cut to the label limit,
/// [`FALLBACK_NAME`] when nothing is left.
#[must_use]
pub fn file_name_for(profile_name: &str) -> String {
    let name: String = profile_name
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_LABEL)
        .collect();
    if name.trim().is_empty() {
        FALLBACK_NAME.to_owned()
    } else {
        name
    }
}

/// The address the app dials for a configuration: this computer on its listen port.
#[must_use]
pub fn local_address(config: Option<&ConnectorConfig>) -> SocketAddr {
    let port = config
        .and_then(ConnectorConfig::listen_addr)
        .map_or(DEFAULT_LISTEN_PORT, |a| a.port());
    SocketAddr::new(IpAddr::from([127, 0, 0, 1]), port)
}

/// The argument list of the connector program: the state directory and nothing else, so the
/// connector reads everything from `connector.toml` (ADR 0107 decision 2).
#[must_use]
pub fn sidecar_args(state_dir: &Path) -> Vec<OsString> {
    vec![
        OsString::from("--state-dir"),
        state_dir.as_os_str().to_owned(),
    ]
}

/// Why a start did not happen, or a stop did not end.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Failure {
    /// The connector program is not in the app's folder.
    NotFound {
        /// The folder that was searched.
        folder: String,
    },
    /// The connector program may not be run.
    NoPermission {
        /// The program's path.
        path: String,
    },
    /// Another program holds the listen port.
    PortInUse {
        /// The listen port.
        port: u16,
    },
    /// Nothing answered in time, or the program ended.
    NoAnswer {
        /// The listen port.
        port: u16,
        /// The last line the program printed.
        last_line: Option<String>,
    },
    /// `connector.toml` is unreadable or refused by the connector's check.
    File {
        /// The dotted path of the field.
        field: String,
        /// The rule it breaks.
        reason: String,
    },
    /// `connector.toml` could not be written.
    WriteFailed {
        /// The cause.
        cause: String,
    },
    /// Another reason, in the app's words.
    Other {
        /// The text after "Not started: ".
        text: String,
    },
    /// The connector did not end after a stop.
    DidNotStop,
}

/// How a local connector stands, from the app's point of view (ADR 0107 decisions 6 and 12).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum LocalStatus {
    /// No `connector.toml` in the state directory.
    NotSetUp,
    /// Nothing answers on the listen port and this app holds no process.
    NotRunning,
    /// The program was started and does not answer yet.
    Starting,
    /// Our connector answers and this app may stop it.
    Running {
        /// The listen port.
        port: u16,
        /// The last line of its output.
        last_line: Option<String>,
    },
    /// Our connector answers, but this app is not its owner.
    OwnerNeeded {
        /// The listen port.
        port: u16,
    },
    /// Another program or another connector answers there.
    OtherOnPort {
        /// The listen port.
        port: u16,
    },
    /// A start or a stop failed.
    NotStarted {
        /// Why.
        cause: Failure,
    },
    /// The program this app started ended by itself.
    StoppedUnexpectedly {
        /// The last line of its output.
        last_line: Option<String>,
    },
}

/// How a status is drawn: neutral, transient (muted) or a failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Look {
    /// The ordinary line.
    Neutral,
    /// A word on the way: Starting, Stopping.
    Muted,
    /// Something went wrong.
    Failure,
}

impl Failure {
    /// The words of the line ("Not started: ...").
    #[must_use]
    pub fn text(&self) -> String {
        match self {
            Self::NotFound { folder } => {
                format!("Not started: connector program not found in {folder}")
            }
            Self::NoPermission { path } => format!("Not started: no permission to run {path}"),
            Self::PortInUse { port } => format!("Not started: port {port} is already in use"),
            Self::NoAnswer { port, last_line } => with_line(
                &format!("Not started: no answer on port {port} in {WAIT_SECONDS} s"),
                last_line.as_deref(),
            ),
            Self::File { field, reason } => format!("Not started: {field}: {reason}"),
            Self::WriteFailed { cause } => format!("Could not write connector.toml: {cause}"),
            Self::Other { text } => format!("Not started: {text}"),
            Self::DidNotStop => format!("Did not stop in {WAIT_SECONDS} s"),
        }
    }
}

fn with_line(text: &str, line: Option<&str>) -> String {
    match line {
        Some(line) if !line.is_empty() => format!("{text}: {line}"),
        _ => text.to_owned(),
    }
}

impl LocalStatus {
    /// The line the Status row shows.
    #[must_use]
    pub fn text(&self) -> String {
        match self {
            Self::NotSetUp | Self::NotRunning => NOT_RUNNING.to_owned(),
            Self::Starting => STARTING.to_owned(),
            Self::Running { port, .. } | Self::OwnerNeeded { port } => {
                format!("Running on port {port}")
            }
            Self::OtherOnPort { port } => format!("Another program uses port {port}"),
            Self::NotStarted { cause } => cause.text(),
            Self::StoppedUnexpectedly { last_line } => {
                with_line("Stopped unexpectedly", last_line.as_deref())
            }
        }
    }

    /// How the line is drawn.
    #[must_use]
    pub fn look(&self) -> Look {
        match self {
            Self::NotSetUp | Self::NotRunning | Self::Running { .. } | Self::OwnerNeeded { .. } => {
                Look::Neutral
            }
            Self::Starting => Look::Muted,
            Self::OtherOnPort { .. }
            | Self::NotStarted { .. }
            | Self::StoppedUnexpectedly { .. } => Look::Failure,
        }
    }
}

/// What a `Hello` on the listen port found, pinned to the key in the state directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Probe {
    /// Our connector answered; `owner` says this app may stop it.
    Ours {
        /// Whether this app is its owner.
        owner: bool,
    },
    /// Another key, or something that is no connector.
    Other,
    /// Nothing answered.
    Silent,
}

/// What this session knows of the process it started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Child {
    /// This session started none, or it was stopped by this app.
    None,
    /// It runs.
    Running,
    /// It ended without this app's Stop.
    Exited,
}

/// What the app observed; the input of [`decide`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Observed {
    /// The listen port of `connector.toml`, or the default.
    pub port: u16,
    /// Whether `connector.toml` exists.
    pub has_file: bool,
    /// The answer of the pinned `Hello`.
    pub probe: Probe,
    /// The process this session started.
    pub child: Child,
    /// A start was pressed and has not ended in an answer or a failure yet.
    pub starting: bool,
    /// The last line of `output.log`.
    pub last_line: Option<String>,
}

/// The one closed state from what was observed.
#[must_use]
pub fn decide(o: &Observed) -> LocalStatus {
    match o.probe {
        Probe::Ours { owner: true } => LocalStatus::Running {
            port: o.port,
            last_line: o.last_line.clone(),
        },
        Probe::Ours { owner: false } => LocalStatus::OwnerNeeded { port: o.port },
        Probe::Other => LocalStatus::OtherOnPort { port: o.port },
        Probe::Silent => match (o.child, o.starting) {
            (Child::Exited, true) => LocalStatus::NotStarted {
                cause: Failure::NoAnswer {
                    port: o.port,
                    last_line: o.last_line.clone(),
                },
            },
            (Child::Exited, false) => LocalStatus::StoppedUnexpectedly {
                last_line: o.last_line.clone(),
            },
            (_, true) => LocalStatus::Starting,
            (_, false) if o.has_file => LocalStatus::NotRunning,
            (_, false) => LocalStatus::NotSetUp,
        },
    }
}

/// What Start does next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartStep {
    /// Write the file and start the program.
    Spawn,
    /// A connector of ours answers already: nothing is started a second time.
    AlreadyRunning {
        /// The port it answers on.
        port: u16,
    },
    /// Do not start.
    Refuse(Failure),
}

/// What Start does given the status and whether the listen port can still be bound.
#[must_use]
pub fn decide_start(status: &LocalStatus, port: u16, port_in_use: bool) -> StartStep {
    match status {
        LocalStatus::Running { .. } | LocalStatus::OwnerNeeded { .. } => {
            StartStep::AlreadyRunning { port }
        }
        LocalStatus::OtherOnPort { .. } => StartStep::Refuse(Failure::PortInUse { port }),
        _ if port_in_use => StartStep::Refuse(Failure::PortInUse { port }),
        _ => StartStep::Spawn,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn serial() -> LocalSettings {
        LocalSettings {
            port: Some("/dev/ttyUSB0".into()),
            ..LocalSettings::default()
        }
    }

    fn observed(probe: Probe, child: Child, starting: bool) -> Observed {
        Observed {
            port: 7447,
            has_file: true,
            probe,
            child,
            starting,
            last_line: Some("bind failed".into()),
        }
    }

    #[test]
    fn settings_become_the_keys_the_app_owns_and_keep_the_rest() {
        let mut existing = serial().apply(None, "Workshop");
        existing.owner = Some("Marc".into());
        let mut s = serial();
        s.reachable = true;
        s.listen_port = 9000;
        s.require_home = true;
        s.log_level = LogLevel::Debug;
        s.homing_timeout_s = 300;
        let config = s.apply(Some(existing), "ignored");
        assert_eq!(config.name, "Workshop");
        assert_eq!(config.owner.as_deref(), Some("Marc"));
        assert_eq!(config.listen.as_deref(), Some("0.0.0.0:9000"));
        assert!(config.require_home);
        assert_eq!(config.log_level, LogLevel::Debug);
        assert_eq!(LocalSettings::from_config(&config), s);
        assert_eq!(config.validate(), Ok(()));
    }

    fn network() -> LocalSettings {
        LocalSettings {
            network: Some(NetworkMachine {
                host: "192.168.1.50".into(),
                port: 23,
            }),
            ..LocalSettings::default()
        }
    }

    #[test]
    fn c29_a_network_machine_writes_grbl_tcp_in_format_3_and_reads_back() {
        let config = network().apply(None, "Ortur");
        assert_eq!(config.format, 3);
        assert_eq!(
            config.controller,
            ControllerConfig::GrblTcp {
                host: "192.168.1.50".into(),
                port: 23,
                spindle: false,
                homing_timeout_s: 120
            }
        );
        assert_eq!(LocalSettings::from_config(&config), network());
        assert_eq!(config.validate(), Ok(()));
    }

    #[test]
    fn c30_the_form_can_switch_a_hand_written_network_machine_back() {
        let tcp = network().apply(None, "x");
        let serial = serial().apply(Some(tcp.clone()), "x");
        assert!(matches!(
            serial.controller,
            ControllerConfig::GrblSerial { .. }
        ));
        let fake = LocalSettings::default().apply(Some(tcp), "x");
        assert!(matches!(fake.controller, ControllerConfig::Fake { .. }));
        // Back to serial from a network machine: the file may say format 3 and stays valid.
        assert_eq!(serial.validate(), Ok(()));
    }

    #[test]
    fn c38_announcing_writes_a_key_only_when_off_and_raises_the_format() {
        let on = serial().apply(None, "x");
        assert!(on.advertise);
        assert_eq!(on.format, 2);
        let mut off = serial();
        off.advertise = false;
        let config = off.apply(None, "x");
        assert!(!config.advertise);
        assert_eq!(config.format, 3);
        assert_eq!(LocalSettings::from_config(&config), off);
    }

    #[test]
    fn c31_a_network_machine_names_the_setting_it_refuses() {
        let mut s = network();
        assert_eq!(s.issue(), None);
        s.network.as_mut().unwrap().host = String::new();
        assert_eq!(s.issue(), Some(SettingsIssue::NetworkHost));
        s.network.as_mut().unwrap().host = "fe80::1%eth0".into();
        assert_eq!(s.issue(), Some(SettingsIssue::NetworkHost));
        for port in [0, 65_536] {
            s = network();
            s.network.as_mut().unwrap().port = port;
            assert_eq!(s.issue(), Some(SettingsIssue::NetworkPort), "{port}");
        }
        // Baud rate belongs to a serial port only; the homing timeout counts for a network machine.
        s = network();
        s.baud = 0;
        assert_eq!(s.issue(), None);
        s.homing_timeout_s = 9;
        assert_eq!(s.issue(), Some(SettingsIssue::HomingTimeout));
        assert_eq!(SettingsIssue::SerialPort.start_cause(), "No controller");
        assert_eq!(SettingsIssue::NetworkHost.start_cause(), "No host");
        assert_eq!(SettingsIssue::NetworkPort.start_cause(), "Port is invalid");
    }

    #[test]
    fn a_fake_controller_keeps_its_pace_and_alarm_line() {
        let mut existing = LocalSettings::default().apply(None, "x");
        existing.controller = ControllerConfig::Fake {
            lines_per_second: 50,
            alarm_at_line: Some(7),
        };
        let config = LocalSettings::default().apply(Some(existing.clone()), "x");
        assert_eq!(config.controller, existing.controller);
        // Back from a serial port to fake: the defaults.
        let from_serial = LocalSettings::default().apply(Some(serial().apply(None, "x")), "x");
        assert_eq!(
            from_serial.controller,
            ControllerConfig::Fake {
                lines_per_second: 20,
                alarm_at_line: None
            }
        );
    }

    #[test]
    fn a_file_without_listen_reads_as_reachable_on_the_default_port() {
        let mut config = serial().apply(None, "x");
        config.listen = None;
        let s = LocalSettings::from_config(&config);
        assert!(s.reachable);
        assert_eq!(s.listen_port, 7447);
        assert_eq!(local_address(Some(&config)).to_string(), "127.0.0.1:7447");
        config.listen = Some("[::1]:8000".into());
        assert!(!LocalSettings::from_config(&config).reachable);
        assert_eq!(local_address(Some(&config)).port(), 8000);
    }

    #[test]
    fn the_name_of_a_fresh_file_follows_the_label_rules() {
        assert_eq!(file_name_for("Diode laser"), "Diode laser");
        assert_eq!(file_name_for("a\tb\n"), "ab");
        assert_eq!(file_name_for(&"x".repeat(100)).chars().count(), 64);
        assert_eq!(file_name_for(" \t"), FALLBACK_NAME);
        assert_eq!(serial().apply(None, "").name, FALLBACK_NAME);
    }

    #[test]
    fn each_refused_setting_names_itself() {
        assert_eq!(LocalSettings::default().issue(), None);
        assert_eq!(serial().issue(), None);
        let mut s = serial();
        s.listen_port = 0;
        assert_eq!(s.issue(), Some(SettingsIssue::ListenPort));
        s.listen_port = 65_536;
        assert_eq!(s.issue(), Some(SettingsIssue::ListenPort));
        s = serial();
        s.baud = 4_000_001;
        assert_eq!(s.issue(), Some(SettingsIssue::Baud));
        s = serial();
        s.homing_timeout_s = 9;
        assert_eq!(s.issue(), Some(SettingsIssue::HomingTimeout));
        s.homing_timeout_s = 0;
        assert_eq!(s.issue(), Some(SettingsIssue::HomingTimeout));
        s = serial();
        s.port = Some(String::new());
        assert_eq!(s.issue(), Some(SettingsIssue::SerialPort));
        // The fake controller has no baud rate and no homing timeout to refuse.
        let fake = LocalSettings {
            baud: 0,
            homing_timeout_s: 0,
            ..LocalSettings::default()
        };
        assert_eq!(fake.issue(), None);
        assert_eq!(
            SettingsIssue::HomingTimeout.range_text(),
            "10 to 3600 seconds"
        );
        assert_eq!(SettingsIssue::Baud.start_cause(), "Baud rate is invalid");
    }

    #[test]
    fn the_argument_list_is_the_state_directory_only() {
        let args = sidecar_args(Path::new("/data/curvyo-connector"));
        assert_eq!(args, ["--state-dir", "/data/curvyo-connector"]);
    }

    #[test]
    fn the_state_follows_the_probe_then_the_process() {
        use LocalStatus::*;
        let at = |p, c, s| decide(&observed(p, c, s));
        assert_eq!(
            at(Probe::Ours { owner: true }, Child::None, false),
            Running {
                port: 7447,
                last_line: Some("bind failed".into())
            }
        );
        assert_eq!(
            at(Probe::Ours { owner: false }, Child::None, false),
            OwnerNeeded { port: 7447 }
        );
        assert_eq!(
            at(Probe::Other, Child::Running, true),
            OtherOnPort { port: 7447 }
        );
        assert_eq!(at(Probe::Silent, Child::Running, true), Starting);
        assert_eq!(at(Probe::Silent, Child::None, false), NotRunning);
        assert_eq!(
            at(Probe::Silent, Child::Exited, false),
            StoppedUnexpectedly {
                last_line: Some("bind failed".into())
            }
        );
        assert_eq!(
            at(Probe::Silent, Child::Exited, true),
            NotStarted {
                cause: Failure::NoAnswer {
                    port: 7447,
                    last_line: Some("bind failed".into())
                }
            }
        );
        let mut none = observed(Probe::Silent, Child::None, false);
        none.has_file = false;
        assert_eq!(decide(&none), NotSetUp);
    }

    #[test]
    fn start_never_starts_a_second_connector_or_takes_a_held_port() {
        let running = LocalStatus::Running {
            port: 7447,
            last_line: None,
        };
        assert_eq!(
            decide_start(&running, 7447, true),
            StartStep::AlreadyRunning { port: 7447 }
        );
        assert_eq!(
            decide_start(&LocalStatus::OtherOnPort { port: 7447 }, 7447, true),
            StartStep::Refuse(Failure::PortInUse { port: 7447 })
        );
        assert_eq!(
            decide_start(&LocalStatus::NotRunning, 7447, true),
            StartStep::Refuse(Failure::PortInUse { port: 7447 })
        );
        assert_eq!(
            decide_start(&LocalStatus::NotRunning, 7447, false),
            StartStep::Spawn
        );
    }

    #[test]
    fn every_status_has_its_words() {
        assert_eq!(LocalStatus::NotRunning.text(), "Not running");
        assert_eq!(LocalStatus::Starting.text(), "Starting");
        assert_eq!(LocalStatus::Starting.look(), Look::Muted);
        assert_eq!(
            LocalStatus::OwnerNeeded { port: 7447 }.text(),
            "Running on port 7447"
        );
        let failed = |cause| LocalStatus::NotStarted { cause }.text();
        assert_eq!(
            failed(Failure::PortInUse { port: 7447 }),
            "Not started: port 7447 is already in use"
        );
        assert_eq!(
            failed(Failure::NotFound {
                folder: "/usr/bin".into()
            }),
            "Not started: connector program not found in /usr/bin"
        );
        assert_eq!(
            failed(Failure::NoPermission {
                path: "/usr/bin/x".into()
            }),
            "Not started: no permission to run /usr/bin/x"
        );
        assert_eq!(
            failed(Failure::NoAnswer {
                port: 7447,
                last_line: Some("cannot listen".into())
            }),
            "Not started: no answer on port 7447 in 10 s: cannot listen"
        );
        assert_eq!(
            failed(Failure::File {
                field: "controller.baud".into(),
                reason: "0 is not from 1 to 4,000,000".into()
            }),
            "Not started: controller.baud: 0 is not from 1 to 4,000,000"
        );
        assert_eq!(
            failed(Failure::WriteFailed {
                cause: "read-only".into()
            }),
            "Could not write connector.toml: read-only"
        );
        assert_eq!(failed(Failure::DidNotStop), "Did not stop in 10 s");
        assert_eq!(
            LocalStatus::StoppedUnexpectedly {
                last_line: Some("boom".into())
            }
            .text(),
            "Stopped unexpectedly: boom"
        );
        assert_eq!(
            LocalStatus::StoppedUnexpectedly { last_line: None }.text(),
            "Stopped unexpectedly"
        );
        assert_eq!(
            LocalStatus::StoppedUnexpectedly { last_line: None }.look(),
            Look::Failure
        );
    }
}
