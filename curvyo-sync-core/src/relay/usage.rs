//! The relay's quota decisions and the `Usage` frames (ADR 17n3 decision 6, criterion 11): what
//! a push or a snapshot may add, and what each connection is told of its room's use.

use super::quota::{Allowance, Bytes, Quotas, UsageSent};
use super::{Relay, RelayOutput, Stage};
use crate::frame::{ConnectionId, NackReason, RelayFrame, RoomId};
use crate::time::Millis;

impl Relay {
    /// Sets the quotas (the server's start and every settings change). Lowering one below a
    /// room's use deletes nothing; the room only stops growing. Each connection is told at its
    /// next tick that the numbers changed (`Usage`).
    pub fn set_quotas(&mut self, quotas: Quotas) {
        self.quotas = quotas;
    }

    /// The quotas in force.
    #[must_use]
    pub fn quotas(&self) -> Quotas {
        self.quotas
    }

    /// The bytes every room stores, the instance sum a total quota is compared with.
    #[must_use]
    pub fn stored_bytes(&self) -> Bytes {
        Bytes(self.rooms.values().map(super::RoomLog::used).sum())
    }

    /// What `room` may hold now: its quota, cut by what the total leaves after the other rooms.
    pub(super) fn allowance(&self, room: RoomId) -> Allowance {
        let others = match self.quotas.total {
            Some(_) => self
                .rooms
                .values()
                .filter(|log| log.room() != room)
                .map(super::RoomLog::used)
                .sum(),
            None => 0,
        };
        self.owner_allowance(room, self.quotas.allowance(others))
    }

    /// Whether `room` may store a record of `len` more bytes.
    pub(super) fn push_fits(&self, room: RoomId, len: u64) -> bool {
        let used = self.rooms.get(&room).map_or(0, super::RoomLog::used);
        self.allowance(room).admits_push(used, len)
    }

    /// Tells a protocol 4 uploader its snapshot was not stored (`client_id` 0 is not a push); an
    /// older uploader gets nothing, the snapshot is dropped as an older one is and the
    /// connection stays.
    pub(super) fn snapshot_full(&self, connection: ConnectionId, out: &mut Vec<RelayOutput>) {
        if self.is_protocol_4(connection) {
            out.push(RelayOutput::Send {
                connection,
                frame: RelayFrame::Nack {
                    client_id: 0,
                    reason: NackReason::Full,
                },
            });
        }
    }

    pub(super) fn is_protocol_4(&self, connection: ConnectionId) -> bool {
        self.protocols.get(&connection).is_some_and(|p| *p >= 4)
    }

    /// The `Usage` right after the `Welcome` of a connection just admitted to `room` (protocol 4
    /// only).
    pub(super) fn usage_after_welcome(
        &mut self,
        connection: ConnectionId,
        room: RoomId,
        now: Millis,
        out: &mut Vec<RelayOutput>,
    ) {
        if !self.is_protocol_4(connection) {
            return;
        }
        let Some(log) = self.rooms.get(&room) else {
            return;
        };
        let (used, quota) = (log.used(), self.quotas.room.0);
        let welcome = out.iter().position(|o| {
            matches!(
                o,
                RelayOutput::Send { connection: c, frame: RelayFrame::Welcome { .. } }
                    if *c == connection
            )
        });
        let at = welcome.map_or(out.len(), |i| i + 1);
        out.insert(
            at,
            RelayOutput::Send {
                connection,
                frame: RelayFrame::Usage { used, quota },
            },
        );
        self.usage.insert(
            connection,
            UsageSent {
                used,
                quota,
                at: now,
            },
        );
    }

    /// Tells each admitted protocol 4 connection whose last `Usage` differs from the room's
    /// numbers now, at most once per `USAGE_INTERVAL_MS`.
    pub(super) fn usage_changes(&mut self, now: Millis, out: &mut Vec<RelayOutput>) {
        let quota = self.quotas.room.0;
        let mut due = Vec::new();
        for (&connection, sent) in &self.usage {
            let Some(Stage::Admitted { room, .. }) = self.connections.get(&connection) else {
                continue;
            };
            let used = self.rooms.get(room).map_or(0, super::RoomLog::used);
            if sent.due(used, quota, now) {
                due.push((connection, used));
            }
        }
        for (connection, used) in due {
            out.push(RelayOutput::Send {
                connection,
                frame: RelayFrame::Usage { used, quota },
            });
            self.usage.insert(
                connection,
                UsageSent {
                    used,
                    quota,
                    at: now,
                },
            );
        }
    }
}
