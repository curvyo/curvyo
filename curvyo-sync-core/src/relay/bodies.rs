//! What the relay and its store exchange about a room's records and snapshot parts (ADR 1zr0
//! decision 6): an index of their lengths, whose bytes the store reads for a catch-up.

use crate::frame::{RecordKind, RoomId};

/// The stream tag column of the index: zero until stream tags exist (data directory format 4,
/// ADR 17n3 decision 1, plan task C2.1); in memory only.
pub type StreamTag = [u8; 16];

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
    /// Its stream tag, zero until format 4.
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
    /// The newest snapshot.
    pub snapshot: Option<SnapshotIndex>,
    /// The records after the snapshot, ascending.
    pub records: Vec<IndexEntry>,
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
    /// The records after the snapshot, ascending.
    pub records: Vec<StoredRecord>,
}
