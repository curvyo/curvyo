//! The connector's enrolment in a machine room (`specs/yccg-cloud` adrs.md §d.2.4, §d.2.6;
//! criteria 67, 77, 89): an owner's `Enrol` opens a pairing slot on the cloud, the code and the
//! check words go back to the asking connection, and the app's sealed machine welcome makes the
//! connector a member of the room it founded.
//!
//! One thread per enrolment; the asking session reads its answers from [`Enrolment`]. The
//! `cloud/` folder is written in one step only after the welcome, so a failed or cancelled
//! enrolment leaves nothing. `replace` first rotates the LAN credentials, then writes the
//! connector's self-removal in the old room and deletes the old `cloud/`.

use std::fmt::Write as _;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use curvyo_connector_core::cloud::EnrolFailure;
use curvyo_connector_core::{Message, Role, Secret};
use curvyo_crypto_core::IdentityKeys;
use curvyo_sync_core::{
    PairEvent, PairFailure, PairOpener, PairOutput, RefusalReason, RoomId, check_encrypted,
};
use ring::rand::{SecureRandom, SystemRandom};
use zeroize::Zeroize as _;

use super::files::{self, CloudLink, LinkState};
use super::runtime::{self, Checked, Expect};
use super::tls_client::{self, CloudSocket};
use crate::admin_log::AdminEvent;
use crate::connector::{Closing, Connector};

/// How long the enrolment waits after the welcome for the first admission to the room; a cloud
/// unreachable then leaves the enrolment in place (state `connecting`).
pub const ENROL_WAIT: Duration = Duration::from_secs(30);
/// The relay's slot lives 5 minutes; past this the enrolment ends `expired` on its own.
const CODE_WAIT: Duration = Duration::from_secs(5 * 60 + 15);
const POLL: Duration = Duration::from_millis(20);

/// A running enrolment as its session holds it: the answers in order, the last one `Enrolled`
/// or `EnrolFailed`. Dropping it cancels the enrolment (the asking connection closed).
pub struct Enrolment {
    /// The answers for the asking connection.
    pub messages: Receiver<Message>,
    cancel: Arc<AtomicBool>,
}

impl Enrolment {
    /// `CancelEnrol`: the slot closes and the answer is `EnrolFailed{cancelled}`.
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

impl Drop for Enrolment {
    fn drop(&mut self) {
        self.cancel();
    }
}

fn failed(reason: EnrolFailure) -> Message {
    let busy = Vec::new();
    Message::EnrolFailed { reason, busy }
}

/// Starts an enrolment for the owner `by` (`role` is the caller's, for the rotation of a move).
///
/// # Errors
/// The one answer when it cannot start: outside configured mode, a plain address, an enrolled
/// connector without `replace`, or a job held or running.
pub fn begin(
    connector: &Arc<Connector>,
    url: &str,
    replace: bool,
    (by, role): (&str, Role),
) -> Result<Enrolment, Box<Message>> {
    let Some(state_dir) = runtime::state_dir(connector).filter(|_| connector.config().is_some())
    else {
        return Err(Box::new(Message::Error {
            code: curvyo_connector_core::ErrorCode::WrongState,
            message: "The connector enrols once it is configured.".to_owned(),
        }));
    };
    let url = curvyo_sync_core::normalize_server_address(url).unwrap_or_else(|| url.to_owned());
    if check_encrypted(&url).is_err() {
        return Err(Box::new(failed(EnrolFailure::NotEncrypted)));
    }
    if files::enrolled(&state_dir) && !replace {
        return Err(Box::new(failed(EnrolFailure::AlreadyEnrolled)));
    }
    // Closed first, asked then: no job starts until the old room is left.
    let closing = connector.close_for_starts();
    let hubs = connector.hubs();
    let busy: Vec<String> = hubs
        .iter()
        .filter(|hub| crate::connector::job_in_hand(hub.state()))
        .map(|hub| hub.name())
        .collect();
    if !busy.is_empty() {
        // One machine needs no name, and its answer stays as it was.
        let busy = if hubs.len() > 1 { busy } else { Vec::new() };
        let reason = EnrolFailure::JobRunning;
        return Err(Box::new(Message::EnrolFailed { reason, busy }));
    }
    let (answers, messages) = channel();
    let cancel = Arc::new(AtomicBool::new(false));
    let job = Job {
        connector: Arc::clone(connector),
        state_dir,
        url,
        replace,
        by: by.to_owned(),
        role,
        answers,
        cancel: Arc::clone(&cancel),
        old_owner: std::sync::Mutex::new(String::new()),
    };
    std::thread::Builder::new()
        .name("cloud-enrol".to_owned())
        .spawn(move || job.run(closing))
        .map_err(|_| Box::new(failed(EnrolFailure::Unreachable)))?;
    Ok(Enrolment { messages, cancel })
}

struct Job {
    connector: Arc<Connector>,
    state_dir: std::path::PathBuf,
    url: String,
    replace: bool,
    by: String,
    role: Role,
    answers: Sender<Message>,
    cancel: Arc<AtomicBool>,
    /// The owner the old room named before a move, for the console line.
    old_owner: std::sync::Mutex<String>,
}

/// The `EnrolFailed` reason of a pairing that ended without the welcome.
fn failure_of(failure: PairFailure) -> EnrolFailure {
    match failure {
        PairFailure::Refused(RefusalReason::Expired) => EnrolFailure::Expired,
        PairFailure::Refused(RefusalReason::Locked) | PairFailure::Locked => {
            EnrolFailure::WrongCode
        }
        PairFailure::Refused(RefusalReason::Protocol) => EnrolFailure::CloudTooOld,
        PairFailure::Cancelled => EnrolFailure::Cancelled,
        PairFailure::Unauthentic | PairFailure::Protocol | PairFailure::WrongCode => {
            EnrolFailure::Mismatch
        }
        PairFailure::Refused(_) | PairFailure::Gone => EnrolFailure::Unreachable,
    }
}

fn word(reason: EnrolFailure) -> &'static str {
    match reason {
        EnrolFailure::Expired => "expired",
        EnrolFailure::WrongCode => "wrong-code",
        EnrolFailure::Mismatch => "mismatch",
        EnrolFailure::NotEncrypted => "not-encrypted",
        EnrolFailure::CloudTooOld => "cloud-too-old",
        EnrolFailure::Cancelled => "cancelled",
        EnrolFailure::JobRunning => "job-running",
        EnrolFailure::AlreadyEnrolled => "already-enrolled",
        EnrolFailure::Unreachable => "unreachable",
    }
}

/// What the pairing gave.
struct Welcomed {
    app: curvyo_crypto_core::Identity,
    label: String,
    room: RoomId,
    genesis: [u8; 32],
}

impl Job {
    fn send(&self, message: Message) {
        let _ = self.answers.send(message);
    }

    fn fail(&self, reason: EnrolFailure) {
        self.connector.admin_event(
            &self.by,
            &AdminEvent::EnrolFailed {
                reason: word(reason),
            },
        );
        self.send(failed(reason));
    }

    fn stopping(&self) -> bool {
        self.cancel.load(Ordering::Relaxed) || with_shutdown(&self.connector)
    }

    /// `closing` ends when the old room is left: the pairing that follows waits for a person and
    /// touches no job.
    fn run(self, closing: Closing) {
        self.connector.admin_event(
            &self.by,
            &AdminEvent::Enrol {
                url: self.url.clone(),
            },
        );
        if self.replace && files::enrolled(&self.state_dir) && !self.move_out() {
            return;
        }
        drop(closing);
        let mut entropy = [0; 64];
        let mut scalar = [0; 32];
        let random = SystemRandom::new();
        if random.fill(&mut entropy).is_err() || random.fill(&mut scalar).is_err() {
            self.fail(EnrolFailure::Unreachable);
            return;
        }
        let keys = IdentityKeys::from_entropy(&entropy);
        let outcome = self.pair(keys.clone(), scalar);
        scalar.zeroize();
        match outcome {
            Ok(welcomed) => self.finish(&welcomed, keys, &entropy),
            Err(reason) => self.fail(reason),
        }
        entropy.zeroize();
    }

    /// `replace`: the LAN half of Rotate credentials (the caller gets a fresh token), the
    /// self-removal in the old room, the old `cloud/` deleted. False when the enrolment ends.
    fn move_out(&self) -> bool {
        match self.connector.rotate(&self.by, self.role, true) {
            Ok(rotation) => self.send(Message::Rotated {
                token: rotation.token.map(|t| Secret::new(t.to_hex().to_string())),
                spki_sha256: rotation.spki.to_hex(),
                identity_next: None,
                unpaired: rotation.unpaired,
            }),
            Err(e) => {
                self.send(Message::Error {
                    code: curvyo_connector_core::ErrorCode::WrongState,
                    message: format!("Could not rotate the credentials: {e}."),
                });
                return false;
            }
        }
        let room = files::load(&self.state_dir)
            .ok()
            .flatten()
            .map(|(link, _)| crate::hex::encode(&link.room.0[..4]))
            .unwrap_or_default();
        let owner = self.connector.cloud_owner_name();
        if let Ok(mut old) = self.old_owner.lock() {
            *old = owner;
        }
        let told = runtime::leave(&self.connector);
        runtime::halt(&self.connector);
        self.connector
            .admin_event(&self.by, &AdminEvent::CloudLeft { room, told });
        if let Err(e) = files::remove(&self.state_dir) {
            self.connector.notice(format!("Cloud: {e}"));
            self.fail(EnrolFailure::Unreachable);
            return false;
        }
        self.connector.cloud_forgotten();
        true
    }

    /// The pairing as the slot's opener until the app's machine welcome.
    fn pair(&self, keys: IdentityKeys, scalar: [u8; 32]) -> Result<Welcomed, EnrolFailure> {
        let Some(roots) = runtime::roots(&self.connector) else {
            return Err(EnrolFailure::Unreachable);
        };
        let label = self
            .connector
            .config()
            .map_or_else(|| "Connector".to_owned(), |c| c.name.clone());
        let lan_spki = self
            .connector
            .config()
            .and_then(|c| c.listen_addr())
            .filter(|a| !a.ip().is_loopback())
            .map(|_| *self.connector.spki().as_bytes());
        let mut opener = PairOpener::machine(&self.url, keys, &label, lan_spki, scalar)
            .map_err(|_| EnrolFailure::NotEncrypted)?;
        let mut socket = tls_client::dial(&self.url, roots(), POLL).map_err(|e| {
            self.connector.notice(format!("Cloud: {e}"));
            EnrolFailure::Unreachable
        })?;
        let started = Instant::now();
        let mut pending = opener.start().map_err(|_| EnrolFailure::Unreachable)?;
        let result = loop {
            if let Some(result) = self.carry(&mut socket, pending) {
                break result;
            }
            if self.stopping() {
                pending = opener.cancel();
                let _ = self.carry(&mut socket, pending);
                break Err(EnrolFailure::Cancelled);
            }
            if started.elapsed() >= CODE_WAIT {
                break Err(EnrolFailure::Expired);
            }
            pending = match socket.read() {
                Ok(tungstenite::Message::Binary(bytes)) => opener.receive(&bytes),
                Ok(tungstenite::Message::Close(_)) => opener.closed(),
                Ok(_) => Vec::new(),
                Err(tungstenite::Error::Io(e))
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    Vec::new()
                }
                Err(_) => opener.closed(),
            };
        };
        let _ = socket.close(None);
        let _ = socket.flush();
        result
    }

    /// Carries the opener's outputs; `Some` once the pairing ended.
    fn carry(
        &self,
        socket: &mut CloudSocket,
        outputs: Vec<PairOutput>,
    ) -> Option<Result<Welcomed, EnrolFailure>> {
        let mut ended = None;
        for output in outputs {
            match output {
                PairOutput::Send(bytes) => {
                    if socket.send(tungstenite::Message::binary(bytes)).is_err() {
                        return Some(Err(EnrolFailure::Unreachable));
                    }
                }
                PairOutput::Close => {}
                PairOutput::Event(event) => {
                    if let Some(result) = self.on_event(event) {
                        ended = Some(result);
                    }
                }
            }
        }
        match socket.flush() {
            Ok(()) => ended,
            Err(tungstenite::Error::Io(e)) if e.kind() == std::io::ErrorKind::WouldBlock => ended,
            Err(_) => Some(ended.unwrap_or(Err(EnrolFailure::Unreachable))),
        }
    }

    fn on_event(&self, event: PairEvent) -> Option<Result<Welcomed, EnrolFailure>> {
        match event {
            PairEvent::Code { code, expires_in_s } => {
                self.connector
                    .admin_event(&self.by, &AdminEvent::EnrolCodeIssued);
                self.send(Message::EnrolCode {
                    code: Secret::new(code),
                    expires_in_s,
                });
                None
            }
            PairEvent::Compare { peer, label, words } => {
                self.send(Message::EnrolCheck {
                    words: words.iter().map(|w| (*w).to_owned()).collect(),
                    app_fingerprint: peer.fingerprint(),
                    app_name: Some(label),
                });
                None
            }
            PairEvent::Enrolled {
                peer,
                label,
                room,
                genesis_hash,
            } => Some(Ok(Welcomed {
                app: peer,
                label,
                room: RoomId::from(room),
                genesis: genesis_hash,
            })),
            PairEvent::Failed(failure) => Some(Err(failure_of(failure))),
            PairEvent::WrongCode { .. } | PairEvent::JoinerLeft | PairEvent::Paired { .. } => None,
        }
    }

    /// The welcome came: `cloud/` in one step, the link started, and the room checked at the
    /// first admission.
    fn finish(&self, welcomed: &Welcomed, keys: IdentityKeys, entropy: &[u8; 64]) {
        let link = CloudLink {
            url: self.url.clone(),
            room: welcomed.room,
            genesis: welcomed.genesis,
            state: LinkState::Linked,
        };
        if let Err(e) = files::install(&self.state_dir, &link, entropy) {
            self.connector.notice(format!("Cloud: {e}"));
            self.fail(EnrolFailure::Unreachable);
            return;
        }
        let (done, checked) = channel();
        let expect = Expect {
            app: welcomed.app.member,
            done,
        };
        self.connector.cloud_enrolled(&link.url, &link.room.0);
        runtime::launch(&self.connector, link, (keys, None), Some(expect));
        let room_short = crate::hex::encode(&welcomed.room.0[..4]);
        match checked.recv_timeout(ENROL_WAIT) {
            Ok(Checked::Mismatch) => {
                runtime::halt(&self.connector);
                let _ = files::remove(&self.state_dir);
                self.connector.cloud_forgotten();
                self.fail(EnrolFailure::Mismatch);
            }
            Ok(Checked::Admitted(owner)) => self.enrolled(room_short, owner, welcomed),
            // Unreachable after the welcome: the enrolment stays, the link keeps dialling.
            Err(_) => self.enrolled(room_short, String::new(), welcomed),
        }
    }

    fn enrolled(&self, room_short: String, owner: String, welcomed: &Welcomed) {
        self.connector.admin_event(
            &self.by,
            &AdminEvent::Enrolled {
                room: room_short.clone(),
                app: welcomed.app.fingerprint(),
            },
        );
        // ux-notes 22.12: "Cloud: enrolled by <device>, owner <name>[; the binding to <old> ended]".
        let mut line = format!("Cloud: enrolled by {}", welcomed.label);
        if !owner.is_empty() {
            let _ = write!(line, ", owner {owner}");
        }
        let old = self.old_owner.lock().map(|o| o.clone()).unwrap_or_default();
        if !old.is_empty() {
            let _ = write!(line, "; the binding to {old} ended");
        }
        self.connector.notice(line);
        self.send(Message::Enrolled { room_short, owner });
    }
}

fn with_shutdown(connector: &Connector) -> bool {
    runtime::shutting_down(connector)
}
