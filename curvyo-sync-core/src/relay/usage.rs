//! The relay's quota decisions and the `Usage` frames (ADR 17n3 decision 6, criterion 11): what
//! a push, a blob or a snapshot may add, and what each connection is told of its room's use.

use super::quota::{Allowance, Bytes, Quotas, UsageSent};
use super::{Relay, RelayOutput, Stage};
use crate::frame::{ClientFrame, ConnectionId, NackReason, RelayFrame, RoomId};
use crate::time::Millis;

impl Relay {
    /// Sets the quotas (the server's start and every settings change). Lowering one below a
    /// room's use deletes nothing; the room only stops growing. Each connection is told at its
    /// next tick (`Usage`), also inside the minute between two `Usage` frames.
    pub fn set_quotas(&mut self, quotas: Quotas) {
        self.quotas_changed |= self.quotas != quotas;
        self.quotas = quotas;
    }

    /// Notes that an owner's quota changed: every connection is told at the next tick.
    pub(super) fn owner_quotas_changed(&mut self) {
        self.quotas_changed = true;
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

    /// For a frame that stores a record or a blob: its client id and whether the quotas admit
    /// it (a blob replacing the tag's earlier one counts only its growth). `None` for any other
    /// frame.
    pub(super) fn write_fits(&self, room: RoomId, frame: &ClientFrame) -> Option<(u64, bool)> {
        match frame {
            ClientFrame::Push {
                client_id,
                envelope,
                ..
            }
            | ClientFrame::TaggedPush {
                client_id,
                envelope,
                ..
            } => Some((*client_id, self.push_fits(room, envelope.len() as u64))),
            ClientFrame::BlobPut {
                client_id,
                tag,
                envelope,
            } => {
                let (used, len) = self
                    .rooms
                    .get(&room)
                    .map_or((0, envelope.len() as u64), |log| {
                        log.blob_growth(tag, envelope.len() as u64)
                    });
                Some((*client_id, self.allowance(room).admits_push(used, len)))
            }
            _ => None,
        }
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
    /// numbers now, at most once per `USAGE_INTERVAL_MS`; after a quota change every one at once,
    /// so a push held as `full` goes out without waiting for the minute (c1 review item 7).
    pub(super) fn usage_changes(&mut self, now: Millis, out: &mut Vec<RelayOutput>) {
        let quota = self.quotas.room.0;
        let forced = core::mem::take(&mut self.quotas_changed);
        let mut due = Vec::new();
        for (&connection, sent) in &self.usage {
            let Some(Stage::Admitted { room, .. }) = self.connections.get(&connection) else {
                continue;
            };
            let used = self.rooms.get(room).map_or(0, super::RoomLog::used);
            if forced || sent.due(used, quota, now) {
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
