//! A room's live records as an index (ADR 1zr0 decision 6): each record's place, stream tag and
//! length, which a catch-up turns into reads for the shell. A record is live while its own
//! stream's snapshot does not cover it (ADR 17n3 note 2026-12-22: per-tag pruning).

use super::RestoreError;
use super::bodies::{IndexEntry, StoredRead, StreamTag, length_of};
use crate::frame::RecordKind;

/// One live record: its place in the index and its envelope's length.
#[derive(Debug, Clone)]
struct Live {
    seq: u64,
    kind: RecordKind,
    tag: StreamTag,
    length: u32,
}

/// The live records of a room, ascending.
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

    /// The head sequence when every stream's snapshot covers `covers(tag)`: the newest record or
    /// covered sequence, checking the records ascend and each lies after its own stream's
    /// snapshot.
    pub(super) fn head(
        &self,
        newest_cover: u64,
        covers: impl Fn(&StreamTag) -> u64,
    ) -> Result<u64, RestoreError> {
        let mut last = 0;
        for record in &self.list {
            if record.seq <= last || record.seq <= covers(&record.tag) {
                return Err(RestoreError::DamagedLog);
            }
            last = record.seq;
        }
        Ok(last.max(newest_cover))
    }

    /// Appends a stored record of stream `tag`.
    pub(super) fn push(&mut self, seq: u64, kind: RecordKind, tag: StreamTag, envelope: &[u8]) {
        let length = length_of(envelope);
        self.bytes += u64::from(length);
        self.list.push(Live {
            seq,
            kind,
            tag,
            length,
        });
    }

    /// How many live records there are.
    pub(super) fn len(&self) -> usize {
        self.list.len()
    }

    /// Whether a live record carries a tag.
    pub(super) fn any_tagged(&self) -> bool {
        self.list.iter().any(|r| r.tag != StreamTag::default())
    }

    /// The bytes of the live envelopes.
    pub(super) fn bytes(&self) -> u64 {
        self.bytes
    }

    /// The bytes of the live envelopes of stream `tag` a snapshot covering `covers` would prune.
    pub(super) fn bytes_up_to(&self, tag: &StreamTag, covers: u64) -> u64 {
        self.list
            .iter()
            .take_while(|r| r.seq <= covers)
            .filter(|r| r.tag == *tag)
            .map(|r| u64::from(r.length))
            .sum()
    }

    /// Drops the records of stream `tag` a snapshot covering `covers` holds.
    pub(super) fn prune(&mut self, tag: &StreamTag, covers: u64) {
        self.bytes -= self.bytes_up_to(tag, covers);
        self.list.retain(|r| r.seq > covers || r.tag != *tag);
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

    /// The reads of every live record after `after(tag)` whose stream `wanted` names, in
    /// sequence order: a `Record` for the untagged part, a `TaggedRecord` for a tagged stream.
    pub(super) fn reads_after(
        &self,
        after: impl Fn(&StreamTag) -> Option<u64>,
        reads: &mut Vec<StoredRead>,
    ) {
        for record in &self.list {
            let Some(from) = after(&record.tag) else {
                continue;
            };
            if record.seq <= from {
                continue;
            }
            reads.push(if record.tag == StreamTag::default() {
                StoredRead::Record {
                    seq: record.seq,
                    kind: record.kind,
                }
            } else {
                StoredRead::TaggedRecord {
                    tag: record.tag,
                    seq: record.seq,
                    kind: record.kind,
                }
            });
        }
    }
}
