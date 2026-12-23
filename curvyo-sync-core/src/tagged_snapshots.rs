//! The reader's side of a tagged room's snapshots (ADR 17n3 notes 2026-12-22): it reassembles each
//! stream's snapshot by its clear tag and keeps only the entries whose sealed stream id has that
//! tag. A reader never routes by the clear tag; an entry whose tag differs is a relay fault.

use std::collections::BTreeMap;

use crate::frame::{RoomId, StreamTag};
use crate::stream_tag::stream_tag;
use crate::workspace_stream::{SnapshotAssembler, StreamEntry, StreamError};

/// What one snapshot part gave.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct TaggedEntries {
    /// The completed entries whose sealed stream id has the part's tag.
    pub entries: Vec<StreamEntry>,
    /// Whether an entry was dropped because its sealed stream id has another tag.
    pub mismatched: bool,
    /// Whether the part completed its snapshot.
    pub complete: bool,
}

/// The snapshots of a room's tagged streams being reassembled, one per tag.
#[derive(Debug)]
pub struct TaggedSnapshots {
    room: RoomId,
    assembling: BTreeMap<StreamTag, (u64, SnapshotAssembler)>,
}

impl TaggedSnapshots {
    /// Nothing being reassembled yet, for `room`.
    #[must_use]
    pub fn new(room: RoomId) -> Self {
        Self {
            room,
            assembling: BTreeMap::new(),
        }
    }

    /// Drops what was reassembled of stream `tag` (a cancelled fetch).
    pub fn forget(&mut self, tag: &StreamTag) {
        self.assembling.remove(tag);
    }

    /// One opened part of the snapshot of stream `tag` covering `covers`. A part of a new
    /// snapshot of the tag starts it again.
    ///
    /// # Errors
    /// As [`SnapshotAssembler::push_part`]; the tag's snapshot is dropped then.
    pub fn push(
        &mut self,
        tag: StreamTag,
        covers: u64,
        part: &[u8],
    ) -> Result<TaggedEntries, StreamError> {
        let fresh = self
            .assembling
            .get(&tag)
            .is_none_or(|(at, _)| *at != covers);
        if fresh {
            self.assembling
                .insert(tag, (covers, SnapshotAssembler::default()));
        }
        let Some((_, assembler)) = self.assembling.get_mut(&tag) else {
            return Err(StreamError::OutOfOrder);
        };
        let mut pushed = assembler.push_part(part);
        // A reconnect sends a snapshot from its first part again.
        if !fresh && pushed == Err(StreamError::OutOfOrder) {
            *assembler = SnapshotAssembler::default();
            pushed = assembler.push_part(part);
        }
        let complete = assembler.is_complete();
        if pushed.is_err() || complete {
            self.assembling.remove(&tag);
        }
        let mut out = TaggedEntries {
            complete,
            ..TaggedEntries::default()
        };
        for entry in pushed? {
            if stream_tag(self.room, entry.stream) == tag {
                out.entries.push(entry);
            } else {
                out.mismatched = true;
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
#[allow(clippy::assert_is_empty)]
mod tests {
    use super::*;
    use crate::workspace_stream::{encode_snapshot_stream, split_snapshot};

    const ROOM: RoomId = RoomId([9; 16]);

    fn parts(stream: [u8; 16], id: u8) -> Vec<Vec<u8>> {
        split_snapshot(
            &encode_snapshot_stream(&[StreamEntry {
                stream,
                bytes: vec![stream[0]; 10],
            }]),
            [id; 16],
        )
    }

    #[test]
    fn two_streams_covering_the_same_sequence_are_kept_apart() {
        let mut snapshots = TaggedSnapshots::new(ROOM);
        let a = [1; 16];
        let b = [2; 16];
        let got_a = snapshots
            .push(stream_tag(ROOM, a), 40, &parts(a, 1)[0])
            .unwrap();
        let got_b = snapshots
            .push(stream_tag(ROOM, b), 40, &parts(b, 2)[0])
            .unwrap();
        assert_eq!(got_a.entries[0].stream, a);
        assert_eq!(got_b.entries[0].stream, b);
        assert!(got_a.complete && got_b.complete);
    }

    #[test]
    fn a_snapshot_sent_again_from_its_first_part_starts_again() {
        let mut snapshots = TaggedSnapshots::new(ROOM);
        let a = [1; 16];
        let tag = stream_tag(ROOM, a);
        let big = StreamEntry {
            stream: a,
            bytes: vec![1; crate::PART_BYTES + 10],
        };
        let parts = split_snapshot(
            &encode_snapshot_stream(core::slice::from_ref(&big)),
            [3; 16],
        );
        assert_eq!(parts.len(), 2);
        assert!(
            snapshots
                .push(tag, 7, &parts[0])
                .unwrap()
                .entries
                .is_empty()
        );
        assert!(
            snapshots
                .push(tag, 7, &parts[0])
                .unwrap()
                .entries
                .is_empty()
        );
        let got = snapshots.push(tag, 7, &parts[1]).unwrap();
        assert_eq!(got.entries, vec![big]);
    }

    #[test]
    fn an_entry_under_another_tag_is_dropped() {
        let mut snapshots = TaggedSnapshots::new(ROOM);
        let got = snapshots
            .push(stream_tag(ROOM, [2; 16]), 40, &parts([1; 16], 1)[0])
            .unwrap();
        assert!(got.entries.is_empty());
        assert!(got.mismatched);
    }
}
