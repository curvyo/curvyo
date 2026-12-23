//! What the relay and its store exchange about a room's records, snapshot parts and blobs (ADR
//! 1zr0 decision 6): an index of their lengths, whose bytes the store reads for a catch-up.

use std::collections::BTreeMap;

use crate::frame::{RecordKind, RelayFrame, RoomId};

pub use crate::frame::StreamTag;

/// The length of an envelope as the index holds it; the bytes are on the shell's store.
pub(super) fn length_of(envelope: &[u8]) -> u32 {
    u32::try_from(envelope.len()).unwrap_or(u32::MAX)
}

/// One live record of a room's log in the index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexEntry {
    /// Its gapless sequence, from 1.
    pub seq: u64,
    /// Update or asset.
    pub kind: RecordKind,
    /// Its stream tag, zero for the untagged part (`log` kinds 0 and 1).
    pub tag: StreamTag,
    /// The envelope's length in bytes.
    pub length: u32,
}

/// The newest snapshot of a room in the index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotIndex {
    /// The last record it covers.
    pub covers_seq: u64,
    /// The length of each part's envelope, in order (one for a single-envelope snapshot).
    pub parts: Vec<u32>,
}

/// What the server's startup scan reads of one room: the keyring entries and the index, never
/// an envelope (ADR 1zr0 decision 6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomIndex {
    /// The room.
    pub room: RoomId,
    /// The accepted keyring entries, in the order they were appended.
    pub keyring: Vec<Vec<u8>>,
    /// The newest snapshot of the untagged part.
    pub snapshot: Option<SnapshotIndex>,
    /// The live records, ascending: each after its own stream's snapshot.
    pub records: Vec<IndexEntry>,
    /// The newest snapshot of each tagged stream (data directory format 4, `snapshots/`).
    pub streams: Vec<(StreamTag, SnapshotIndex)>,
    /// The length of each stored blob's envelope (`blobs/`).
    pub blobs: Vec<(StreamTag, u32)>,
}

/// One envelope the shell reads from its store and sends as a `Record` frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoredRead {
    /// Part `index` of the snapshot covering `covers_seq`, sent as a snapshot record of that
    /// sequence.
    Part {
        /// The sequence the snapshot covers.
        covers_seq: u64,
        /// The part's place.
        index: u32,
    },
    /// A record of the log.
    Record {
        /// Its sequence.
        seq: u64,
        /// Update or asset.
        kind: RecordKind,
    },
    /// Part `index` of a tagged stream's snapshot covering `covers_seq`, sent as a tagged
    /// snapshot record of that sequence.
    TaggedPart {
        /// The stream.
        tag: StreamTag,
        /// The sequence the snapshot covers.
        covers_seq: u64,
        /// The part's place.
        index: u32,
    },
    /// A tagged record of the log.
    TaggedRecord {
        /// Its stream.
        tag: StreamTag,
        /// Its sequence.
        seq: u64,
        /// Update or asset.
        kind: RecordKind,
    },
    /// The stored blob of a tag, sent as a present `Blob`.
    Blob {
        /// The blob's tag.
        tag: StreamTag,
    },
}

impl StoredRead {
    /// The frame that carries `envelope`, the bytes this read names: `Record` for the untagged
    /// part, `TaggedRecord` for a tagged stream, `Blob` for a blob.
    #[must_use]
    pub fn frame(self, envelope: Vec<u8>) -> RelayFrame {
        match self {
            Self::Part { covers_seq, .. } => RelayFrame::Record {
                seq: covers_seq,
                kind: RecordKind::Snapshot,
                envelope,
            },
            Self::Record { seq, kind } => RelayFrame::Record {
                seq,
                kind,
                envelope,
            },
            Self::TaggedPart {
                tag, covers_seq, ..
            } => RelayFrame::TaggedRecord {
                tag,
                seq: covers_seq,
                kind: RecordKind::Snapshot,
                envelope,
            },
            Self::TaggedRecord { tag, seq, kind } => RelayFrame::TaggedRecord {
                tag,
                seq,
                kind,
                envelope,
            },
            Self::Blob { tag } => RelayFrame::Blob {
                tag,
                envelope: Some(envelope),
            },
        }
    }
}

/// One stored record of a room's log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredRecord {
    /// Its gapless sequence, from 1.
    pub seq: u64,
    /// Update or asset.
    pub kind: RecordKind,
    /// The sealed envelope, as pushed.
    pub envelope: Vec<u8>,
}

/// Everything a store holds of one room, envelopes included: what [`super::MemoryStore`] keeps
/// (the server's startup scan reads a [`RoomIndex`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredRoom {
    /// The room.
    pub room: RoomId,
    /// The accepted keyring entries, in the order they were appended.
    pub keyring: Vec<Vec<u8>>,
    /// The newest snapshot: the sequence it covers and its envelope, the first part of a
    /// multi-part snapshot.
    pub snapshot: Option<(u64, Vec<u8>)>,
    /// The parts after the first of a multi-part snapshot (ADR 0037 decision 7), in order; empty
    /// for a single one.
    pub snapshot_rest: Vec<Vec<u8>>,
    /// The live records, ascending.
    pub records: Vec<StoredRecord>,
    /// The stream tag of each tagged record, by sequence (a record not named is untagged).
    pub tags: BTreeMap<u64, StreamTag>,
    /// The newest snapshot of each tagged stream: the sequence it covers and its parts.
    pub streams: BTreeMap<StreamTag, (u64, Vec<Vec<u8>>)>,
    /// The stored blobs.
    pub blobs: BTreeMap<StreamTag, Vec<u8>>,
}
