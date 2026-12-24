//! A client's view of a tagged room's streams (ADR 17n3 notes 2026-12-22, plan C2.2): per stream
//! tag the cursor taken from delivered records and `Ack` sequences, the tail since the stream's
//! last snapshot, and when that stream's snapshot is due.

use std::collections::BTreeMap;

use crate::frame::StreamTag;

/// The least tail bytes that make a stream's snapshot due: 256 KiB **(Proposal)**.
const MIN_TAIL_BYTES: u64 = 256 * 1024;
/// The least tail records that make a stream's snapshot due **(Proposal)**.
const MIN_TAIL_RECORDS: u64 = 200;
/// Snapshot bytes per tail record of the record rule: 8 KiB **(Proposal)**.
const BYTES_PER_RECORD: u64 = 8 * 1024;

/// Whether a stream's snapshot is due (ADR 17n3 note 2026-12-22): its tail since the last snapshot
/// has reached max(256 KiB, half the last snapshot's bytes) or max(200, the last snapshot's bytes
/// / 8 KiB) records **(Proposal)**. One stream's fetch then reads at most about 1.5 times its
/// snapshot plus 256 KiB.
#[must_use]
pub fn stream_snapshot_due(tail_bytes: u64, tail_records: u64, last_snapshot_bytes: u64) -> bool {
    tail_bytes >= MIN_TAIL_BYTES.max(last_snapshot_bytes / 2)
        || tail_records >= MIN_TAIL_RECORDS.max(last_snapshot_bytes / BYTES_PER_RECORD)
}

/// What the client knows of one tagged stream.
#[derive(Debug, Clone, Default)]
struct Stream {
    /// The sealed stream id, once a verified record or an own push named it.
    id: Option<[u8; 16]>,
    /// The highest sequence of the stream this client holds: delivered records and snapshots,
    /// and own pushes the relay acknowledged ("stored means acknowledged"), never a push alone.
    cursor: u64,
    /// Records and bytes since the stream's last snapshot.
    tail: (u64, u64),
    /// The bytes of the stream's last snapshot, and the sequence it covers.
    last: (u64, u64),
    /// Whether its snapshot was asked of the app and not uploaded yet.
    asked: bool,
}

/// Every tagged stream this client has seen in its room.
#[derive(Debug, Default)]
pub(super) struct StreamBook {
    streams: BTreeMap<StreamTag, Stream>,
}

impl StreamBook {
    /// `tag` is the stream `id`'s, as a verified record or an own push showed.
    pub(super) fn learn(&mut self, tag: StreamTag, id: [u8; 16]) {
        self.streams.entry(tag).or_default().id = Some(id);
    }

    /// A subset session receives the stream `tag` (`id`, `None` for the untagged part) and holds
    /// it through `since` already (the host's stored cursor).
    pub(super) fn begin(&mut self, tag: StreamTag, id: Option<[u8; 16]>, since: u64) {
        let stream = self.streams.entry(tag).or_default();
        if id.is_some() {
            stream.id = id;
        }
        stream.cursor = stream.cursor.max(since);
    }

    /// A record of `len` sealed bytes at `seq`: delivered, or an own push acknowledged.
    pub(super) fn record(&mut self, tag: StreamTag, seq: u64, len: u64) {
        let stream = self.streams.entry(tag).or_default();
        stream.cursor = stream.cursor.max(seq);
        stream.tail.0 += 1;
        stream.tail.1 = stream.tail.1.saturating_add(len);
    }

    /// A record of `len` bytes of `tag` that counts toward its tail without moving its cursor
    /// (an own push stored behind a record that waits for a key).
    pub(super) fn count(&mut self, tag: StreamTag, len: u64) {
        let stream = self.streams.entry(tag).or_default();
        stream.tail.0 += 1;
        stream.tail.1 = stream.tail.1.saturating_add(len);
    }

    /// A received snapshot part of `len` bytes covering `covers`: the parts of one snapshot share
    /// it, so their sizes add up.
    pub(super) fn snapshot_part(&mut self, tag: StreamTag, covers: u64, len: u64) {
        let stream = self.streams.entry(tag).or_default();
        stream.cursor = stream.cursor.max(covers);
        stream.tail = (0, 0);
        stream.last = if stream.last.1 == covers {
            (stream.last.0.saturating_add(len), covers)
        } else {
            (len, covers)
        };
    }

    /// This client uploaded a snapshot of `bytes` plaintext bytes for `tag`.
    pub(super) fn uploaded(&mut self, tag: StreamTag, id: [u8; 16], covers: u64, bytes: u64) {
        let stream = self.streams.entry(tag).or_default();
        stream.id = Some(id);
        stream.tail = (0, 0);
        stream.last = (bytes, covers);
        stream.asked = false;
    }

    /// A snapshot asked of the app was not stored: it is asked again when due.
    pub(super) fn not_stored(&mut self) {
        for stream in self.streams.values_mut() {
            stream.asked = false;
        }
    }

    /// The sequence through which this client holds the stream `tag` (0 for one it never saw).
    pub(super) fn cursor(&self, tag: &StreamTag) -> u64 {
        self.streams.get(tag).map_or(0, |s| s.cursor)
    }

    /// The streams whose snapshot is due and was not asked yet, now marked asked, each with its
    /// cursor; only those whose id is known, since the app builds a snapshot by id, and that
    /// `whole` admits (a subset session: only streams whose fetch ended).
    pub(super) fn take_due(&mut self, whole: impl Fn(&StreamTag) -> bool) -> Vec<([u8; 16], u64)> {
        let mut due = Vec::new();
        for (tag, stream) in &mut self.streams {
            let (records, bytes) = stream.tail;
            if let Some(id) = stream.id
                && !stream.asked
                && whole(tag)
                && stream_snapshot_due(bytes, records, stream.last.0)
            {
                stream.asked = true;
                due.push((id, stream.cursor));
            }
        }
        due
    }

    /// Every stream whose id is known and that `whole` admits, with its cursor: a removal
    /// snapshots each of them under the new epoch (ADR 17n3 notes 2026-12-22).
    pub(super) fn held(&mut self, whole: impl Fn(&StreamTag) -> bool) -> Vec<([u8; 16], u64)> {
        let mut held = Vec::new();
        for (tag, stream) in &mut self.streams {
            if let Some(id) = stream.id
                && whole(tag)
            {
                stream.asked = true;
                held.push((id, stream.cursor));
            }
        }
        held
    }

    /// Forgets the stream `tag`: a cancelled fetch drops what came of it.
    pub(super) fn forget(&mut self, tag: &StreamTag) {
        self.streams.remove(tag);
    }

    /// Whether any stream's cursor is above `head` (a restored room's `Welcome`).
    pub(super) fn any_above(&self, head: u64) -> bool {
        self.streams.values().any(|s| s.cursor > head)
    }

    /// Every stream's cursor goes back to at most `head` (a restored room).
    pub(super) fn rewind_all(&mut self, head: u64) {
        for stream in self.streams.values_mut() {
            stream.cursor = stream.cursor.min(head);
            stream.asked = false;
        }
    }

    /// The stream `tag` is read again from `since` (a resync): its cursor goes back to it.
    pub(super) fn rewind(&mut self, tag: &StreamTag, since: u64) {
        if let Some(stream) = self.streams.get_mut(tag) {
            stream.cursor = stream.cursor.min(since);
        }
    }
}

#[cfg(test)]
#[allow(clippy::assert_is_empty)]
mod tests {
    use super::*;

    const T: StreamTag = [7; 16];

    #[test]
    fn the_due_rule_has_its_floors_and_grows_with_the_snapshot() {
        assert!(!stream_snapshot_due(256 * 1024 - 1, 199, 0));
        assert!(stream_snapshot_due(256 * 1024, 0, 0));
        assert!(stream_snapshot_due(0, 200, 0));
        // A 4 MiB snapshot: half of it, and 512 records.
        let last = 4 * 1024 * 1024;
        assert!(!stream_snapshot_due(2 * 1024 * 1024 - 1, 511, last));
        assert!(stream_snapshot_due(2 * 1024 * 1024, 0, last));
        assert!(stream_snapshot_due(0, 512, last));
    }

    #[test]
    fn the_cursor_moves_by_delivered_and_acknowledged_records_only() {
        let mut book = StreamBook::default();
        assert_eq!(book.cursor(&T), 0);
        book.record(T, 5, 10);
        book.snapshot_part(T, 9, 10);
        assert_eq!(book.cursor(&T), 9);
        book.record(T, 7, 10);
        assert_eq!(book.cursor(&T), 9, "an older record does not move it back");
    }

    #[test]
    fn a_stream_is_asked_once_and_only_with_a_known_id() {
        let mut book = StreamBook::default();
        for seq in 1..=200 {
            book.record(T, seq, 1);
        }
        assert!(book.take_due(|_| true).is_empty(), "no id known yet");
        book.learn(T, [1; 16]);
        assert!(book.take_due(|_| false).is_empty(), "not held whole");
        assert_eq!(book.take_due(|_| true), vec![([1; 16], 200)]);
        assert!(book.take_due(|_| true).is_empty(), "asked once");
        book.not_stored();
        assert_eq!(book.take_due(|_| true), vec![([1; 16], 200)]);
        book.uploaded(T, [1; 16], 200, 1);
        assert!(book.take_due(|_| true).is_empty(), "the tail starts again");
    }

    #[test]
    fn a_snapshot_in_parts_adds_up_and_starts_the_tail_again() {
        let mut book = StreamBook::default();
        book.learn(T, [1; 16]);
        book.record(T, 1, 100_000);
        book.snapshot_part(T, 3, 1_000_000);
        book.snapshot_part(T, 3, 1_000_000);
        // Last snapshot 2 MB: 1 MB of tail or 244 records are due.
        book.record(T, 4, 999_999);
        assert!(book.take_due(|_| true).is_empty());
        book.record(T, 5, 1);
        assert_eq!(book.take_due(|_| true), vec![([1; 16], 5)]);
    }
}
