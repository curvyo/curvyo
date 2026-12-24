//! What the relay does when a store write failed (ADR 17n3 decision 6, criterion 16): the room
//! is rebuilt from what its files hold and the writer of a push is told.

use super::{Relay, RelayOutput, RoomIndex, RoomLog};
use crate::frame::{ConnectionId, NackReason, RelayFrame, RoomId};

impl Relay {
    /// A store write for `room` failed (criterion 16): the room is rebuilt from what its store
    /// holds (`None`: nothing, the room is dropped and its connections closed); the writer of a
    /// push gets `Nack{store}` (an older client is closed without a frame), every other
    /// connection stays, and the next write tries the store again. The shell drops the outputs
    /// that followed the failed write. A room rebuilt here is served from disk.
    pub fn store_failed(&mut self, room: RoomId, on_disk: Option<RoomIndex>) -> Vec<RelayOutput> {
        let mut out = Vec::new();
        self.undo_deletion(room, &mut out);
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
        self.flush_channels(&mut out);
        out
    }

    /// Tells a protocol 4 connection its push was not stored; an older one cannot read a `Nack`
    /// and is closed without a frame, so it reconnects and sends the push again.
    pub(super) fn nack(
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
            out.push(RelayOutput::Close { connection });
            out.extend(self.disconnect(connection));
        }
    }
}
