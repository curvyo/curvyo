//! What the desktop app does to a state directory before it starts a connector there, under the
//! connector's own lock (ADR 0107 decisions 4 to 6): write `connector.toml`, make the app the
//! owner of a fresh directory, and tell whether a connector holds the directory.

use std::path::Path;

use curvyo_connector_core::{
    ConfigEdit, ConfigError, ConnectorConfig, ErrorCode, MachineId, Role, check_client_name,
};
use time::OffsetDateTime;

use crate::admin_log::{AdminEvent, AdminLog};
use crate::clients::{CLIENTS_FILE, Clients, ClientsError};
use crate::config_file::{self, CONFIG_FILE, ConfigFileError};
use crate::connector::change_rules::{change_events, removed};
use crate::connector::common::store_current;
use crate::connector::edit::edited_file;
use crate::identity::{self, IdentityError};
use crate::machine_dir::{self, FolderError, MachineDir};
use crate::ports::Devices;
use crate::spki::SpkiHash;
use crate::state_dir::{self, LOCK_FILE, StateDirError};
use crate::token::Token;

/// Why the directory could not be set up.
#[derive(Debug, thiserror::Error)]
pub enum LocalSetupError {
    /// A connector holds the lock, or the directory cannot be used.
    #[error(transparent)]
    State(#[from] StateDirError),
    /// `connector.toml` is unreadable or invalid (an existing file is never overwritten), or
    /// could not be written.
    #[error(transparent)]
    File(#[from] ConfigFileError),
    /// The configuration to write breaks a rule.
    #[error(transparent)]
    Invalid(#[from] ConfigError),
    /// The client name breaks a rule.
    #[error("client name: {0}")]
    ClientName(String),
    /// The key file.
    #[error(transparent)]
    Identity(#[from] IdentityError),
    /// `clients.json`.
    #[error(transparent)]
    Clients(#[from] ClientsError),
    /// `admin.log`.
    #[error("admin.log: {0}")]
    AdminLog(std::io::Error),
    /// The folder of a machine.
    #[error(transparent)]
    Folder(#[from] FolderError),
    /// The edits are refused, in the code and the words the running connector would use.
    #[error("{text}")]
    Refused {
        /// The code of its `Error`.
        code: ErrorCode,
        /// The sentence.
        text: String,
    },
    /// The directory already holds a configuration or paired apps: the app adds no owner there.
    #[error("the state directory is set up already")]
    NotFresh,
    /// The system has no random bytes for a token.
    #[error("no random bytes are available")]
    NoRandom,
}

/// What a fresh directory gives the app: its owner token and the key apps pin.
#[derive(Debug)]
pub struct Provisioned {
    /// The owner token; the caller stores it in the credential store and nowhere else.
    pub token: Token,
    /// The connector's key, to pin.
    pub spki: SpkiHash,
}

/// Whether another process holds `dir`'s lock, that is, a connector runs there. Nothing is
/// created: a directory without a lock file has no connector.
#[must_use]
pub fn is_held(dir: &Path) -> bool {
    if !dir.join(LOCK_FILE).exists() {
        return false;
    }
    matches!(state_dir::lock(dir), Err(StateDirError::Locked(_)))
}

/// Whether `dir` has neither `connector.toml` nor `clients.json`.
#[must_use]
pub fn is_fresh(dir: &Path) -> bool {
    !dir.join(CONFIG_FILE).exists() && !dir.join(CLIENTS_FILE).exists()
}

/// Reads `connector.toml`, lets `edit` change it, validates and writes the result, all under the
/// lock. `edit` gets `None` for a directory without a file. An unreadable or invalid file is an
/// error and stays as it is: it is never overwritten as a whole. A file in which nothing changes
/// keeps its bytes.
///
/// # Errors
/// [`LocalSetupError`]: the lock is held, the file is invalid, the result breaks a rule, or the
/// write failed.
pub fn update_config(
    dir: &Path,
    edit: impl FnOnce(Option<ConnectorConfig>) -> ConnectorConfig,
) -> Result<ConnectorConfig, LocalSetupError> {
    let _lock = state_dir::lock(dir)?;
    crate::running_file::remove(dir);
    let old = config_file::load(dir)?;
    let config = edit(old.clone());
    config.validate()?;
    config_file::check_one_machine(&config)?;
    if old.as_ref() != Some(&config) {
        config_file::store(dir, &config)?;
    }
    Ok(config)
}

/// The jobs in the list of the machine `id` of a connector that does not run (criterion 29).
#[must_use]
pub fn waiting_jobs(dir: &Path, id: MachineId) -> usize {
    crate::job_store::waiting(&MachineDir::of(dir, id).path)
}

/// What an edit of a stopped connector's file came to.
#[derive(Debug)]
pub struct Edited {
    /// The configuration as it is stored now.
    pub config: ConnectorConfig,
    /// Why `admin.log` lacks a line of the edit, which was made all the same.
    pub log_failure: Option<std::io::Error>,
}

/// The edits `edits` makes for the file of a connector that does not run, all or none, as the
/// running one would do them (`specs/0177` MM6); it gets the configuration with every id: under
/// the lock it finds the machines' ids and folders, gives an added machine its id, applies the
/// same rules, writes the file and tells `admin.log` as `client_name` with the address
/// `local file`. Once the file is written the edit is made: a log that cannot be written is told
/// beside it, as the running connector tells its terminal.
///
/// # Errors
/// [`LocalSetupError::State`] with `Locked` while a connector runs: it takes the edits itself, by
/// `EditConfig`. [`LocalSetupError::Refused`] for edits the running one would refuse, and for a
/// directory without a file. Nothing is written then.
pub fn edit_config(
    dir: &Path,
    devices: &Devices,
    client_name: &str,
    edits: impl FnOnce(&ConnectorConfig) -> Vec<ConfigEdit>,
) -> Result<Edited, LocalSetupError> {
    let _lock = state_dir::lock(dir)?;
    crate::running_file::remove(dir);
    let mut old = config_file::load(dir)?.ok_or_else(|| LocalSetupError::Refused {
        code: ErrorCode::WrongState,
        text: "The connector is not set up.".to_owned(),
    })?;
    machine_dir::claim_all(dir, &mut old)?;
    let folder = |id: MachineId| MachineDir::of(dir, id);
    let waiting = |id| waiting_jobs(dir, id);
    let changed = edited_file(devices, &old, &edits(&old), waiting).map_err(|e| {
        let (code, text) = (e.code, e.text);
        LocalSetupError::Refused { code, text }
    })?;
    let Some(mut stored) = changed else {
        return Ok(Edited {
            config: old,
            log_failure: None,
        });
    };
    let mut events = Vec::new();
    for was in removed(&old, &stored) {
        // invariant: `claim_all` gave every machine its id.
        let Some(id) = was.id else { continue };
        let log = folder(id).path.join(crate::job_log::JOB_LOG_FILE);
        events.push(AdminEvent::MachineRemoved {
            id,
            name: was.name.clone(),
            head: crate::chained_log::head(&log).ok().flatten(),
            local_file: false,
        });
    }
    let gone: Vec<MachineDir> = removed(&old, &stored)
        .filter_map(|was| was.id.map(folder))
        .collect();
    events.extend(change_events(&old, &stored));
    store_current(dir, devices, &mut stored)?;
    let log = AdminLog::new(dir);
    let mut log_failure = None;
    for event in &events {
        let told = log.append_local(OffsetDateTime::now_utc(), client_name, event);
        log_failure = log_failure.or(told.err());
    }
    for folder in &gone {
        // What fails here is finished at the next start.
        let _ = machine_dir::set_aside(dir, folder);
    }
    Ok(Edited {
        config: stored,
        log_failure,
    })
}

/// The first Start of a fresh directory: under the lock it makes the key, adds the app as owner
/// under `client_name` with a new token (its hash only in `clients.json`), writes `config`, and
/// records `configured` (address `local file`) in `admin.log`. The file is written last, so a
/// failure leaves the directory fresh again. The connector started on it has no maintenance
/// window.
///
/// # Errors
/// [`LocalSetupError::NotFresh`] when the directory is set up already; otherwise as
/// [`update_config`].
pub fn provision_owner(
    dir: &Path,
    config: &ConnectorConfig,
    client_name: &str,
) -> Result<Provisioned, LocalSetupError> {
    let _lock = state_dir::lock(dir)?;
    if !is_fresh(dir) {
        return Err(LocalSetupError::NotFresh);
    }
    config.validate()?;
    config_file::check_one_machine(config)?;
    check_client_name(client_name).map_err(LocalSetupError::ClientName)?;
    let identity = identity::load_or_create(dir)?;
    let token = Token::generate().ok_or(LocalSetupError::NoRandom)?;
    let now = OffsetDateTime::now_utc();
    Clients::new(dir).add(client_name, Role::Owner, &token.sha256_hex(), now)?;
    let committed = config_file::store(dir, config)
        .map_err(LocalSetupError::from)
        .and_then(|()| {
            AdminLog::new(dir)
                .append(now, client_name, &AdminEvent::ConfiguredLocally)
                .map_err(LocalSetupError::AdminLog)
        });
    if let Err(e) = committed {
        // Back to a fresh directory, so the next Start can try again.
        let _ = std::fs::remove_file(dir.join(CONFIG_FILE));
        let _ = std::fs::remove_file(dir.join(CLIENTS_FILE));
        return Err(e);
    }
    Ok(Provisioned {
        token,
        spki: identity.spki,
    })
}
