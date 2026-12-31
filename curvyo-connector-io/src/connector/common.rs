//! What the machines of one connector share with it: the mode with the configuration, the paired
//! clients, `admin.log` and the terminal.

use std::collections::BTreeMap;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};

use curvyo_connector_core::{
    CONFIG_FORMAT, ConnectorConfig, ConnectorMode, ErrorCode, LogHeads, LogLevel, Message,
    StartRule,
};
use time::OffsetDateTime;

use super::HubMode;
use crate::admin_log::{AdminEvent, AdminLog};
use crate::claims::Claims;
use crate::clients::Clients;
use crate::config_file::{self, ConfigFileError};
use crate::hub::{HubSettings, Refused};
use crate::notices::Notices;
use crate::pairing_code::PairingCodes;
use crate::ports::Devices;

/// The shortest time between two terminal lines about a failed log write (J11).
const LOG_FAILURE_EVERY: Duration = Duration::from_secs(60);

/// One authenticated connection: its client's name and its close flag.
pub(super) struct SessionEntry {
    pub(super) name: String,
    pub(super) close: Weak<AtomicBool>,
}

/// Who may connect. Its lock is held for a whole step that reads and then writes `clients.json`,
/// so two logins, a pairing, a revoke and a rotation never mix (`specs/yccg-cloud` criterion 80).
#[derive(Default)]
pub(crate) struct Access {
    pub(super) codes: PairingCodes,
    pub(super) sessions: Vec<SessionEntry>,
    /// Who configured the connector, from which address (A7).
    pub(super) configured_by: Option<(String, IpAddr)>,
}

/// The mode as everyone reads it.
struct ModeState {
    mode: HubMode,
    /// Counts the switches out of maintenance mode; a maintenance session closes when it moves.
    epoch: u64,
}

/// What a connector and its machines share. The locks, in the order they are taken: `change`,
/// then the lock of at most one machine, then `access`, then the ones that end with a value
/// (the mode, the notices, the names).
pub(crate) struct Common {
    pub(crate) state_dir: PathBuf,
    /// The name before a configuration gives one.
    connector_name: String,
    require_local_start: bool,
    /// Held while the configuration changes, so of two changes one waits for the other.
    pub(crate) change: Mutex<()>,
    /// A Reset emptied the state directory; read under `change`.
    pub(super) wiped: AtomicBool,
    state: Mutex<ModeState>,
    access: Mutex<Access>,
    pub(crate) clients: Clients,
    pub(crate) admin_log: AdminLog,
    pub(crate) notices: Notices,
    /// How many hold every machine closed for starts (`connector::Closing`), those included that
    /// are added meanwhile; read under a machine's lock.
    pub(super) closing: AtomicUsize,
    /// Which machine has which device open.
    pub(crate) claims: Arc<Claims>,
    /// Where this computer tells its serial ports.
    pub(crate) devices: Devices,
    /// When a failed log write was last reported on the terminal (J11).
    log_failure_told: Mutex<Option<Instant>>,
    /// The names of the peers that came through the cloud, with their member id in 64 hex, for
    /// `jobs.log`'s `via=cloud` (`specs/yccg-cloud` criterion 93).
    cloud_members: Mutex<BTreeMap<String, String>>,
}

/// The value behind `mutex`, whatever a panic left: every value here is whole at each unlock.
pub(crate) fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Common {
    /// In foreground mode, and the receiver of the terminal's lines.
    pub(crate) fn new(settings: &HubSettings, devices: Devices) -> (Self, Receiver<String>) {
        let (notices, receiver) = channel();
        let common = Self {
            state_dir: settings.state_dir.clone(),
            connector_name: settings.connector_name.clone(),
            require_local_start: settings.require_local_start,
            change: Mutex::new(()),
            wiped: AtomicBool::new(false),
            state: Mutex::new(ModeState {
                mode: HubMode::Foreground,
                epoch: 0,
            }),
            access: Mutex::new(Access::default()),
            clients: Clients::new(&settings.state_dir),
            admin_log: AdminLog::new(&settings.state_dir),
            notices: Notices::new(notices),
            closing: AtomicUsize::new(0),
            claims: Arc::default(),
            devices,
            log_failure_told: Mutex::new(None),
            cloud_members: Mutex::new(BTreeMap::new()),
        };
        // Tokens of a connector before slice d carry no issue date: they get this first start's
        // (criterion 80 iv).
        let _ = common.clients.upgrade(OffsetDateTime::now_utc());
        (common, receiver)
    }

    pub(crate) fn access(&self) -> MutexGuard<'_, Access> {
        locked(&self.access)
    }

    pub(crate) fn mode(&self) -> HubMode {
        locked(&self.state).mode.clone()
    }

    pub(crate) fn is_foreground(&self) -> bool {
        locked(&self.state).mode == HubMode::Foreground
    }

    pub(crate) fn epoch(&self) -> u64 {
        locked(&self.state).epoch
    }

    pub(crate) fn config(&self) -> Option<ConnectorConfig> {
        match self.mode() {
            HubMode::Configured(config) => Some(*config),
            _ => None,
        }
    }

    /// Takes `mode`; a configuration brings its log level.
    pub(crate) fn set_mode(&self, mode: HubMode) {
        if let HubMode::Configured(config) = &mode {
            self.notices.follow(config);
        }
        locked(&self.state).mode = mode;
    }

    /// The first configuration: maintenance mode ends.
    pub(super) fn leave_maintenance(&self, config: ConnectorConfig) {
        self.notices.follow(&config);
        let mut state = locked(&self.state);
        state.mode = HubMode::Configured(Box::new(config));
        state.epoch += 1;
    }

    /// The turn to change the configuration; every writer of `connector.toml` takes it here.
    ///
    /// # Errors
    /// The refusal to answer after a Reset, when nothing is written any more.
    pub(crate) fn begin_change(&self) -> Result<MutexGuard<'_, ()>, Refused> {
        let turn = locked(&self.change);
        if self.wiped.load(Ordering::Relaxed) {
            return Err(Refused {
                code: ErrorCode::WrongState,
                text: "The connector was reset.".to_owned(),
            });
        }
        Ok(turn)
    }

    /// Writes `config` to `connector.toml` ([`store_current`]).
    pub(crate) fn store(&self, config: &mut ConnectorConfig) -> Result<(), ConfigFileError> {
        store_current(&self.state_dir, &self.devices, config)
    }

    /// Whether every machine is closed for starts.
    pub(crate) fn is_closed(&self) -> bool {
        self.closing.load(Ordering::Relaxed) > 0
    }

    /// Who starts a job in `mode`.
    pub(crate) fn start_rule(&self) -> StartRule {
        match &locked(&self.state).mode {
            HubMode::Configured(_) => StartRule::OwnerConfirms,
            _ if self.require_local_start => StartRule::LocalPress,
            _ => StartRule::Immediate,
        }
    }

    /// The connector's name: the configuration's, else the host's.
    pub(crate) fn name(&self) -> String {
        match &locked(&self.state).mode {
            HubMode::Configured(config) => config.name.clone(),
            _ => self.connector_name.clone(),
        }
    }

    /// The `Welcome` for a greeted client.
    pub(crate) fn welcome(&self, now: Instant) -> Message {
        let mode = match self.mode() {
            HubMode::Foreground => ConnectorMode::Foreground,
            HubMode::Maintenance(window) => ConnectorMode::Maintenance {
                closes_in_s: window.closes_in(now).as_secs(),
            },
            HubMode::Configured(config) => ConnectorMode::Configured {
                owner: config.owner,
            },
        };
        Message::Welcome {
            connector_name: self.name(),
            mode: Some(mode),
            log_heads: Some(LogHeads {
                admin: crate::chained_log::head(self.admin_log.path())
                    .ok()
                    .flatten(),
                jobs: None,
            }),
            cloud: None,
        }
    }

    /// Appends one `admin.log` line by `by` (empty: the host); a failure is a terminal line.
    pub(crate) fn append_admin(&self, by: &str, event: &AdminEvent) {
        if let Err(e) = self.admin_log.append(OffsetDateTime::now_utc(), by, event) {
            self.log_write_failed(&self.notices, &format!("Cannot write the admin log: {e}"));
        }
    }

    /// A failed log write (J11): one terminal line a minute at most; nothing waits and nothing
    /// reaches the job.
    pub(crate) fn log_write_failed(&self, to: &Notices, line: &str) {
        let now = Instant::now();
        let mut told = locked(&self.log_failure_told);
        if told.is_some_and(|at| now.saturating_duration_since(at) < LOG_FAILURE_EVERY) {
            return;
        }
        *told = Some(now);
        let _ = to.send_at(LogLevel::Error, line.to_owned());
    }

    /// The peer `name` came through the cloud as the member `member` (64 hex).
    pub(crate) fn cloud_peer(&self, name: &str, member: &str) {
        locked(&self.cloud_members).insert(name.to_owned(), member.to_owned());
    }

    /// The first characters of the member id behind the peer `name`, when it came by the cloud.
    pub(crate) fn cloud_member(&self, name: &str) -> Option<String> {
        locked(&self.cloud_members)
            .get(name)
            .map(|m| m.chars().take(8).collect())
    }
}

/// Writes `config` to the `connector.toml` in `state_dir`. The write that turns a file of an older
/// format into this one gives its port the name that stays, once: a second machine would else make
/// the two swap their names (`specs/0177` MM9).
pub(crate) fn store_current(
    state_dir: &Path,
    devices: &Devices,
    config: &mut ConnectorConfig,
) -> Result<(), ConfigFileError> {
    if config.format < CONFIG_FORMAT {
        devices.stabilise(config);
        config.format = CONFIG_FORMAT;
    }
    config_file::store(state_dir, config)
}
