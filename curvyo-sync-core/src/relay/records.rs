//! A room's live records after its snapshot as an index (ADR 1zr0 decision 6): each record's
//! place and length, which a catch-up turns into reads for the shell.

use super::bodies::{IndexEntry, StoredRead, StreamTag, length_of};
use super::snapshot::Snapshots;
use super::{RelayOutput, RestoreError, StoreOp};
use crate::frame::{ConnectionId, RecordKind, RoomId};

/// One live record: its place in the index and its envelope's length.
#[derive(Debug, Clone)]
struct Live {
    seq: u64,
    kind: RecordKind,
    tag: StreamTag,
    length: u32,
}

/// The records after a room's snapshot, ascending.
pub(super) struct Records {
    list: Vec<Live>,
    /// The sum of the live envelope lengths.
    bytes: u64,
}

impl Records {
    pub(super) fn new() -> Self {
        Self {
            list: Vec::new(),
            bytes: 0,
        }
    }

    /// Records of the server's startup scan.
    pub(super) fn from_index(index: Vec<IndexEntry>) -> Self {
        let list: Vec<Live> = index
            .into_iter()
            .map(|r| Live {
                seq: r.seq,
                kind: r.kind,
                tag: r.tag,
                length: r.length,
            })
            .collect();
        let bytes = list.iter().map(|r| u64::from(r.length)).sum();
        Self { list, bytes }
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

    /// Appends a stored record.
    pub(super) fn push(&mut self, seq: u64, kind: RecordKind, envelope: &[u8]) {
        let length = length_of(envelope);
        self.bytes += u64::from(length);
        self.list.push(Live {
            seq,
            kind,
            tag: StreamTag::default(),
            length,
        });
    }

    /// How many live records there are.
    pub(super) fn len(&self) -> usize {
        self.list.len()
    }

    /// The bytes of the live envelopes.
    pub(super) fn bytes(&self) -> u64 {
        self.bytes
    }

    /// The bytes of the live envelopes a snapshot covering `covers` would prune.
    pub(super) fn bytes_up_to(&self, covers: u64) -> u64 {
        self.list
            .iter()
            .take_while(|r| r.seq <= covers)
            .map(|r| u64::from(r.length))
            .sum()
    }

    /// Drops the records a snapshot covers.
    pub(super) fn prune(&mut self, covers: u64) {
        self.bytes -= self.bytes_up_to(covers);
        self.list.retain(|r| r.seq > covers);
    }

    /// The index entries.
    pub(super) fn index(&self) -> Vec<IndexEntry> {
        self.list
            .iter()
            .map(|r| IndexEntry {
                seq: r.seq,
                kind: r.kind,
                tag: r.tag,
                length: r.length,
            })
            .collect()
    }

    /// Asks the shell to read and send, in order, the snapshot (for a cursor of 0 or one before
    /// it) and the records after the cursor.
    pub(super) fn catch_up(
        &self,
        room: RoomId,
        snapshots: &Snapshots,
        connection: ConnectionId,
        since_seq: u64,
        out: &mut Vec<RelayOutput>,
    ) {
        let mut reads = Vec::new();
        let mut after = since_seq;
        // A multi-part snapshot goes out as consecutive snapshot records of one sequence.
        if let Some((covers, parts)) = snapshots.current()
            && (since_seq == 0 || since_seq < *covers)
        {
            for index in 0..u32::try_from(parts.len()).unwrap_or(u32::MAX) {
                reads.push(StoredRead::Part {
                    covers_seq: *covers,
                    index,
                });
            }
            after = *covers;
        }
        reads.extend(
            self.list
                .iter()
                .filter(|r| r.seq > after)
                .map(|r| StoredRead::Record {
                    seq: r.seq,
                    kind: r.kind,
                }),
        );
        if !reads.is_empty() {
            out.push(RelayOutput::Store(StoreOp::Read {
                connection,
                room,
                reads,
            }));
        }
    }
}
