//! What the desktop app does to a state directory before it starts a connector there, under the
//! connector's own lock (ADR 0107 decisions 4 to 6): write `connector.toml`, make the app the
//! owner of a fresh directory, and tell whether a connector holds the directory.

use std::path::Path;

use curvyo_connector_core::{ConfigError, ConnectorConfig, Role, check_client_name};
use time::OffsetDateTime;

use crate::admin_log::{AdminEvent, AdminLog};
use crate::clients::{CLIENTS_FILE, Clients, ClientsError};
use crate::config_file::{self, CONFIG_FILE, ConfigFileError};
use crate::identity::{self, IdentityError};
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
/// error and stays as it is: it is never overwritten as a whole.
///
/// # Errors
/// [`LocalSetupError`]: the lock is held, the file is invalid, the result breaks a rule, or the
/// write failed.
pub fn update_config(
    dir: &Path,
    edit: impl FnOnce(Option<ConnectorConfig>) -> ConnectorConfig,
) -> Result<ConnectorConfig, LocalSetupError> {
    let _lock = state_dir::lock(dir)?;
    let config = edit(config_file::load(dir)?);
    config.validate()?;
    config_file::store(dir, &config)?;
    Ok(config)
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
