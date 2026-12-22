//! A client's session with the relay (ADR 0031 decisions 5 to 10): handshake, cursor, outbox,
//! sealing at send time, liveness and reconnect, snapshot trigger, presence, joining, removal.
//!
//! Sans-I/O: the caller opens and closes the socket when told ([`ClientOutput::Connect`],
//! [`ClientOutput::Close`]), feeds received messages and the time in, sends the bytes that come
//! out, and applies the [`SessionEvent`]s to its document. No document type appears here.

mod account;
mod answers;
mod api;
mod confirm;
mod inbound;
mod keys;
mod link;
mod outgoing;
mod presence;
mod probe;
mod share_verdict;

use std::collections::{BTreeMap, VecDeque};

use curvyo_crypto_core::keyring::{Entry, Keyring};
use curvyo_crypto_core::{EpochKey, InviteKey, MemberId};

use crate::entropy::Entropy;
use crate::frame::{ClientFrame, ConnectionId, LinkKind, NackReason, PROTOCOL_VERSION, RoomId};
use crate::time::Millis;
pub use answers::{FullCause, full_cause};
pub use api::{
    ClientOutput, InviteSecret, SessionConfig, SessionError, SessionEvent, SessionStart,
};
use confirm::Confirmation;
pub use confirm::{PendingAct, PendingKind};
use inbound::Incoming;
use keys::Keys;
use link::Link;
use outgoing::OutItem;
use presence::Presence;
pub use probe::{ProbeError, ProbeVerdict, RoomProbe};
pub use share_verdict::ShareSnapshot;
use share_verdict::ShareState;

/// A room log longer than this many records since its snapshot asks for a new one (adrs.md
/// decision 8, Proposal).
pub const SNAPSHOT_RECORDS: u64 = 500;
/// How long after a `Nack` the session sends the records the relay did not store again.
pub const NACK_RETRY_MS: u64 = 1_000;
/// How long a push the relay refused as `full` is held before it is sent again, when no
/// `Usage` showed room for it sooner (ADR 17n3 notes 2026-12-13, Proposal).
pub const FULL_RETRY_MS: u64 = 60_000;
/// A room log larger than this many bytes since its snapshot asks for a new one.
pub const SNAPSHOT_BYTES: u64 = 4 * 1024 * 1024;

/// How the session started, as far as it still matters.
enum Start {
    Member,
    Share { genesis: Entry, uploaded: bool },
    Join { key: InviteKey, claimed: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Idle { retry_at: Millis },
    Connecting,
    Handshake,
    Joined { caught_up: bool },
    Ended,
}

/// Whether an invite joiner still waits for the room's snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FirstRecord {
    /// A member or sharer, which nothing is sent later.
    NotAwaited,
    Awaited,
}

/// Where the deletion of the room stands, from this session's side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Deletion {
    None,
    /// This device asked and has no answer yet.
    Asked,
    /// The relay told this session the room is deleted.
    Done,
}

/// One client's session with one room.
pub struct ClientSession {
    room: RoomId,
    keys: Keys,
    entropy: Entropy,
    start: Start,
    invite_expires: Option<u64>,
    awaiting_admission: bool,
    /// A joiner that has received no record yet: a `Usage` showing the room grew asks for a
    /// resync (ADR 17n3 notes 2026-12-13, Proposal).
    first_record: FirstRecord,
    state: State,
    link: Link,
    presence: Presence,
    peers: BTreeMap<ConnectionId, MemberId>,
    delivered: u64,
    pending: VecDeque<Incoming>,
    outbox: BTreeMap<u64, OutItem>,
    next_client_id: u64,
    pending_snapshot: Option<(u64, Vec<u8>)>,
    /// A workspace snapshot's sealed parts waiting for the connection, with what it covers.
    pending_parts: Option<(u64, Vec<Vec<u8>>)>,
    /// For a workspace room (ADR 0037 decision 7): the bytes of the last snapshot, which set
    /// when the next one is due; `None` for a document's room.
    workspace_snapshot: Option<u64>,
    /// The sequence and the bytes so far of the snapshot being received in parts.
    receiving_snapshot: (u64, u64),
    since_snapshot: (u64, u64),
    snapshot_asked: bool,
    /// The room quota in force when a snapshot was refused `full` (0 when no `Usage` came yet): a
    /// later `Usage` with a larger quota asks the app for the snapshot again.
    snapshot_refused: Option<u64>,
    rejected_shown: bool,
    /// The highest sequence the room was known to hold when this session last resynced from
    /// the snapshot; a rejected record up to it starts no new resync.
    resynced_through: Option<u64>,
    /// The highest sequence the relay reported or delivered.
    head_seq: u64,
    /// Which own keyring entries the relay holds (ADR 0041 decision 11).
    confirmation: Confirmation,
    /// The protocol named in `Hello`: [`PROTOCOL_VERSION`], or 3 after an older relay refused it.
    protocol: u16,
    /// When pushes the relay did not store (`Nack`) are sent again.
    retry_nacked: Option<Millis>,
    /// While set, no push goes out: the relay refused one as `full`; sent again at this time or
    /// at the next `Usage` that shows room.
    full_hold: Option<Millis>,
    /// Why the last push was not stored, until a push is stored or a `Usage` shows room.
    blocked: Option<NackReason>,
    /// The room's use as the relay last reported it: `(used, quota)`.
    usage: Option<(u64, u64)>,
    /// Which quota the last `full` refusal met (ux-notes 18.10 answer A3).
    full_cause: Option<FullCause>,
    /// The sealed bytes of the last snapshot sent, which a `full` refusal of it is judged by.
    snapshot_len: u64,
    /// A new share's first snapshot and its verdict (answer A4).
    share_snapshot: Option<ShareState>,
    /// The `Challenge` nonce of the open connection, which a `DeleteRoom` signs.
    nonce: Option<[u8; 32]>,
    deletion: Deletion,
    /// The login ticket the next connection sends first, and the account it stands for.
    ticket: Option<[u8; 32]>,
    account: Option<[u8; 16]>,
    /// The account of the ticket the open connection sent, if it sent one.
    ticketed: Option<[u8; 16]>,
    /// The device group room named in the first frame of the open connection, and the one the
    /// next connection names.
    grouped: Option<RoomId>,
    device_group: Option<RoomId>,
    /// What to link this room to the account as, until the relay answers.
    link_goal: Option<LinkKind>,
    out: Vec<ClientOutput>,
}

impl ClientSession {
    /// A session that asks to connect at once.
    ///
    /// # Errors
    /// `Crypto` if the genesis or the invite key cannot be made.
    pub fn new(config: SessionConfig, now: Millis) -> Result<Self, SessionError> {
        let mut entropy = Entropy::new(config.entropy_seed);
        let mut keys = Keys::new(
            config.identity,
            config.room.document_id(),
            config.peer_id,
            config.nonce_seed,
        );
        let awaiting_admission = matches!(config.start, SessionStart::Join(_));
        let since_seq = config.since_seq;
        let mut confirmation = Confirmation::default();
        let start = match config.start {
            SessionStart::Member {
                keyring,
                epoch_keys,
            } => {
                confirmation = Confirmation::from_log(&keyring, keys.me());
                keys.add_keys(epoch_keys);
                keys.add_entries(keyring);
                Start::Member
            }
            SessionStart::Share => Start::Share {
                genesis: keys.write_genesis(&mut entropy)?,
                uploaded: false,
            },
            SessionStart::Join(secret) => Start::Join {
                key: InviteKey::from_seed(&secret.seed)?,
                claimed: false,
            },
        };
        let mut link = Link::new();
        link.heard(now);
        Ok(Self {
            room: config.room,
            keys,
            entropy,
            start,
            invite_expires: None,
            awaiting_admission,
            first_record: if awaiting_admission {
                FirstRecord::Awaited
            } else {
                FirstRecord::NotAwaited
            },
            state: State::Connecting,
            link,
            presence: Presence::default(),
            peers: BTreeMap::new(),
            delivered: since_seq,
            pending: VecDeque::new(),
            outbox: BTreeMap::new(),
            next_client_id: 1,
            pending_snapshot: None,
            pending_parts: None,
            workspace_snapshot: None,
            receiving_snapshot: (0, 0),
            since_snapshot: (0, 0),
            snapshot_asked: false,
            snapshot_refused: None,
            rejected_shown: false,
            resynced_through: None,
            head_seq: since_seq,
            confirmation,
            protocol: PROTOCOL_VERSION,
            retry_nacked: None,
            full_hold: None,
            blocked: None,
            usage: None,
            full_cause: None,
            snapshot_len: 0,
            share_snapshot: None,
            nonce: None,
            deletion: Deletion::None,
            ticket: None,
            account: None,
            ticketed: None,
            grouped: None,
            device_group: None,
            link_goal: None,
            out: vec![ClientOutput::Connect],
        })
    }

    /// Takes everything the caller must carry out, in order.
    pub fn drain(&mut self) -> Vec<ClientOutput> {
        core::mem::take(&mut self.out)
    }

    /// Makes this the session of a workspace room (ADR 0037 decision 7): a snapshot is due by
    /// [`snapshot_due`](crate::snapshot_due) against the last snapshot's size, and is uploaded
    /// with [`upload_snapshot_parts`](Self::upload_snapshot_parts).
    pub fn use_workspace_snapshots(&mut self) {
        self.workspace_snapshot.get_or_insert(0);
    }

    /// A fresh 16-byte id for a snapshot the caller cuts with
    /// [`split_snapshot`](crate::split_snapshot) (ADR 0062 decision 1).
    #[must_use]
    pub fn fresh_snapshot_id(&mut self) -> [u8; 16] {
        let secret = self.entropy.secret();
        let mut id = [0; 16];
        id.copy_from_slice(&secret[..16]);
        id
    }

    /// The room.
    #[must_use]
    pub fn room(&self) -> RoomId {
        self.room
    }

    /// This device's member id.
    #[must_use]
    pub fn me(&self) -> MemberId {
        self.keys.me()
    }

    /// The replayed keyring, once one is known.
    #[must_use]
    pub fn keyring(&self) -> Option<&Keyring> {
        self.keys.keyring()
    }

    /// The keyring entries to save as `keyring.log`.
    #[must_use]
    pub fn keyring_entries(&self) -> Vec<Entry> {
        self.keys.keyring().map_or_else(
            || self.keys.entries().to_vec(),
            |k| k.accepted_entries().into_iter().cloned().collect(),
        )
    }

    /// The epoch keys held, for the credential store.
    #[must_use]
    pub fn epoch_keys(&self) -> Vec<(u32, EpochKey)> {
        self.keys.held_keys()
    }

    /// The last record sequence the caller has received in order (`share.json` `server_seq`),
    /// lowered to the cursor at the send of the oldest own push that may be stored and has no
    /// answer: a reconnect from it receives that push's record, which answers it (ADR 0031
    /// note 2026-12-17).
    #[must_use]
    pub fn cursor(&self) -> u64 {
        self.outbox
            .values()
            .filter_map(|item| item.sent_at)
            .fold(self.received_cursor(), u64::min)
    }

    /// The last record sequence received in order.
    fn received_cursor(&self) -> u64 {
        self.pending
            .front()
            .map_or(self.delivered, |incoming| incoming.seq.saturating_sub(1))
    }

    /// Whether the session is connected, caught up and holds the current key.
    #[must_use]
    pub fn is_online(&self) -> bool {
        self.state == State::Joined { caught_up: true } && self.keys.holds_any_key()
    }

    /// Whether the session has ended for good (removed, refused, invite expired).
    #[must_use]
    pub fn has_ended(&self) -> bool {
        self.state == State::Ended
    }

    /// The room's stored bytes and its quota as the relay last reported them (criterion 11).
    #[must_use]
    pub fn usage(&self) -> Option<(u64, u64)> {
        self.usage
    }

    /// Why the last push was not stored, until a push is stored or a `Usage` shows room:
    /// `Full` (criterion 11) or `Store` (criterion 16, "the server cannot store").
    #[must_use]
    pub fn write_blocked(&self) -> Option<NackReason> {
        self.blocked
    }

    /// Which quota the room's `full` state met, while [`write_blocked`](Self::write_blocked) is
    /// `Full`: the room's own or the cloud's (the account's or the instance total, which the
    /// client cannot tell apart).
    #[must_use]
    pub fn full_cause(&self) -> Option<FullCause> {
        self.full_cause
            .filter(|_| self.blocked == Some(NackReason::Full))
    }

    /// How many pushes wait for the relay to store them.
    #[must_use]
    pub fn waiting(&self) -> usize {
        self.outbox.len()
    }

    /// Whether the server deleted the room (criterion 12): the session has ended and the local
    /// copy stays.
    #[must_use]
    pub fn was_deleted(&self) -> bool {
        self.deletion == Deletion::Done
    }

    /// The socket opened.
    pub fn connected(&mut self, now: Millis) {
        if self.state != State::Connecting {
            return;
        }
        self.link.heard(now);
        self.state = State::Handshake;
        self.reset_pings();
        self.send_ticket();
        self.send(&ClientFrame::Hello {
            protocol: self.protocol,
            room: self.room,
            since_seq: self.cursor(),
            identity: self.keys.me(),
        });
    }

    /// The socket closed or failed to open.
    pub fn disconnected(&mut self, now: Millis) {
        if matches!(self.state, State::Ended | State::Idle { .. }) {
            return;
        }
        self.lose(now, false);
    }

    /// The platform reports the network is back (the browser's `online` event): a reconnect
    /// waiting for its backoff is tried now, from the first delay again, so a merge after a long
    /// outage does not wait up to 10 s (criterion 18). Connected or ended: nothing.
    pub fn network_back(&mut self, now: Millis) {
        if let State::Idle { .. } = self.state {
            self.link.reset_backoff();
            self.state = State::Idle { retry_at: now };
            self.tick(now);
        }
    }

    /// Time passed: pings, loss detection, reconnects, presence and invite expiry.
    pub fn tick(&mut self, now: Millis) {
        self.link.ticked(now);
        match self.state {
            State::Ended => return,
            State::Idle { retry_at } => {
                if now >= retry_at {
                    self.state = State::Connecting;
                    self.link.heard(now);
                    self.out.push(ClientOutput::Connect);
                }
                return;
            }
            State::Connecting | State::Handshake | State::Joined { .. } => {
                if self.link.is_lost(now) {
                    self.lose(now, true);
                    return;
                }
            }
        }
        if let State::Joined { caught_up } = self.state {
            if self.link.ping_due(now) {
                self.send_ping();
            }
            if self.full_hold.is_some_and(|at| now >= at) {
                self.full_hold = None;
                let _ = self.flush();
            }
            if self.retry_nacked.is_some_and(|at| now >= at) {
                self.retry_nacked = None;
                // A push that cannot be sealed now waits for the next flush.
                let _ = self.flush();
            }
            if caught_up {
                self.tick_joined(now);
            }
        }
    }

    fn tick_joined(&mut self, now: Millis) {
        if !self.keys.holds_any_key()
            && self
                .invite_expires
                .is_some_and(|expires| expires <= now.unix_seconds())
        {
            self.event(SessionEvent::InviteExpired);
            self.end();
            return;
        }
        self.send_presence(now);
        for connection in self.presence.expire(now) {
            self.event(SessionEvent::PresenceGone { connection });
        }
    }

    /// The link is gone: offline, peers gone, a reconnect scheduled; a return check ends.
    fn lose(&mut self, now: Millis, close: bool) {
        let was_online = self.is_online();
        if close {
            self.out.push(ClientOutput::Close);
        }
        if was_online {
            self.event(SessionEvent::Offline);
        }
        self.peers.clear();
        self.nonce = None;
        self.ticketed = None;
        self.grouped = None;
        for connection in self.presence.forget_all() {
            self.event(SessionEvent::PresenceGone { connection });
        }
        for item in self.outbox.values_mut() {
            item.sent = false;
        }
        self.share_link_lost();
        let retry_at = self.link.next_attempt(now, &mut self.entropy);
        self.state = State::Idle { retry_at };
    }

    fn end(&mut self) {
        self.state = State::Ended;
        self.out.push(ClientOutput::Close);
    }

    fn send(&mut self, frame: &ClientFrame) {
        self.out.push(ClientOutput::Send(frame.encode()));
    }

    fn event(&mut self, event: SessionEvent) {
        self.out.push(ClientOutput::Event(event));
    }
}
