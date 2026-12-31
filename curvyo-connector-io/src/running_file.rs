//! `running.json`: what the running connector listens on, for the app on its computer, because
//! `connector.toml` may name another port for the next start (`specs/0177` MM17, criterion 59).

use std::net::SocketAddr;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::identity::write_private;

/// The file's name in the state directory.
pub const RUNNING_FILE: &str = "running.json";

/// What the running connector started with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Running {
    /// The address it is bound to.
    pub listen: SocketAddr,
    /// Whether it announces itself on the local network.
    pub advertise: bool,
}

impl Running {
    /// What the connector running on `dir` started with; `None` when no connector holds the lock,
    /// so a file left by a crash counts for nothing, or when the file cannot be read.
    #[must_use]
    pub fn read(dir: &Path) -> Option<Self> {
        // The file first: without one the lock is not even tried.
        let bytes = std::fs::read(dir.join(RUNNING_FILE)).ok()?;
        let running = serde_json::from_slice(&bytes).ok()?;
        crate::local_setup::is_held(dir).then_some(running)
    }

    /// Writes the file; the caller holds the state lock.
    pub(crate) fn write(&self, dir: &Path) -> std::io::Result<()> {
        write_private(&dir.join(RUNNING_FILE), &serde_json::to_vec(self)?)
    }
}

/// Deletes the file; the caller holds the state lock. The app does it too before it starts a
/// connector: a file a crash left would have it try the lock the connector is about to take.
pub(crate) fn remove(dir: &Path) {
    // What stays is not read once the lock is free, and the next holder tries again.
    let _ = std::fs::remove_file(dir.join(RUNNING_FILE));
}
