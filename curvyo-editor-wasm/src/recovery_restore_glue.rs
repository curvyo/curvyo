//! A browser restoring its devices from a recovery code, as the page drives it (criterion 31,
//! `ux-notes.md` 17.4 and 17.5): the record read, then the group session and each workspace
//! session as the recovery identity, one room at a time behind one transport port, until the
//! recovery keys are dropped. The keys live in this object (wasm memory) and nowhere else; the
//! workspace passes are in `recovery_restore_rooms.rs`.

use curvyo_crypto_core::{DocumentId, Identity, IdentityKeys, RecoveryCode, restore_session_seeds};
use curvyo_sync_core::{
    BackupExchange, BackupOutcome, DeviceAction, Millis, RecoveryCodeError, RecoveryCodeRestore,
    RoomId,
};
use curvyo_ui_core::cloud_access_text::Who;
use zeroize::Zeroizing;

use crate::device_group_glue::DeviceGroupGlue;
use crate::session::{SyncSeeds, TransportAction};
use rooms::Room;

/// How long one room may take to come online before the restore goes on to the next (ms).
const ROOM_MS: u64 = 20_000;
/// How long a room's write has to leave through the transport before the room is left (ms).
const SETTLE_MS: u64 = 500;
/// The pause before the rooms that were left are tried again (ms).
const RETRY_MS: u64 = 10_000;
/// How many passes after the first over the rooms that are left (seven in all) before the
/// restore ends with them missing.
const PASSES: u8 = 6;

/// Where a restore is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// The record is being read.
    Reading,
    /// The group room: this browser is being added.
    Group,
    /// The workspace rooms: this browser is being added where it is missing.
    Workspaces,
    /// Over: the keys are gone.
    Done,
    /// Over with a failure: the keys are gone.
    Failed,
}

impl Stage {
    /// The word `WasmRecoveryRestore.stage()` answers the page.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Reading => "reading",
            Self::Group => "group",
            Self::Workspaces => "workspaces",
            Self::Done => "done",
            Self::Failed => "failed",
        }
    }
}

/// What the next connection presents: who, the ticket, nothing to link.
type Presented = (Who, Option<([u8; 16], [u8; 32])>);

/// One restore.
pub struct RecoveryRestoreGlue {
    restore: Option<RecoveryCodeRestore>,
    read: Option<BackupExchange>,
    server: String,
    device: Identity,
    label: String,
    /// 64 fresh bytes of the page every session's seeds are derived from.
    pool: Zeroizing<[u8; 64]>,
    /// The sessions built so far: each takes the next number, so no two share a seed (R1).
    sessions: u32,
    peer: u64,
    stage: Stage,
    error: Option<RecoveryCodeError>,
    group: Option<DeviceGroupGlue>,
    /// The group room once the record was read; kept after the end, where the group session and
    /// its keys are gone, because the page joins it then (UX review b4b pass 4, M1). Not a secret:
    /// the relay knows it.
    room: Option<DocumentId>,
    group_asked: bool,
    marked: bool,
    ids: Vec<[u8; 16]>,
    added: Vec<[u8; 16]>,
    /// Rooms only another device can add this browser to: not tried again.
    given_up: Vec<[u8; 16]>,
    rooms: Vec<Room>,
    current: Option<usize>,
    pass: u8,
    pause_until: Option<Millis>,
    waiting: usize,
    presented: Presented,
    actions: std::collections::VecDeque<TransportAction>,
    now: Millis,
    revision: u32,
}

impl RecoveryRestoreGlue {
    /// A restore of this browser (named `label`) with `code_text` on the cloud at `server`;
    /// `device` is the 64 bytes the page keeps as the browser's identity, the secret entropy its
    /// own sessions are built from (never the public encoding: the member added must be the one
    /// the browser connects as, UX review b4a B1). `paired_group` is the browser's device group
    /// if it has one. `pool` is 64 fresh bytes the rooms' sessions take their seeds from.
    ///
    /// # Errors
    /// `NoBackupForCode` for text that is not a code (the code's own text is never in the error).
    #[allow(clippy::too_many_arguments)] // The host's bytes cross as flat arguments (ADR 0001 §5).
    pub fn new(
        code_text: &str,
        device: &[u8; 64],
        label: &str,
        server: &str,
        paired_group: Option<DocumentId>,
        pool: [u8; 64],
        peer: u64,
        now: Millis,
    ) -> Result<Self, RecoveryCodeError> {
        let code =
            RecoveryCode::parse(code_text).map_err(|_| RecoveryCodeError::NoBackupForCode)?;
        let device = IdentityKeys::from_entropy(device).identity();
        let restore = RecoveryCodeRestore::new(code, device, server, paired_group);
        let read = restore.read_exchange();
        Ok(Self {
            restore: Some(restore),
            read: Some(read),
            server: server.to_owned(),
            device,
            label: label.to_owned(),
            pool: Zeroizing::new(pool),
            sessions: 0,
            peer,
            stage: Stage::Reading,
            error: None,
            group: None,
            room: None,
            group_asked: false,
            marked: false,
            ids: Vec::new(),
            added: Vec::new(),
            given_up: Vec::new(),
            rooms: Vec::new(),
            current: None,
            pass: 0,
            pause_until: None,
            waiting: 0,
            presented: (Who::Browser, None),
            actions: std::collections::VecDeque::new(),
            now,
            revision: 1,
        })
    }

    /// Where the restore is.
    #[must_use]
    pub fn stage(&self) -> Stage {
        self.stage
    }

    /// Why it failed, once `Failed`.
    #[must_use]
    pub fn error(&self) -> Option<&RecoveryCodeError> {
        self.error.as_ref()
    }

    /// Workspaces left without this browser (the cut-off line), once `Done`.
    #[must_use]
    pub fn waiting(&self) -> usize {
        self.waiting
    }

    /// Whether any key the code gave is still held: false once the restore ended.
    #[must_use]
    pub fn holds_keys(&self) -> bool {
        self.restore.is_some() || self.group.is_some() || !self.rooms.is_empty()
    }

    /// Bumped whenever the stage changes.
    #[must_use]
    pub fn revision(&self) -> u32 {
        self.revision
    }

    /// The group room once the record was read, also after the end: where this browser joins.
    #[must_use]
    pub fn group_room(&self) -> Option<DocumentId> {
        self.room
    }

    /// The group room as the page reads it (`WasmRecoveryRestore.group_room()`): hex, empty
    /// before the record was read.
    #[must_use]
    pub fn group_room_text(&self) -> String {
        self.group_room()
            .map(|room| crate::session::hex(&room.0))
            .unwrap_or_default()
    }

    // The record read: the backup exchange over its own socket.

    /// The frame that opens the read.
    #[must_use]
    pub fn read_first_frame(&self) -> Vec<u8> {
        self.read
            .as_ref()
            .map_or_else(Vec::new, BackupExchange::first_frame)
    }

    /// One frame of the read.
    pub fn read_receive(&mut self, bytes: &[u8]) -> Option<Vec<u8>> {
        self.read.as_mut().and_then(|read| read.receive(bytes))
    }

    /// The read's socket ended.
    pub fn read_closed(&mut self) {
        if let Some(read) = self.read.as_mut() {
            read.closed();
        }
    }

    /// Whether the read ended.
    #[must_use]
    pub fn read_finished(&self) -> bool {
        self.read.as_ref().is_some_and(BackupExchange::finished)
    }

    /// Takes the read's outcome and starts the group step or fails; the stage says which.
    pub fn read_done(&mut self) {
        let Some(mut read) = self.read.take() else {
            return;
        };
        let outcome = read.take_outcome().unwrap_or(BackupOutcome::Failed);
        let Some(restore) = self.restore.as_mut() else {
            return;
        };
        match restore.record_read(outcome) {
            Ok(record) => self.start_group(record.group_room),
            Err(error) => self.fail(error),
        }
    }

    /// The seeds of the next session built for `room`: derived from the pool, the room and the
    /// session's number, never the same twice in one restore (architect review b4a R1). `None`
    /// once the numbers are used up: no number is ever taken twice.
    fn seeds(&mut self, room: &[u8; 16]) -> Option<SyncSeeds> {
        let number = self.sessions;
        self.sessions = number.checked_add(1)?;
        let derived = restore_session_seeds(&self.pool, room, number);
        let mut seeds = SyncSeeds {
            identity: [0; 64],
            nonce: [0; 32],
            entropy: [0; 32],
        };
        seeds.nonce.copy_from_slice(&derived[..32]);
        seeds.entropy.copy_from_slice(&derived[32..]);
        if let Some(restore) = self.restore.as_ref() {
            seeds.identity = *restore.recovery_identity().to_entropy();
        }
        Some(seeds)
    }

    fn start_group(&mut self, room: DocumentId) {
        let Some(seeds) = self.seeds(&room.0) else {
            self.fail(RecoveryCodeError::Failed);
            return;
        };
        match DeviceGroupGlue::join_for_restore(
            &self.server,
            room.0,
            curvyo_ui_core::recovery_code_text::ROW_LABEL,
            &seeds,
            self.peer,
            self.now,
        ) {
            Ok(mut group) => {
                let (who, ticket) = self.presented;
                group.prepare(who, ticket, None);
                self.group = Some(group);
                self.room = Some(room);
                self.stage = Stage::Group;
                self.revision = self.revision.wrapping_add(1);
            }
            Err(_) => self.fail(RecoveryCodeError::Failed),
        }
    }

    fn fail(&mut self, error: RecoveryCodeError) {
        self.error = Some(error);
        self.end(Stage::Failed);
    }

    /// Drops every key and ends in `stage`; the group room stays for the page.
    fn end(&mut self, stage: Stage) {
        self.restore = None;
        self.group = None;
        self.rooms.clear();
        self.current = None;
        self.actions.push_back(TransportAction::Close);
        self.stage = stage;
        self.revision = self.revision.wrapping_add(1);
    }

    /// The restore as it would end now, for the cut-off case: the page asks to give up.
    pub fn give_up(&mut self) {
        if matches!(self.stage, Stage::Group | Stage::Workspaces) {
            self.waiting = self.waiting.max(1);
            self.end(Stage::Done);
        }
    }

    // The transport port of the rooms.

    /// What the next connection presents to the cloud.
    pub fn prepare(&mut self, who: Who, ticket: Option<([u8; 16], [u8; 32])>) {
        self.presented = (who, ticket);
        if let Some(group) = self.group.as_mut().filter(|_| self.stage == Stage::Group) {
            group.prepare(who, ticket, None);
        }
        if let Some(room) = self.current.and_then(|i| self.rooms.get_mut(i)) {
            let group_room = self.group.as_ref().map(|g| RoomId(g.room()));
            room.cloud
                .prepare(&mut room.client, group_room, who, ticket, None);
        }
    }

    /// The next transport action of the room in turn.
    pub fn next_action(&mut self) -> Option<TransportAction> {
        if let Some(action) = self.actions.pop_front() {
            return Some(action);
        }
        match self.stage {
            Stage::Group => self.group.as_mut().and_then(DeviceGroupGlue::next_action),
            Stage::Workspaces => self.pump_room(),
            _ => None,
        }
    }

    /// The socket opened.
    pub fn connected(&mut self, now: Millis) {
        self.now = now;
        match self.stage {
            Stage::Group => {
                if let Some(group) = self.group.as_mut() {
                    group.connected(now);
                }
            }
            Stage::Workspaces => {
                if let Some(room) = self.current.and_then(|i| self.rooms.get_mut(i)) {
                    room.client.connected(now);
                }
            }
            _ => {}
        }
    }

    /// The socket closed or did not open.
    pub fn disconnected(&mut self, now: Millis) {
        self.now = now;
        match self.stage {
            Stage::Group => {
                if let Some(group) = self.group.as_mut() {
                    group.disconnected(now);
                }
            }
            Stage::Workspaces => {
                if let Some(room) = self.current.and_then(|i| self.rooms.get_mut(i)) {
                    room.client.disconnected(now);
                }
            }
            _ => {}
        }
    }

    /// A message arrived.
    pub fn received(&mut self, bytes: &[u8], now: Millis) {
        self.now = now;
        match self.stage {
            Stage::Group => {
                if let Some(group) = self.group.as_mut() {
                    group.received(bytes, now);
                }
            }
            Stage::Workspaces => {
                if let Some(room) = self.current.and_then(|i| self.rooms.get_mut(i)) {
                    room.client.received(bytes, now);
                }
            }
            _ => {}
        }
    }

    /// The network is back.
    pub fn network_back(&mut self, now: Millis) {
        self.now = now;
        match self.stage {
            Stage::Group => {
                if let Some(group) = self.group.as_mut() {
                    group.network_back(now);
                }
            }
            Stage::Workspaces => {
                if let Some(room) = self.current.and_then(|i| self.rooms.get_mut(i)) {
                    room.client.network_back(now);
                }
            }
            _ => {}
        }
    }

    /// The timer: the step in turn goes on.
    pub fn tick(&mut self, now: Millis) {
        self.now = now;
        match self.stage {
            Stage::Group => self.tick_group(now),
            Stage::Workspaces => self.tick_rooms(now),
            _ => {}
        }
    }

    fn tick_group(&mut self, now: Millis) {
        let Some(group) = self.group.as_mut() else {
            return;
        };
        group.tick(now);
        if group.removed() || group.deleted() || !group.access_kind().is_empty() {
            let error = if group.access_kind() == "login-required" {
                RecoveryCodeError::Refused(curvyo_sync_core::RefusalReason::LoginRequired)
            } else if group.access_kind() == "account-disabled" {
                RecoveryCodeError::Refused(curvyo_sync_core::RefusalReason::AccountDisabled)
            } else {
                RecoveryCodeError::NoBackupForCode
            };
            self.fail(error);
            return;
        }
        if !group.is_online() {
            return;
        }
        let Some(restore) = self.restore.as_ref() else {
            return;
        };
        if !self.group_asked {
            let Some(keyring) = group.keyring() else {
                return;
            };
            match restore.group_plan(keyring) {
                Ok(plan) => {
                    self.group_asked = true;
                    // A member whose entry never reached the list (an earlier restore was cut
                    // off) gets it now, with its kind: nothing else would write it.
                    if matches!(plan, Some(DeviceAction::Add { .. }))
                        || !group.lists_device(&self.device.member)
                    {
                        group.add_browser(self.device, &self.label);
                    }
                }
                Err(error) => self.fail(error),
            }
            return;
        }
        if !group.has_member(&self.device.member) {
            return;
        }
        if !self.marked {
            let recovery = restore.recovery_identity().identity().member;
            group.mark_recovery_used(recovery, self.device.member, now.unix_seconds());
            self.marked = true;
        }
        if group.settled() {
            self.begin_rooms();
        }
    }
}

#[path = "recovery_restore_rooms.rs"]
mod rooms;

#[cfg(test)]
#[path = "recovery_restore_glue_tests.rs"]
mod tests;
