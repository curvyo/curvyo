//! Why a connector does not start.

use std::net::SocketAddr;
use std::path::PathBuf;

use crate::clients::ClientsError;
use crate::config_file::ConfigFileError;
use crate::identity::IdentityError;
use crate::state_dir::StateDirError;

/// Why the server did not start.
#[derive(Debug, thiserror::Error)]
pub enum ServerError {
    /// The state directory is held by another connector or cannot be used.
    #[error(transparent)]
    StateDir(#[from] StateDirError),
    /// `connector.toml` is unreadable, damaged or invalid; the start is refused (addendum D8).
    #[error("{}: {source}", .path.display())]
    Config {
        /// The file.
        path: PathBuf,
        /// The fault.
        source: ConfigFileError,
    },
    /// `connector.toml` names a machine that was removed.
    #[error(transparent)]
    Machine(crate::machine_dir::FolderError),
    /// The key file.
    #[error(transparent)]
    Identity(#[from] IdentityError),
    /// The list of paired apps.
    #[error(transparent)]
    Clients(#[from] ClientsError),
    /// The TLS setup.
    #[error("TLS setup failed: {0}")]
    Tls(#[from] rustls::Error),
    /// The address could not be bound.
    #[error("cannot listen on {addr}: {source}")]
    Bind {
        /// The address.
        addr: SocketAddr,
        /// The cause.
        source: std::io::Error,
    },
    /// No random bytes for the pairing code.
    #[error("no random bytes are available")]
    Random,
    /// The cloud link's files or address (`specs/yccg-cloud` criteria 79, 125).
    #[error(transparent)]
    Cloud(#[from] crate::cloud::CloudError),
}
