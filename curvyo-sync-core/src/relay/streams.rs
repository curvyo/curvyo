//! A room's tagged part kept by stream tag (ADR 17n3 note 2026-12-22): each tagged stream's
//! snapshots and each tag's blob length. The relay reads neither; it only knows their tags and
//! sizes.

use std::collections::BTreeMap;

use super::StoreOp;
use super::bodies::{SnapshotIndex, StreamTag};
use super::snapshot::Snapshots;
use crate::frame::{ConnectionId, RoomId};

/// The tagged streams' snapshots and the blobs of one room.
#[derive(Debug, Default)]
pub(super) struct Streams {
    snapshots: BTreeMap<StreamTag, Snapshots>,
    blobs: BTreeMap<StreamTag, u32>,
}

impl Streams {
    /// The tagged part of the server's startup scan.
    pub(super) fn from_index(
        snapshots: Vec<(StreamTag, SnapshotIndex)>,
        blobs: Vec<(StreamTag, u32)>,
    ) -> Self {
        Self {
            snapshots: snapshots
                .into_iter()
                .map(|(tag, index)| (tag, Snapshots::tagged(tag, index)))
                .collect(),
            blobs: blobs.into_iter().collect(),
        }
    }

    /// Whether a tagged snapshot or a blob is stored (staged parts do not count).
    pub(super) fn holds_any(&self) -> bool {
        !self.blobs.is_empty() || self.snapshots.values().any(|s| s.current().is_some())
    }

    /// The bytes of the stored tagged snapshots and blobs.
    pub(super) fn bytes(&self) -> u64 {
        let snapshots: u64 = self.snapshots.values().map(Snapshots::bytes).sum();
        let blobs: u64 = self.blobs.values().map(|len| u64::from(*len)).sum();
        snapshots + blobs
    }

    /// The bytes staged for every tagged stream but `except`.
    pub(super) fn staged_bytes_except(&self, except: &StreamTag) -> u64 {
        self.snapshots
            .iter()
            .filter(|(tag, _)| *tag != except)
            .map(|(_, s)| s.staged_bytes())
            .sum()
    }

    /// The sequence the stream's stored snapshot covers, 0 without one.
    pub(super) fn covers(&self, tag: &StreamTag) -> u64 {
        self.snapshots.get(tag).map_or(0, Snapshots::covers)
    }

    /// The highest sequence any tagged snapshot covers.
    pub(super) fn newest_cover(&self) -> u64 {
        self.snapshots
            .values()
            .map(Snapshots::covers)
            .max()
            .unwrap_or(0)
    }

    /// The stream's snapshots, made empty at its first upload.
    pub(super) fn stream_mut(&mut self, tag: StreamTag) -> &mut Snapshots {
        self.snapshots
            .entry(tag)
            .or_insert_with(|| Snapshots::empty(tag))
    }

    /// The stream's snapshots, if it ever uploaded one.
    pub(super) fn stream(&self, tag: &StreamTag) -> Option<&Snapshots> {
        self.snapshots.get(tag)
    }

    /// Every stream with a stored snapshot, ascending by tag.
    pub(super) fn stored(&self) -> impl Iterator<Item = (&StreamTag, &(u64, Vec<u32>))> {
        self.snapshots
            .iter()
            .filter_map(|(tag, s)| s.current().map(|current| (tag, current)))
    }

    /// The stored snapshots as an index.
    pub(super) fn index(&self) -> Vec<(StreamTag, SnapshotIndex)> {
        self.snapshots
            .iter()
            .filter_map(|(tag, s)| s.index().map(|index| (*tag, index)))
            .collect()
    }

    /// The blob lengths.
    pub(super) fn blob_index(&self) -> Vec<(StreamTag, u32)> {
        self.blobs.iter().map(|(tag, len)| (*tag, *len)).collect()
    }

    /// The length of a tag's blob, if stored.
    pub(super) fn blob(&self, tag: &StreamTag) -> Option<u32> {
        self.blobs.get(tag).copied()
    }

    /// A blob of `length` bytes replaces the tag's.
    pub(super) fn put_blob(&mut self, tag: StreamTag, length: u32) {
        self.blobs.insert(tag, length);
    }

    /// `connection` left: every unfinished upload of it is dropped.
    pub(super) fn forget(
        &mut self,
        room: RoomId,
        connection: ConnectionId,
        out: &mut Vec<StoreOp>,
    ) {
        for snapshots in self.snapshots.values_mut() {
            snapshots.forget(room, connection, out);
        }
    }
}
