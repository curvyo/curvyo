//! The relay protocol's wire frames (ADR 0031 decision 5): one binary WebSocket message is one
//! frame, a tag byte followed by little-endian fields; a frame's last byte field runs to the end
//! of the message.

mod codec;
mod codec_channel;
mod codec_client;
mod codec_relay;
mod reasons;

use curvyo_crypto_core::{BackupId, DocumentId, MemberId};

pub use codec_channel::OWNER_NAME_MAX;
pub use reasons::{
    ChannelReason, LinkKind, LinkOutcome, NackReason, PairCloseReason, RefusalReason,
};

/// The protocol version a client names in its `Hello`: 2 adds `SnapshotPart` (ADR 0037 decision
/// 7), 3 the pairing frames (ADR 0040 decision 3), 4 `Nack`, `Usage`, the refusal `Rate`,
/// `DeleteRoom` with the refusal `Deleted`, the tickets and links ([`PROTOCOL_CLOUD`]), 5 the stream
/// tags ([`PROTOCOL_TAGS`]), 6 the connector channels ([`PROTOCOL_MACHINE`]; yccg-cloud adrs.md
/// §d.2.1: `ChannelOpen`, `ChannelMsg`, `ChannelClose`, `Serving`, `ChannelIncoming`,
/// `ChannelData`, `ChannelEnded`, `Owner`, the link kind `machine`; no frame of 1 to 5 changes).
/// The newest protocol the relay speaks; it still admits clients of protocols 1 to 5 wherever
/// they could go before and sends each nothing of a later protocol.
pub const PROTOCOL_VERSION: u16 = 6;
/// The protocol of the stream tags (ADR 17n3 and ADR 0031 notes 2026-12-22: `TaggedPush`,
/// `TaggedSnapshotPart`, `Fetch`, `BlobPut`, `BlobGet`, `TaggedRecord`, `Blob`, `BlobStored`); a
/// tagged room admits it and later ones. The document session names it in its `Hello`.
pub const PROTOCOL_TAGS: u16 = 5;
/// The protocol of the connector channels and machine rooms (yccg-cloud adrs.md §d.2.1): a
/// machine room admits it and later ones, only after a valid proof.
pub const PROTOCOL_MACHINE: u16 = 6;
/// The longest handshake or message body one channel frame carries; a longer one ends that
/// channel `too-large` (the Noise message limit).
pub const CHANNEL_BODY_MAX: usize = 65_535;
/// The protocol of the cloud's first frames (`Nack`, `Usage`, `DeleteRoom`, `Ticket`, `Link`,
/// `BackupLink`, the refusals from `Rate` on): a connection of an older one reads none of them.
pub const PROTOCOL_CLOUD: u16 = 4;
/// The most streams one `Fetch` names (ADR 17n3 note 2026-12-22).
pub const FETCH_TAGS_MAX: usize = 256;
/// The most blobs one `BlobGet` names (ADR 17n3 note 2026-12-22).
pub const BLOB_GET_MAX: usize = 64;
/// The largest blob envelope a `BlobPut` may carry; a larger one is refused `TooLarge` (ADR 17n3
/// note 2026-12-22).
pub const BLOB_ENVELOPE_MAX: usize = 65_536;

/// The clear stream tag of a record, snapshot or blob (ADR 17n3 decision 1): 16 opaque bytes, all
/// zero for the untagged part of a room.
pub type StreamTag = [u8; 16];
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
    /// A sealed update or asset of one stream to store and relay (protocol 5); an all-zero tag is
    /// malformed (the untagged part is `Push`).
    TaggedPush {
        /// The client's own number for it, echoed in the `Ack`.
        client_id: u64,
        /// Update or asset; never snapshot.
        kind: RecordKind,
        /// The stream's tag, not zero.
        tag: StreamTag,
        /// The envelope.
        envelope: Vec<u8>,
    },
    /// One part of a stream's signed snapshot covering that stream's records up to `covers_seq`
    /// (protocol 5).
    TaggedSnapshotPart {
        /// The stream's tag.
        tag: StreamTag,
        /// The last record the snapshot holds.
        covers_seq: u64,
        /// The part's place, from 0.
        index: u32,
        /// Whether it is the snapshot's last part.
        last: bool,
        /// The signed envelope.
        envelope: Vec<u8>,
    },
    /// Adds streams to a subset connection (protocol 5): per stream, its newest snapshot after
    /// `since_seq` and its records after it; 1 to [`FETCH_TAGS_MAX`] streams.
    Fetch {
        /// Each stream's tag and the client's cursor in it.
        streams: Vec<(StreamTag, u64)>,
    },
    /// Stores or replaces the blob of a tag (protocol 5); answered `BlobStored` or `Nack`.
    BlobPut {
        /// The client's own number for it, from the counter of its pushes.
        client_id: u64,
        /// The blob's tag.
        tag: StreamTag,
        /// The sealed envelope, at most [`BLOB_ENVELOPE_MAX`] bytes.
        envelope: Vec<u8>,
    },
    /// Asks for the blobs of 1 to [`BLOB_GET_MAX`] tags (protocol 5); answered by one `Blob` per
    /// tag, in the order asked.
    BlobGet {
        /// The tags.
        tags: Vec<StreamTag>,
    },
    /// Opens a channel to the newest admitted connection of `target` in this room (protocol 6).
    ChannelOpen {
        /// This connection's number for the channel.
        channel: u32,
        /// The member the channel goes to.
        target: MemberId,
        /// The first Noise message, 1 or more bytes.
        handshake: Vec<u8>,
    },
    /// A Noise message on an open channel (protocol 6), 1 or more bytes.
    ChannelMsg {
        /// This connection's number for the channel.
        channel: u32,
        /// The message.
        bytes: Vec<u8>,
    },
    /// Ends a channel (protocol 6); the other side gets `ChannelEnded{closed}`.
    ChannelClose {
        /// This connection's number for the channel.
        channel: u32,
        /// Why.
        reason: ChannelReason,
    },
    /// Marks this connection as its room's connector, in memory only (protocol 6): sent once,
    /// right after `Welcome`.
    Serving,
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
    /// One stored record or snapshot part of a tagged stream (protocol 5; a zero-tag one goes out
    /// as `Record`).
    TaggedRecord {
        /// The stream's tag.
        tag: StreamTag,
        /// Its sequence (a snapshot part's: its `covers_seq`).
        seq: u64,
        /// What it carries.
        kind: RecordKind,
        /// The envelope.
        envelope: Vec<u8>,
    },
    /// The answer to one tag of a `BlobGet` (protocol 5).
    Blob {
        /// The tag asked for.
        tag: StreamTag,
        /// Its stored envelope, `None` when the room holds no blob of that tag.
        envelope: Option<Vec<u8>>,
    },
    /// A `BlobPut` is stored (protocol 5).
    BlobStored {
        /// The put's client id.
        client_id: u64,
    },
    /// Another member opened a channel to this connection (protocol 6).
    ChannelIncoming {
        /// This connection's number for the channel, from the relay's counter.
        channel: u32,
        /// The opener's member id.
        from: MemberId,
        /// The opener's first Noise message.
        handshake: Vec<u8>,
    },
    /// A Noise message on an open channel (protocol 6).
    ChannelData {
        /// This connection's number for the channel.
        channel: u32,
        /// The message.
        bytes: Vec<u8>,
    },
    /// A channel ended (protocol 6).
    ChannelEnded {
        /// This connection's number for the channel.
        channel: u32,
        /// Why.
        reason: ChannelReason,
    },
    /// The display name of the account a machine-linked room belongs to (protocol 6), at most
    /// 255 bytes of UTF-8; empty when the cloud has no login.
    Owner {
        /// The name.
        name: String,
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
