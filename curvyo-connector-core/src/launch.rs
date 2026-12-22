//! The rules of a connector the desktop app runs from `connector.toml` (`specs/0169`, ADR 0107),
//! as pure data: no process, file or socket.

use core::net::{IpAddr, SocketAddr};
use std::ffi::OsString;
use std::path::Path;

use serde::Serialize;

use crate::config::{ConnectorConfig, MAX_LABEL};

/// The format of a file the app writes fresh: 2, the keys of `0169`; `apply` raises it with
/// `ConnectorConfig::with_needed_format` when a key of a later format is used (`specs/0173` NT4).
pub(crate) const LAUNCH_FORMAT: u32 = 2;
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
        /// How it ended ("exit code 101", "signal 9"), when the system said.
        #[serde(skip_serializing_if = "Option::is_none")]
        exit: Option<String>,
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
            Self::StoppedUnexpectedly { last_line, exit } => with_line(
                &exit.as_ref().map_or_else(
                    || "Stopped unexpectedly".to_owned(),
                    |exit| format!("Stopped unexpectedly ({exit})"),
                ),
                last_line.as_deref(),
            ),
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
    /// How the process ended, once it did (see `exit_text`).
    pub exit: Option<String>,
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
                exit: o.exit.clone(),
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

    fn observed(probe: Probe, child: Child, starting: bool) -> Observed {
        Observed {
            port: 7447,
            has_file: true,
            probe,
            child,
            starting,
            last_line: Some("bind failed".into()),
            exit: Some("exit code 101".into()),
        }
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
                last_line: Some("bind failed".into()),
                exit: Some("exit code 101".into())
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
        let stopped = |last_line: Option<&str>, exit: Option<&str>| {
            LocalStatus::StoppedUnexpectedly {
                last_line: last_line.map(Into::into),
                exit: exit.map(Into::into),
            }
            .text()
        };
        assert_eq!(
            stopped(Some("boom"), Some("exit code 101")),
            "Stopped unexpectedly (exit code 101): boom"
        );
        assert_eq!(
            stopped(Some("boom"), Some("signal 9")),
            "Stopped unexpectedly (signal 9): boom"
        );
        assert_eq!(
            stopped(None, Some("signal 9")),
            "Stopped unexpectedly (signal 9)"
        );
        assert_eq!(stopped(Some("boom"), None), "Stopped unexpectedly: boom");
        assert_eq!(stopped(None, None), "Stopped unexpectedly");
        assert_eq!(
            LocalStatus::StoppedUnexpectedly {
                last_line: None,
                exit: None
            }
            .look(),
            Look::Failure
        );
    }
}
