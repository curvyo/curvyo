//! The hub's side of the admin socket: each request is carried out between two messages of the
//! relay, so the socket never races it (ADR 1zr0 note 2026-12-13 decision 5).

use curvyo_sync_core::RoomId;

use super::{Hub, HubError};
use crate::admin_wire::{ConnectorSeen, ErrorWord, Reply, Request, RoomRow};
use crate::admin_wire_pages::{ROOMS_PAGE, RoomCursor, rooms_page};
use crate::login_gate::account_of;

impl Hub {
    /// Answers one admin request.
    pub(super) fn admin(&mut self, request: Request) -> Result<Reply, HubError> {
        Ok(match request {
            Request::Rooms => Reply::Rooms(self.rooms_page(None)),
            Request::RoomsAfter(cursor) => Reply::Rooms(self.rooms_page(Some(cursor))),
            Request::DeleteRoom(room) => self.admin_delete(room)?,
            // The accounts task answers the rest (`admin_socket.rs` routes by `Request::for_hub`).
            Request::Settings
            | Request::SettingsSet { .. }
            | Request::Accounts
            | Request::AccountsAfter(_)
            | Request::Identities
            | Request::AccountDisable(_)
            | Request::AccountEnable(_)
            | Request::AccountQuota { .. }
            | Request::AccountRooms(_)
            | Request::AccountDelete(_)
            | Request::Allow(_) => Reply::Error(ErrorWord::UnknownCommand),
        })
    }

    /// The cut of a backup into `target`, refused for a target that is not empty or lies in the
    /// data directory (criterion 101).
    pub(super) fn backup_cut(
        &self,
        target: &std::path::Path,
    ) -> Result<crate::data_backup::Cut, crate::data_backup::BackupError> {
        crate::data_backup::check_target(target, self.store.root())?;
        crate::data_backup::take_cut(&self.store, crate::clock::now().0)
    }

    /// One page of rooms in id order; the file times are read for these rows only.
    fn rooms_page(&self, after: Option<RoomCursor>) -> Vec<RoomRow> {
        rooms_page(self.relay.room_ids(), after, ROOMS_PAGE, |id| {
            let log = self.relay.room(&id)?;
            let link = self.relay.links().get(&id);
            Some(RoomRow {
                room: crate::store::room_hex(id),
                bytes: log.stored_bytes().0,
                records: log.record_count() as u64,
                devices: log.keyring().participants().len() as u64,
                last_activity: self.store.last_activity(id).unwrap_or(0),
                account: link.map(|l| account_of(l.owner).to_string()),
                group: link.is_some_and(|l| l.group),
                connector: ConnectorSeen::of(self.relay.connector_presence(&id)),
            })
        })
    }

    /// The operator's deletion: the relay's own, without a signature; `store` when the tombstone
    /// could not be written and the room came back.
    fn admin_delete(&mut self, room: RoomId) -> Result<Reply, HubError> {
        let Some((bytes, out)) = self.relay.delete_room(room) else {
            return Ok(Reply::Error(ErrorWord::UnknownRoom));
        };
        self.carry_out(out)?;
        Ok(if self.relay.tombstoned(&room) {
            Reply::Deleted { bytes }
        } else {
            Reply::Error(ErrorWord::Store)
        })
    }
}
