//! The connector's mode (ADR 0071 decisions 1 to 4): maintenance with its window, configured, or
//! foreground; the first configuration and its race, the port list and the reset's exit request.

use std::net::IpAddr;
use std::sync::mpsc::Sender;
use std::time::Instant;

use curvyo_connector_core::{
    CONFIG_FORMAT, ConnectorConfig, ErrorCode, LogLevel, Mode, Peer, Role, check_client_name,
};
use time::OffsetDateTime;

use super::fixed::{check_fixed, check_locks};
use super::{Applied, Connector, locked};
use crate::admin_log::AdminEvent;
use crate::config_file;
use crate::hub::{Hub, Origin, Refused};
use crate::log_tail::last_lines;
use crate::machine_dir;
use crate::maintenance::MaintenanceWindow;
use crate::token::Token;

/// The connector's mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HubMode {
    /// Run with the command-line flags: no owners, nothing written but pairings and logs.
    Foreground,
    /// Not configured; `ApplyConfig` is taken while the window is open.
    Maintenance(MaintenanceWindow),
    /// Configured from `connector.toml`.
    Configured(Box<ConnectorConfig>),
}

/// Why the program is asked to end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExitReason {
    /// SIGINT or SIGTERM.
    Signal,
    /// An owner's `Reset`: the state directory is to be emptied after the shutdown (A19).
    Reset {
        /// The owner who sent it.
        by: String,
    },
    /// An owner's `Shutdown`: the SIGTERM path, then exit 0 (ADR 0107 decision 9).
    Shutdown {
        /// The owner who sent it.
        by: String,
    },
}

pub(super) fn error(code: ErrorCode, text: impl Into<String>) -> Refused {
    Refused {
        code,
        text: text.into(),
    }
}

/// The answer when the disk did not take a configuration.
pub(super) fn not_written() -> Refused {
    error(ErrorCode::WrongState, "The configuration was not written.")
}

impl Connector {
    /// Sets the mode at start, before any connection: every machine follows the mode's start
    /// rule and its entry of the configuration.
    pub fn set_mode(&self, mode: HubMode) {
        let mut mode = mode;
        if let (HubMode::Configured(config), [only]) = (&mut mode, self.hubs().as_slice()) {
            config.name_sole(only.machine_id());
        }
        self.common.set_mode(mode);
        let Some(config) = self.config() else { return };
        for entry in &config.machines {
            if let Some(hub) = entry.id.and_then(|id| self.hub(id)) {
                hub.set_up(entry.clone());
            }
        }
    }

    /// The serial device names of this computer, as `ListPorts` answers.
    #[must_use]
    pub(crate) fn ports(&self) -> Vec<String> {
        self.common.devices.list()
    }

    /// The channel `Reset` and the signal thread send the exit request on.
    pub fn set_exit(&self, exit: Sender<ExitReason>) {
        *locked(&self.exit) = Some(exit);
    }

    /// Asks the main thread to end the program.
    pub fn request_exit(&self, reason: ExitReason) {
        if let Some(exit) = &*locked(&self.exit) {
            let _ = exit.send(reason);
        }
    }

    /// The mode as the access table needs it.
    #[must_use]
    pub fn access_mode(&self, now: Instant) -> Mode {
        match self.mode() {
            HubMode::Foreground => Mode::Foreground,
            HubMode::Configured(_) => Mode::Configured,
            HubMode::Maintenance(window) => Mode::Maintenance {
                window_open: window.is_open(now),
            },
        }
    }

    /// The mode itself.
    #[must_use]
    pub fn mode(&self) -> HubMode {
        self.common.mode()
    }

    /// Counts the switches out of maintenance mode.
    #[must_use]
    pub fn epoch(&self) -> u64 {
        self.common.epoch()
    }

    /// The configuration, in configured mode.
    #[must_use]
    pub fn config(&self) -> Option<ConnectorConfig> {
        self.common.config()
    }

    /// `ApplyConfig` (A6, A7, A16): `owner` is `None` from a session that is not logged in. In
    /// maintenance mode the sender becomes the owner and the answer carries its token; in
    /// configured mode an owner replaces the configuration. One change at a time, so of two
    /// first configurations exactly one wins (addendum D6).
    ///
    /// # Errors
    /// The `Error` to answer: window closed, invalid, already configured, or a job in hand on a
    /// machine it changes.
    pub fn apply_config(
        &self,
        config: ConnectorConfig,
        client_name: &str,
        owner: Option<&Peer>,
        peer: IpAddr,
        origin: Origin,
        now: Instant,
    ) -> Result<Applied, Refused> {
        let _one_at_a_time = self.common.begin_change()?;
        match (self.mode(), owner) {
            (HubMode::Foreground, _) => Err(Refused::fixed(ErrorCode::OwnerRequired)),
            (HubMode::Maintenance(window), _) if !window.is_open(now) => {
                Err(Refused::fixed(ErrorCode::MaintenanceClosed))
            }
            (HubMode::Maintenance(_), _) => {
                check_locks(None, &config, None, origin)?;
                check_fixed(None, &config, None, origin)?;
                self.first_config(config, client_name, peer)
            }
            (HubMode::Configured(_), None) => {
                self.note_refused_setup(peer);
                Err(error(
                    ErrorCode::OwnerRequired,
                    "The connector is configured already.",
                ))
            }
            (HubMode::Configured(old), Some(by)) => self.replace_config(&old, config, by, origin),
        }
    }

    /// The setup: the machines of `config`, each with a new id; the token of the new owner.
    fn first_config(
        &self,
        mut config: ConnectorConfig,
        client_name: &str,
        peer: IpAddr,
    ) -> Result<Applied, Refused> {
        let invalid = |text: String| error(ErrorCode::InvalidConfig, text);
        config.validate().map_err(|e| invalid(e.to_string()))?;
        let state_dir = &self.common.state_dir;
        machine_dir::number_first_setup(state_dir, &mut config.machines)
            .map_err(|e| self.setup_failed(&e))?;
        self.common.devices.stabilise(&mut config);
        config.format = CONFIG_FORMAT;
        config
            .check_devices(|port| self.common.devices.resolve(port))
            .map_err(|e| invalid(e.to_string()))?;
        let folders = self.hook_folders();
        for machine in &config.machines {
            Hub::check_hooks_in(folders.as_ref(), machine)?;
        }
        check_client_name(client_name).map_err(|r| invalid(format!("client_name: {r}")))?;
        let token = self
            .first_owner(&config, client_name)
            .map_err(|e| self.setup_failed(e.as_ref()))?;
        self.notice(format!("Configured by {client_name} from {peer}"));
        self.common.leave_maintenance(config.clone());
        self.common.access().configured_by = Some((client_name.to_owned(), peer));
        self.common
            .append_admin(client_name, &AdminEvent::Configured { peer });
        // A connector that was given a machine before its setup gets those of the file instead.
        locked(&self.machines).clear();
        let added = self.add_machines(&config.machines, client_name);
        Ok(Applied {
            token: Some(token.to_hex().to_string()),
            added,
        })
    }

    fn setup_failed(&self, e: &dyn std::error::Error) -> Refused {
        let line = format!("Cannot configure: {e}");
        let _ = self.common.notices.send_at(LogLevel::Error, line);
        not_written()
    }

    /// `clients.json` first, then `connector.toml`, the commit point (addendum D6).
    fn first_owner(
        &self,
        config: &ConnectorConfig,
        client_name: &str,
    ) -> Result<Token, Box<dyn std::error::Error>> {
        let token = Token::generate().ok_or("no random bytes are available")?;
        let at = OffsetDateTime::now_utc();
        let _one_at_a_time = self.common.access();
        let clients = &self.common.clients;
        clients.drop_owners()?;
        clients.add(client_name, Role::Owner, &token.sha256_hex(), at)?;
        config_file::store(&self.common.state_dir, config)?;
        Ok(token)
    }

    /// The terminal line of a setup refused because the connector is configured (A7).
    fn note_refused_setup(&self, peer: IpAddr) {
        let known = self.common.access().configured_by.clone();
        let by = known.map_or_else(
            || {
                let lines = last_lines(self.common.admin_log.path(), 1000).unwrap_or_default();
                let found = lines.iter().rev().find_map(|l| {
                    let mut f = curvyo_connector_core::log_chain::entry(l)?.split('\t');
                    let (_, event, by, _, detail) =
                        (f.next()?, f.next()?, f.next()?, f.next()?, f.next()?);
                    (event == "configured").then(|| format!("{by} from {detail}"))
                });
                found.unwrap_or_else(|| "an earlier setup".to_owned())
            },
            |(name, address)| format!("{name} from {address}"),
        );
        let _ = self.common.notices.send_at(
            LogLevel::Warn,
            format!("Setup from {peer} refused: configured by {by}"),
        );
    }

    /// A refused setup from a session that is not logged in, seen by the gate (A7).
    pub fn setup_refused(&self, peer: IpAddr) {
        if matches!(self.mode(), HubMode::Configured(_)) {
            self.note_refused_setup(peer);
        }
    }

    /// Prints "Maintenance window closed at HH:MM UTC" once, when the window has closed (A5).
    pub fn check_window(&self, now: Instant, closed_at: &str) {
        let closed = matches!(self.mode(), HubMode::Maintenance(w) if !w.is_open(now));
        if closed && !std::mem::replace(&mut *locked(&self.window_told), true) {
            self.notice(format!("Maintenance window closed at {closed_at}"));
        }
    }

    /// `Reset { connector_name }` (A19): the name must be the configuration's.
    ///
    /// # Errors
    /// `UnknownName` for another name; nothing changes.
    pub fn check_reset(&self, connector_name: &str) -> Result<(), Refused> {
        match self.config() {
            Some(config) if config.name == connector_name => Ok(()),
            _ => Err(error(
                ErrorCode::UnknownName,
                format!("This connector is not called {connector_name}."),
            )),
        }
    }
}
