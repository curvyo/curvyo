//! Deleting a room: the admin's signed request, the tombstone set and what a failed store write
//! undoes (ADR 17n3 decision 7, criterion 12).

use curvyo_crypto_core::keyring::Role;
use curvyo_crypto_core::verify;

use super::gate::RoomLink;
use super::{Relay, RelayOutput, Stage, StoreOp};
use crate::frame::{ConnectionId, NackReason, RefusalReason, RelayFrame, RoomId};

const DELETE_TAG: &[u8] = b"curvyo-delete-room-v1";

/// What an admin signs to delete a room: `"curvyo-delete-room-v1" ‖ room ‖ nonce`, the nonce
/// being the `Challenge` nonce of the connection the frame is sent on.
pub(crate) fn delete_room_message(room: RoomId, nonce: &[u8; 32]) -> Vec<u8> {
    let mut message = Vec::with_capacity(DELETE_TAG.len() + 16 + 32);
    message.extend_from_slice(DELETE_TAG);
    message.extend_from_slice(&room.0);
    message.extend_from_slice(nonce);
    message
}

/// The deletion whose store write is being carried out, which a failed write undoes.
pub(super) struct Deleting {
    room: RoomId,
    /// The link the room had, which a failed deletion gives back.
    link: Option<RoomLink>,
    /// The protocol 4 requester, told `Nack{client_id: 0, store}` when the write failed.
    nack: Option<ConnectionId>,
}

impl Relay {
    /// Whether `room` was deleted: its id is never created again.
    #[must_use]
    pub fn tombstoned(&self, room: &RoomId) -> bool {
        self.tombstones.contains(room)
    }

    /// Deletes `room` on the operator's word (the admin socket, no signature): the same
    /// outputs as an admin's `DeleteRoom`. Returns the bytes the room stored with them, `None`
    /// for an unknown room. The shell checks [`Self::tombstoned`] after carrying them out: a
    /// failed store write takes the tombstone back.
    pub fn delete_room(&mut self, room: RoomId) -> Option<(u64, Vec<RelayOutput>)> {
        self.deleting_rooms.clear();
        self.access.clear_linking();
        let bytes = self.rooms.get(&room)?.used();
        Some((bytes, self.remove_room(room, None)))
    }

    /// A `DeleteRoom` from a connection admitted to `room`: obeyed when the signature covers this
    /// connection's own nonce and its identity is a current admin; otherwise `forbidden`.
    pub(super) fn on_delete_room(
        &mut self,
        room: RoomId,
        connection: ConnectionId,
        nonce: &[u8; 32],
        signature: &[u8; 64],
        out: &mut Vec<RelayOutput>,
    ) -> Result<Option<Stage>, RefusalReason> {
        if !self.is_protocol_4(connection) {
            return Err(RefusalReason::Protocol);
        }
        let log = self.rooms.get(&room).ok_or(RefusalReason::Protocol)?;
        let member = log.member_of(connection).ok_or(RefusalReason::Protocol)?;
        verify(&member, &delete_room_message(room, nonce), signature)
            .map_err(|_| RefusalReason::Forbidden)?;
        if log.keyring().role(&member) != Some(Role::Admin) {
            return Err(RefusalReason::Forbidden);
        }
        out.extend(self.remove_room(room, Some(connection)));
        Ok(None)
    }

    /// Forgets the room, adds its id to the tombstones and tells every admitted connection
    /// `Refused{deleted}` (a protocol 1 to 3 connection is closed without a frame).
    fn remove_room(&mut self, room: RoomId, requester: Option<ConnectionId>) -> Vec<RelayOutput> {
        let mut out = vec![RelayOutput::Store(StoreOp::Delete { room })];
        let Some(log) = self.rooms.remove(&room) else {
            return out;
        };
        self.tombstones.insert(room);
        // The link goes in the same handling: its write follows the deletion's.
        let link = self.access.links.remove(&room);
        if link.is_some() {
            self.access.owners_stale = true;
            out.push(RelayOutput::Store(StoreOp::Links));
        }
        self.deleting_rooms.push(Deleting {
            room,
            link,
            nack: requester.filter(|c| self.is_protocol_4(*c)),
        });
        for connection in log.connections() {
            if self.is_protocol_4(connection) {
                out.push(RelayOutput::Send {
                    connection,
                    frame: RelayFrame::Refused {
                        reason: RefusalReason::Deleted,
                    },
                });
            }
            out.push(RelayOutput::Close { connection });
            self.forget(connection);
        }
        self.flush_channels(&mut out);
        out
    }

    /// The deletion's store write failed: its tombstone goes and its requester is told.
    pub(super) fn undo_deletion(&mut self, room: RoomId, out: &mut Vec<RelayOutput>) {
        let Some(at) = self.deleting_rooms.iter().position(|d| d.room == room) else {
            return;
        };
        let deleting = self.deleting_rooms.remove(at);
        self.tombstones.remove(&room);
        if let Some(link) = deleting.link {
            self.access.links.insert(room, link);
            self.access.owners_stale = true;
        }
        if let Some(connection) = deleting.nack {
            out.push(RelayOutput::Send {
                connection,
                frame: RelayFrame::Nack {
                    client_id: 0,
                    reason: NackReason::Store,
                },
            });
        }
    }
}
