//! One room's stored state with the rules that keep it whole (ADR 0031 decisions 5, 6a, 10).
//!
//! The record sequence is gapless; the keyring goes out before any record; a removal closes the
//! removed member's connections; a snapshot replaces the older one, pruning what it covers. The
//! records and snapshot parts are an index (ADR 1zr0 decision 6). A push is stored by
//! `crate::relay::room_push`, the tagged streams of protocol 5 are `crate::relay::room_streams`.

use std::collections::{BTreeMap, BTreeSet};

use curvyo_crypto_core::keyring::{Entry, Keyring};
use curvyo_crypto_core::{EnvelopeHeader, EnvelopeKind, MemberId};

use super::bodies::{RoomIndex, StreamTag};
use super::quota::Allowance;
use super::records::Records;
use super::room_snapshot::Part;
use super::room_streams::View;
use super::snapshot::Snapshots;
use super::streams::Streams;
use super::{RelayOutput, RestoreError, StoreOp};
use crate::frame::{ClientFrame, ConnectionId, PROTOCOL_TAGS, RefusalReason, RelayFrame, RoomId};

/// What a room did with an admitted connection's frame.
pub(super) enum Handled {
    /// Handled (stored, relayed, answered or ignored).
    Done,
    /// A snapshot upload the quotas do not admit was dropped (ADR 17n3 decision 6); the shell
    /// tells a protocol 4 uploader.
    Full,
}

/// One room: its keyring, the index of its live log and its snapshots, and its admitted
/// connections.
pub struct RoomLog {
    pub(super) room: RoomId,
    entries: Vec<(Entry, Vec<u8>)>,
    keyring: Keyring,
    pub(super) head_seq: u64,
    /// The untagged part's snapshots.
    pub(super) snapshots: Snapshots,
    /// The tagged streams' snapshots and the blobs.
    pub(super) streams: Streams,
    pub(super) records: Records,
    pub(super) online: BTreeMap<ConnectionId, MemberId>,
    pub(super) views: BTreeMap<ConnectionId, View>,
    /// Whether the store holds a tagged record, snapshot or blob: the room refuses protocol 1 to
    /// 4 (criterion 41). Once tagged, always tagged.
    pub(super) tagged: bool,
}

impl RoomLog {
    pub(super) fn new(room: RoomId, genesis: Entry, bytes: Vec<u8>, keyring: Keyring) -> Self {
        Self {
            room,
            entries: vec![(genesis, bytes)],
            keyring,
            head_seq: 0,
            snapshots: Snapshots::default(),
            streams: Streams::default(),
            records: Records::new(),
            online: BTreeMap::new(),
            views: BTreeMap::new(),
            tagged: false,
        }
    }

    /// A room from the server's startup scan: the index only, the envelopes stay on disk.
    pub(super) fn restore_index(index: RoomIndex) -> Result<Self, RestoreError> {
        let snapshots = Snapshots::from_index(index.snapshot);
        let streams = Streams::from_index(index.streams, index.blobs);
        let records = Records::from_index(index.records);
        Self::rebuild(index.room, index.keyring, (snapshots, streams), records)
    }

    fn rebuild(
        room: RoomId,
        keyring: Vec<Vec<u8>>,
        (snapshots, streams): (Snapshots, Streams),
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
        let newest_cover = snapshots.covers().max(streams.newest_cover());
        let head_seq = records.head(newest_cover, |tag| {
            if *tag == StreamTag::default() {
                snapshots.covers()
            } else {
                streams.covers(tag)
            }
        })?;
        let tagged = records.any_tagged() || streams.holds_any();
        Ok(Self {
            room,
            entries,
            keyring: replayed,
            head_seq,
            snapshots,
            streams,
            records,
            online: BTreeMap::new(),
            views: BTreeMap::new(),
            tagged,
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

    /// The bytes the room stores: its keyring entries, its live record envelopes, its current
    /// snapshots' parts (untagged and tagged) and its blobs (ADR 17n3 decision 6 and note
    /// 2026-12-22; not the files' framing, not staged parts). The quotas, `Usage` and the admin
    /// socket's room size are this number.
    #[must_use]
    pub fn stored_bytes(&self) -> super::Bytes {
        super::Bytes(self.used())
    }

    /// [`Self::stored_bytes`] as the relay's own arithmetic uses it.
    pub(super) fn used(&self) -> u64 {
        let entries: u64 = self.entries.iter().map(|(_, b)| b.len() as u64).sum();
        entries + self.records.bytes() + self.snapshots.bytes() + self.streams.bytes()
    }

    /// Whether the room is in tagged mode: its store holds a tagged record, a tagged snapshot or
    /// a blob (ADR 17n3 note 2026-12-22).
    #[must_use]
    pub fn is_tagged(&self) -> bool {
        self.tagged
    }

    /// The newest record sequence.
    #[must_use]
    pub fn head_seq(&self) -> u64 {
        self.head_seq
    }

    /// The sequence the stored untagged snapshot covers, 0 without one.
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
        self.views = old.views;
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
            streams: self.streams.index(),
            blobs: self.streams.blob_index(),
        }
    }

    /// Admits a connection: `Welcome`, every keyring entry, then (all mode) the snapshots after
    /// the cursor and the records after it, then the peers. A protocol 5 `Hello` with the cursor
    /// `u64::MAX` is subset mode: no snapshot and no record until it fetches.
    pub(super) fn admit(
        &mut self,
        connection: ConnectionId,
        (member, protocol): (MemberId, u16),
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
        let subset = protocol >= PROTOCOL_TAGS && since_seq == u64::MAX;
        if !subset {
            self.catch_up_all(connection, since_seq, out);
        }
        self.views.insert(
            connection,
            View {
                protocol,
                fetched: subset.then(BTreeSet::new),
            },
        );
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
        self.streams.forget(self.room, connection, &mut ops);
        out.extend(ops.into_iter().map(RelayOutput::Store));
        self.views.remove(&connection);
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
            } => self.on_push(
                connection,
                client_id,
                (kind, StreamTag::default()),
                envelope,
                out,
            )?,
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
                return self.on_snapshot_part(
                    connection,
                    StreamTag::default(),
                    part,
                    allowance,
                    out,
                );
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
            ClientFrame::TaggedPush { .. }
            | ClientFrame::TaggedSnapshotPart { .. }
            | ClientFrame::Fetch { .. }
            | ClientFrame::BlobPut { .. }
            | ClientFrame::BlobGet { .. } => {
                return self.handle_tagged(connection, frame, allowance, out);
            }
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
            | ClientFrame::BackupLink { .. }
            | ClientFrame::ChannelOpen { .. }
            | ClientFrame::ChannelMsg { .. }
            | ClientFrame::ChannelClose { .. }
            | ClientFrame::Serving => {
                return Err(RefusalReason::Protocol);
            }
        }
        Ok(Handled::Done)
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
    pub(super) fn close_removed(&mut self, out: &mut Vec<RelayOutput>) {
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
