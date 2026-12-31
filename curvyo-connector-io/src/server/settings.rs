//! What a connector is started with, by its flags or as a service.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use crate::grbl::Timing;
use crate::hub::ControllerChoice;
use crate::maintenance::WINDOW;
use crate::ports::Devices;

/// What a server is started with.
#[derive(Debug, Clone)]
pub struct ServerConfig {
    /// Where to listen; port 0 picks a free one.
    pub listen: SocketAddr,
    /// The state directory.
    pub state_dir: PathBuf,
    /// The controller.
    pub controller: ControllerChoice,
    /// `Start` waits for the connector's terminal.
    pub require_local_start: bool,
    /// The name `Welcome` carries.
    pub connector_name: String,
    /// Issue a pairing code at start even when an app is paired.
    pub issue_code: bool,
}

/// What a connector run as a service is started with: everything else is in `connector.toml`.
#[derive(Debug, Clone)]
pub struct ServiceConfig {
    /// Where to listen unless `connector.toml` says; port 0 picks a free one.
    pub listen: SocketAddr,
    /// The state directory.
    pub state_dir: PathBuf,
    /// The name `Welcome` carries before a configuration names one (the host name).
    pub host_name: String,
    /// The limits (the tests shorten them).
    pub timing: ServerTiming,
    /// The hook folder and call limit (ADR gy9m R2, R4): `None` reads no hook at all (no
    /// `[[addons]]` runs), the server sets the default folders or `--hooks-dir`.
    pub hooks: Option<(crate::hooks::HookFolders, Duration)>,
}

/// The limits of a service connector and the folders its serial ports are read from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerTiming {
    /// How long maintenance mode takes `ApplyConfig` (30 minutes).
    pub maintenance_window: Duration,
    /// The folder the serial ports are in (`/dev`; a test gives a folder of its own).
    pub ports_dir: PathBuf,
    /// The kernel's description of the devices (`/sys`, as above).
    pub sys_dir: PathBuf,
    /// The GRBL controller's limits.
    pub serial: Timing,
}

impl Default for ServerTiming {
    fn default() -> Self {
        let devices = Devices::default();
        Self {
            maintenance_window: WINDOW,
            ports_dir: devices.dev,
            sys_dir: devices.sys,
            serial: Timing::default(),
        }
    }
}

impl ServerTiming {
    pub(super) fn devices(&self) -> Devices {
        Devices {
            dev: self.ports_dir.clone(),
            sys: self.sys_dir.clone(),
        }
    }
}
