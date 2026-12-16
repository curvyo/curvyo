//! The relay protocol's wire frames (ADR 0031 decision 5): one binary WebSocket message is one
//! frame, a tag byte followed by little-endian fields; a frame's last byte field runs to the end
//! of the message.

mod codec;
mod codec_client;
mod codec_relay;

use curvyo_crypto_core::{BackupId, DocumentId, MemberId};

/// The protocol version a client names in its `Hello`: 2 adds `SnapshotPart` (ADR 0037 decision
/// 7), 3 the pairing frames (ADR 0040 decision 3), 4 `Nack`, `Usage`, the refusal `Rate` and `DeleteRoom` with the refusal `Deleted` (ADR 17n3
/// decisions 6 and 7; later frames of the cloud epic join 4 until a release is cut). The relay still
/// admits clients of protocols 1 to 3 and sends them nothing of 4.
pub const PROTOCOL_VERSION: u16 = 4;
/// The oldest protocol version the relay admits.
pub const OLDEST_PROTOCOL_VERSION: u16 = 1;

/// The largest message either side accepts: 64 MiB (ADR 0031 decision 5, Proposal; above the
/// image import ceiling).
pub const MAX_MESSAGE_LEN: usize = 64 * 1024 * 1024;

/// An opaque 16-byte room id. The relay knows rooms, never documents; in slice 1 a room's id is
/// its document's id (COOP-SCOPE A), but nothing assumes one room per server or per user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RoomId(pub [u8; 16]);

impl From<DocumentId> for RoomId {
    fn from(id: DocumentId) -> Self {
        Self(id.0)
    }
}

impl RoomId {
    /// The document whose envelopes this room carries (slice 1: the same 16 bytes).
    #[must_use]
    pub fn document_id(self) -> DocumentId {
        DocumentId(self.0)
    }
}

/// The relay's number for one connection, unique while the relay runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ConnectionId(pub u64);

/// What a stored record carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RecordKind {
    /// A sealed Loro update.
    Update,
    /// The sealed bytes of an embedded asset.
    Asset,
    /// The room's newest signed snapshot; only the relay sends this kind, as the first record a
    /// client receives when its cursor lies before the snapshot (Proposal).
    Snapshot,
}

/// Why the relay refused a connection or a frame (ADR 0031 decisions 5 and 6a).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RefusalReason {
    /// The invite was already claimed.
    Used,
    /// The invite is past its expiry by the relay's clock.
    Expired,
    /// The identity is not a current member and offered no valid genesis or claim.
    NotAMember,
    /// A message is over [`MAX_MESSAGE_LEN`].
    TooLarge,
    /// A frame was malformed or out of order.
    Protocol,
    /// The identity was removed from the room's keyring.
    Removed,
    /// No pairing slot has that number (protocol 3).
    Unknown,
    /// The pairing code was locked after too many tries (protocol 3).
    Locked,
    /// The pairing slot already has a joiner, or the relay holds its most slots (protocol 3).
    Busy,
    /// A backup write's signature or write key does not check out (protocol 3).
    Forbidden,
    /// The source address is over its share of unauthenticated connections or was refused after
    /// too many failed proofs (protocol 4; sent before the `Hello`, so an older client reads a
    /// malformed frame and closes).
    Rate,
    /// The room was deleted from the server (protocol 4, ADR 17n3 decision 7): sent to every
    /// connection of the room when it is deleted, and to a `Hello` for its id once the `Proof`
    /// verifies. Terminal: the room is not created again.
    Deleted,
    /// The cloud requires a login and this connection has none: no valid ticket (a ticket the
    /// relay does not know, used or expired ends the connection too), or past the grace no
    /// account (protocol 4; criteria 29 and 42). Terminal; local work goes on.
    LoginRequired,
    /// The account this connection acts for, or owns the room it asked for, is disabled or was
    /// deleted (protocol 4; criterion 34). Terminal; local work goes on.
    AccountDisabled,
}

/// What an admin's `Link` asks for (protocol 4, ADR zway note 2026-12-14).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LinkKind {
    /// The room is the account's device group: at most one room per account.
    Group,
    /// The room is one the account's storage pays for.
    Room,
}

/// How the relay answered a `Link`; none ends the session (a refusal would, and a bookkeeping
/// "no" must not stop a room from syncing).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LinkOutcome {
    /// The room is linked to the account (also: it was already).
    Done,
    /// The room is linked to another account.
    LinkedRoom,
    /// The account already links another device group room.
    LinkedAccount,
    /// The server could not store the link; nothing changed.
    Store,
}

/// Why the relay did not store a pushed record (protocol 4, ADR 17n3 decision 6). The record is
/// not stored and not relayed; the client sends it again later.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NackReason {
    /// The room is over its record rate.
    Rate,
    /// The server cannot store: its disk is read-only or full.
    Store,
    /// The room is at its quota (or the instance at its total), so the record or snapshot was
    /// not stored (criterion 11). `client_id` 0 is a snapshot, which is not a push.
    Full,
}

/// Why a pairing ended, sent by either side and forwarded by the relay (ADR 0040 decision 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PairCloseReason {
    /// The joiner's confirmation did not check out: a wrong code (opener only).
    Wrong,
    /// The maker cancelled.
    Cancelled,
    /// The opener locked the code after too many wrong tries (opener only).
    Locked,
    /// The pairing finished (opener only).
    Done,
    /// The other side's connection ended (relay only).
    Gone,
}

/// The 32 secret bytes of a login ticket; its `Debug` prints no byte, so a logged frame cannot
/// leak a live ticket.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct TicketBytes(pub [u8; 32]);

impl core::fmt::Debug for TicketBytes {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("TicketBytes(<redacted>)")
    }
}

/// A frame a client sends to the relay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClientFrame {
    /// Opens a room session: the protocol version, the room, the last record sequence the
    /// client holds (0: none) and the client's ed25519 identity key.
    Hello {
        /// [`PROTOCOL_VERSION`].
        protocol: u16,
        /// The room.
        room: RoomId,
        /// The client's cursor.
        since_seq: u64,
        /// Who connects.
        identity: MemberId,
    },
    /// The signature over `"curvyo-relay-v1" ‖ room ‖ nonce` answering a `Challenge`.
    Proof {
        /// The ed25519 signature.
        signature: [u8; 64],
    },
    /// One encoded keyring entry.
    Keyring {
        /// The entry's bytes (`Entry::encode`).
        entry: Vec<u8>,
    },
    /// A sealed update or asset to store and relay.
    Push {
        /// The client's own number for it, echoed in the `Ack`.
        client_id: u64,
        /// Update or asset; never snapshot.
        kind: RecordKind,
        /// The envelope.
        envelope: Vec<u8>,
    },
    /// A signed snapshot covering every record up to `covers_seq`.
    Snapshot {
        /// The last record the snapshot holds.
        covers_seq: u64,
        /// The signed envelope.
        envelope: Vec<u8>,
    },
    /// A sealed presence message, relayed and never stored.
    Awareness {
        /// The envelope.
        envelope: Vec<u8>,
    },
    /// Liveness.
    Ping,
    /// One part of a multi-part signed snapshot covering every record up to `covers_seq`
    /// (protocol 2): parts arrive in order from index 0; the relay swaps them in on `last`.
    SnapshotPart {
        /// The last record the snapshot holds.
        covers_seq: u64,
        /// The part's place, from 0.
        index: u32,
        /// Whether it is the snapshot's last part.
        last: bool,
        /// The signed envelope.
        envelope: Vec<u8>,
    },
    /// Opens a pairing slot (protocol 3; the first frame of a pairing connection).
    PairOpen,
    /// Joins the pairing slot a code names (protocol 3; the first frame of a pairing connection).
    PairJoin {
        /// The slot, below 2^15.
        slot: u16,
    },
    /// A pairing message for the other side, forwarded unread.
    PairMsg {
        /// The message bytes.
        bytes: Vec<u8>,
    },
    /// Ends this side's part in the pairing.
    PairClose {
        /// Why.
        reason: PairCloseReason,
    },
    /// Asks for the backup record stored under `id` (protocol 3; the first and only frame of a
    /// backup read).
    BackupGet {
        /// The record id.
        id: BackupId,
    },
    /// Opens a write of the backup record `id`; the relay answers with a `Challenge` (protocol
    /// 3; the first frame of a backup write).
    BackupBegin {
        /// The record id.
        id: BackupId,
    },
    /// Stores or replaces the record, signed by the write key over the challenge.
    BackupPut {
        /// The write key; the first put pins it.
        write_key: MemberId,
        /// The signature (`curvyo_crypto_core::verify_backup_write`, op put).
        signature: [u8; 64],
        /// The sealed backup record.
        record: Vec<u8>,
    },
    /// Deletes the record, signed by its write key over the challenge.
    BackupDelete {
        /// The signature (op delete, empty record).
        signature: [u8; 64],
    },
    /// Deletes the room the connection is admitted to (protocol 4; ADR 17n3 decision 7). Only a
    /// current admin of the room is obeyed.
    DeleteRoom {
        /// The admitted identity's signature over `"curvyo-delete-room-v1" ‖ room ‖ nonce`,
        /// with the nonce of this connection's own `Challenge`.
        signature: [u8; 64],
    },
    /// A login ticket from `POST /api/ticket` (protocol 4): the first frame of a connection or
    /// nothing. The server's hub redeems it before the relay routes anything; one use.
    Ticket {
        /// The 32 secret bytes.
        ticket: TicketBytes,
    },
    /// Names the device group room of the sending device (protocol 4): the first frame of a
    /// connection that has no ticket, followed by `Hello`. It is not signed: the relay reads it
    /// only after the `Proof` of the `Hello` identity verifies, and it gives an owner only when
    /// that room has a `group` link and its keyring lists the identity.
    DeviceGroup {
        /// The device group's room.
        room: RoomId,
    },
    /// Links the room the connection is admitted to to the account of the connection's ticket
    /// (protocol 4). Only a ticketed connection whose identity is a current admin is obeyed.
    Link {
        /// What to link the room as.
        kind: LinkKind,
        /// The admitted identity's signature over `"curvyo-link-v1" ‖ room ‖ account ‖ kind ‖
        /// nonce`, with the nonce of this connection's own `Challenge`.
        signature: [u8; 64],
    },
    /// Links the backup record of the connection's `BackupBegin` to the account of its ticket
    /// (protocol 4, ADR zway decision 5), in place of a put or delete. The record's bytes stay as
    /// they are.
    BackupLink {
        /// The pinned write key's signature (`curvyo_crypto_core::verify_backup_link`) over
        /// `"curvyo-backup-link-v1" ‖ account ‖ id ‖ nonce`, with the nonce of the backup
        /// connection's `Challenge`.
        signature: [u8; 64],
    },
}

/// A frame the relay sends to a client.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelayFrame {
    /// The nonce a client signs in its `Proof`.
    Challenge {
        /// 32 bytes of the relay's entropy.
        nonce: [u8; 32],
    },
    /// Admission: the room's newest sequence, its snapshot's `covers_seq` (0: none) and this
    /// connection's number.
    Welcome {
        /// The newest record sequence.
        head_seq: u64,
        /// The sequence the stored snapshot covers.
        snapshot_seq: u64,
        /// This connection.
        connection: ConnectionId,
    },
    /// One accepted keyring entry.
    Keyring {
        /// The entry's bytes.
        entry: Vec<u8>,
    },
    /// One stored record.
    Record {
        /// Its sequence (a snapshot's: its `covers_seq`).
        seq: u64,
        /// What it carries.
        kind: RecordKind,
        /// The envelope.
        envelope: Vec<u8>,
    },
    /// A push was stored under `seq`.
    Ack {
        /// The client's number of the push.
        client_id: u64,
        /// Its sequence.
        seq: u64,
    },
    /// Another connection in the room joined (with its identity) or left (`None`).
    Peer {
        /// The other connection.
        connection: ConnectionId,
        /// Its identity, `None` when it left.
        identity: Option<MemberId>,
    },
    /// Another connection's sealed presence message.
    Awareness {
        /// The sender's connection.
        connection: ConnectionId,
        /// The envelope.
        envelope: Vec<u8>,
    },
    /// The connection is refused and will be closed.
    Refused {
        /// Why.
        reason: RefusalReason,
    },
    /// The answer to a `Ping`.
    Pong,
    /// The opener's slot: its number and its lifetime.
    PairSlot {
        /// The slot, below 2^15.
        slot: u16,
        /// Seconds until the slot expires.
        expires_in_s: u32,
    },
    /// A joiner joined the slot; sent to the joiner and to the opener.
    PairJoined {
        /// The `CPace` session id, fresh for every join.
        sid: [u8; 16],
    },
    /// The other side's pairing message.
    PairMsg {
        /// The message bytes.
        bytes: Vec<u8>,
    },
    /// The other side ended its part in the pairing.
    PairClose {
        /// Why.
        reason: PairCloseReason,
    },
    /// The stored backup record a `BackupGet` asked for.
    BackupRecord {
        /// The sealed record.
        record: Vec<u8>,
    },
    /// A backup put or delete is on disk.
    BackupDone,
    /// A pushed record was not stored (protocol 4).
    Nack {
        /// The push's client id.
        client_id: u64,
        /// Why.
        reason: NackReason,
    },
    /// How much the room stores and what its quota is (protocol 4): sent right after `Welcome`
    /// and later when either changed, at most once per minute per connection. `quota` is the
    /// room's own quota, never the instance total (ADR 17n3 decision 2).
    Usage {
        /// The room's stored bytes (ADR 17n3 decision 6).
        used: u64,
        /// The room's quota in bytes.
        quota: u64,
    },
    /// The answer to a `Link` (protocol 4); never fatal.
    LinkDone {
        /// What happened.
        outcome: LinkOutcome,
    },
    /// The cloud requires a login and this connection has none yet: the first second the relay
    /// refuses it is `end` (Unix seconds). Sent right after `Welcome` and again when the end
    /// changes (protocol 4).
    Grace {
        /// Unix seconds.
        end: u64,
    },
}

/// Why bytes are not a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum FrameError {
    /// The message is over [`MAX_MESSAGE_LEN`].
    #[error("the message is over the size limit")]
    TooLarge,
    /// The message is truncated, has trailing bytes, or an unknown tag or field value.
    #[error("the message is not a frame")]
    Malformed,
}
