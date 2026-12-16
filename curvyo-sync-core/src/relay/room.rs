//! One room's stored state and rules (ADR 0031 decisions 5, 6a, 10): the gapless record
//! sequence, the keyring sent before any record, removal closing connections, and snapshot
//! replace and prune. The records and snapshot parts are an index (ADR 1zr0 decision 6).

use std::collections::BTreeMap;

use curvyo_crypto_core::keyring::{Entry, Keyring};
use curvyo_crypto_core::{EnvelopeHeader, EnvelopeKind, MemberId};

use super::bodies::{RoomIndex, StoredRecord};
use super::quota::Allowance;
use super::records::Records;
use super::room_snapshot::Part;
use super::snapshot::Snapshots;
use super::{RelayOutput, RestoreError, StoreOp};
use crate::frame::{ClientFrame, ConnectionId, RecordKind, RefusalReason, RelayFrame, RoomId};

/// What a room did with an admitted connection's frame.
pub(super) enum Handled {
    /// Handled (stored, relayed, answered or ignored).
    Done,
    /// A snapshot upload the quotas do not admit was dropped (ADR 17n3 decision 6); the shell
    /// tells a protocol 4 uploader.
    Full,
}

/// One room: its keyring, the index of its log after the newest snapshot, and its admitted
/// connections.
pub struct RoomLog {
    pub(super) room: RoomId,
    entries: Vec<(Entry, Vec<u8>)>,
    keyring: Keyring,
    pub(super) head_seq: u64,
    pub(super) snapshots: Snapshots,
    pub(super) records: Records,
    online: BTreeMap<ConnectionId, MemberId>,
}

impl RoomLog {
    pub(super) fn new(room: RoomId, genesis: Entry, bytes: Vec<u8>, keyring: Keyring) -> Self {
        Self {
            room,
            entries: vec![(genesis, bytes)],
            keyring,
            head_seq: 0,
            snapshots: Snapshots::default(),
            records: Records::new(),
            online: BTreeMap::new(),
        }
    }

    /// A room from the server's startup scan: the index only, the envelopes stay on disk.
    pub(super) fn restore_index(index: RoomIndex) -> Result<Self, RestoreError> {
        let snapshots = Snapshots::from_index(index.snapshot);
        let records = Records::from_index(index.records);
        Self::rebuild(index.room, index.keyring, snapshots, records)
    }

    fn rebuild(
        room: RoomId,
        keyring: Vec<Vec<u8>>,
        snapshots: Snapshots,
        records: Records,
    ) -> Result<Self, RestoreError> {
        let mut entries = Vec::with_capacity(keyring.len());
        for bytes in keyring {
            let entry = Entry::decode(&bytes).map_err(|_| RestoreError::DamagedKeyring)?;
            entries.push((entry, bytes));
        }
        let plain: Vec<Entry> = entries.iter().map(|(e, _)| e.clone()).collect();
        let replayed = Keyring::replay(&plain).map_err(|_| RestoreError::DamagedKeyring)?;
        if replayed.document_id() != room.document_id() {
            return Err(RestoreError::DamagedKeyring);
        }
        let head_seq = records.head(snapshots.covers())?;
        Ok(Self {
            room,
            entries,
            keyring: replayed,
            head_seq,
            snapshots,
            records,
            online: BTreeMap::new(),
        })
    }

    /// The room's id.
    #[must_use]
    pub fn room(&self) -> RoomId {
        self.room
    }

    /// The replayed keyring the relay holds (its membership check, ADR 0010 §10).
    #[must_use]
    pub fn keyring(&self) -> &Keyring {
        &self.keyring
    }

    /// The bytes the room stores: its keyring entries, its live record envelopes and its current
    /// snapshot's parts (ADR 17n3 decision 6; not the files' framing, not staged parts). The
    /// quotas, `Usage` and the admin socket's room size are this number.
    #[must_use]
    pub fn stored_bytes(&self) -> super::Bytes {
        super::Bytes(self.used())
    }

    /// [`Self::stored_bytes`] as the relay's own arithmetic uses it.
    pub(super) fn used(&self) -> u64 {
        let entries: u64 = self.entries.iter().map(|(_, b)| b.len() as u64).sum();
        entries + self.records.bytes() + self.snapshots.bytes()
    }

    /// The newest record sequence.
    #[must_use]
    pub fn head_seq(&self) -> u64 {
        self.head_seq
    }

    /// The sequence the stored snapshot covers, 0 without one.
    #[must_use]
    pub fn snapshot_seq(&self) -> u64 {
        self.snapshots.covers()
    }

    /// The admitted connections.
    pub(super) fn connections(&self) -> Vec<ConnectionId> {
        self.online.keys().copied().collect()
    }

    /// Takes over the admitted connections of the room this one replaces (a rebuild after a
    /// failed store write).
    pub(super) fn take_online(&mut self, old: Self) {
        self.online = old.online;
    }

    /// The member an admitted connection proved to be.
    pub(super) fn member_of(&self, connection: ConnectionId) -> Option<MemberId> {
        self.online.get(&connection).copied()
    }

    /// How many live records the room holds (after its newest snapshot).
    #[must_use]
    pub fn record_count(&self) -> usize {
        self.records.len()
    }

    /// The members with an open, admitted connection.
    #[must_use]
    pub fn online(&self) -> Vec<MemberId> {
        self.online.values().copied().collect()
    }

    /// The keyring and the index, as the server's startup scan reads them.
    #[must_use]
    pub fn index(&self) -> RoomIndex {
        RoomIndex {
            room: self.room,
            keyring: self.entries.iter().map(|(_, b)| b.clone()).collect(),
            snapshot: self.snapshots.index(),
            records: self.records.index(),
        }
    }

    /// Admits a connection: `Welcome`, every keyring entry, then the snapshot (for a cursor of
    /// 0 or one before it) and the records after the cursor, then the peers.
    pub(super) fn admit(
        &mut self,
        connection: ConnectionId,
        member: MemberId,
        since_seq: u64,
        out: &mut Vec<RelayOutput>,
    ) {
        let send = |frame| RelayOutput::Send { connection, frame };
        out.push(send(RelayFrame::Welcome {
            head_seq: self.head_seq,
            snapshot_seq: self.snapshot_seq(),
            connection,
        }));
        self.send_keyring(connection, out);
        self.records
            .catch_up(self.room, &self.snapshots, connection, since_seq, out);
        for (&other, &other_member) in &self.online {
            out.push(send(RelayFrame::Peer {
                connection: other,
                identity: Some(other_member),
            }));
            out.push(RelayOutput::Send {
                connection: other,
                frame: RelayFrame::Peer {
                    connection,
                    identity: Some(member),
                },
            });
        }
        self.online.insert(connection, member);
    }

    /// Sends every accepted keyring entry to one connection.
    pub(super) fn send_keyring(&self, connection: ConnectionId, out: &mut Vec<RelayOutput>) {
        for (_, bytes) in &self.entries {
            out.push(RelayOutput::Send {
                connection,
                frame: RelayFrame::Keyring {
                    entry: bytes.clone(),
                },
            });
        }
    }

    /// A connection left: the others are told.
    pub(super) fn leave(&mut self, connection: ConnectionId, out: &mut Vec<RelayOutput>) {
        let mut ops = Vec::new();
        self.snapshots.forget(self.room, connection, &mut ops);
        out.extend(ops.into_iter().map(RelayOutput::Store));
        if self.online.remove(&connection).is_none() {
            return;
        }
        self.broadcast(
            Some(connection),
            &RelayFrame::Peer {
                connection,
                identity: None,
            },
            out,
        );
    }

    /// A frame from an admitted connection.
    pub(super) fn handle(
        &mut self,
        connection: ConnectionId,
        frame: ClientFrame,
        allowance: Allowance,
        out: &mut Vec<RelayOutput>,
    ) -> Result<Handled, RefusalReason> {
        match frame {
            ClientFrame::Keyring { entry } => {
                let decoded = Entry::decode(&entry).map_err(|_| RefusalReason::Protocol)?;
                // An entry the replay refuses is dropped, not stored (Proposal): every replica
                // replays to the same verdict, so storing it would only cost space.
                self.append_entry(decoded, &entry, Some(connection), out);
            }
            ClientFrame::Push {
                client_id,
                kind,
                envelope,
            } => self.on_push(connection, client_id, kind, envelope, out)?,
            ClientFrame::Snapshot {
                covers_seq,
                envelope,
            } => return self.on_snapshot(covers_seq, envelope, allowance, out),
            ClientFrame::SnapshotPart {
                covers_seq,
                index,
                last,
                envelope,
            } => {
                let part = Part {
                    covers_seq,
                    index,
                    last,
                    envelope,
                };
                return self.on_snapshot_part(connection, part, allowance, out);
            }
            ClientFrame::Awareness { envelope } => {
                self.check_envelope(&envelope, EnvelopeKind::Presence)?;
                self.broadcast(
                    Some(connection),
                    &RelayFrame::Awareness {
                        connection,
                        envelope,
                    },
                    out,
                );
            }
            ClientFrame::Ping => out.push(RelayOutput::Send {
                connection,
                frame: RelayFrame::Pong,
            }),
            ClientFrame::Hello { .. }
            | ClientFrame::Proof { .. }
            | ClientFrame::PairOpen
            | ClientFrame::PairJoin { .. }
            | ClientFrame::PairMsg { .. }
            | ClientFrame::PairClose { .. }
            | ClientFrame::BackupGet { .. }
            | ClientFrame::BackupBegin { .. }
            | ClientFrame::BackupPut { .. }
            | ClientFrame::BackupDelete { .. }
            | ClientFrame::DeleteRoom { .. }
            | ClientFrame::Ticket { .. }
            | ClientFrame::DeviceGroup { .. }
            | ClientFrame::Link { .. }
            | ClientFrame::BackupLink { .. } => {
                return Err(RefusalReason::Protocol);
            }
        }
        Ok(Handled::Done)
    }

    /// Stores a pushed update or asset under the next sequence, acknowledges it to the sender
    /// and relays it to the others.
    fn on_push(
        &mut self,
        connection: ConnectionId,
        client_id: u64,
        kind: RecordKind,
        envelope: Vec<u8>,
        out: &mut Vec<RelayOutput>,
    ) -> Result<(), RefusalReason> {
        let expected = match kind {
            RecordKind::Update => EnvelopeKind::Update,
            RecordKind::Asset => EnvelopeKind::Asset,
            RecordKind::Snapshot => return Err(RefusalReason::Protocol),
        };
        self.check_envelope(&envelope, expected)?;
        self.head_seq += 1;
        let seq = self.head_seq;
        out.push(RelayOutput::Store(StoreOp::Record {
            room: self.room,
            record: StoredRecord {
                seq,
                kind,
                envelope: envelope.clone(),
            },
        }));
        out.push(RelayOutput::Send {
            connection,
            frame: RelayFrame::Ack { client_id, seq },
        });
        self.records.push(seq, kind, &envelope);
        let frame = RelayFrame::Record {
            seq,
            kind,
            envelope,
        };
        self.broadcast(Some(connection), &frame, out);
        Ok(())
    }

    /// Appends an entry the replay accepts, stores it, relays it to every admitted connection
    /// but `from`, and closes the connections of members it removed. Returns whether it was
    /// appended (false for a refused or known entry).
    pub(super) fn append_entry(
        &mut self,
        entry: Entry,
        bytes: &[u8],
        from: Option<ConnectionId>,
        out: &mut Vec<RelayOutput>,
    ) -> bool {
        let Some(keyring) = self.candidate(&entry) else {
            return false;
        };
        self.append_replayed(entry, keyring, bytes, from, out);
        true
    }

    /// The keyring with `entry` appended, if the entry is new and accepted; nothing is stored.
    pub(super) fn candidate(&self, entry: &Entry) -> Option<Keyring> {
        let hash = entry.try_hash().ok()?;
        if self.keyring.is_accepted(&hash) {
            return None;
        }
        let mut all: Vec<Entry> = self.entries.iter().map(|(e, _)| e.clone()).collect();
        all.push(entry.clone());
        let keyring = Keyring::replay(&all).ok()?;
        keyring.is_accepted(&hash).then_some(keyring)
    }

    /// Stores `entry` with its replayed `keyring` (from [`Self::candidate`]), sends it to the
    /// others and closes the connections it removed.
    pub(super) fn append_replayed(
        &mut self,
        entry: Entry,
        keyring: Keyring,
        bytes: &[u8],
        from: Option<ConnectionId>,
        out: &mut Vec<RelayOutput>,
    ) {
        self.keyring = keyring;
        self.entries.push((entry, bytes.to_vec()));
        out.push(RelayOutput::Store(StoreOp::Keyring {
            room: self.room,
            entry: bytes.to_vec(),
        }));
        self.broadcast(
            from,
            &RelayFrame::Keyring {
                entry: bytes.to_vec(),
            },
            out,
        );
        self.close_removed(out);
    }

    /// Closes every admitted connection whose member the keyring no longer lists.
    fn close_removed(&mut self, out: &mut Vec<RelayOutput>) {
        let removed: Vec<ConnectionId> = self
            .online
            .iter()
            .filter(|(_, member)| self.keyring.role(member).is_none())
            .map(|(&c, _)| c)
            .collect();
        for connection in removed {
            out.push(RelayOutput::Send {
                connection,
                frame: RelayFrame::Refused {
                    reason: RefusalReason::Removed,
                },
            });
            out.push(RelayOutput::Close { connection });
            self.leave(connection, out);
        }
    }

    /// An envelope of the expected kind, for this room, under an epoch key its keyring names.
    pub(super) fn check_envelope(
        &self,
        envelope: &[u8],
        kind: EnvelopeKind,
    ) -> Result<EnvelopeHeader, RefusalReason> {
        let header = EnvelopeHeader::parse(envelope).map_err(|_| RefusalReason::Protocol)?;
        let known_key = self
            .keyring
            .epochs()
            .iter()
            .any(|e| e.number == header.epoch && e.key_id == header.key_id);
        if header.kind != kind || header.document_id != self.room.document_id() || !known_key {
            return Err(RefusalReason::Protocol);
        }
        Ok(header)
    }

    fn broadcast(
        &self,
        except: Option<ConnectionId>,
        frame: &RelayFrame,
        out: &mut Vec<RelayOutput>,
    ) {
        for &connection in self.online.keys() {
            if Some(connection) != except {
                out.push(RelayOutput::Send {
                    connection,
                    frame: frame.clone(),
                });
            }
        }
    }
}
