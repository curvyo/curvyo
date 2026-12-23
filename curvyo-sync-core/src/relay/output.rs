//! The relay's effects for the server to carry out, in order: frames to send, connections to close
//! and store operations. Moved out of `relay/mod.rs` unchanged (c2 stage 3 leftovers).

use super::{StoredBackup, StoredRead, StoredRecord, StreamTag};
use crate::frame::{ConnectionId, RelayFrame, RoomId};

/// One effect of the relay's decision, for the server to carry out in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelayOutput {
    /// Send a frame on a connection.
    Send {
        /// To whom.
        connection: ConnectionId,
        /// What.
        frame: RelayFrame,
    },
    /// Close a connection (after the frames sent before it).
    Close {
        /// Which.
        connection: ConnectionId,
    },
    /// Write to (or, for [`StoreOp::Read`], read from) the room's store before the outputs that
    /// follow it are carried out.
    Store(StoreOp),
}

/// A write to the relay's store (ADR 0031 decision 11: `keyring.log`, `log`, `snapshot`; ADR 0040
/// decision 13: `backups/`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreOp {
    /// Append an accepted keyring entry; the first one creates the room.
    Keyring {
        /// The room.
        room: RoomId,
        /// The entry's bytes.
        entry: Vec<u8>,
    },
    /// Append a record to the room's log.
    Record {
        /// The room.
        room: RoomId,
        /// The record.
        record: StoredRecord,
    },
    /// Replace the room's untagged snapshot and drop every untagged record up to `covers_seq`.
    Snapshot {
        /// The room.
        room: RoomId,
        /// The last record it covers.
        covers_seq: u64,
        /// The signed envelope.
        envelope: Vec<u8>,
    },
    /// Stage one part of a multi-part snapshot (`snapshot.part/`); part 0 discards any staged
    /// parts first (ADR 0037 decision 7).
    SnapshotPart {
        /// The room.
        room: RoomId,
        /// The last record the snapshot covers.
        covers_seq: u64,
        /// The part's place.
        index: u32,
        /// The signed envelope.
        envelope: Vec<u8>,
    },
    /// The staged `count` parts replace the room's untagged snapshot; every untagged record up to
    /// `covers_seq` is dropped.
    SnapshotParts {
        /// The room.
        room: RoomId,
        /// The last record they cover.
        covers_seq: u64,
        /// How many parts are staged.
        count: u32,
    },
    /// Discard the staged parts: a complete snapshot older than the stored one.
    DropStagedParts {
        /// The room.
        room: RoomId,
    },
    /// Append a record of a tagged stream to the room's log (protocol 5, data format 4).
    TaggedRecord {
        /// The room.
        room: RoomId,
        /// Its stream.
        tag: StreamTag,
        /// The record.
        record: StoredRecord,
    },
    /// Stage one part of a tagged stream's snapshot (`staged/<tag>/`); part 0 discards that
    /// stream's staged parts first.
    TaggedSnapshotPart {
        /// The room.
        room: RoomId,
        /// The stream.
        tag: StreamTag,
        /// The last record the snapshot covers.
        covers_seq: u64,
        /// The part's place.
        index: u32,
        /// The signed envelope.
        envelope: Vec<u8>,
    },
    /// The staged `count` parts replace the stream's snapshot (`snapshots/<tag>`); every record
    /// of that stream up to `covers_seq` is dropped.
    TaggedSnapshotParts {
        /// The room.
        room: RoomId,
        /// The stream.
        tag: StreamTag,
        /// The last record they cover.
        covers_seq: u64,
        /// How many parts are staged.
        count: u32,
    },
    /// Discard a stream's staged parts.
    DropTaggedStagedParts {
        /// The room.
        room: RoomId,
        /// The stream.
        tag: StreamTag,
    },
    /// Store or replace the blob of a tag (`blobs/<tag>`).
    Blob {
        /// The room.
        room: RoomId,
        /// The blob's tag.
        tag: StreamTag,
        /// The sealed envelope.
        envelope: Vec<u8>,
    },
    /// The room links changed (a `Link`, a genesis of an owned room, a deleted linked room): the
    /// server writes [`Relay::links`](super::Relay::links) whole. A failed write is told to
    /// [`Relay::links_failed`](super::Relay::links_failed).
    Links,
    /// Delete the room (ADR 17n3 decision 7): the server writes the tombstone, then removes the
    /// room's directory. A failure before the tombstone is a store failure (the room comes
    /// back); one after it is the server's to log, the deletion stands.
    Delete {
        /// The room.
        room: RoomId,
    },
    /// Store or replace a passkey backup (ADR 0040 decision 13).
    Backup(StoredBackup),
    /// The backup links changed (`BackupLink`, a delete of a linked record, an account's
    /// deletion): the server writes [`Backups::links`](super::Backups::links) with the room links. A failed write
    /// reads the backups again and puts the links the file holds back.
    BackupLinks,
    /// Delete a passkey backup.
    DropBackup {
        /// Its id.
        id: curvyo_crypto_core::BackupId,
    },
    /// Read envelopes of a room served from disk and send each, in order, as a `Record` frame
    /// on the connection (a catch-up, ADR 1zr0 decision 6). Writes nothing.
    Read {
        /// To whom.
        connection: ConnectionId,
        /// The room.
        room: RoomId,
        /// What, in order.
        reads: Vec<StoredRead>,
    },
}
