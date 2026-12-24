//! The relay's side of the protocol: the connection handshake and the routing of frames to rooms
//! (ADR 0031 decision 5). The server is an I/O shell around [`Relay`]: it feeds each received
//! message in and carries the [`RelayOutput`]s out (sends, closes and store writes).

mod admission;
mod backups;
mod bodies;
mod channel_route;
mod channels;
mod delete;
mod gate;
mod guard;
mod limits;
mod link;
mod machine_link;
mod memory_store;
mod old_space;
mod output;
mod owner;
mod pair_slots;
mod quota;
mod records;
mod refusal;
mod room;
mod room_push;
mod room_snapshot;
mod room_streams;
mod snapshot;
mod store_failure;
mod streams;
mod usage;

use std::collections::{BTreeMap, BTreeSet};

use curvyo_crypto_core::MemberId;

pub use backups::{BACKUP_RECORD_MAX, BACKUPS_PER_ACCOUNT_MAX, Backups, StoredBackup};
pub use bodies::{
    IndexEntry, RoomIndex, SnapshotIndex, StoredRead, StoredRecord, StoredRoom, StreamTag,
};
pub use channels::{
    CHANNEL_MESSAGE_BURST, CHANNEL_MESSAGES_PER_SECOND, CHANNEL_OPENS_PER_MINUTE,
    CHANNELS_PER_CONNECTION,
};
pub use gate::{Gate, Login, Owner, RoomLink};
pub use guard::REFUSED_HELLO_WAIT_MS;
pub use limits::{
    ADMISSION_MS, FAILED_PROOF_WINDOW_MS, FAILED_PROOFS, LimitConfig, Limits, RECORD_BURST,
    RECORDS_PER_SECOND, REFUSAL_MS, Source, UNAUTHENTICATED_PER_SOURCE, UNAUTHENTICATED_TOTAL,
};
pub use machine_link::ConnectorPresence;
pub use memory_store::MemoryStore;
pub use output::{RelayOutput, StoreOp};
pub use pair_slots::{
    PAIR_JOINS_PER_SLOT, PAIR_MESSAGE_MAX, PAIR_SLOT_LIFETIME_MS, PAIR_SLOTS_PER_SERVER, PairSlots,
};
pub use quota::{Bytes, Quotas, ROOM_QUOTA_DEFAULT, USAGE_INTERVAL_MS};
pub use room::RoomLog;
pub use snapshot::STAGED_BYTES_MAX;

use crate::frame::{
    BLOB_ENVELOPE_MAX, ClientFrame, ConnectionId, FrameError, NackReason, PROTOCOL_TAGS,
    RefusalReason, RelayFrame, RoomId,
};
use crate::time::Millis;
use gate::Access;
use quota::UsageSent;
use room::Handled;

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
    /// A quota changed since the last tick: every connection is told at the next one, inside
    /// the minute (c1 review item 7).
    quotas_changed: bool,
    /// The ids of deleted rooms: never created again (ADR 17n3 decision 7).
    tombstones: BTreeSet<RoomId>,
    /// The deletions whose store writes are being carried out, for a failure to undo.
    deleting_rooms: Vec<delete::Deleting>,
    /// The login rule, the room links and the owner of each connection.
    access: Access,
    /// The open connector channels (protocol 6).
    channels: channels::Channels,
    /// Connections forgotten since the last output whose channels still end.
    channel_gone: Vec<ConnectionId>,
    /// Connections that sent `Serving`, with the time it came (right after their `Welcome`).
    serving: BTreeMap<ConnectionId, Millis>,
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
        self.serving.remove(&connection);
        self.channel_gone.push(connection);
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
        self.flush_channels(&mut out);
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
                    self.owner_after_welcome(connection, room, &mut out);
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
        self.flush_channels(&mut out);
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
                    protocol: self.protocol_of(connection),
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
                    protocol: self.protocol_of(connection),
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
        let mut frame = frame;
        if let Some(verdict) = self.channel_frame(room, &mut frame, connection, now, out) {
            return verdict;
        }
        let tagged = matches!(
            frame,
            ClientFrame::TaggedPush { .. }
                | ClientFrame::TaggedSnapshotPart { .. }
                | ClientFrame::Fetch { .. }
                | ClientFrame::BlobPut { .. }
                | ClientFrame::BlobGet { .. }
        );
        // A connection of protocol 1 to 4 that sends a frame of 5 is refused (ADR 17n3 note
        // 2026-12-22).
        if tagged && self.protocol_of(connection) < PROTOCOL_TAGS {
            return Err(RefusalReason::Protocol);
        }
        // A read past the room's record rate closes the connection without a word: the client
        // reconnects with its backoff and fetches again from its cursors, so nothing is lost and
        // no catch-up ends without its records (architect review 1 of c2, should 4).
        if matches!(
            frame,
            ClientFrame::Fetch { .. } | ClientFrame::BlobGet { .. }
        ) && !self.read_allowed(room, now)
        {
            out.push(RelayOutput::Close { connection });
            out.extend(self.disconnect(connection));
            return Ok(None);
        }
        if let ClientFrame::BlobPut { envelope, .. } = &frame
            && envelope.len() > BLOB_ENVELOPE_MAX
        {
            return Err(RefusalReason::TooLarge);
        }
        if let Some((client_id, fits)) = self.write_fits(room, &frame) {
            if !self.push_allowed(connection, client_id, room, now, out) {
                return Ok(None);
            }
            if !fits {
                self.writing = None;
                self.nack(connection, client_id, NackReason::Full, out);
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

impl Relay {
    /// The protocol a connection named in its `Hello`, 0 before one.
    fn protocol_of(&self, connection: ConnectionId) -> u16 {
        self.protocols.get(&connection).copied().unwrap_or(0)
    }
}

pub(crate) use admission::relay_proof_message;
pub(crate) use delete::delete_room_message;
pub use link::link_message;

fn stage_is_fresh(stage: Stage) -> bool {
    matches!(stage, Stage::Fresh)
}
