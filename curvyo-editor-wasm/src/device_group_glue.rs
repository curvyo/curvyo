//! The maker's device group as the page drives it (ADR 0040 decisions 1, 5 to 8,
//! `specs/0096-own-devices-sync` criteria 3, 6, 9, 13, 22 to 28): the group room's session, its
//! devices list, who is online, and the files and keys the host keeps.
//!
//! The page owns the socket (the same transport port as a room session), the clock and the
//! entropy. Changes of the devices list go out as updates; the room's snapshot is the list's.

use std::collections::{BTreeMap, VecDeque};

use curvyo_crypto_core::keyring::{Keyring, Role, decode_log, encode_log};
use curvyo_crypto_core::{EpochKey, Identity, IdentityKeys, MemberId};
use curvyo_document_core::{DevicesList, DocumentVersion, LibraryKind, LibraryList};
use curvyo_sync_core::{
    ClientSession, ConnectionId, DeviceAction, Millis, RecordKind, RoomId, SessionConfig,
    SessionError, SessionStart, SnapshotAssembler, Target, reconcile,
};

use crate::cloud_access::CloudAccess;
use crate::session::{OwnState, SyncSeeds, TransportAction};

use self::fonts::FontSync;
pub use self::fonts::{FontArrival, FontChange, FontInput};

/// How often a freshly paired device retries its first connection when the relay has not yet
/// stored the opener's `AddMember` (the welcome travels on another socket).
const JOIN_RETRIES: u8 = 5;
/// The wait between two such retries (ms).
const JOIN_RETRY_MS: u64 = 1_000;

/// The files of the group the host writes to `devices/`.
pub struct GroupFiles {
    /// `keyring.log`.
    pub keyring_log: Vec<u8>,
    /// `devices.loro`.
    pub list: Vec<u8>,
    /// `library.loro` (ADR 0062 decision 1), written before the group's files.
    pub library: Vec<u8>,
    /// The relay sequence the list holds.
    pub server_seq: u64,
    /// The list's version the room acknowledged last.
    pub synced_version: String,
}

/// One library entry that changed in the group room's library stream and waits for the page's
/// session to apply it (`specs/0116-library-sync`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryArrival {
    /// Which library the item belongs to.
    pub kind: LibraryKind,
    /// The record id.
    pub id: String,
    /// What changed.
    pub change: ArrivalChange,
}

/// What changed in one library entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArrivalChange {
    /// The entry is new, or its text changed: `sync` and the record text after the change.
    Arrived {
        /// Whether the item's sync is on.
        sync: bool,
        /// The record text, absent in a marker.
        text: Option<String>,
        /// The text the entry held before, `None` for a new entry or a marker: a local record
        /// that still equals it was not edited here, so the arrival supersedes it without a
        /// conflict.
        previous: Option<String>,
    },
    /// A synced item was switched off elsewhere: every device keeps its local copy.
    SwitchedOff,
    /// The entry went: a synced item was deleted elsewhere. `previous` is the text it held before
    /// (a palette is removed here only when it was not edited here since, ADR 09q8 decision 5).
    Removed {
        /// The entry's last text.
        previous: Option<String>,
    },
}

/// The device group of this device.
// Independent facts of one group (online, removed, files and keys changed); one enum would merge
// unrelated states.
#[allow(clippy::struct_excessive_bools)]
pub struct DeviceGroupGlue {
    client: ClientSession,
    server: String,
    room: RoomId,
    /// How the group session was started, kept for a retry of a fresh join; wiped on drop.
    seeds: SyncSeeds,
    peer: u64,
    list: DevicesList,
    exported: DocumentVersion,
    synced: DocumentVersion,
    pushed: BTreeMap<u64, DocumentVersion>,
    library: LibraryList,
    library_exported: DocumentVersion,
    library_synced: DocumentVersion,
    library_pushed: BTreeMap<u64, DocumentVersion>,
    /// The first sync was confirmed (here or in an earlier run, the page tells): an item
    /// without an entry is a new one and starts on. Before it, an item that never synced stays
    /// local until its toggle is pressed (audit 2026-11-19, criterion 4).
    library_new_items: bool,
    /// A switch-off or delete was pushed: the room's snapshot follows its ack, so the server's
    /// record history no longer holds the item's text (criteria 23 and 27).
    snapshot_after_ack: bool,
    /// Library entries that changed and wait for the page's session to apply them.
    library_arrivals: VecDeque<LibraryArrival>,
    /// The entries the list held when the group resumed, for the session to apply once where
    /// it has no record (`specs/0159` `adrs.md` L4: an older build skipped them).
    library_held: Vec<LibraryArrival>,
    /// The font entries' blobs and arrivals (`specs/0116-library-sync` slice 2).
    fonts: FontSync,
    /// The framed room snapshot being assembled, with the sequence of its first part.
    assembling: Option<(u64, SnapshotAssembler)>,
    /// The snapshot given up half way (an entry over its limit or the budget): its other parts
    /// are ignored.
    skipped_snapshot: Option<u64>,
    actions: VecDeque<TransportAction>,
    online: bool,
    /// The group was online since the page started: its keyring is this session's (the keys step
    /// reads it offline too, c1 fix round 11, UX pass 9 N44).
    admitted: bool,
    removed: bool,
    /// The cloud deleted this group's room (an account deletion): terminal, nothing is dialled.
    deleted: bool,
    /// Join retries left, and when the next one is due.
    retries: Option<(u8, Option<Millis>)>,
    /// A restore's session as the recovery identity: it writes only the `Add` of the restored
    /// device and the code's `used` fields, never a group key renewal (architect review b4a S1).
    restoring: bool,
    peers: BTreeMap<ConnectionId, MemberId>,
    last_seen: BTreeMap<MemberId, u64>,
    /// The group members at the last keyring change, for the added, removed and left notices.
    devices_seen: Vec<MemberId>,
    /// Every recovery code member this session has seen listed: never a device notice (UX
    /// review b4a Minor 8), also once its list entry is gone.
    codes_seen: Vec<MemberId>,
    /// Members added to the keyring whose devices-list entry has not arrived: told as added only
    /// once the entry shows they are no recovery code (UX review b4a pass 2, m1).
    pending_added: Vec<MemberId>,
    /// This device knew the group before it started (a resume) or has been online once: only then
    /// is a member that appears news. A restore or a pairing learns the group entry by entry, and
    /// what it finds there is no "added" notice (UX review b4a pass 3, m1).
    learned: bool,
    /// Devices to add once the session is online: identity and name.
    pending_adds: Vec<(Identity, String)>,
    /// Added devices that are browsers: their entry is marked with the name (a restore adds only
    /// browsers).
    browser_adds: Vec<MemberId>,
    /// The records of removed recovery codes still to delete, with their write keys.
    recovery_deletes: Vec<curvyo_crypto_core::BackupWriteKey>,
    /// Paired devices the group refused to add: the opener's pairing ends instead of waiting.
    refused_adds: Vec<MemberId>,
    /// This device's name, written to the list once it can be.
    own_label: Option<String>,
    /// This device is the app in a browser: its list entry is marked so once it can be.
    own_browser: bool,
    files_changed: bool,
    keys_changed: bool,
    /// A list update of a newer build was refused (ADR 0040 decision 11): reported once, and no
    /// snapshot is uploaded since this replica lacks that update.
    newer_list: bool,
    /// The same for a library update (ADR 0040 decision 11 for `library.loro`).
    newer_library: bool,
    notices: VecDeque<String>,
    /// What this connection knows of the cloud's login rule (`specs/yccg-cloud` b2).
    cloud: CloudAccess,
    /// The workspaces' summaries in the devices list and when they go out (`yccg-cloud` c1).
    summaries: summary::SummaryState,
    now: Millis,
    revision: u32,
}

impl DeviceGroupGlue {
    /// A new group with this device as its first admin (Pair on a device without a group): the
    /// session writes the genesis of `room` and connects.
    ///
    /// # Errors
    /// `Crypto` if the genesis cannot be made.
    pub fn create(
        server: &str,
        room: [u8; 16],
        label: &str,
        seeds: &SyncSeeds,
        peer: u64,
        now: Millis,
    ) -> Result<Self, SessionError> {
        let mut glue = Self::start(server, room, SessionStart::Share, 0, seeds, peer, now)?;
        glue.own_label = Some(label.to_owned());
        Ok(glue)
    }

    /// This device after its pairing: a member of `room` by the opener's `AddMember`, without
    /// keys yet; they arrive with the keyring.
    ///
    /// # Errors
    /// `Crypto`.
    pub fn join(
        server: &str,
        room: [u8; 16],
        label: &str,
        seeds: &SyncSeeds,
        peer: u64,
        now: Millis,
    ) -> Result<Self, SessionError> {
        let start = SessionStart::Member {
            keyring: Vec::new(),
            epoch_keys: Vec::new(),
        };
        let mut glue = Self::start(server, room, start, 0, seeds, peer, now)?;
        glue.own_label = Some(label.to_owned());
        glue.retries = Some((JOIN_RETRIES, None));
        Ok(glue)
    }

    /// The session of a restore as the recovery identity: as [`join`](Self::join), but it never
    /// renews the group key; another device of the group does that.
    ///
    /// # Errors
    /// `Crypto`.
    pub fn join_for_restore(
        server: &str,
        room: [u8; 16],
        label: &str,
        seeds: &SyncSeeds,
        peer: u64,
        now: Millis,
    ) -> Result<Self, SessionError> {
        let mut glue = Self::join(server, room, label, seeds, peer, now)?;
        glue.restoring = true;
        Ok(glue)
    }

    /// The group as this device saved it (`devices/` and the credential store).
    ///
    /// # Errors
    /// `Crypto` for a damaged keyring; `Ended` for a damaged list or library.
    #[allow(clippy::too_many_arguments)] // The saved files, the keys and the seeds.
    pub fn resume(
        server: &str,
        room: [u8; 16],
        keyring_log: &[u8],
        list: &[u8],
        library: &[u8],
        server_seq: u64,
        epoch_keys: Vec<(u32, [u8; 32])>,
        seeds: &SyncSeeds,
        peer: u64,
        now: Millis,
    ) -> Result<Self, SessionError> {
        let keyring = decode_log(keyring_log)?;
        let epoch_keys = epoch_keys
            .into_iter()
            .map(|(n, k)| (n, EpochKey::from_bytes(k)))
            .collect();
        let start = SessionStart::Member {
            keyring,
            epoch_keys,
        };
        let mut glue = Self::start(server, room, start, server_seq, seeds, peer, now)?;
        glue.learned = true;
        glue.list = DevicesList::from_snapshot(peer, list).map_err(|_| SessionError::Ended)?;
        // Nothing is known to be in the room until the stored acknowledged version is handed
        // back (`set_acknowledged`): a change written to `devices.loro` whose push was held or
        // unanswered at the stop goes out again, never skipped (c1 UX pass 6, N26).
        glue.exported = DocumentVersion::never();
        glue.synced = DocumentVersion::never();
        if library.is_empty() {
            glue.library = LibraryList::new(peer);
        } else {
            glue.library =
                LibraryList::from_snapshot(peer, library).map_err(|_| SessionError::Ended)?;
        }
        glue.library_exported = glue.library.version();
        glue.library_synced = glue.library_exported.clone();
        glue.library_held = glue.held_entries();
        glue.keys_changed = false;
        // What this device knew when it stopped is what it saved: a member that is new against it
        // is news once the group is back, also the first one (b4a UX fourth pass, M7).
        glue.note_codes();
        glue.devices_seen = glue.device_ids();
        Ok(glue)
    }

    /// The list version the room acknowledged, as the group's files stored it (`group.json`
    /// `synced_version`), handed back right after [`resume`](Self::resume): the list's changes
    /// past it go out once the group is online. An empty or unreadable text keeps "nothing
    /// acknowledged", so the whole list goes out once (the room's replicas ignore what they hold).
    pub fn set_acknowledged(&mut self, synced_version: &str) {
        if let Some(version) = DocumentVersion::from_text(synced_version) {
            self.exported = version.clone();
            self.synced = version;
        }
    }

    fn start(
        server: &str,
        room: [u8; 16],
        start: SessionStart,
        since_seq: u64,
        seeds: &SyncSeeds,
        peer: u64,
        now: Millis,
    ) -> Result<Self, SessionError> {
        let saved = seeds.clone();
        let mut client = new_client(room, start, since_seq, &saved, peer, now)?;
        client.use_workspace_snapshots();
        // The group room names itself: a device of a linked group acts for its account (Frage
        // n3zg: A), also before it holds a ticket.
        client.name_device_group(RoomId(room));
        let list = DevicesList::new(peer);
        let library = LibraryList::new(peer);
        let mut glue = Self {
            client,
            server: server.to_owned(),
            room: RoomId(room),
            seeds: saved,
            peer,
            // A fresh list's own first change (its `format_version`) goes out with the first
            // push: a replica that never saw it could not apply anything this one writes.
            exported: DocumentVersion::never(),
            synced: DocumentVersion::never(),
            list,
            library,
            library_exported: DocumentVersion::never(),
            library_synced: DocumentVersion::never(),
            library_pushed: BTreeMap::new(),
            library_new_items: false,
            snapshot_after_ack: false,
            library_arrivals: VecDeque::new(),
            library_held: Vec::new(),
            fonts: FontSync::default(),
            assembling: None,
            skipped_snapshot: None,
            pushed: BTreeMap::new(),
            actions: VecDeque::new(),
            online: false,
            admitted: false,
            removed: false,
            deleted: false,
            retries: None,
            restoring: false,
            peers: BTreeMap::new(),
            last_seen: BTreeMap::new(),
            devices_seen: Vec::new(),
            codes_seen: Vec::new(),
            pending_added: Vec::new(),
            learned: false,
            pending_adds: Vec::new(),
            browser_adds: Vec::new(),
            recovery_deletes: Vec::new(),
            refused_adds: Vec::new(),
            own_label: None,
            own_browser: false,
            files_changed: true,
            keys_changed: true,
            newer_list: false,
            newer_library: false,
            notices: VecDeque::new(),
            cloud: CloudAccess::default(),
            summaries: summary::SummaryState::default(),
            now,
            revision: 1,
        };
        glue.note_codes();
        glue.pump();
        Ok(glue)
    }

    /// Moves the group to `server` (the maker's "Change address..." after the same-cloud check)
    /// and connects there at once. `false` for an address that may not be dialled.
    pub fn set_server(&mut self, server: &str, now: Millis) -> bool {
        let Some(server) = curvyo_sync_core::normalize_server_address(server)
            .filter(|server| curvyo_sync_core::check_encrypted(server).is_ok())
        else {
            return false;
        };
        self.server = server;
        self.now = now;
        // A plain address never opened a socket, so the client still waits for one: end that
        // attempt and start the next at once.
        self.client.disconnected(now);
        self.client.network_back(now);
        self.pump();
        true
    }

    /// The relay address the group lives on: the only relay that is told the group's room.
    #[must_use]
    pub fn server(&self) -> &str {
        &self.server
    }

    /// The group room.
    #[must_use]
    pub fn room(&self) -> [u8; 16] {
        self.room.0
    }

    /// This device's member id.
    #[must_use]
    pub fn me(&self) -> MemberId {
        self.client.me()
    }

    /// The replayed group keyring, once known.
    #[must_use]
    pub fn keyring(&self) -> Option<&Keyring> {
        self.client.keyring()
    }

    /// The devices list.
    #[must_use]
    pub fn list(&self) -> &DevicesList {
        &self.list
    }

    /// Whether this device was removed from the group (criterion 24) or left it.
    #[must_use]
    pub fn removed(&self) -> bool {
        self.removed
    }

    /// Whether the cloud deleted the group's room (the account was deleted): the session has
    /// ended for good, nothing is dialled again and the local files stay.
    #[must_use]
    pub fn deleted(&self) -> bool {
        self.deleted
    }

    /// Whether the group session is connected and holds the current key.
    #[must_use]
    pub fn is_online(&self) -> bool {
        self.online
    }

    /// Bumped whenever the view changes.
    #[must_use]
    pub fn revision(&self) -> u32 {
        self.revision
    }

    /// The next transport action.
    pub fn next_action(&mut self) -> Option<TransportAction> {
        self.actions.pop_front()
    }

    /// What the next connection presents to the cloud (ux-notes 15.0): who this device is to it
    /// and a login `ticket` for `account` with what to link as. The group names its own room
    /// itself. Called by the transport before the socket opens.
    pub fn prepare(
        &mut self,
        who: curvyo_ui_core::cloud_access_text::Who,
        ticket: Option<([u8; 16], [u8; 32])>,
        link: Option<curvyo_sync_core::LinkKind>,
    ) {
        let room = self.room;
        self.cloud
            .prepare(&mut self.client, Some(room), who, ticket, link);
        self.bump();
    }

    /// Links the group room to the account of this connection's ticket ("Link to my account").
    /// The answer is `link_outcome` once the relay has sent it.
    ///
    /// # Errors
    /// `NotAdmin` or `NotAMember` as [`ClientSession::link_to_account`]; `Ended` after a refusal.
    pub fn link_to_account(&mut self) -> Result<(), SessionError> {
        self.client
            .link_to_account(curvyo_sync_core::LinkKind::Group)?;
        self.pump();
        Ok(())
    }

    /// The relay's answer to the last `Link` of this group, taken: `done`, `linked-room`,
    /// `linked-account`, `store`, or empty when none came.
    pub fn take_link_outcome(&mut self) -> &'static str {
        self.cloud.take_link_outcome()
    }

    /// What the cloud refused this group connection, if it did (`login-required`,
    /// `account-disabled`, `needs-newer`); empty otherwise.
    #[must_use]
    pub fn access_kind(&self) -> &'static str {
        self.cloud
            .access()
            .map_or("", curvyo_ui_core::cloud_access_text::Access::name)
    }

    /// The socket opened.
    pub fn connected(&mut self, now: Millis) {
        self.now = now;
        self.client.connected(now);
        self.pump();
    }

    /// The socket closed or could not open.
    pub fn disconnected(&mut self, now: Millis) {
        self.now = now;
        self.client.disconnected(now);
        self.pump();
    }

    /// One message arrived.
    pub fn received(&mut self, bytes: &[u8], now: Millis) {
        self.now = now;
        self.client.received(bytes, now);
        self.pump();
    }

    /// The platform reports the network is back.
    pub fn network_back(&mut self, now: Millis) {
        self.now = now;
        self.client.network_back(now);
        self.pump();
    }

    /// Time passed: list changes go out, a fresh join retries, a stale group key is renewed.
    pub fn tick(&mut self, now: Millis) {
        self.now = now;
        if let Some((left, Some(at))) = self.retries
            && now >= at
        {
            self.retry(left, now);
        }
        self.client.tick(now);
        self.summaries_tick(now);
        self.export_list();
        self.export_library();
        self.font_tick();
        self.reconcile_group();
        self.pump();
    }

    /// Adds a paired device to the group (the opener's Pair): `AddMember` with every group key
    /// and its name in the list, as soon as the session is online.
    pub fn add_device(&mut self, identity: Identity, label: &str) {
        self.pending_adds.push((identity, label.to_owned()));
        self.write_pending();
        self.pump();
    }

    /// As [`add_device`](Self::add_device) for a browser (a restore's): its entry carries the
    /// browser mark with the name, so every device draws it as one before its own session has
    /// written anything.
    pub fn add_browser(&mut self, identity: Identity, label: &str) {
        if !self.browser_adds.contains(&identity.member) {
            self.browser_adds.push(identity.member);
        }
        self.add_device(identity, label);
    }

    /// Whether the devices list holds an entry for `member`.
    #[must_use]
    pub fn lists_device(&self, member: &MemberId) -> bool {
        self.list.device(&member.0).is_some()
    }

    /// Whether `member` is a member of the group by this device's keyring, and the `AddMember`
    /// left this device (then the opener sends its welcome).
    #[must_use]
    pub fn has_member(&self, member: &MemberId) -> bool {
        self.pending_adds.iter().all(|(i, _)| i.member != *member)
            && self
                .client
                .keyring()
                .is_some_and(|k| k.role(member).is_some())
    }

    /// Whether the group refused to add the paired device `member` (the opener's pairing ends
    /// with "Could not add").
    #[must_use]
    pub fn add_refused(&self, member: &MemberId) -> bool {
        self.refused_adds.contains(member)
    }

    /// This device is a browser: its row shows as one on every device (ADR 0040 decision 1).
    pub fn set_browser(&mut self) {
        self.own_browser = true;
        self.write_own_label();
        self.pump();
    }

    /// Renames this device (criterion 16); the other devices see it with the next update.
    pub fn set_own_label(&mut self, label: &str) {
        self.own_label = Some(label.trim().to_owned());
        self.write_own_label();
        self.pump();
    }

    /// Writes the switch of workspace `id` named `name` (ADR 0040 decision 6). Call it for `on`
    /// after the workspace's devices were admitted, for off before they are removed.
    pub fn switch_workspace(&mut self, id: [u8; 16], name: &str, on: bool) {
        if self.list.switch_workspace(id, name, on).is_ok() {
            self.files_changed = true;
            self.bump();
        }
        self.export_list();
        self.pump();
    }

    /// Marks workspace `id` named `name` as left by the maker (`specs/0097` criterion 16, ADR
    /// 0041 decision 3): switched off with `left`. The leaving device runs the leave once
    /// [`list_acked`](Self::list_acked) says the relay stored the mark.
    pub fn leave_workspace(&mut self, id: [u8; 16], name: &str) {
        if self.list.leave_workspace(id, name).is_ok() {
            self.files_changed = true;
            self.bump();
        }
        self.export_list();
        self.pump();
    }

    /// Whether every change of the devices list went out and the relay acknowledged it.
    #[must_use]
    pub fn list_acked(&self) -> bool {
        self.pushed.is_empty() && self.exported == self.list.version()
    }

    /// The group room's own sync state while a devices-list change waits (`None` when none
    /// does): offline, any change not acknowledged; online, a push without its answer or a
    /// change not sent, except a summary the 15 s window holds on purpose **(Proposal)**. The
    /// list counts as one document.
    fn list_state(&self) -> Option<OwnState> {
        if self.removed || self.deleted || self.list_acked() {
            return None;
        }
        if !self.online {
            return Some(OwnState::Offline { waiting: 1 });
        }
        let version = self.list.version();
        let unsent = version != self.exported && !self.summaries_held(&version);
        (unsent || !self.pushed.is_empty()).then_some(OwnState::Syncing { done: 0, total: 1 })
    }

    /// Removes another device from the group with a key rotation (criterion 23). Its name
    /// stays in the list, so every device can still say who was removed; rows come from the
    /// keyring.
    ///
    /// # Errors
    /// `Offline` (nothing written), `NotAdmin`, `NotAMember`.
    pub fn remove_device(&mut self, member: MemberId) -> Result<(), SessionError> {
        self.client.remove_members(&[member])?;
        self.files_changed = true;
        self.pump();
        Ok(())
    }

    /// This device leaves the group (criterion 27): its own `RemoveMember`, then the session
    /// ends; the host forgets `devices/` and the group's keys. The group's last admin device
    /// writes nothing and the group ends here (customer 2026-11-09, reversing `specs/0097`
    /// criterion 14), also while offline.
    ///
    /// # Errors
    /// `Offline` (nothing written), `NotAMember`.
    pub fn leave(&mut self) -> Result<(), SessionError> {
        if !self.is_last_device() {
            self.client.leave()?;
            self.pump();
        }
        self.removed = true;
        self.actions.push_back(TransportAction::Close);
        self.bump();
        Ok(())
    }

    /// Whether no other admin device would remain once this one left (with DEV-ROLE A: it is
    /// the group's only device).
    #[must_use]
    pub fn is_last_device(&self) -> bool {
        // Recovery codes are admins but not devices (ADR zway decision 4).
        let codes = self.recovery_listed();
        let me = self.client.me();
        self.client.keyring().is_none_or(|keyring| {
            !keyring
                .participants()
                .iter()
                .any(|p| p.identity.member != me && !codes.contains(&p.identity.member))
        })
    }

    /// The files to write when they changed since the last call.
    pub fn take_files(&mut self) -> Option<GroupFiles> {
        self.take_files_when(false)
    }

    /// The files as [`Self::take_files`], also when only the host's part of `group.json` (the
    /// synced workspaces' folders) changed.
    pub fn take_files_when(&mut self, host_changed: bool) -> Option<GroupFiles> {
        if host_changed {
            self.files_changed = true;
        }
        if !std::mem::take(&mut self.files_changed) || self.removed {
            return None;
        }
        Some(GroupFiles {
            keyring_log: encode_log(&self.client.keyring_entries()).ok()?,
            list: self.list.snapshot().ok()?,
            library: self.library.snapshot().ok()?,
            server_seq: self.client.cursor(),
            synced_version: self.synced.to_text(),
        })
    }

    /// The group's epoch keys when they changed since the last call.
    pub fn take_key_update(&mut self) -> Option<Vec<(u32, [u8; 32])>> {
        if !std::mem::take(&mut self.keys_changed) {
            return None;
        }
        let keys: Vec<(u32, [u8; 32])> = self
            .client
            .epoch_keys()
            .into_iter()
            .map(|(n, k)| (n, *k.as_bytes()))
            .collect();
        (!keys.is_empty()).then_some(keys)
    }

    /// The next notice to show (a device was added, removed or left), once.
    pub fn take_notice(&mut self) -> Option<String> {
        self.notices.pop_front()
    }

    fn bump(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }

    fn retry(&mut self, left: u8, now: Millis) {
        let start = SessionStart::Member {
            keyring: Vec::new(),
            epoch_keys: Vec::new(),
        };
        // The session that is replaced never held a key, so it sealed nothing under its seeds.
        if let Ok(mut client) = new_client(self.room.0, start, 0, &self.seeds, self.peer, now) {
            client.name_device_group(self.room);
            self.client = client;
            self.retries = Some((left.saturating_sub(1), None));
        }
    }

    fn write_pending(&mut self) {
        if !self.online {
            return;
        }
        let adds = std::mem::take(&mut self.pending_adds);
        for (identity, label) in adds {
            match self.admit(identity) {
                Ok(()) => {
                    self.refused_adds.retain(|m| *m != identity.member);
                    let _ = self.list.set_label(identity.member.0, &label);
                    if self.browser_adds.contains(&identity.member) {
                        let _ = self.list.mark_browser(identity.member.0);
                    }
                    self.files_changed = true;
                }
                Err(SessionError::Offline) => self.pending_adds.push((identity, label)),
                Err(_) => self.refused_adds.push(identity.member),
            }
        }
        self.export_list();
    }

    /// Makes the paired device `identity` an admin of the group: a new one by `AddMember`; one
    /// that was removed or left and is paired again (ADR 0040: "removed from another device,
    /// paired again") by the add back of ADR 0041 decision 5 with every key, then `SetRole`
    /// admin as every group device (DEV-ROLE A). `AddMember` alone refuses a removed identity.
    fn admit(&mut self, identity: Identity) -> Result<(), SessionError> {
        let keyring = self.client.keyring().ok_or(SessionError::NotAMember)?;
        if keyring.role(&identity.member).is_some() {
            return Ok(());
        }
        if keyring.was_removed(&identity.member) {
            self.client.add_back(identity.member)?;
            return self.client.set_role(identity.member, Role::Admin);
        }
        self.client.add_member(identity, Role::Admin)
    }

    /// Writes this device's name and browser mark once it can. A device another one added
    /// waits until the list holds the entry the adder wrote: the entry is one register (last
    /// writer wins), and a write made before seeing the adder's would lose to it.
    fn write_own_label(&mut self) {
        if !self.online {
            return;
        }
        let me = self.me().0;
        let alone = self
            .client
            .keyring()
            .is_some_and(|keyring| keyring.participants().len() <= 1);
        if self.list.device(&me).is_none() && !alone {
            return;
        }
        if let Some(label) = self.own_label.take()
            && self.list.label(&me).as_deref() != Some(label.as_str())
        {
            let _ = self.list.set_label(me, &label);
            self.files_changed = true;
            self.bump();
        }
        if self.own_browser && self.list.device(&me).is_some_and(|d| !d.browser) {
            let _ = self.list.mark_browser(me);
            self.files_changed = true;
            self.bump();
        }
        self.export_list();
    }

    /// Pushes the list's changes since the last push.
    fn export_list(&mut self) {
        let version = self.list.version();
        if version == self.exported || !self.online || self.summaries_held(&version) {
            return;
        }
        let Ok(bytes) = self.list.export_updates(&self.exported) else {
            return;
        };
        if let Ok(id) = self.client.push(RecordKind::Update, bytes) {
            self.pushed.insert(id, version.clone());
            self.exported = version;
            self.summaries_exported(self.now);
        }
    }

    /// Renews the group key after a device left by itself (criterion 27); never in a restore.
    fn reconcile_group(&mut self) {
        if !self.online || self.restoring {
            return;
        }
        let Some(group) = self.client.keyring() else {
            return;
        };
        let rotate = reconcile(group, &[], self.client.me()).iter().any(|plan| {
            plan.target == Target::Group
                && !plan.needs_admin
                && plan.actions.contains(&DeviceAction::Rotate)
        });
        if rotate {
            let _ = self.client.rotate();
        }
    }

    fn device_ids(&self) -> Vec<MemberId> {
        self.client.keyring().map_or_else(Vec::new, |k| {
            k.participants().iter().map(|p| p.identity.member).collect()
        })
    }

    fn label_of(&self, member: &MemberId) -> String {
        self.list
            .label(&member.0)
            .unwrap_or_else(|| "A device".to_owned())
    }
}

fn new_client(
    room: [u8; 16],
    start: SessionStart,
    since_seq: u64,
    seeds: &SyncSeeds,
    peer: u64,
    now: Millis,
) -> Result<ClientSession, SessionError> {
    ClientSession::new(
        SessionConfig {
            room: RoomId(room),
            identity: IdentityKeys::from_entropy(&seeds.identity),
            peer_id: peer,
            nonce_seed: seeds.nonce,
            entropy_seed: seeds.entropy,
            since_seq,
            start,
        },
        now,
    )
}

#[path = "device_group_deletion.rs"]
mod deletion;
#[path = "device_group_events.rs"]
mod events;
#[path = "device_group_font_changes.rs"]
mod font_changes;
#[path = "device_group_font_receive.rs"]
mod font_receive;
#[path = "device_group_fonts.rs"]
mod fonts;
#[path = "device_group_library.rs"]
mod library;
#[path = "device_group_machines.rs"]
mod machines;
#[path = "device_group_recent.rs"]
mod recent;
#[path = "device_group_recovery.rs"]
mod recovery;
#[path = "device_group_summary.rs"]
mod summary;
#[path = "device_group_view.rs"]
mod view;

#[cfg(test)]
#[path = "device_group_glue_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "device_group_resume_tests.rs"]
mod resume_tests;

#[cfg(test)]
#[path = "device_group_cloud_tests.rs"]
mod cloud_tests;

#[cfg(test)]
#[path = "device_group_summary_tests.rs"]
mod summary_tests;

#[cfg(test)]
#[path = "device_group_recent_tests.rs"]
mod recent_tests;

#[cfg(test)]
#[path = "device_group_machines_tests.rs"]
mod machines_tests;

#[cfg(test)]
#[path = "device_group_library_tests.rs"]
mod library_tests;

#[cfg(test)]
#[path = "device_group_fonts_tests.rs"]
mod font_tests;

#[cfg(test)]
#[path = "device_group_font_review_tests.rs"]
mod font_review_tests;

#[cfg(test)]
#[path = "device_group_font_rereview_tests.rs"]
mod font_rereview_tests;

#[cfg(test)]
#[path = "device_group_font_snapshot_tests.rs"]
mod font_snapshot_tests;

#[cfg(test)]
#[path = "device_group_font_wait_tests.rs"]
mod font_wait_tests;
