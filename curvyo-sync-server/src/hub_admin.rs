//! The hub's side of the admin socket: each request is carried out between two messages of the
//! relay, so the socket never races it (ADR 1zr0 note 2026-12-13 decision 5).

use curvyo_sync_core::RoomId;

use super::{Hub, HubError};
use crate::accounts_store::{quotas_of, save_settings};
use crate::admin_wire::{ErrorWord, Reply, Request, RoomRow};

impl Hub {
    /// Answers one admin request.
    pub(super) fn admin(&mut self, request: Request) -> Result<Reply, HubError> {
        Ok(match request {
            Request::Rooms => Reply::Rooms(self.room_rows()),
            Request::DeleteRoom(room) => self.admin_delete(room)?,
            Request::Settings => Reply::Settings(self.settings),
            Request::SettingsSet { key, value } => self.admin_set(key, value),
        })
    }

    /// Every room, newest activity first.
    fn room_rows(&self) -> Vec<RoomRow> {
        let mut rows: Vec<RoomRow> = self
            .relay
            .room_ids()
            .into_iter()
            .filter_map(|id| {
                let log = self.relay.room(&id)?;
                Some(RoomRow {
                    room: crate::store::room_hex(id),
                    bytes: log.stored_bytes().0,
                    records: log.record_count() as u64,
                    devices: log.keyring().participants().len() as u64,
                    last_activity: self.store.last_activity(id).unwrap_or(0),
                })
            })
            .collect();
        rows.sort_by(|a, b| {
            b.last_activity
                .cmp(&a.last_activity)
                .then(a.room.cmp(&b.room))
        });
        rows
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

    /// A settings change: validated, written first, then given to the relay (ADR 1zr0 note
    /// 2026-12-13 decision 4); a failed write changes nothing.
    fn admin_set(
        &mut self,
        key: curvyo_account_core::SettingKey,
        value: Option<curvyo_account_core::Bytes>,
    ) -> Reply {
        let Ok(next) = self.settings.with(key, value) else {
            return Reply::Error(ErrorWord::Invalid);
        };
        if let Err(error) = save_settings(&self.data, &next) {
            self.log.line(&format!(
                "the instance settings could not be written: {error}"
            ));
            return Reply::Error(ErrorWord::Store);
        }
        self.settings = next;
        self.relay.set_quotas(quotas_of(&next));
        Reply::Settings(next)
    }
}
