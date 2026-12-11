//! The relay's side of the protocol: the connection handshake and the routing of frames to rooms
//! (ADR 0031 decision 5). The server is an I/O shell around [`Relay`]: it feeds each received
//! message in and carries the [`RelayOutput`]s out (sends, closes and store writes).

mod admission;
mod backups;
mod bodies;
mod limits;
mod pair_slots;
mod records;
mod room;
mod snapshot;

use std::collections::BTreeMap;

use curvyo_crypto_core::MemberId;

pub use backups::{BACKUP_RECORD_MAX, Backups, StoredBackup};
pub use bodies::{
    IndexEntry, RoomIndex, SnapshotIndex, StoredRead, StoredRecord, StoredRoom, StreamTag,
};
pub use limits::{
    ADMISSION_MS, FAILED_PROOF_WINDOW_MS, FAILED_PROOFS, LimitConfig, Limits, RECORD_BURST,
    RECORDS_PER_SECOND, REFUSAL_MS, Source, UNAUTHENTICATED_PER_SOURCE, UNAUTHENTICATED_TOTAL,
};
pub use pair_slots::{
    PAIR_JOINS_PER_SLOT, PAIR_MESSAGE_MAX, PAIR_SLOT_LIFETIME_MS, PAIR_SLOTS_PER_SERVER, PairSlots,
};
pub use room::RoomLog;
pub use snapshot::STAGED_BYTES_MAX;

use crate::frame::{
    ClientFrame, ConnectionId, FrameError, NackReason, RefusalReason, RelayFrame, RoomId,
};
use crate::time::Millis;

/// One effect of the relay's decision, for the server to carry out in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelayOutput {
    /// Send a frame on a connection.
    Send {
        /// To whom.
        connection: ConnectionId,
        /// What.
        frame: RelayFrame,
    },
    /// Close a connection (after the frames sent before it).
    Close {
        /// Which.
        connection: ConnectionId,
    },
    /// Write to (or, for [`StoreOp::Read`], read from) the room's store before the outputs that
    /// follow it are carried out.
    Store(StoreOp),
}

/// A write to the relay's store (ADR 0031 decision 11: `keyring.log`, `log`, `snapshot`; ADR 0040
/// decision 13: `backups/`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreOp {
    /// Append an accepted keyring entry; the first one creates the room.
    Keyring {
        /// The room.
        room: RoomId,
        /// The entry's bytes.
        entry: Vec<u8>,
    },
    /// Append a record to the room's log.
    Record {
        /// The room.
        room: RoomId,
        /// The record.
        record: StoredRecord,
    },
    /// Replace the room's snapshot and drop every record up to `covers_seq`.
    Snapshot {
        /// The room.
        room: RoomId,
        /// The last record it covers.
        covers_seq: u64,
        /// The signed envelope.
        envelope: Vec<u8>,
    },
    /// Stage one part of a multi-part snapshot (`snapshot.part/`); part 0 discards any staged
    /// parts first (ADR 0037 decision 7).
    SnapshotPart {
        /// The room.
        room: RoomId,
        /// The last record the snapshot covers.
        covers_seq: u64,
        /// The part's place.
        index: u32,
        /// The signed envelope.
        envelope: Vec<u8>,
    },
    /// The staged `count` parts replace the room's snapshot; every record up to `covers_seq` is
    /// dropped.
    SnapshotParts {
        /// The room.
        room: RoomId,
        /// The last record they cover.
        covers_seq: u64,
        /// How many parts are staged.
        count: u32,
    },
    /// Discard the staged parts: a complete snapshot older than the stored one.
    DropStagedParts {
        /// The room.
        room: RoomId,
    },
    /// Store or replace a passkey backup (ADR 0040 decision 13).
    Backup(StoredBackup),
    /// Delete a passkey backup.
    DropBackup {
        /// Its id.
        id: curvyo_crypto_core::BackupId,
    },
    /// Read envelopes of a room served from disk and send each, in order, as a `Record` frame
    /// on the connection (a catch-up, ADR 1zr0 decision 6). Writes nothing.
    Read {
        /// To whom.
        connection: ConnectionId,
        /// The room.
        room: RoomId,
        /// What, in order.
        reads: Vec<StoredRead>,
    },
}

/// Why stored rooms cannot be restored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RestoreError {
    /// A stored keyring entry does not decode or the keyring has no valid genesis.
    #[error("a stored keyring is damaged")]
    DamagedKeyring,
    /// The stored records are not in ascending sequence order.
    #[error("a stored log is out of order")]
    DamagedLog,
}

/// Where a connection stands in the handshake.
#[derive(Debug, Clone, Copy)]
enum Stage {
    /// Waiting for `Hello`.
    Fresh,
    /// `Challenge` sent, waiting for `Proof`.
    Challenged {
        room: RoomId,
        member: MemberId,
        since_seq: u64,
        nonce: [u8; 32],
    },
    /// Identity proven but not a member: waiting for a genesis or a claim.
    Proven {
        room: RoomId,
        member: MemberId,
        since_seq: u64,
    },
    /// In the room.
    Admitted { room: RoomId },
}

/// Every room this relay holds and every open connection.
pub struct Relay {
    rooms: BTreeMap<RoomId, RoomLog>,
    connections: BTreeMap<ConnectionId, Stage>,
    next_connection: u64,
    /// Whether envelopes are kept in memory (simulators, tests) or left to the shell's store.
    keep: bool,
    /// The protocol each connection named in its `Hello`.
    protocols: BTreeMap<ConnectionId, u16>,
    /// The limits against strangers; none in simulators and tests.
    limits: Option<Limits>,
    /// The push of the frame being handled, whose writer a failed store write is told about.
    writing: Option<(ConnectionId, u64)>,
}

impl Default for Relay {
    fn default() -> Self {
        Self {
            rooms: BTreeMap::new(),
            connections: BTreeMap::new(),
            next_connection: 0,
            keep: true,
            protocols: BTreeMap::new(),
            limits: None,
            writing: None,
        }
    }
}

impl Relay {
    /// A relay without rooms that keeps every envelope in memory (simulators and tests).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A relay holding the stored rooms with their envelopes in memory (a simulator's restart).
    ///
    /// # Errors
    /// See [`RestoreError`].
    pub fn restore(rooms: Vec<StoredRoom>) -> Result<Self, RestoreError> {
        let mut relay = Self::new();
        for stored in rooms {
            let room = RoomLog::restore(stored)?;
            relay.rooms.insert(room.room(), room);
        }
        Ok(relay)
    }

    /// A relay holding the indexes of the server's startup scan (criterion 20): every envelope
    /// stays on disk and a catch-up is a [`StoreOp::Read`] (ADR 1zr0 decision 6).
    ///
    /// # Errors
    /// See [`RestoreError`].
    pub fn restore_index(rooms: Vec<RoomIndex>) -> Result<Self, RestoreError> {
        let mut relay = Self {
            keep: false,
            ..Self::default()
        };
        for index in rooms {
            let room = RoomLog::restore_index(index)?;
            relay.rooms.insert(room.room(), room);
        }
        Ok(relay)
    }

    /// The relay with `limits` against strangers (the server; criteria 8 to 10).
    #[must_use]
    pub fn with_limits(mut self, limits: Limits) -> Self {
        self.limits = Some(limits);
        self
    }

    /// The room with this id, if the relay holds it.
    #[must_use]
    pub fn room(&self, room: &RoomId) -> Option<&RoomLog> {
        self.rooms.get(room)
    }

    /// The ids of every room, ascending.
    #[must_use]
    pub fn room_ids(&self) -> Vec<RoomId> {
        self.rooms.keys().copied().collect()
    }

    /// Registers a new connection and returns its number.
    pub fn connect(&mut self) -> ConnectionId {
        self.next_connection += 1;
        let connection = ConnectionId(self.next_connection);
        self.connections.insert(connection, Stage::Fresh);
        connection
    }

    /// Registers a connection from `source` accepted at `now`; with limits, a source over its
    /// share or a full relay is refused at once (criterion 9).
    pub fn connect_from(
        &mut self,
        source: Source,
        now: Millis,
    ) -> (ConnectionId, Vec<RelayOutput>) {
        let connection = self.connect();
        let mut out = Vec::new();
        if let Some(Err(reason)) = self
            .limits
            .as_mut()
            .map(|limits| limits.open(connection, source, now))
        {
            self.refuse(connection, reason, &mut out);
        }
        (connection, out)
    }

    /// Time passed: connections not admitted within the admission time are closed without a
    /// word (criterion 8).
    pub fn tick(&mut self, now: Millis) -> Vec<RelayOutput> {
        let mut out = Vec::new();
        let Some(limits) = self.limits.as_mut() else {
            return out;
        };
        limits.forget_idle(now);
        for connection in limits.overdue(now) {
            out.push(RelayOutput::Close { connection });
            out.extend(self.disconnect(connection));
        }
        out
    }

    /// A store write for `room` failed (criterion 16): the room is rebuilt from what its store
    /// holds (`None`: nothing, the room is dropped and its connections closed); the writer of a
    /// push gets `Nack{store}` (an older client is closed), every other connection stays, and
    /// the next write tries the store again. The shell drops the outputs that followed the
    /// failed write. A room rebuilt here is served from disk.
    pub fn store_failed(&mut self, room: RoomId, on_disk: Option<RoomIndex>) -> Vec<RelayOutput> {
        let mut out = Vec::new();
        let rebuilt = on_disk.and_then(|index| RoomLog::restore_index(index).ok());
        let old = self.rooms.remove(&room);
        match (rebuilt, old) {
            (Some(mut log), Some(old)) => {
                log.take_online(old);
                self.rooms.insert(room, log);
            }
            (Some(log), None) => {
                self.rooms.insert(room, log);
            }
            (None, Some(old)) => {
                for connection in old.connections() {
                    out.push(RelayOutput::Close { connection });
                    self.forget(connection);
                }
            }
            (None, None) => {}
        }
        if let Some((connection, client_id)) = self.writing.take()
            && self.connections.contains_key(&connection)
        {
            self.nack(connection, client_id, NackReason::Store, &mut out);
        }
        out
    }

    /// Tells a protocol 4 connection its push was not stored; an older one is closed with
    /// `Protocol`, as it cannot read a `Nack`.
    fn nack(
        &mut self,
        connection: ConnectionId,
        client_id: u64,
        reason: NackReason,
        out: &mut Vec<RelayOutput>,
    ) {
        if self.protocols.get(&connection).is_some_and(|p| *p >= 4) {
            out.push(RelayOutput::Send {
                connection,
                frame: RelayFrame::Nack { client_id, reason },
            });
        } else {
            self.refuse(connection, RefusalReason::Protocol, out);
        }
    }

    /// Forgets a connection's protocol and its place in the limits.
    fn forget(&mut self, connection: ConnectionId) {
        self.connections.remove(&connection);
        self.protocols.remove(&connection);
        if let Some(limits) = self.limits.as_mut() {
            limits.closed(connection);
        }
    }

    /// Forgets a closed connection and tells its room's other connections.
    pub fn disconnect(&mut self, connection: ConnectionId) -> Vec<RelayOutput> {
        let mut out = Vec::new();
        let stage = self.connections.get(&connection).copied();
        self.forget(connection);
        if let Some(Stage::Admitted { room }) = stage
            && let Some(log) = self.rooms.get_mut(&room)
        {
            log.leave(connection, &mut out);
        }
        out
    }

    /// Handles one message from `connection`. `now` is the relay's clock (invite expiry);
    /// `nonce` is 32 fresh bytes of the server's entropy, used if a `Challenge` is due.
    pub fn receive(
        &mut self,
        connection: ConnectionId,
        bytes: &[u8],
        now: Millis,
        nonce: [u8; 32],
    ) -> Vec<RelayOutput> {
        let mut out = Vec::new();
        self.writing = None;
        let Some(stage) = self.connections.get(&connection).copied() else {
            return out;
        };
        let frame = match ClientFrame::decode(bytes) {
            Ok(frame) => frame,
            Err(FrameError::TooLarge) => {
                self.refuse(connection, RefusalReason::TooLarge, &mut out);
                return out;
            }
            Err(FrameError::Malformed) => {
                self.refuse(connection, RefusalReason::Protocol, &mut out);
                return out;
            }
        };
        if let ClientFrame::Hello { protocol, .. } = frame {
            self.protocols.insert(connection, protocol);
        }
        let verdict = self.dispatch(stage, frame, connection, now, nonce, &mut out);
        match verdict {
            Ok(Some(next)) => {
                if let (Stage::Admitted { .. }, Some(limits)) = (next, self.limits.as_mut()) {
                    limits.admitted(connection);
                }
                self.connections.insert(connection, next);
            }
            Ok(None) => {}
            Err(reason) => {
                // A proof that does not verify is the only `NotAMember` of that stage.
                if let (Stage::Challenged { .. }, RefusalReason::NotAMember, Some(limits)) =
                    (stage, reason, self.limits.as_mut())
                {
                    limits.failed_proof(connection, now);
                }
                self.refuse(connection, reason, &mut out);
            }
        }
        self.close_removed(&mut out);
        out
    }

    /// The frame's verdict at the connection's stage: the next stage, or a refusal.
    fn dispatch(
        &mut self,
        stage: Stage,
        frame: ClientFrame,
        connection: ConnectionId,
        now: Millis,
        nonce: [u8; 32],
        out: &mut Vec<RelayOutput>,
    ) -> Result<Option<Stage>, RefusalReason> {
        match stage {
            Stage::Fresh => admission::hello(&frame, nonce, connection, out),
            Stage::Challenged {
                room,
                member,
                since_seq,
                nonce,
            } => admission::proof(
                &frame,
                &admission::Claimant {
                    room,
                    member,
                    since_seq,
                },
                &nonce,
                &mut self.rooms,
                connection,
                out,
            ),
            Stage::Proven {
                room,
                member,
                since_seq,
            } => admission::genesis_or_claim(
                &frame,
                &admission::Claimant {
                    room,
                    member,
                    since_seq,
                },
                now,
                self.keep,
                &mut self.rooms,
                connection,
                out,
            ),
            Stage::Admitted { room } => {
                if let ClientFrame::Push { client_id, .. } = frame {
                    if let Some(limits) = self.limits.as_mut()
                        && !limits.record(room, now)
                    {
                        self.nack(connection, client_id, NackReason::Rate, out);
                        return Ok(None);
                    }
                    self.writing = Some((connection, client_id));
                }
                match self.rooms.get_mut(&room) {
                    Some(log) => log.handle(connection, frame, out),
                    None => Err(RefusalReason::Protocol),
                }
            }
        }
    }

    /// Sends `Refused`, closes and forgets the connection.
    fn refuse(
        &mut self,
        connection: ConnectionId,
        reason: RefusalReason,
        out: &mut Vec<RelayOutput>,
    ) {
        out.push(RelayOutput::Send {
            connection,
            frame: RelayFrame::Refused { reason },
        });
        out.push(RelayOutput::Close { connection });
        out.extend(self.disconnect(connection));
    }

    /// Forgets connections a room closed (removed members, ADR 0031 decision 6a).
    fn close_removed(&mut self, out: &mut [RelayOutput]) {
        let closed: Vec<ConnectionId> = out
            .iter()
            .filter_map(|output| match output {
                RelayOutput::Close { connection } => Some(*connection),
                _ => None,
            })
            .collect();
        for connection in closed {
            self.forget(connection);
        }
    }
}

pub(crate) use admission::relay_proof_message;
