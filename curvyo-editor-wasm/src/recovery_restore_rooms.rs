//! The workspace passes of a restore (criterion 31, `ux-notes.md` 17.5): one session as the
//! recovery identity per room left, one room at a time, each pass a new session per room.

use curvyo_crypto_core::IdentityKeys;
use curvyo_sync_core::{
    ClientOutput, ClientSession, DeviceAction, Millis, RoomId, SessionConfig, SessionEvent,
    SessionStart, WorkspaceInput,
};

use super::{PASSES, RETRY_MS, ROOM_MS, RecoveryRestoreGlue, SETTLE_MS, Stage};
use crate::cloud_access::CloudAccess;
use crate::session::TransportAction;

/// One workspace room as the recovery identity.
// Independent facts of one room (asked, done, refused, hopeless); one enum would merge them.
#[allow(clippy::struct_excessive_bools)]
pub(super) struct Room {
    pub(super) id: [u8; 16],
    pub(super) client: ClientSession,
    pub(super) cloud: CloudAccess,
    started: Millis,
    asked: bool,
    asked_at: Millis,
    done: bool,
    /// The relay refused the room or removed the recovery identity from it.
    gone: bool,
    /// Nothing the recovery identity can add here: another device adds this browser.
    hopeless: bool,
}

impl RecoveryRestoreGlue {
    pub(super) fn pump_room(&mut self) -> Option<TransportAction> {
        let server = self.server.clone();
        let room = self.current.and_then(|i| self.rooms.get_mut(i))?;
        loop {
            let out = room.client.drain();
            if out.is_empty() {
                return self.actions.pop_front();
            }
            for output in out {
                match output {
                    ClientOutput::Connect => {
                        self.actions.extend(TransportAction::connect(&server));
                    }
                    ClientOutput::Send(bytes) => {
                        self.actions.push_back(TransportAction::Send(bytes));
                    }
                    ClientOutput::Close => self.actions.push_back(TransportAction::Close),
                    ClientOutput::Event(event) => {
                        room.cloud.event(&event);
                        if matches!(event, SessionEvent::Removed | SessionEvent::Refused(_)) {
                            room.gone = true;
                        }
                    }
                }
            }
            if let Some(action) = self.actions.pop_front() {
                return Some(action);
            }
        }
    }

    pub(super) fn begin_rooms(&mut self) {
        let Some(group) = self.group.as_ref() else {
            return;
        };
        self.ids = group.list().switched_on();
        self.stage = Stage::Workspaces;
        self.revision = self.revision.wrapping_add(1);
        self.start_pass();
    }

    /// Starts a pass over the rooms that are not added yet, from the first one.
    fn start_pass(&mut self) {
        let left: Vec<[u8; 16]> = self
            .ids
            .iter()
            .filter(|id| !self.added.contains(*id) && !self.given_up.contains(*id))
            .copied()
            .collect();
        // Each room of each pass is a new session with seeds of its own (R1).
        self.rooms = left.into_iter().filter_map(|id| self.room(id)).collect();
        self.current = None;
        self.advance_room();
    }

    fn room(&mut self, id: [u8; 16]) -> Option<Room> {
        let seeds = self.seeds(&id)?;
        let config = SessionConfig {
            room: RoomId(id),
            identity: IdentityKeys::from_entropy(&seeds.identity),
            peer_id: self.peer,
            nonce_seed: seeds.nonce,
            entropy_seed: seeds.entropy,
            since_seq: 0,
            start: SessionStart::Member {
                keyring: Vec::new(),
                epoch_keys: Vec::new(),
            },
        };
        let mut client = ClientSession::new(config, self.now).ok()?;
        let mut cloud = CloudAccess::default();
        let (who, ticket) = self.presented;
        let group_room = self.group.as_ref().map(|g| RoomId(g.room()));
        cloud.prepare(&mut client, group_room, who, ticket, None);
        Some(Room {
            id,
            client,
            cloud,
            started: self.now,
            asked: false,
            asked_at: self.now,
            done: false,
            gone: false,
            hopeless: false,
        })
    }

    /// Makes the next room that is not done the current one; the end of the pass when none is left.
    fn advance_room(&mut self) {
        self.actions.push_back(TransportAction::Close);
        let Some(index) = self.rooms.iter().position(|room| !room.done) else {
            self.current = None;
            self.end_pass();
            return;
        };
        self.current = Some(index);
        self.rooms[index].started = self.now;
    }

    fn end_pass(&mut self) {
        let missing = self
            .ids
            .iter()
            .filter(|id| !self.added.contains(*id))
            .count();
        let retriable = self
            .ids
            .iter()
            .filter(|id| !self.added.contains(*id) && !self.given_up.contains(*id))
            .count();
        if retriable == 0 || self.pass >= PASSES {
            self.waiting = missing;
            if let Some(restore) = self.restore.take() {
                let _ = restore.finish();
            }
            self.end(Stage::Done);
            return;
        }
        // Rooms that did not answer are tried again after a pause, while the tab is open.
        self.pass += 1;
        self.pause_until = Some(Millis(self.now.0 + RETRY_MS));
    }

    pub(super) fn tick_rooms(&mut self, now: Millis) {
        if let Some(until) = self.pause_until {
            if now >= until {
                self.pause_until = None;
                self.start_pass();
            }
            return;
        }
        let Some(index) = self.current else {
            return;
        };
        let (Some(restore), Some(group_keyring)) = (
            self.restore.as_ref(),
            self.group.as_ref().and_then(|g| g.keyring()),
        ) else {
            return;
        };
        let room = &mut self.rooms[index];
        room.client.tick(now);
        if room.client.is_online()
            && !room.asked
            && let Some(ws_keyring) = room.client.keyring()
        {
            let input = [WorkspaceInput {
                on: true,
                keyring: ws_keyring,
                machine: false,
            }];
            let plans = restore.workspace_plans(group_keyring, &input);
            for plan in &plans.plans {
                for action in &plan.actions {
                    if let DeviceAction::Add { identity, role } = action {
                        let _ = room.client.admit_device(group_keyring, *identity, *role);
                    }
                }
            }
            // Nothing to add here and still no member: another device adds it.
            room.hopeless = plans.plans.is_empty() && !plans.waiting.is_empty();
            room.asked = true;
            room.asked_at = now;
        }
        // The write has left through the transport and the relay answered nothing against it.
        let finished = room.asked
            && room.client.waiting() == 0
            && now.0.saturating_sub(room.asked_at.0) >= SETTLE_MS;
        let gave_up = room.gone || now.0.saturating_sub(room.started.0) > ROOM_MS;
        if finished || gave_up {
            if finished && room.hopeless {
                self.given_up.push(room.id);
            } else if finished {
                self.added.push(room.id);
            }
            room.done = true;
            self.advance_room();
        }
    }
}
