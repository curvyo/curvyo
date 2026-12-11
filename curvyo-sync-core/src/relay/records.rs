//! A room's live records after its snapshot as an index (ADR 1zr0 decision 6): each record's
//! place, length and body, which a catch-up sends as frames or as reads for the shell.

use super::bodies::{Body, IndexEntry, StoredRead, StoredRecord, StreamTag};
use super::snapshot::Snapshots;
use super::{RelayOutput, RestoreError, StoreOp};
use crate::frame::{ConnectionId, RecordKind, RelayFrame, RoomId};

/// One live record: its place in the index and its envelope.
#[derive(Debug, Clone)]
struct Live {
    seq: u64,
    kind: RecordKind,
    tag: StreamTag,
    body: Body,
}

/// The records after a room's snapshot, ascending.
pub(super) struct Records {
    list: Vec<Live>,
    /// Whether envelopes are kept in memory (simulators) or left to the shell's store (server).
    keep: bool,
}

impl Records {
    pub(super) fn new(keep: bool) -> Self {
        Self {
            list: Vec::new(),
            keep,
        }
    }

    /// Records with their envelopes, from a simulator's store.
    pub(super) fn kept(stored: Vec<StoredRecord>) -> Self {
        let list = stored
            .into_iter()
            .map(|r| Live {
                seq: r.seq,
                kind: r.kind,
                tag: StreamTag::default(),
                body: Body::Kept(r.envelope),
            })
            .collect();
        Self { list, keep: true }
    }

    /// Records of the server's startup scan: the index only.
    pub(super) fn on_disk(index: Vec<IndexEntry>) -> Self {
        let list = index
            .into_iter()
            .map(|r| Live {
                seq: r.seq,
                kind: r.kind,
                tag: r.tag,
                body: Body::OnDisk(r.length),
            })
            .collect();
        Self { list, keep: false }
    }

    /// Whether envelopes stay in memory.
    pub(super) fn keep(&self) -> bool {
        self.keep
    }

    /// The head sequence after a snapshot covering `covers`, checking the records ascend after it
    /// with a zero tag.
    pub(super) fn head(&self, covers: u64) -> Result<u64, RestoreError> {
        let mut head = covers;
        for record in &self.list {
            if record.seq <= head || record.tag != StreamTag::default() {
                return Err(RestoreError::DamagedLog);
            }
            head = record.seq;
        }
        Ok(head)
    }

    /// A body for a new envelope, kept or reduced to its length.
    pub(super) fn body(&self, envelope: &[u8]) -> Body {
        Body::new(envelope, self.keep)
    }

    /// Appends a stored record.
    pub(super) fn push(&mut self, seq: u64, kind: RecordKind, envelope: &[u8]) {
        self.list.push(Live {
            seq,
            kind,
            tag: StreamTag::default(),
            body: self.body(envelope),
        });
    }

    /// Drops the records a snapshot covers.
    pub(super) fn prune(&mut self, covers: u64) {
        self.list.retain(|r| r.seq > covers);
    }

    /// The records with the envelopes kept in memory (empty ones when they are on disk).
    pub(super) fn stored(&self) -> Vec<StoredRecord> {
        self.list
            .iter()
            .map(|r| StoredRecord {
                seq: r.seq,
                kind: r.kind,
                envelope: r.body.bytes(),
            })
            .collect()
    }

    /// The index entries.
    pub(super) fn index(&self) -> Vec<IndexEntry> {
        self.list
            .iter()
            .map(|r| IndexEntry {
                seq: r.seq,
                kind: r.kind,
                tag: r.tag,
                length: u32::try_from(r.body.len()).unwrap_or(u32::MAX),
            })
            .collect()
    }

    /// The envelope bytes held in memory.
    pub(super) fn resident(&self) -> u64 {
        self.list.iter().map(|r| r.body.resident()).sum()
    }

    /// Sends the snapshot (for a cursor of 0 or one before it) and the records after the cursor:
    /// kept envelopes as frames, envelopes on disk as one read the shell carries out in order.
    pub(super) fn catch_up(
        &self,
        room: RoomId,
        snapshots: &Snapshots,
        connection: ConnectionId,
        since_seq: u64,
        out: &mut Vec<RelayOutput>,
    ) {
        let mut reads = Vec::new();
        let mut serve = |seq, kind, body: &Body, read| match body {
            Body::Kept(envelope) => out.push(RelayOutput::Send {
                connection,
                frame: RelayFrame::Record {
                    seq,
                    kind,
                    envelope: envelope.clone(),
                },
            }),
            Body::OnDisk(_) => reads.push(read),
        };
        let mut after = since_seq;
        // A multi-part snapshot goes out as consecutive snapshot records of one sequence.
        if let Some((covers, parts)) = snapshots.current()
            && (since_seq == 0 || since_seq < *covers)
        {
            for (index, body) in (0..).zip(parts) {
                let read = StoredRead::Part {
                    covers_seq: *covers,
                    index,
                };
                serve(*covers, RecordKind::Snapshot, body, read);
            }
            after = *covers;
        }
        for record in self.list.iter().filter(|r| r.seq > after) {
            let read = StoredRead::Record {
                seq: record.seq,
                kind: record.kind,
            };
            serve(record.seq, record.kind, &record.body, read);
        }
        if !reads.is_empty() {
            out.push(RelayOutput::Store(StoreOp::Read {
                connection,
                room,
                reads,
            }));
        }
    }
}
