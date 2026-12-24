//! The single owner of the relay's state, applying every connection's messages to the sans-I/O
//! [`Relay`] or, for a pairing connection, to its [`PairSlots`] in arrival order with each store
//! write on disk before the sends that follow it (ADR 0031 decisions 5 and 11, ADR 0040
//! decision 3).
//!
//! A connection whose first message is `PairOpen` or `PairJoin` is a pairing connection for its
//! whole life; its slots live in memory only and nothing about them is logged. One whose first
//! message is `BackupGet` or `BackupBegin` is a backup connection (ADR 0040 decision 13): one
//! request, one answer.
//!
//! A `Ticket` as a connection's first message is redeemed here, before anything routes
//! (`hub_links.rs`); the connection stays fresh and its next message routes as usual.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use curvyo_account_core::{AccountId, Secret, Tickets, TokenHash};
use curvyo_crypto_core::BackupId;
use curvyo_sync_core::{
    Backups, Bytes, ClientFrame, ConnectionId, Gate, Owner, PairSlots, Quotas, Relay, RelayFrame,
    RelayOutput, RoomId, RoomLink, Source, StoreOp,
};

/// The time between two `Tick`s.
pub(crate) const TICK_MS: u64 = 1_000;
use tokio::sync::{OwnedSemaphorePermit, oneshot};

use crate::admin_wire::{Reply, Request};
use crate::admin_wire_accounts::RoomCounts;
use crate::clock;
use crate::log::{Level, Log};
use crate::login_gate::owner_of;
use crate::metrics::{Counters, Gauges};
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
    /// The operator's `admin backup` (`admin_backup.rs`): the cut, taken between two messages of
    /// the relay, or why none was taken.
    BackupCut {
        /// The directory the copy goes to.
        target: std::path::PathBuf,
        /// Where the cut goes.
        reply: oneshot::Sender<Result<crate::data_backup::Cut, crate::data_backup::BackupError>>,
    },
    /// The accounts task wrote a changed quota: the relay takes it, then `done` is answered, so
    /// the admin's answer says the quota is in force.
    SetQuotas {
        /// The quotas now in force.
        quotas: Quotas,
        /// Answered once the relay holds them.
        done: oneshot::Sender<()>,
    },
    /// The HTTP handler of `POST /api/ticket` holds a ticket (the SHA-256 of its 32 bytes) for an
    /// account the accounts task vouched for; `done` says whether it is held (`false`: the table
    /// is full).
    Ticket {
        /// The ticket's hash.
        hash: TokenHash,
        /// The account it stands for.
        account: AccountId,
        /// Answered once the hub holds it.
        done: oneshot::Sender<bool>,
    },
    /// The accounts task changed who may act: the relay takes the gate and the per-account quotas,
    /// closes what the gate refuses, then `done` is answered.
    SetGate {
        /// The login rule now in force.
        gate: Gate,
        /// The most each account's linked rooms store together.
        quotas: BTreeMap<Owner, Bytes>,
        /// Answered once the gate is in force and its closes are carried out.
        done: oneshot::Sender<()>,
    },
    /// `GET /api/account`: what an account's rooms add up to.
    AccountUsage {
        /// The account.
        account: AccountId,
        /// The answer.
        reply: oneshot::Sender<AccountUsage>,
    },
    /// The ids and sizes of the backup records linked to an account.
    AccountBackups {
        /// The account.
        account: AccountId,
        /// The answer.
        reply: oneshot::Sender<Vec<(BackupId, u64)>>,
    },
    /// The deletion of an account's linked backup records (`accounts_delete.rs` step 4): the
    /// files, then `accounts/links.json` once. Answers how many were deleted, `None` when a write
    /// failed (the account stays `deleting`).
    DeleteBackups {
        /// The account.
        account: AccountId,
        /// The answer.
        reply: oneshot::Sender<Option<u64>>,
    },
    /// How many rooms there are and how many have no account.
    RoomCounts {
        /// The answer.
        reply: oneshot::Sender<RoomCounts>,
    },
    /// The rooms linked to an account, for the disable warning.
    AccountRooms {
        /// The account.
        account: AccountId,
        /// The answer.
        reply: oneshot::Sender<Vec<RoomView>>,
    },
    /// The ids of the rooms linked to an account (its deletion deletes them one by one).
    OwnerRooms {
        /// The account.
        account: AccountId,
        /// The answer.
        reply: oneshot::Sender<Vec<RoomId>>,
    },
    /// Start over and the old cloud space (`hub_old_space.rs`).
    OldSpace(OldSpaceAsk),
    /// What every account's linked rooms add up to, as (rooms, bytes).
    AccountTotals {
        /// The answer.
        reply: oneshot::Sender<BTreeMap<AccountId, (u64, u64)>>,
    },
    /// A metrics scrape's gauges (criterion 98).
    Metrics {
        /// The answer.
        reply: oneshot::Sender<Gauges>,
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
    /// The tickets issued and not yet used (memory only).
    tickets: Tickets,
    /// What `accounts/links.json` holds now.
    written_links: BTreeMap<RoomId, RoomLink>,
    /// The backup links `accounts/links.json` holds now.
    written_backup_links: BTreeMap<BackupId, Owner>,
    /// The backup links of an old cloud space `accounts/links.json` holds now.
    written_backup_old: BTreeSet<BackupId>,
    /// Connections that have sent nothing yet.
    fresh: BTreeSet<ConnectionId>,
    /// Pairing connections.
    pairs: BTreeSet<ConnectionId>,
    /// Backup connections.
    backup_connections: BTreeSet<ConnectionId>,
    counters: Arc<Counters>,
    log: Log,
}

#[path = "hub_admin.rs"]
mod admin;
#[path = "hub_links.rs"]
mod links;
#[path = "hub_old_space.rs"]
mod old_space;

#[path = "hub_route.rs"]
mod route;

pub(crate) use links::{AccountUsage, RoomView, links_file_of};
pub(crate) use old_space::{OldSpaceAsk, OldSpaceRooms};
use route::{Route, op_room, route};

impl Hub {
    pub(crate) fn new(relay: Relay, backups: Backups, store: Store, log: Log) -> Self {
        Self {
            written_links: relay.links().clone(),
            written_backup_links: backups.links().clone(),
            written_backup_old: backups.old().clone(),
            tickets: Tickets::default(),
            relay,
            pairing: PairSlots::new(),
            backups,
            store,
            connections: BTreeMap::new(),
            fresh: BTreeSet::new(),
            pairs: BTreeSet::new(),
            backup_connections: BTreeSet::new(),
            counters: Arc::default(),
            log,
        }
    }

    /// The counters the hub adds to, shared with the metrics endpoint.
    pub(crate) fn counters(&self) -> Arc<Counters> {
        Arc::clone(&self.counters)
    }

    /// What a scrape reports of the hub's state now.
    fn gauges(&self) -> Gauges {
        let count = |n: usize| u64::try_from(n).unwrap_or(u64::MAX);
        let special = self.pairs.len() + self.backup_connections.len();
        Gauges {
            connections: [
                count(self.connections.len().saturating_sub(special)),
                count(self.pairs.len()),
                count(self.backup_connections.len()),
                count(self.relay.open_channels()),
            ],
            rooms: count(self.relay.room_ids().len()),
            stored_bytes: self.relay.stored_bytes().0,
        }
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
                let connection = self.relay.connect_from(source, clock::millis());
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
            ToHub::BackupCut { target, reply } => {
                let _ = reply.send(self.backup_cut(&target));
            }
            ToHub::SetQuotas { quotas, done } => {
                self.relay.set_quotas(quotas);
                let _ = done.send(());
            }
            ToHub::Ticket {
                hash,
                account,
                done,
            } => {
                let _ = done.send(self.issue_ticket(hash, account));
            }
            ToHub::SetGate { gate, quotas, done } => self.set_gate(gate, quotas, done)?,
            ToHub::AccountUsage { account, reply } => {
                let _ = reply.send(self.account_usage(account));
            }
            ToHub::AccountBackups { account, reply } => {
                let _ = reply.send(self.backups.listed(owner_of(account)));
            }
            ToHub::DeleteBackups { account, reply } => {
                let _ = reply.send(self.delete_backups(account));
            }
            ToHub::RoomCounts { reply } => {
                let _ = reply.send(self.room_counts());
            }
            ToHub::AccountRooms { account, reply } => {
                let _ = reply.send(self.account_rooms(account));
            }
            ToHub::OwnerRooms { account, reply } => {
                let _ = reply.send(self.owner_room_ids(account));
            }
            ToHub::OldSpace(ask) => self.old_space(ask),
            ToHub::AccountTotals { reply } => {
                let _ = reply.send(self.account_totals());
            }
            ToHub::Metrics { reply } => {
                let _ = reply.send(self.gauges());
            }
            ToHub::Tick => {
                if !self.tickets.is_empty() {
                    self.tickets.drop_expired(links::seconds());
                }
                let out = self.pairing.expire(clock::millis());
                self.carry_out(out)?;
                // Closed at the tick before the admission time runs out, so within it.
                let out = self.relay.tick(clock::millis(), TICK_MS);
                self.carry_out(out)?;
            }
        }
        Ok(())
    }

    /// One message from a connection: its first decides its route; then the relay, the pairing
    /// slots or the backups handle it.
    fn message(&mut self, connection: ConnectionId, bytes: &[u8]) -> Result<(), HubError> {
        if self.fresh.contains(&connection)
            && let Ok(ClientFrame::Ticket { ticket }) = ClientFrame::decode(bytes)
        {
            // Used up by this look whatever follows; the connection stays fresh.
            let owner = self
                .tickets
                .redeem(&Secret(ticket.0).hash(), links::seconds())
                .map(owner_of);
            let out = self.relay.ticket(connection, owner, clock::millis());
            return self.carry_out(out);
        }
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
            self.pairing
                .receive(connection, bytes, clock::millis(), entropy)
        } else if self.backup_connections.contains(&connection) {
            if matches!(
                ClientFrame::decode(bytes),
                Ok(ClientFrame::BackupBegin { .. })
            ) && !self.relay.backup_write_allowed(connection, clock::millis())
            {
                // A write on a required cloud after the grace needs an owner: closed without a
                // frame (the connection's version is not known to read a reason).
                vec![RelayOutput::Close { connection }]
            } else {
                let owner = self.relay.ticket_owner(connection);
                self.backups.receive_as(connection, owner, bytes, entropy)
            }
        } else {
            self.relay
                .receive(connection, bytes, clock::millis(), entropy)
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
        let mut overflowing = Vec::new();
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
                    self.counters.sent(&frame);
                    // A channel's message that does not fit the outbox ends that channel `rate`
                    // at both sides, never the connection (yccg-cloud adrs.md §d.2.1).
                    let channel = match &frame {
                        RelayFrame::ChannelData { channel, .. } => Some(*channel),
                        _ => None,
                    };
                    if let Some(outbox) = self.connections.get_mut(&connection)
                        && outbox.frame(frame.encode()).is_err()
                    {
                        match channel {
                            Some(channel) => overflowing.push((connection, channel)),
                            None => closing.push((connection, true)),
                        }
                    }
                }
                RelayOutput::Close { connection } => {
                    if let Some(outbox) = self.connections.remove(&connection) {
                        outbox.close(false);
                    }
                }
            }
        }
        for (connection, channel) in overflowing {
            let ends = self.relay.channel_overflow(connection, channel);
            self.carry_out(ends)?;
        }
        for (connection, overflow) in closing {
            self.overloaded(connection, overflow)?;
        }
        Ok(())
    }

    /// One store write of the relay; a deletion's last step failing is logged, the deletion
    /// stands (ADR 17n3 decision 7).
    fn apply_store(&mut self, op: &StoreOp) -> Result<(), StoreError> {
        if matches!(op, StoreOp::Links | StoreOp::BackupLinks) {
            return self.write_links();
        }
        if let StoreOp::Delete { room } = op {
            let room_word = crate::store::room_hex(*room);
            self.log
                .event(Level::Debug, "room-deleted", &[("room", &room_word[..8])]);
            if let Some(error) = self.store.delete_room(*room)? {
                self.log.warn(
                    "room-remove-failed",
                    &format!(
                        "a deleted room's directory could not be removed, the next start removes \
                         it: {}",
                        error.cause()
                    ),
                );
                self.log.event(
                    Level::Debug,
                    "room-remove-failed",
                    &[("detail", &error.to_string())],
                );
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
        self.log.error(
            "store-write-failed",
            &format!("a store write failed: {}", error.cause()),
        );
        self.log.event(
            Level::Debug,
            "store-write-failed",
            &[("detail", &error.to_string())],
        );
        if matches!(op, StoreOp::BackupLinks) {
            // The backup links go back to what the file holds; the connection is closed without
            // its answer, so the client reads a failure and tries again.
            self.backups = std::mem::take(&mut self.backups)
                .with_links(self.written_backup_links.clone())
                .with_old(self.written_backup_old.clone());
            return Ok(self
                .backup_connections
                .iter()
                .map(|&connection| RelayOutput::Close { connection })
                .collect());
        }
        if matches!(op, StoreOp::Links) {
            // The link change goes back; the requester of a `Link` is told `store`.
            return Ok(self.relay.links_failed());
        }
        if let Some(room) = op_room(op) {
            let on_disk = self.store.rescan(room)?;
            return Ok(self.relay.store_failed(room, on_disk));
        }
        // What the files hold is the truth: the records as stored, the links as written.
        self.backups = Backups::restore(self.store.backups()?)
            .with_links(self.written_backup_links.clone())
            .with_old(self.written_backup_old.clone());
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

#[cfg(test)]
#[path = "hub_tests.rs"]
pub(crate) mod hub_tests;

#[cfg(test)]
#[path = "hub_links_tests.rs"]
mod links_tests;
