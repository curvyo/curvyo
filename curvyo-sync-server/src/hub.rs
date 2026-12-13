//! The single owner of the relay's state, applying every connection's messages to the sans-I/O
//! [`Relay`] or, for a pairing connection, to its [`PairSlots`] in arrival order with each store
//! write on disk before the sends that follow it (ADR 0031 decisions 5 and 11, ADR 0040
//! decision 3).
//!
//! A connection whose first message is `PairOpen` or `PairJoin` is a pairing connection for its
//! whole life; its slots live in memory only and nothing about them is logged. One whose first
//! message is `BackupGet` or `BackupBegin` is a backup connection (ADR 0040 decision 13): one
//! request, one answer.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use curvyo_account_core::InstanceSettings;

use curvyo_sync_core::{
    Backups, ClientFrame, ConnectionId, Millis, PairSlots, Relay, RelayOutput, RoomId, Source,
    StoreOp,
};

/// The time between two `Tick`s.
pub(crate) const TICK_MS: u64 = 1_000;
use tokio::sync::{OwnedSemaphorePermit, oneshot};

use crate::admin_wire::{Reply, Request};
use crate::log::Log;
use crate::outbox::{Outbox, OutboxError, Queue};
use crate::store::{Store, StoreError};

/// What a connection's task tells the hub.
pub(crate) enum ToHub {
    /// A WebSocket was accepted: register it and answer with its number.
    Open {
        /// Where the hub sends this connection's outgoing messages.
        outgoing: Queue,
        /// The client's address as the relay's source (criterion 109).
        source: Source,
        /// The connection's number.
        reply: oneshot::Sender<ConnectionId>,
    },
    /// A binary message arrived.
    Message {
        /// From which connection.
        connection: ConnectionId,
        /// Its bytes.
        bytes: Vec<u8>,
        /// Its share of the inbound budget for large messages, released when it is handled.
        budget: Option<OwnedSemaphorePermit>,
    },
    /// The connection's queue ran empty: take more from its backlog.
    Drained {
        /// Which connection.
        connection: ConnectionId,
    },
    /// The socket closed.
    Gone {
        /// Which connection.
        connection: ConnectionId,
    },
    /// The operator's admin socket asks (`admin_socket.rs`); the answer goes back on `reply`.
    Admin {
        /// What is asked.
        request: Request,
        /// Where the answer goes.
        reply: oneshot::Sender<Reply>,
    },
    /// A second passed: pairing slots whose lifetime ended are refused as expired, and
    /// connections not admitted in time are closed.
    Tick,
}

/// Why the hub stopped before it was asked to.
#[derive(Debug, thiserror::Error)]
pub enum HubError {
    /// A store write failed and the store could not even be read back; the relay stops
    /// (fail-stop) and the next start restores from what is on disk. Unacknowledged pushes are
    /// resent by their clients.
    #[error("a store write failed: {0}")]
    Store(#[from] StoreError),
    /// The operating system gave no entropy for a challenge nonce.
    #[error("no entropy for a challenge nonce: {0}")]
    Entropy(getrandom::Error),
}

/// The relay, its store and the open connections.
pub(crate) struct Hub {
    relay: Relay,
    pairing: PairSlots,
    backups: Backups,
    store: Store,
    connections: BTreeMap<ConnectionId, Outbox>,
    /// Connections that have sent nothing yet.
    fresh: BTreeSet<ConnectionId>,
    /// Pairing connections.
    pairs: BTreeSet<ConnectionId>,
    /// Backup connections.
    backup_connections: BTreeSet<ConnectionId>,
    log: Log,
    /// The data directory and the instance settings, for the admin socket's settings changes.
    data: PathBuf,
    settings: InstanceSettings,
}

#[path = "hub_admin.rs"]
mod admin;

/// What a connection is, by its first message.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Route {
    Room,
    Pairing,
    Backup,
}

impl Hub {
    pub(crate) fn new(relay: Relay, backups: Backups, store: Store, log: Log) -> Self {
        Self {
            relay,
            pairing: PairSlots::new(),
            backups,
            store,
            connections: BTreeMap::new(),
            fresh: BTreeSet::new(),
            pairs: BTreeSet::new(),
            backup_connections: BTreeSet::new(),
            log,
            data: PathBuf::new(),
            settings: InstanceSettings::default(),
        }
    }

    /// The hub with the data directory and the instance settings it read at the start.
    pub(crate) fn with_settings(mut self, data: PathBuf, settings: InstanceSettings) -> Self {
        self.data = data;
        self.settings = settings;
        self
    }

    /// Handles messages until every sender is gone (all sockets closed and the server stopped),
    /// so every message received before the shutdown is stored. Blocking: run it on its own
    /// thread.
    pub(crate) fn run(
        mut self,
        mut inbox: tokio::sync::mpsc::UnboundedReceiver<ToHub>,
    ) -> Result<(), HubError> {
        while let Some(message) = inbox.blocking_recv() {
            self.handle(message)?;
        }
        Ok(())
    }

    fn handle(&mut self, message: ToHub) -> Result<(), HubError> {
        match message {
            ToHub::Open {
                outgoing,
                source,
                reply,
            } => {
                let connection = self.relay.connect_from(source, now());
                self.connections.insert(connection, Outbox::new(outgoing));
                self.fresh.insert(connection);
                if reply.send(connection).is_err() {
                    self.gone(connection)?;
                }
            }
            ToHub::Message {
                connection,
                bytes,
                budget,
            } => {
                self.message(connection, &bytes)?;
                // The large message's share of the inbound budget is free again.
                drop(budget);
            }
            ToHub::Gone { connection } => self.gone(connection)?,
            ToHub::Drained { connection } => {
                let pumped = self
                    .connections
                    .get_mut(&connection)
                    .map(|outbox| outbox.pump(&self.store));
                if let Some(Err(e)) = pumped {
                    self.overloaded(connection, matches!(e, OutboxError::Overflow))?;
                }
            }
            ToHub::Admin { request, reply } => {
                // A closed reply channel is a command that gave up; the change stands.
                let _ = reply.send(self.admin(request)?);
            }
            ToHub::Tick => {
                let out = self.pairing.expire(now());
                self.carry_out(out)?;
                // Closed at the tick before the admission time runs out, so within it.
                let out = self.relay.tick(now(), TICK_MS);
                self.carry_out(out)?;
            }
        }
        Ok(())
    }

    /// One message from a connection: its first decides its route; then the relay, the pairing
    /// slots or the backups handle it.
    fn message(&mut self, connection: ConnectionId, bytes: &[u8]) -> Result<(), HubError> {
        if self.fresh.remove(&connection) {
            // A connection the limits refused stays with the relay, which refuses it.
            let route = if self.relay.is_refusing(connection) {
                Route::Room
            } else {
                route(bytes)
            };
            if route != Route::Room {
                // The pairing slots or the backups take it; it stays counted by the limits.
                self.relay.hand_over(connection, route == Route::Backup);
            }
            match route {
                Route::Room => {}
                Route::Pairing => {
                    self.pairs.insert(connection);
                }
                Route::Backup => {
                    self.backup_connections.insert(connection);
                }
            }
        }
        let mut entropy = [0; 32];
        getrandom::fill(&mut entropy).map_err(HubError::Entropy)?;
        let out = if self.pairs.contains(&connection) {
            self.pairing.receive(connection, bytes, now(), entropy)
        } else if self.backup_connections.contains(&connection) {
            self.backups.receive(connection, bytes, entropy)
        } else {
            self.relay.receive(connection, bytes, now(), entropy)
        };
        self.carry_out(out)?;
        Ok(())
    }

    fn gone(&mut self, connection: ConnectionId) -> Result<(), HubError> {
        self.connections.remove(&connection);
        self.fresh.remove(&connection);
        let out = if self.pairs.remove(&connection) {
            // Frees its place in the limits; the relay no longer knows its stage.
            self.relay.disconnect(connection);
            self.pairing.disconnect(connection)
        } else if self.backup_connections.remove(&connection) {
            self.relay.disconnect(connection);
            self.backups.disconnect(connection);
            Vec::new()
        } else {
            self.relay.disconnect(connection)
        };
        self.carry_out(out)
    }

    /// Carries out the relay's outputs in order; a store write is synced before what follows,
    /// a read joins the connection's backlog behind the frames before it.
    fn carry_out(&mut self, out: Vec<RelayOutput>) -> Result<(), HubError> {
        let mut closing = Vec::new();
        let mut outputs = out.into_iter();
        while let Some(output) = outputs.next() {
            match output {
                RelayOutput::Store(StoreOp::Read {
                    connection,
                    room,
                    reads,
                }) => {
                    if let Some(outbox) = self.connections.get_mut(&connection)
                        && let Err(e) = outbox.reads(room, &reads, &self.store)
                    {
                        closing.push((connection, matches!(e, OutboxError::Overflow)));
                    }
                }
                RelayOutput::Store(op) => {
                    if let Err(error) = self.apply_store(&op) {
                        // What followed the write (its `Ack`, the relays) is dropped, but not its
                        // closes: the relay has already forgotten those connections.
                        let closes: Vec<RelayOutput> = outputs
                            .filter(|o| matches!(o, RelayOutput::Close { .. }))
                            .collect();
                        let recovery = self.write_failed(&op, &error)?;
                        self.carry_out(recovery)?;
                        self.carry_out(closes)?;
                        break;
                    }
                }
                RelayOutput::Send { connection, frame } => {
                    if let Some(outbox) = self.connections.get_mut(&connection)
                        && outbox.frame(frame.encode()).is_err()
                    {
                        closing.push((connection, true));
                    }
                }
                RelayOutput::Close { connection } => {
                    if let Some(outbox) = self.connections.remove(&connection) {
                        outbox.close(false);
                    }
                }
            }
        }
        for (connection, overflow) in closing {
            self.overloaded(connection, overflow)?;
        }
        Ok(())
    }

    /// One store write of the relay; a deletion's last step failing is logged, the deletion
    /// stands (ADR 17n3 decision 7).
    fn apply_store(&mut self, op: &StoreOp) -> Result<(), StoreError> {
        if let StoreOp::Delete { room } = op {
            if let Some(error) = self.store.delete_room(*room)? {
                self.log.line(&format!(
                    "a deleted room's directory could not be removed, the next start removes it: {error}"
                ));
            }
            return Ok(());
        }
        self.store.apply(op)
    }

    /// A store write failed (criterion 16, ADR 17n3 decision 6): the server stays up. A room is
    /// read back from its files and rebuilt from what they hold, and the writer of a push is told
    /// `Nack{store}`; after a backup write the backups are read again and their connections
    /// closed. The next write tries the disk again. Only a store that cannot even be read back
    /// stops the hub.
    fn write_failed(
        &mut self,
        op: &StoreOp,
        error: &StoreError,
    ) -> Result<Vec<RelayOutput>, HubError> {
        self.log.line(&format!("a store write failed: {error}"));
        if let Some(room) = op_room(op) {
            let on_disk = self.store.rescan(room)?;
            return Ok(self.relay.store_failed(room, on_disk));
        }
        self.backups = Backups::restore(self.store.backups()?);
        Ok(self
            .backup_connections
            .iter()
            .map(|&connection| RelayOutput::Close { connection })
            .collect())
    }

    /// Closes a connection that did not drain its queue (1013) or whose catch-up could not be
    /// read (closed plainly; it reconnects and asks again).
    fn overloaded(&mut self, connection: ConnectionId, overflow: bool) -> Result<(), HubError> {
        if let Some(outbox) = self.connections.remove(&connection) {
            outbox.close(overflow);
        }
        self.gone(connection)
    }
}

/// The room a write is for; `None` for a backup write.
fn op_room(op: &StoreOp) -> Option<RoomId> {
    match op {
        StoreOp::Keyring { room, .. }
        | StoreOp::Record { room, .. }
        | StoreOp::Snapshot { room, .. }
        | StoreOp::SnapshotPart { room, .. }
        | StoreOp::SnapshotParts { room, .. }
        | StoreOp::DropStagedParts { room }
        | StoreOp::Delete { room }
        | StoreOp::Read { room, .. } => Some(*room),
        StoreOp::Backup(_) | StoreOp::DropBackup { .. } => None,
    }
}

/// What a connection's first message makes it.
fn route(bytes: &[u8]) -> Route {
    match ClientFrame::decode(bytes) {
        Ok(ClientFrame::PairOpen | ClientFrame::PairJoin { .. }) => Route::Pairing,
        Ok(ClientFrame::BackupGet { .. } | ClientFrame::BackupBegin { .. }) => Route::Backup,
        _ => Route::Room,
    }
}

/// The server's clock as the relay reads it (invite expiry, pairing slots).
fn now() -> Millis {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    Millis(u64::try_from(since.as_millis()).unwrap_or(u64::MAX))
}

#[cfg(test)]
#[path = "hub_tests.rs"]
pub(crate) mod hub_tests;
