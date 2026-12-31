//! The cloud link as the connector holds it in configured mode (`specs/yccg-cloud` adrs.md §d.2.4 to
//! §d.2.6): where the `cloud/` folder is, the link thread that runs now, and the calls an
//! enrolment makes on it (start after the welcome, the self-removal before a move, the stop).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use curvyo_crypto_core::{IdentityKeys, MemberId};
use rustls::RootCertStore;

use super::files::CloudLink;
use super::link::Link;
use crate::connector::Connector;

/// The most a move waits for the relay to take the connector's self-removal (§d.2.6).
pub const LEAVE_WAIT: Duration = Duration::from_secs(10);

/// What the connector holds: set once by [`super::start`] in configured mode.
pub struct Runtime {
    pub(super) state_dir: PathBuf,
    pub(super) roots: fn() -> RootCertStore,
    pub(super) shutdown: Arc<AtomicBool>,
    running: Option<Running>,
}

struct Running {
    stop: Arc<AtomicBool>,
    control: Sender<Control>,
    thread: JoinHandle<()>,
}

/// A request to the link thread.
pub(super) enum Control {
    /// Write the self-removal and answer whether the relay took it.
    Leave(Sender<bool>),
    /// A rotation waits: only admin channels from now on, and this identity takes over once
    /// an owner's app has moved the room to it (§d.2.9).
    Rotate(Box<IdentityKeys>),
}

/// A fresh enrolment's check at the first admission (§d.2.4 step 5).
pub(super) struct Expect {
    /// The app of the sealed hello, which must be the genesis entry's author.
    pub app: MemberId,
    /// Where the result goes.
    pub done: Sender<Checked>,
}

/// The result of [`Expect`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Checked {
    /// The room is the welcome's; the connector is admitted. The owner the cloud named, empty
    /// when it names none.
    Admitted(String),
    /// The cloud served another room's keyring than the welcome named.
    Mismatch,
}

impl Runtime {
    pub(super) fn new(
        state_dir: PathBuf,
        roots: fn() -> RootCertStore,
        shutdown: Arc<AtomicBool>,
    ) -> Self {
        Self {
            state_dir,
            roots,
            shutdown,
            running: None,
        }
    }
}

fn with<T>(connector: &Connector, f: impl FnOnce(&mut Option<Runtime>) -> T) -> T {
    let mut guard = connector
        .cloud_runtime
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    f(&mut guard)
}

/// The state directory of the runtime; `None` outside configured mode.
pub(super) fn state_dir(connector: &Connector) -> Option<PathBuf> {
    with(connector, |rt| rt.as_ref().map(|r| r.state_dir.clone()))
}

/// The certificate roots of the runtime.
pub(super) fn roots(connector: &Connector) -> Option<fn() -> RootCertStore> {
    with(connector, |rt| rt.as_ref().map(|r| r.roots))
}

/// Starts the link thread for `cloud` (a running one is stopped first).
pub(super) fn launch(
    connector: &Arc<Connector>,
    cloud: CloudLink,
    (keys, next): (IdentityKeys, Option<IdentityKeys>),
    expect: Option<Expect>,
) -> bool {
    halt(connector);
    let Some((state_dir, roots, shutdown)) = with(connector, |rt| {
        rt.as_ref()
            .map(|r| (r.state_dir.clone(), r.roots, Arc::clone(&r.shutdown)))
    }) else {
        return false;
    };
    let stop = Arc::new(AtomicBool::new(false));
    let (control, requests): (Sender<Control>, Receiver<Control>) = channel();
    let link = Link {
        connector: Arc::clone(connector),
        state_dir,
        cloud,
        keys,
        roots,
        shutdown,
        stop: Arc::clone(&stop),
        control: requests,
        expect,
        state: "",
        ring: None,
        append_failed: false,
        lost_at: None,
        next,
        promote: false,
        refusals: super::link::RefusalLog::default(),
    };
    let Ok(thread) = std::thread::Builder::new()
        .name("cloud-link".to_owned())
        .spawn(move || link.run())
    else {
        return false;
    };
    with(connector, |rt| {
        if let Some(rt) = rt.as_mut() {
            rt.running = Some(Running {
                stop,
                control,
                thread,
            });
        }
    });
    true
}

/// Asks the running link to write the self-removal; whether the relay took it within
/// [`LEAVE_WAIT`]. `false` without a link or when it is not admitted.
pub(super) fn leave(connector: &Connector) -> bool {
    let (answer, result) = channel();
    let sent = with(connector, |rt| {
        rt.as_ref()
            .and_then(|r| r.running.as_ref())
            .is_some_and(|r| r.control.send(Control::Leave(answer)).is_ok())
    });
    sent && result.recv_timeout(LEAVE_WAIT).unwrap_or(false)
}

/// Rotate credentials' cloud half (§d.2.9, criterion 80): a new cloud identity in
/// `cloud/next-identity.key`, the link told; the identity's 128 hex for `Rotated.identity_next`.
/// A rotation that waits already keeps its identity. `None` when the connector is in no cloud.
pub(crate) fn rotate(connector: &Connector) -> Option<String> {
    use ring::rand::SecureRandom as _;
    use zeroize::Zeroize as _;
    let state_dir = state_dir(connector)?;
    if !super::files::enrolled(&state_dir) {
        return None;
    }
    if let Some(next) = connector.rotation_next() {
        return Some(next);
    }
    let mut entropy = [0; 64];
    ring::rand::SystemRandom::new().fill(&mut entropy).ok()?;
    let stored = super::files::store_next_identity(&state_dir, &entropy);
    let keys = IdentityKeys::from_entropy(&entropy);
    entropy.zeroize();
    if let Err(e) = stored {
        connector.notice(format!("Cloud: {e}"));
        return None;
    }
    let next = identity_hex(&keys);
    connector.set_rotation_next(Some(next.clone()));
    with(connector, |rt| {
        if let Some(running) = rt.as_ref().and_then(|r| r.running.as_ref()) {
            let _ = running.control.send(Control::Rotate(Box::new(keys)));
        }
    });
    Some(next)
}

/// An identity as `Rotated.identity_next` and `Welcome.rotation_next` carry it: its 64 bytes
/// (signing key, then agreement key) in lower-case hex.
pub(super) fn identity_hex(keys: &IdentityKeys) -> String {
    crate::hex::encode(&keys.identity().to_bytes())
}

/// The fingerprint (`0096`'s 16-character form) of an identity in `identity_hex`'s form; `None`
/// for another text.
#[must_use]
pub fn fingerprint_of(hex: &str) -> Option<String> {
    let bytes: [u8; 64] = crate::hex::decode(hex)?.try_into().ok()?;
    Some(curvyo_crypto_core::Identity::from_bytes(&bytes).fingerprint())
}

/// Stops the link thread and waits for it; nothing without one.
pub(super) fn halt(connector: &Connector) {
    let running = with(connector, |rt| rt.as_mut().and_then(|r| r.running.take()));
    if let Some(running) = running {
        running.stop.store(true, Ordering::Relaxed);
        let _ = running.thread.join();
    }
}

/// Waits for the link thread at the connector's end (the shutdown flag is set already).
pub fn join(connector: &Connector) {
    halt(connector);
}

/// Whether the connector ends (the shutdown flag of the runtime).
pub(super) fn shutting_down(connector: &Connector) -> bool {
    with(connector, |rt| {
        rt.as_ref()
            .is_some_and(|r| r.shutdown.load(Ordering::Relaxed))
    })
}
