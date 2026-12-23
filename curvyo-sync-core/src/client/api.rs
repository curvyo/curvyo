//! The session's inputs and outputs: how it starts, what it asks the caller to do, the events
//! it reports and why a call is refused.

use curvyo_crypto_core::keyring::Entry;
use curvyo_crypto_core::{CryptoError, EpochKey, IdentityKeys, MemberId};

use crate::frame::{
    ConnectionId, LinkOutcome, NackReason, RecordKind, RefusalReason, RoomId, StreamTag,
};

/// What an invite link carries after `#` (ADR 0031 decision 8): the room and the one-time seed.
#[derive(Clone, PartialEq, Eq)]
pub struct InviteSecret {
    /// The room (slice 1: the document id).
    pub room: RoomId,
    /// The 32-byte invite seed.
    pub seed: [u8; 32],
}

impl core::fmt::Debug for InviteSecret {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "InviteSecret({:?})", self.room)
    }
}

/// How a session starts.
pub enum SessionStart {
    /// A document already shared: its `keyring.log` entries and the epoch keys from the
    /// credential store.
    Member {
        /// The keyring entries.
        keyring: Vec<Entry>,
        /// The epoch keys held, with their epoch numbers.
        epoch_keys: Vec<(u32, EpochKey)>,
    },
    /// Sharing the document now (criterion 1): the session writes the genesis.
    Share,
    /// Joining by invite link (criterion 3).
    Join(InviteSecret),
}

/// Everything a session needs from its caller at the start.
pub struct SessionConfig {
    /// The room (for a join: the link's room).
    pub room: RoomId,
    /// This device's identity keys.
    pub identity: IdentityKeys,
    /// The session's Loro peer id, the envelopes' sender (ADR 0031 decision 4).
    pub peer_id: u64,
    /// 32 fresh bytes seeding the nonce stream.
    pub nonce_seed: [u8; 32],
    /// 32 further fresh bytes for keys, wrap ephemerals, invite seeds and jitter.
    pub entropy_seed: [u8; 32],
    /// The last record sequence the local file holds (`share.json` `server_seq`).
    pub since_seq: u64,
    /// How it starts.
    pub start: SessionStart,
}

/// What the caller does next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClientOutput {
    /// Open the socket, then call [`connected`](crate::ClientSession::connected) (or
    /// `disconnected`).
    Connect,
    /// Send one binary message.
    Send(Vec<u8>),
    /// Close the socket.
    Close,
    /// Something to apply or show.
    Event(SessionEvent),
}

/// Something the caller applies to its document or shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionEvent {
    /// Connected, caught up and holding the current key.
    Online,
    /// The connection was lost; edits are kept and go out on reconnect (criterion 17).
    Offline,
    /// An opened record: update bytes to import, asset bytes to insert, or snapshot bytes to
    /// open or merge.
    Remote {
        /// Its sequence.
        seq: u64,
        /// What it is.
        kind: RecordKind,
        /// The plaintext.
        bytes: Vec<u8>,
    },
    /// An opened record of a tagged stream (protocol 5, ADR 17n3 notes 2026-12-22): an update or
    /// asset whose sealed stream id has the record's tag (one that does not is dropped with
    /// [`SessionEvent::RelayFault`]), or a part of the stream's snapshot, which the app
    /// reassembles with [`TaggedSnapshots`](crate::TaggedSnapshots).
    StreamRemote {
        /// The clear tag; the app routes by the sealed stream id.
        tag: StreamTag,
        /// Its sequence (a snapshot part's: the sequence its snapshot covers).
        seq: u64,
        /// What it is.
        kind: RecordKind,
        /// The plaintext.
        bytes: Vec<u8>,
    },
    /// The catch-up of a stream a subset session fetched ended (the `Pong` after its `Fetch`):
    /// its stored cursor ([`stored_stream_cursor`](crate::ClientSession::stored_stream_cursor))
    /// may be written now. `None` is the untagged part.
    StreamFetched {
        /// The stream id; `None` for the untagged part.
        stream: Option<[u8; 16]>,
    },
    /// The relay sent a record, snapshot entry or blob under a tag that is not its sealed stream's:
    /// it was dropped; shown once per session.
    RelayFault,
    /// A push was stored under `seq`.
    Acked {
        /// The push's number from [`push`](crate::ClientSession::push).
        client_id: u64,
        /// Its sequence.
        seq: u64,
    },
    /// The keyring changed (participants, roles, epochs): save `keyring.log` and keys.
    KeyringChanged,
    /// Admitted to the room but holding no key yet: "Waiting for a member to let you in".
    WaitingForMember,
    /// A member handed this device the key.
    Admitted,
    /// The invite expired while waiting (criterion 3).
    InviteExpired,
    /// The relay refused this session; it has ended.
    Refused(RefusalReason),
    /// This device was removed (criterion 33): it stops syncing, the file stays local.
    Removed,
    /// Another device connected to the room.
    Peer {
        /// Its connection.
        connection: ConnectionId,
        /// Its identity as the relay reports it.
        member: MemberId,
    },
    /// Another device's presence.
    Presence {
        /// Its connection.
        connection: ConnectionId,
        /// Its identity as the relay reported it, if known.
        member: Option<MemberId>,
        /// The opened payload.
        payload: Vec<u8>,
    },
    /// Another device's presence is gone (left, or silent for 5 s).
    PresenceGone {
        /// Its connection.
        connection: ConnectionId,
    },
    /// A snapshot is due: call
    /// [`upload_snapshot`](crate::ClientSession::upload_snapshot) with the replica's state, which
    /// holds every record up to `covers_seq`.
    SnapshotDue {
        /// The records it covers.
        covers_seq: u64,
    },
    /// One stream's snapshot is due in a tagged room (ADR 17n3 notes 2026-12-22): call
    /// [`upload_stream_snapshots`](crate::ClientSession::upload_stream_snapshots) with that
    /// stream's state, which holds every record up to `covers_seq`.
    StreamSnapshotDue {
        /// The stream: a document's id, or the workspace's id for its list.
        stream: [u8; 16],
        /// The records it covers.
        covers_seq: u64,
    },
    /// A received record failed to open; shown once (criterion 25).
    UpdateRejected,
    /// After a rejected record the session reconnects from the room's snapshot: every record
    /// from the snapshot on arrives again (ADR 0031 decision 3, UX notes §6 "Resyncing").
    Resyncing,
    /// The room's stored bytes and its quota (protocol 4, criterion 11), after the welcome and
    /// whenever either changed.
    Usage {
        /// The room's stored bytes.
        used: u64,
        /// The room's quota in bytes.
        quota: u64,
    },
    /// The server deleted the room (criterion 12): the session has ended and will not
    /// reconnect; the document and the files stay on this device.
    Deleted {
        /// Whether this device asked for it.
        requested: bool,
    },
    /// This device's deletion was not stored by the server: nothing was deleted.
    DeleteFailed,
    /// The relay did not store a push (protocol 4): over the room's rate, the room is full
    /// (criterion 11) or the server cannot store (criterion 16). The session sends it again;
    /// `client_id` 0 is a snapshot, not a push.
    NotStored {
        /// The push.
        client_id: u64,
        /// Why.
        reason: NackReason,
    },
    /// The relay's answer to this device's `Link` (protocol 4): the room is linked to the
    /// account, or why not. The session keeps going; `Store` is tried again on the next
    /// connection.
    LinkDone(LinkOutcome),
    /// The cloud requires a login and this connection has none: the relay refuses it from
    /// `end` (Unix seconds) on. Local work always continues.
    Grace {
        /// The first second the relay refuses it.
        end: u64,
    },
    /// The answer to one document of [`fetch_thumbnails`](crate::ClientSession::fetch_thumbnails)
    /// (protocol 5, `specs/yccg-cloud` criterion 46): its picture, or `None` (the placeholder)
    /// when the room holds no blob of it or the blob does not open, names another document, is no
    /// PNG or is over 16 KiB. The app checks the hash against the list's `thumb`.
    Thumbnail {
        /// The document.
        document: [u8; 16],
        /// The PNG.
        png: Option<Vec<u8>>,
    },
}

/// Why a session call was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SessionError {
    /// This document contains data that cannot yet be shared safely with older peers.
    #[error("documents with editable curves or width profiles cannot be shared yet")]
    UnsupportedDocument,
    /// Only an admin may do this.
    #[error("only an admin can do this")]
    NotAdmin,
    /// No admin would remain outside the devices this act removes or demotes (ADR 0041
    /// decision 1): "You are the only admin. Make someone else an admin first".
    #[error("no other admin would remain")]
    LastAdmin,
    /// The device named, or this device, is not a current member.
    #[error("not a current member")]
    NotAMember,
    /// The device to add is a member already, or was removed.
    #[error("already a member or removed")]
    AlreadyMember,
    /// The payload is over the message size limit.
    #[error("the message is too large")]
    TooLarge,
    /// This device holds no key of the current epoch yet.
    #[error("no key to seal with")]
    NoKey,
    /// A snapshot goes through [`upload_snapshot`](crate::ClientSession::upload_snapshot), not as
    /// a push.
    #[error("a snapshot is not pushed")]
    SnapshotPushed,
    /// A subset session holds only some streams of the room: it builds no conversion and no
    /// whole snapshot (architect review 1 of c2, A).
    #[error("this device does not hold the whole room")]
    NotWhole,
    /// Inviting and removing need a connection.
    #[error("not connected")]
    Offline,
    /// The session has ended (removed, refused, expired).
    #[error("the session has ended")]
    Ended,
    /// A sealing or keyring operation failed.
    #[error(transparent)]
    Crypto(#[from] CryptoError),
}
