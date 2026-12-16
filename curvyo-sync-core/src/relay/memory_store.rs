//! A relay store held in memory that answers [`StoreOp::Read`] as the server's disk does, for
//! the simulators and tests.

use std::collections::{BTreeMap, BTreeSet};

use super::bodies::{IndexEntry, RoomIndex, SnapshotIndex, StoredRead, StoredRoom, StreamTag};
use super::{RelayOutput, StoreOp};
use crate::frame::{ConnectionId, RecordKind, RelayFrame, RoomId};

/// The rooms a relay stored, with their envelopes: [`Self::apply`] carries out a [`StoreOp`] and
/// [`Self::indexes`] is what a restart of the relay reads (`Relay::restore_index`).
#[derive(Debug, Default, Clone)]
pub struct MemoryStore {
    /// Every room as stored.
    pub rooms: BTreeMap<RoomId, StoredRoom>,
    /// The snapshot parts staged per room (`snapshot.part/`).
    staged: BTreeMap<RoomId, Vec<Vec<u8>>>,
    /// The ids of deleted rooms (the server's `tombstones/`); [`Relay::with_tombstones`] reads
    /// them at a restart.
    ///
    /// [`Relay::with_tombstones`]: super::Relay::with_tombstones
    pub tombstones: BTreeSet<RoomId>,
}

impl MemoryStore {
    /// An empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The index of every stored room, as the server's startup scan reads it.
    #[must_use]
    pub fn indexes(&self) -> Vec<RoomIndex> {
        self.rooms.values().map(index_of).collect()
    }

    /// Carries out every store op in `out` and splices the answers of the reads in, each right
    /// after its read: what a shell does with a relay's outputs.
    pub fn settle(&mut self, out: Vec<RelayOutput>) -> Vec<RelayOutput> {
        let mut settled = Vec::with_capacity(out.len());
        for output in out {
            let answers = match &output {
                RelayOutput::Store(op) => self.apply(op.clone()),
                _ => Vec::new(),
            };
            settled.push(output);
            settled.extend(answers);
        }
        settled
    }

    /// Carries out `op`. A read answers with the `Record` frames to send, in order; a write, and
    /// a backup (the room relay never writes one), answer with nothing.
    pub fn apply(&mut self, op: StoreOp) -> Vec<RelayOutput> {
        match op {
            StoreOp::Keyring { room, entry } => self.room_mut(room).keyring.push(entry),
            StoreOp::Record { room, record } => self.room_mut(room).records.push(record),
            StoreOp::Snapshot {
                room,
                covers_seq,
                envelope,
            } => {
                let stored = self.room_mut(room);
                stored.records.retain(|r| r.seq > covers_seq);
                stored.snapshot = Some((covers_seq, envelope));
                stored.snapshot_rest.clear();
            }
            StoreOp::SnapshotPart {
                room,
                index,
                envelope,
                ..
            } => {
                let staged = self.staged.entry(room).or_default();
                if index == 0 {
                    staged.clear();
                }
                staged.push(envelope);
            }
            StoreOp::SnapshotParts {
                room, covers_seq, ..
            } => {
                let mut parts = self.staged.remove(&room).unwrap_or_default().into_iter();
                let stored = self.room_mut(room);
                stored.records.retain(|r| r.seq > covers_seq);
                stored.snapshot = parts.next().map(|first| (covers_seq, first));
                stored.snapshot_rest = parts.collect();
            }
            StoreOp::DropStagedParts { room } => {
                self.staged.remove(&room);
            }
            StoreOp::Delete { room } => {
                self.rooms.remove(&room);
                self.staged.remove(&room);
                self.tombstones.insert(room);
            }
            StoreOp::Read {
                connection,
                room,
                reads,
            } => return self.serve_reads(connection, room, reads),
            // The link table is the relay's: a restart reads it back from the relay it replaces.
            StoreOp::Links
            | StoreOp::BackupLinks
            | StoreOp::Backup(_)
            | StoreOp::DropBackup { .. } => {}
        }
        Vec::new()
    }

    /// The `Record` frames for the stored envelopes `reads` name, those the room holds.
    fn serve_reads(
        &self,
        connection: ConnectionId,
        room: RoomId,
        reads: Vec<StoredRead>,
    ) -> Vec<RelayOutput> {
        let stored = self.rooms.get(&room);
        reads
            .into_iter()
            .filter_map(|read| {
                let (seq, kind, envelope) = stored?.read(read)?;
                Some(RelayOutput::Send {
                    connection,
                    frame: RelayFrame::Record {
                        seq,
                        kind,
                        envelope,
                    },
                })
            })
            .collect()
    }

    fn room_mut(&mut self, room: RoomId) -> &mut StoredRoom {
        self.rooms.entry(room).or_insert_with(|| StoredRoom {
            room,
            keyring: Vec::new(),
            snapshot: None,
            snapshot_rest: Vec::new(),
            records: Vec::new(),
        })
    }
}

impl StoredRoom {
    /// The sequence, kind and envelope `read` names, `None` when the room holds no such one.
    fn read(&self, read: StoredRead) -> Option<(u64, RecordKind, Vec<u8>)> {
        match read {
            StoredRead::Part { covers_seq, index } => {
                let (covers, first) = self.snapshot.as_ref()?;
                if *covers != covers_seq {
                    return None;
                }
                let envelope = match usize::try_from(index).ok()?.checked_sub(1) {
                    None => first,
                    Some(rest) => self.snapshot_rest.get(rest)?,
                };
                Some((covers_seq, RecordKind::Snapshot, envelope.clone()))
            }
            StoredRead::Record { seq, kind } => {
                let record = self.records.iter().find(|r| r.seq == seq)?;
                Some((seq, kind, record.envelope.clone()))
            }
        }
    }
}

fn index_of(stored: &StoredRoom) -> RoomIndex {
    let length = |envelope: &[u8]| u32::try_from(envelope.len()).unwrap_or(u32::MAX);
    RoomIndex {
        room: stored.room,
        keyring: stored.keyring.clone(),
        snapshot: stored
            .snapshot
            .as_ref()
            .map(|(covers_seq, first)| SnapshotIndex {
                covers_seq: *covers_seq,
                parts: std::iter::once(first)
                    .chain(&stored.snapshot_rest)
                    .map(|part| length(part))
                    .collect(),
            }),
        records: stored
            .records
            .iter()
            .map(|r| IndexEntry {
                seq: r.seq,
                kind: r.kind,
                tag: StreamTag::default(),
                length: length(&r.envelope),
            })
            .collect(),
    }
}
