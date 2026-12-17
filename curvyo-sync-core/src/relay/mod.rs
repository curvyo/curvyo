//! The relay's side of the protocol: the connection handshake and the routing of frames to rooms
//! (ADR 0031 decision 5). The server is an I/O shell around [`Relay`]: it feeds each received
//! message in and carries the [`RelayOutput`]s out (sends, closes and store writes).

mod admission;
mod backups;
mod bodies;
mod delete;
mod gate;
mod guard;
mod limits;
mod link;
mod memory_store;
mod old_space;
mod owner;
mod pair_slots;
mod quota;
mod records;
mod refusal;
mod room;
mod room_snapshot;
mod snapshot;
mod store_failure;
mod usage;

use std::collections::{BTreeMap, BTreeSet};

use curvyo_crypto_core::MemberId;

pub use backups::{BACKUP_RECORD_MAX, BACKUPS_PER_ACCOUNT_MAX, Backups, StoredBackup};
pub use bodies::{
    IndexEntry, RoomIndex, SnapshotIndex, StoredRead, StoredRecord, StoredRoom, StreamTag,
};
pub use gate::{Gate, Login, Owner, RoomLink};
pub use guard::REFUSED_HELLO_WAIT_MS;
pub use limits::{
    ADMISSION_MS, FAILED_PROOF_WINDOW_MS, FAILED_PROOFS, LimitConfig, Limits, RECORD_BURST,
    RECORDS_PER_SECOND, REFUSAL_MS, Source, UNAUTHENTICATED_PER_SOURCE, UNAUTHENTICATED_TOTAL,
};
pub use memory_store::MemoryStore;
pub use pair_slots::{
    PAIR_JOINS_PER_SLOT, PAIR_MESSAGE_MAX, PAIR_SLOT_LIFETIME_MS, PAIR_SLOTS_PER_SERVER, PairSlots,
};
pub use quota::{Bytes, Quotas, ROOM_QUOTA_DEFAULT, USAGE_INTERVAL_MS};
pub use room::RoomLog;
pub use snapshot::STAGED_BYTES_MAX;

use crate::frame::{
    ClientFrame, ConnectionId, FrameError, NackReason, RefusalReason, RelayFrame, RoomId,
};
use crate::time::Millis;
use gate::Access;
use quota::UsageSent;
use room::Handled;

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
    /// The room links changed (a `Link`, a genesis of an owned room, a deleted linked room): the
    /// server writes [`Relay::links`] whole. A failed write is told to
    /// [`Relay::links_failed`].
    Links,
    /// Delete the room (ADR 17n3 decision 7): the server writes the tombstone, then removes the
    /// room's directory. A failure before the tombstone is a store failure (the room comes
    /// back); one after it is the server's to log, the deletion stands.
    Delete {
        /// The room.
        room: RoomId,
    },
    /// Store or replace a passkey backup (ADR 0040 decision 13).
    Backup(StoredBackup),
    /// The backup links changed (`BackupLink`, a delete of a linked record, an account's
    /// deletion): the server writes [`Backups::links`] with the room links. A failed write
    /// reads the backups again and puts the links the file holds back.
    BackupLinks,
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
        nonce: [u8; 32],
    },
    /// In the room; `nonce` is the connection's own `Challenge` nonce, which a `DeleteRoom`
    /// signature must cover.
    Admitted { room: RoomId, nonce: [u8; 32] },
}

/// Every room this relay holds and every open connection.
#[derive(Default)]
pub struct Relay {
    rooms: BTreeMap<RoomId, RoomLog>,
    connections: BTreeMap<ConnectionId, Stage>,
    next_connection: u64,
    /// The protocol each connection named in its `Hello`.
    protocols: BTreeMap<ConnectionId, u16>,
    /// The limits against strangers; none in simulators and tests.
    limits: Option<Limits>,
    /// The push of the frame being handled, whose writer a failed store write is told about.
    writing: Option<(ConnectionId, u64)>,
    /// Connections the limits refused at connect, with the reason and the time, until their
    /// first frame tells their protocol.
    refusing: BTreeMap<ConnectionId, (RefusalReason, Millis)>,
    /// The byte quotas; the defaults until the server sets them.
    quotas: Quotas,
    /// What each protocol 4 connection was last told of its room's use.
    usage: BTreeMap<ConnectionId, UsageSent>,
    /// The ids of deleted rooms: never created again (ADR 17n3 decision 7).
    tombstones: BTreeSet<RoomId>,
    /// The deletions whose store writes are being carried out, for a failure to undo.
    deleting_rooms: Vec<delete::Deleting>,
    /// The login rule, the room links and the owner of each connection.
    access: Access,
}

impl Relay {
    /// A relay without rooms. It keeps no envelope: a catch-up is a [`StoreOp::Read`] (ADR 1zr0
    /// decision 6).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A relay holding the indexes of the server's startup scan (criterion 20): every envelope
    /// stays on disk and a catch-up is a [`StoreOp::Read`] (ADR 1zr0 decision 6).
    ///
    /// # Errors
    /// See [`RestoreError`].
    pub fn restore_index(rooms: Vec<RoomIndex>) -> Result<Self, RestoreError> {
        let mut relay = Self::new();
        for index in rooms {
            let room = RoomLog::restore_index(index)?;
            relay.rooms.insert(room.room(), room);
        }
        Ok(relay)
    }

    /// The relay refusing every id in `tombstones` (the server's start reads them from its
    /// `tombstones/` directory).
    #[must_use]
    pub fn with_tombstones(mut self, tombstones: impl IntoIterator<Item = RoomId>) -> Self {
        self.tombstones.extend(tombstones);
        let tombstones = &self.tombstones;
        self.access
            .links
            .retain(|room, _| !tombstones.contains(room));
        self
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

    /// Forgets a connection's protocol and its place in the limits.
    fn forget(&mut self, connection: ConnectionId) {
        self.refusing.remove(&connection);
        self.usage.remove(&connection);
        self.connections.remove(&connection);
        self.protocols.remove(&connection);
        self.access.owners.remove(&connection);
        self.access.tickets.remove(&connection);
        self.access.groups.remove(&connection);
        if let Some(limits) = self.limits.as_mut() {
            limits.closed(connection);
        }
    }

    /// Forgets a closed connection and tells its room's other connections.
    pub fn disconnect(&mut self, connection: ConnectionId) -> Vec<RelayOutput> {
        self.writing = None;
        let mut out = Vec::new();
        let stage = self.connections.get(&connection).copied();
        self.forget(connection);
        if let Some(Stage::Admitted { room, .. }) = stage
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
        self.deleting_rooms.clear();
        self.access.clear_linking();
        if let Some((reason, _)) = self.refusing.remove(&connection) {
            self.refused_at_first(connection, reason, bytes, &mut out);
            return out;
        }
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
                // A claim makes the identity a member only now: its group, if any, gives its owner.
                if let (Stage::Proven { member, .. }, Stage::Admitted { .. }) = (stage, next) {
                    self.settle_owner(connection, &member);
                }
                if let Stage::Admitted { room, .. } = next {
                    self.usage_after_welcome(connection, room, now, &mut out);
                    self.grace_after_welcome(connection, now, &mut out);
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
        if self.access.owners_stale {
            self.refresh_owners(now, true, &mut out);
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
        // A `Ticket` is the hub's, before anything routes: here it is out of place. A
        // `DeviceGroup` is the first frame of a connection without a ticket, at most once.
        if let ClientFrame::DeviceGroup { room } = frame {
            let first = stage_is_fresh(stage)
                && !self.access.tickets.contains_key(&connection)
                && !self.access.groups.contains_key(&connection);
            if !first {
                return Err(RefusalReason::Protocol);
            }
            self.access.groups.insert(connection, room);
            return Ok(None);
        }
        if matches!(frame, ClientFrame::Ticket { .. }) {
            return Err(RefusalReason::Protocol);
        }
        match stage {
            Stage::Fresh => admission::hello(&frame, nonce, connection, &self.access, out),
            Stage::Challenged {
                room,
                member,
                since_seq,
                nonce,
            } => {
                let claimant = admission::Claimant {
                    room,
                    member,
                    since_seq,
                    nonce,
                };
                admission::verify_proof(&frame, &claimant)?;
                self.settle_owner(connection, &member);
                let rules = admission::Rules {
                    access: &mut self.access,
                    tombstones: &self.tombstones,
                    now,
                };
                admission::proof(&claimant, &rules, &mut self.rooms, connection, out)
            }
            Stage::Proven {
                room,
                member,
                since_seq,
                nonce,
            } => {
                let claimant = admission::Claimant {
                    room,
                    member,
                    since_seq,
                    nonce,
                };
                let rules = admission::Rules {
                    access: &mut self.access,
                    tombstones: &self.tombstones,
                    now,
                };
                admission::genesis_or_claim(
                    &frame,
                    &claimant,
                    rules,
                    &mut self.rooms,
                    connection,
                    out,
                )
            }
            Stage::Admitted { room, nonce } => {
                self.admitted_frame(room, nonce, frame, connection, now, out)
            }
        }
    }

    /// A frame from a connection admitted to `room`: a push passes the rate, then the quota.
    fn admitted_frame(
        &mut self,
        room: RoomId,
        nonce: [u8; 32],
        frame: ClientFrame,
        connection: ConnectionId,
        now: Millis,
        out: &mut Vec<RelayOutput>,
    ) -> Result<Option<Stage>, RefusalReason> {
        if let ClientFrame::DeleteRoom { signature } = &frame {
            return self.on_delete_room(room, connection, &nonce, signature, out);
        }
        if matches!(frame, ClientFrame::Keyring { .. })
            && self.access.links.get(&room).is_some_and(|link| link.group)
        {
            self.access.owners_stale = true;
        }
        if let ClientFrame::Link { kind, signature } = &frame {
            return self.on_link(room, connection, &nonce, (*kind, signature), out);
        }
        if let ClientFrame::Push {
            client_id,
            envelope,
            ..
        } = &frame
        {
            if !self.push_allowed(connection, *client_id, room, now, out) {
                return Ok(None);
            }
            if !self.push_fits(room, envelope.len() as u64) {
                self.writing = None;
                self.nack(connection, *client_id, NackReason::Full, out);
                return Ok(None);
            }
        }
        let allowance = self.allowance(room);
        let Some(log) = self.rooms.get_mut(&room) else {
            return Err(RefusalReason::Protocol);
        };
        if let Handled::Full = log.handle(connection, frame, allowance, out)? {
            self.snapshot_full(connection, out);
        }
        Ok(None)
    }
}

pub(crate) use admission::relay_proof_message;
pub(crate) use delete::delete_room_message;
pub(crate) use link::link_message;

fn stage_is_fresh(stage: Stage) -> bool {
    matches!(stage, Stage::Fresh)
}
