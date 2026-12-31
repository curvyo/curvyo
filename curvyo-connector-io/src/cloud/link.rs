//! The cloud link's thread (`specs/yccg-cloud` adrs.md §d.2.5): dial, the member session of the
//! machine room, its channels, and the reconnect after a lost link or a refusal.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use curvyo_crypto_core::IdentityKeys;
use curvyo_sync_core::machine_member::{MachineMember, MemberKeyring, MemberOutput};
use curvyo_sync_core::{ChannelReason, Millis, RefusalReason};
use ring::rand::{SecureRandom, SystemRandom};
use rustls::RootCertStore;

use super::channels::Channels;
use super::files::{self, CloudLink, LinkState};
use super::keyring_store;
use super::runtime::{Checked, Control, Expect};
use super::tls_client::{self, CloudSocket};
use crate::admin_log::AdminEvent;
use crate::connector::Connector;
use curvyo_crypto_core::keyring::EntryHash;

/// The first wait after a lost link; it doubles up to [`BACKOFF_MAX`].
pub const BACKOFF_FIRST: Duration = Duration::from_secs(1);
/// The longest wait between two dials.
pub const BACKOFF_MAX: Duration = Duration::from_secs(60);
/// The wait after a refusal the cloud repeats until something changes there.
pub const REFUSED_RETRY: Duration = Duration::from_secs(60);
/// An admission that held this long sets the wait back to [`BACKOFF_FIRST`].
pub const STEADY: Duration = Duration::from_secs(60);
/// How long one read of the cloud's socket waits: how often the link looks at its channels.
const POLL: Duration = Duration::from_millis(20);

/// What ended one connection.
enum Ended {
    /// The connector shuts down.
    Shutdown,
    /// The socket closed, failed or went silent, or the relay neither admitted nor refused.
    Lost {
        /// The relay had admitted the connection for at least [`STEADY`].
        steady: bool,
    },
    /// The relay refused the connection.
    Refused(RefusalReason),
    /// The relay took the connector's self-removal; the link ends.
    Left,
    /// The cloud served another room than the enrolment's.
    Mismatch,
    /// The cloud served another room before this enrolment ever reached its own (nothing in
    /// `keyring.bin`) and no enrolment waits for the answer any more: `cloud/` is removed and the
    /// link ends (review S6).
    Abandoned,
}

/// How often one opener's refusal of one reason is written to `admin.log` (review S4).
const REFUSAL_LOG_EVERY: Duration = Duration::from_secs(60);
/// The most openers and reasons the refusal limit remembers; past it the table starts afresh.
const REFUSAL_LOG_KEYS: usize = 1_024;

/// The `channel-refused` lines of a link: at most one per opener and reason per minute, the next
/// one with the count of those left out.
#[derive(Default)]
pub(super) struct RefusalLog {
    seen: std::collections::HashMap<(curvyo_crypto_core::MemberId, &'static str), (Instant, u32)>,
}

impl RefusalLog {
    /// Whether a refusal at `now` is written, and with which count (1 plus the ones left out).
    fn admit(
        &mut self,
        member: curvyo_crypto_core::MemberId,
        reason: &'static str,
        now: Instant,
    ) -> Option<u32> {
        if self.seen.len() >= REFUSAL_LOG_KEYS && !self.seen.contains_key(&(member, reason)) {
            self.seen.clear();
        }
        match self.seen.get_mut(&(member, reason)) {
            Some((at, left_out)) if now.duration_since(*at) < REFUSAL_LOG_EVERY => {
                *left_out = left_out.saturating_add(1);
                None
            }
            Some((at, left_out)) => {
                let count = left_out.saturating_add(1);
                *at = now;
                *left_out = 0;
                Some(count)
            }
            None => {
                self.seen.insert((member, reason), (now, 0));
                Some(1)
            }
        }
    }
}

/// Everything the link thread needs.
pub(super) struct Link {
    pub connector: Arc<Connector>,
    pub state_dir: PathBuf,
    pub cloud: CloudLink,
    pub keys: IdentityKeys,
    pub roots: fn() -> RootCertStore,
    pub shutdown: Arc<AtomicBool>,
    /// Set when this link is stopped while the connector goes on (an enrolment moves it).
    pub stop: Arc<AtomicBool>,
    /// Requests of an enrolment.
    pub control: std::sync::mpsc::Receiver<Control>,
    /// A fresh enrolment's check at the first admission.
    pub expect: Option<Expect>,
    pub state: &'static str,
    /// The keyring across connections; `None` reads `keyring.bin` again (at the start, and
    /// after an append failed so memory never runs ahead of the file).
    pub ring: Option<MemberKeyring>,
    /// An append to `keyring.bin` failed on this connection.
    pub append_failed: bool,
    /// When the link was last lost after it was linked, for "online again after".
    pub lost_at: Option<Instant>,
    /// The next identity while a rotation waits (§d.2.9).
    pub next: Option<IdentityKeys>,
    /// The link dials as the next identity: its first admission renames `next-identity.key`.
    pub promote: bool,
    /// The `channel-refused` lines' limit.
    pub refusals: RefusalLog,
}

/// Text of a keyring whose genesis is not the enrolment's, on the console.
pub const MISMATCH_TEXT: &str = "Cloud: the cloud served another machine room than the one this \
     connector was enrolled in; no channel is taken";

/// Text of an enrolment abandoned because the cloud served another room (review S6).
pub const ABANDONED_TEXT: &str = "Cloud: the cloud never served the machine room this connector \
     was enrolled in; the enrolment is removed. Enrol again";

/// Text of a rollback (criterion 75), on the console and in the debug log.
pub const ROLLBACK_TEXT: &str = "Cloud: the cloud served an older member list than this connector \
     holds; no channel is taken";

fn entropy() -> [u8; 32] {
    let mut bytes = [0; 32];
    // A host without random bytes cannot open a channel; the handshake then fails, nothing else.
    let _ = SystemRandom::new().fill(&mut bytes);
    bytes
}

/// `wait` times a factor drawn uniformly in [0.5, 1.5).
fn jittered(wait: Duration) -> Duration {
    let mut bytes = [0; 4];
    let _ = SystemRandom::new().fill(&mut bytes);
    let factor = 0.5 + f64::from(u32::from_le_bytes(bytes)) / (f64::from(u32::MAX) + 1.0);
    wait.mul_f64(factor)
}

impl Link {
    fn stopping(&self) -> bool {
        self.shutdown.load(Ordering::Relaxed) || self.stop.load(Ordering::Relaxed)
    }

    /// Runs until shutdown, or until the cloud deleted the room or removed the connector.
    pub(super) fn run(mut self) {
        let mut wait = BACKOFF_FIRST;
        while !self.stopping() {
            self.set_state("connecting");
            let pause = match tls_client::dial(&self.cloud.url, (self.roots)(), POLL) {
                Err(e) => {
                    self.connector.notice(format!("Cloud: {e}"));
                    if let tls_client::DialError::Handshake { .. } = e {
                        self.set_state("certificate");
                    }
                    let pause = jittered(wait);
                    wait = (wait * 2).min(BACKOFF_MAX);
                    pause
                }
                Ok(socket) => match self.serve(socket) {
                    Ended::Shutdown | Ended::Left => return,
                    Ended::Mismatch if self.expect.is_some() => return,
                    Ended::Abandoned => {
                        self.abandon();
                        return;
                    }
                    // A cloud that serves another room is retried like a lost link.
                    ended @ (Ended::Mismatch | Ended::Lost { .. }) => {
                        if matches!(ended, Ended::Lost { steady: true }) {
                            wait = BACKOFF_FIRST;
                        }
                        let pause = jittered(wait);
                        wait = (wait * 2).min(BACKOFF_MAX);
                        pause
                    }
                    Ended::Refused(reason) => match self.refused(reason) {
                        Some(pause) => pause,
                        None => return,
                    },
                },
            };
            self.sleep(pause);
        }
    }

    /// The state a refusal leads to and the wait before the next dial; `None` for the two that
    /// end the link for good, written to `link.json`.
    fn refused(&mut self, reason: RefusalReason) -> Option<Duration> {
        if matches!(reason, RefusalReason::NotAMember | RefusalReason::Removed)
            && let Some(next) = self.next.take()
        {
            // An owner's app moved the room to the next identity and removed this one (§d.2.9):
            // dial again as the next identity; its admission makes it the identity.
            self.keys = next;
            self.promote = true;
            self.ring = None;
            return Some(BACKOFF_FIRST);
        }
        if self.promote && matches!(reason, RefusalReason::NotAMember | RefusalReason::Removed) {
            // The next identity is not in the room yet: it keeps trying, never `removed`.
            self.set_state("rotation-pending");
            return Some(jittered(BACKOFF_FIRST * 2));
        }
        let (word, end) = match reason {
            RefusalReason::Protocol => ("cloud-too-old", None),
            RefusalReason::AccountDisabled => ("owner-disabled", None),
            RefusalReason::LoginRequired => ("login-required", None),
            RefusalReason::Deleted => ("deleted", Some(LinkState::Deleted)),
            RefusalReason::NotAMember | RefusalReason::Removed => {
                ("removed", Some(LinkState::Removed))
            }
            _ => ("connecting", None),
        };
        self.set_state(word);
        let Some(state) = end else {
            return Some(jittered(REFUSED_RETRY));
        };
        self.cloud.state = state;
        if let Err(e) = files::store(&self.state_dir, &self.cloud) {
            self.connector
                .notice(format!("Cloud: cannot write the link: {e}"));
        }
        None
    }

    /// One state word on the console and in `admin.log`, when it changes.
    fn set_state(&mut self, word: &'static str) {
        if self.state == word {
            return;
        }
        let before = std::mem::replace(&mut self.state, word);
        self.connector.cloud_state(word);
        if before == "linked" {
            self.lost_at = Some(Instant::now());
        }
        let lost_for = if word == "linked" {
            self.lost_at.take().map(|at| at.elapsed())
        } else {
            None
        };
        let host = self
            .cloud
            .url
            .split_once("://")
            .map_or(self.cloud.url.as_str(), |(_, h)| h);
        if let Some(line) = super::words::line(before, word, host.trim_end_matches('/'), lost_for) {
            self.connector.notice(line);
        }
        self.connector.admin_event(
            "",
            &AdminEvent::CloudState {
                state: word,
                url: self.cloud.url.clone(),
            },
        );
    }

    fn sleep(&self, pause: Duration) {
        let until = Instant::now() + pause;
        while !self.stopping() && Instant::now() < until {
            std::thread::sleep(POLL.min(until.saturating_duration_since(Instant::now())));
        }
    }

    /// One connection: the member session and its channels until it ends. Every channel's
    /// session ends with it; a held or running job is untouched (J2).
    fn serve(&mut self, mut socket: CloudSocket) -> Ended {
        let start = Instant::now();
        let now = || Millis(u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX));
        let ring = match self.ring.take() {
            Some(ring) => ring,
            None => match keyring_store::load(&self.state_dir) {
                Ok(entries) => {
                    MemberKeyring::from_stored(entries).pinned(EntryHash(self.cloud.genesis))
                }
                Err(e) => {
                    self.connector.notice(format!("Cloud: {e}"));
                    return Self::lost(None);
                }
            },
        };
        let (mut member, hello) = MachineMember::start_with(
            self.keys.clone(),
            self.cloud.room,
            &self.cloud.url,
            ring,
            now(),
        );
        if self.next.is_some() {
            // While a rotation waits only an admin's channel is taken (§d.2.9).
            let _ = member.set_admins_only(true);
        }
        let mut channels = Channels::new(Arc::clone(&self.connector), Arc::clone(&self.shutdown));
        let mut admitted_at = None;
        let mut pending = hello;
        let mut leaving: Option<std::sync::mpsc::Sender<bool>> = None;
        let ended = loop {
            if let Some(ended) = self.carry(
                &mut socket,
                &mut member,
                &mut channels,
                pending,
                &mut admitted_at,
            ) {
                if let Some(answer) = leaving.take() {
                    let _ = answer.send(matches!(ended, Ended::Left));
                }
                break ended;
            }
            if self.stopping() {
                break Ended::Shutdown;
            }
            pending = match socket.read() {
                Ok(tungstenite::Message::Binary(bytes)) => member.receive(&bytes, now(), entropy()),
                Ok(tungstenite::Message::Close(_)) => break Self::lost(admitted_at),
                Ok(_) => Vec::new(),
                Err(tungstenite::Error::Io(e))
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    Vec::new()
                }
                Err(_) => break Self::lost(admitted_at),
            };
            pending.extend(member.tick(now()));
            self.take_control(&mut member, &mut pending, &mut leaving);
            for batch in self.connector.take_keyring() {
                match member.learn(&batch) {
                    Ok(out) => pending.extend(out),
                    Err(e) => self
                        .connector
                        .notice(format!("Cloud: keyring entries refused: {e}")),
                }
            }
            let (frames, gone) = channels.outgoing();
            for (channel, text) in frames {
                pending.extend(member.send(channel, &text));
            }
            for channel in gone {
                pending.extend(member.close(channel));
            }
        };
        channels.end_all();
        let _ = socket.close(None);
        let _ = socket.flush();
        if !self.append_failed {
            self.ring = Some(member.into_keyring());
        }
        self.append_failed = false;
        ended
    }

    /// The next identity was admitted: it is the identity from now on (§d.2.9).
    fn promote_admitted(&mut self) {
        if !self.promote {
            return;
        }
        match files::promote_next_identity(&self.state_dir) {
            Ok(()) => {
                self.promote = false;
                self.connector.set_rotation_next(None);
                self.connector
                    .notice("Cloud: the new cloud key is in use".to_owned());
            }
            Err(e) => self.connector.notice(format!("Cloud: {e}")),
        }
    }

    /// The requests of the runtime: a self-removal (`Leave`) and a waiting rotation.
    fn take_control(
        &mut self,
        member: &mut MachineMember,
        pending: &mut Vec<MemberOutput>,
        leaving: &mut Option<std::sync::mpsc::Sender<bool>>,
    ) {
        while let Ok(control) = self.control.try_recv() {
            match control {
                Control::Leave(answer) => match member.leave() {
                    Some(out) => {
                        *leaving = Some(answer);
                        pending.extend(out);
                    }
                    None => {
                        let _ = answer.send(false);
                    }
                },
                Control::Rotate(next) => {
                    self.next = Some(*next);
                    pending.extend(member.set_admins_only(true));
                    if member.is_admitted() {
                        self.set_state("rotation-pending");
                    }
                }
            }
        }
    }

    /// Whether the keyring's genesis is the one the enrolment named (the pure session takes no
    /// other root) and, in a fresh enrolment, the app of the sealed hello wrote it.
    fn genesis_matches(&self, member: &MachineMember) -> bool {
        let Some((hash, author)) = member.keyring().genesis() else {
            return false;
        };
        hash.0 == self.cloud.genesis && self.expect.as_ref().is_none_or(|e| e.app == author)
    }

    /// The cloud served another room: told to a waiting enrolment (which removes `cloud/`);
    /// with none waiting, an enrolment that never reached its room is abandoned, and a room this
    /// connector holds is dialled again like a lost link (review S6).
    fn mismatch(&mut self, member: &MachineMember) -> Ended {
        self.connector.notice(MISMATCH_TEXT.to_owned());
        self.append_failed = true;
        if let Some(expect) = self.expect.take()
            && expect.done.send(Checked::Mismatch).is_ok()
        {
            self.expect = Some(expect);
            return Ended::Mismatch;
        }
        if member.keyring().stored().is_empty() {
            return Ended::Abandoned;
        }
        Ended::Mismatch
    }

    /// An enrolment whose room the cloud never served: `cloud/` goes, `admin.log` says so, and
    /// the connector is in no cloud (review S6).
    fn abandon(&mut self) {
        self.connector
            .admin_event("", &AdminEvent::EnrolFailed { reason: "mismatch" });
        if let Err(e) = files::remove(&self.state_dir) {
            self.connector.notice(format!("Cloud: {e}"));
        }
        self.connector.cloud_forgotten();
        self.connector.notice(ABANDONED_TEXT.to_owned());
    }

    fn lost(admitted_at: Option<Instant>) -> Ended {
        Ended::Lost {
            steady: admitted_at.is_some_and(|at| at.elapsed() >= STEADY),
        }
    }

    /// Carries the member session's outputs: bytes to the relay, channel events to the table.
    fn carry(
        &mut self,
        socket: &mut CloudSocket,
        member: &mut MachineMember,
        channels: &mut Channels,
        outputs: Vec<MemberOutput>,
        admitted_at: &mut Option<Instant>,
    ) -> Option<Ended> {
        let mut queue = std::collections::VecDeque::from(outputs);
        while let Some(output) = queue.pop_front() {
            match output {
                MemberOutput::Send(bytes) => {
                    if socket.send(tungstenite::Message::binary(bytes)).is_err() {
                        return Some(Self::lost(*admitted_at));
                    }
                }
                MemberOutput::Admitted => {
                    *admitted_at = Some(Instant::now());
                    self.connector.cloud_known(member.keyring());
                    self.promote_admitted();
                    self.set_state(if self.next.is_some() || self.promote {
                        "rotation-pending"
                    } else {
                        "linked"
                    });
                    if let Some(expect) = self.expect.take() {
                        let owner = self.connector.cloud_owner_name();
                        let _ = expect.done.send(Checked::Admitted(owner));
                    }
                }
                MemberOutput::Left => return Some(Ended::Left),
                MemberOutput::Owner(name) => {
                    self.connector.cloud_owner(&name);
                    self.connector
                        .debug_notice(format!("Cloud: the machine room belongs to {name}"));
                }
                MemberOutput::Refused(reason) => return Some(Ended::Refused(reason)),
                MemberOutput::NotAdmitted | MemberOutput::Dead => {
                    return Some(Self::lost(*admitted_at));
                }
                MemberOutput::ChannelRefused { member, reason } => {
                    if let Some(count) = self.refusals.admit(member, reason, Instant::now()) {
                        self.connector.admin_event(
                            "",
                            &AdminEvent::ChannelRefused {
                                member: crate::hex::encode(&member.0[..4]),
                                reason,
                                count,
                            },
                        );
                    }
                }
                MemberOutput::ChannelReady {
                    channel,
                    identity,
                    role,
                } => channels.open(channel, identity, role),
                MemberOutput::Frame { channel, text } => {
                    if !channels.frame(channel, text) {
                        channels.ended(channel);
                        queue.extend(member.close(channel));
                    }
                }
                MemberOutput::Priority { channel, text } => {
                    if let Some(answers) = channels.priority(channel, &text) {
                        for answer in answers {
                            queue.extend(member.send(channel, &answer));
                        }
                    } else {
                        channels.ended(channel);
                        queue.extend(member.close_with(channel, ChannelReason::Protocol));
                    }
                }
                MemberOutput::ChannelEnded { channel } => channels.ended(channel),
                MemberOutput::Persist(entries) => {
                    if !self.genesis_matches(member) {
                        return Some(self.mismatch(member));
                    }
                    if let Err(e) = keyring_store::append(&self.state_dir, &entries) {
                        self.connector.notice(format!("Cloud: {e}"));
                        self.append_failed = true;
                        return Some(Self::lost(*admitted_at));
                    }
                    self.connector.cloud_known(member.keyring());
                }
                MemberOutput::Removed(gone) => {
                    self.connector.revoke_member(&crate::hex::encode(&gone.0));
                }
                MemberOutput::Mismatch => return Some(self.mismatch(member)),
                MemberOutput::Rollback => {
                    self.connector.notice(ROLLBACK_TEXT.to_owned());
                    self.set_state("connecting");
                    return Some(Self::lost(*admitted_at));
                }
            }
        }
        match socket.flush() {
            Ok(()) => None,
            Err(tungstenite::Error::Io(e)) if e.kind() == std::io::ErrorKind::WouldBlock => None,
            Err(_) => Some(Self::lost(*admitted_at)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wait_is_jittered_between_half_and_one_and_a_half_times() {
        for _ in 0..200 {
            let pause = jittered(Duration::from_secs(10));
            assert!(pause >= Duration::from_secs(5) && pause < Duration::from_secs(15));
        }
    }
}
