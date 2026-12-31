//! The connector's one outbound link to its machine room in the Curvyo cloud (`specs/yccg-cloud`
//! adrs.md §d.2.5, plan D2b): started in configured mode when `cloud/link.json` says `linked`.
//!
//! The link never touches a held or running job: a lost link ends the channels' sessions as a
//! LAN socket's end does (J1, J2), and nothing it receives is a machine command except what an
//! authenticated member sends inside its Noise channel.

mod channels;
mod enrol;
pub mod files;
pub mod keyring_store;
mod link;
pub mod runtime;
pub mod tls_client;
mod words;

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

pub use curvyo_sync_core::{
    NOT_ENCRYPTED_TEXT, PlainAddress, RoomId, check_encrypted, normalize_server_address,
};
use rustls::RootCertStore;

pub use channels::SESSION_BACKLOG;
pub use enrol::{ENROL_WAIT, Enrolment, begin as begin_enrolment};
pub use files::{CloudFileError, CloudLink, LinkState};
pub use link::{
    ABANDONED_TEXT, BACKOFF_FIRST, BACKOFF_MAX, MISMATCH_TEXT, REFUSED_RETRY, ROLLBACK_TEXT, STEADY,
};
pub use runtime::{LEAVE_WAIT, fingerprint_of, join};

use crate::connector::Connector;

/// Why the cloud link does not start; the connector's start is refused.
#[derive(Debug, thiserror::Error)]
pub enum CloudError {
    /// A `cloud/` file is unreadable, too open or damaged (criterion 79).
    #[error(transparent)]
    Files(#[from] CloudFileError),
    /// `link.json` names a plain address to another computer (criterion 125's text).
    #[error(transparent)]
    NotEncrypted(#[from] PlainAddress),
}

/// Checks the `cloud/` files and the address before the connector binds anything.
///
/// # Errors
/// As [`start`].
pub fn check(state_dir: &Path) -> Result<(), CloudError> {
    if let Some((link, _)) = files::load(state_dir)? {
        check_encrypted(&link.url)?;
        keyring_store::load(state_dir)?;
        files::load_next_identity(state_dir)?;
    }
    Ok(())
}

/// Gives the connector its cloud runtime (a service: an enrolment can start a link once the connector
/// is configured) and, in configured mode, starts the link of `state_dir` when it is enrolled and `linked`; no link when it is not
/// enrolled, or the cloud deleted the room or removed the connector (one console line).
/// [`join`] waits for the link thread at the end.
///
/// # Errors
/// [`CloudError`] before any byte is sent: a damaged or open file, a plain address.
pub fn start(
    connector: &Arc<Connector>,
    state_dir: &Path,
    roots: fn() -> RootCertStore,
    shutdown: &Arc<AtomicBool>,
    configured: bool,
) -> Result<(), CloudError> {
    connector.set_cloud_runtime(runtime::Runtime::new(
        state_dir.to_owned(),
        roots,
        Arc::clone(shutdown),
    ));
    if !configured {
        return Ok(());
    }
    let Some((link, keys)) = files::load(state_dir)? else {
        return Ok(());
    };
    check_encrypted(&link.url)?;
    connector.cloud_enrolled(&link.url, &link.room.0);
    let host = link
        .url
        .split_once("://")
        .map_or(link.url.as_str(), |(_, h)| h);
    if link.state != LinkState::Linked {
        if let Some(line) = words::line("", link.state.word(), host.trim_end_matches('/'), None) {
            connector.notice(line);
        }
        return Ok(());
    }
    connector.notice(format!("Cloud: {}", host.trim_end_matches('/')));
    let next = files::load_next_identity(state_dir)?;
    if let Some(next) = &next {
        connector.set_rotation_next(Some(runtime::identity_hex(next)));
    }
    runtime::launch(connector, link, (keys, next), None);
    Ok(())
}
