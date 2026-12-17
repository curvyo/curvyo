//! A whole restore through the glue (criterion 31): a group with a recovery code and one synced
//! workspace, an in-memory relay and its backups, and a fresh browser with the typed code.

use curvyo_crypto_core::keyring::Role;
use curvyo_crypto_core::{DocumentId, IdentityKeys, RecoveryCode};
use curvyo_document_core::RecoveryCodeEntry;
use curvyo_sync_core::{
    BackupExchange, BackupOutcome, Backups, ClientOutput, ClientSession, ConnectionId, MemoryStore,
    Millis, Relay, RelayOutput, RoomId, SessionConfig, SessionStart, StoreOp,
};

use super::*;
use crate::device_group_glue::DeviceGroupGlue;

const SERVER: &str = "wss://cloud.lan";
const GROUP: [u8; 16] = [0x6e; 16];
const WS: [u8; 16] = [0x77; 16];

fn seeds(n: u8) -> SyncSeeds {
    SyncSeeds {
        identity: [n; 64],
        nonce: [n.wrapping_add(100); 32],
        entropy: [n.wrapping_add(200); 32],
    }
}

fn code() -> RecoveryCode {
    RecoveryCode::from_entropy([0x24; 16])
}

/// A's group glue and workspace session, the relay, the backups and the restore.
struct Rig {
    relay: Relay,
    store: MemoryStore,
    backups: Backups,
    stored:
        std::collections::BTreeMap<curvyo_crypto_core::BackupId, curvyo_sync_core::StoredBackup>,
    a: DeviceGroupGlue,
    a_conn: Option<ConnectionId>,
    ws: ClientSession,
    ws_conn: Option<ConnectionId>,
    /// A's sessions of further synced workspaces, each with its connection (`act` number 10 + i).
    more: Vec<(ClientSession, Option<ConnectionId>)>,
    restore: Option<RecoveryRestoreGlue>,
    r_conn: Option<ConnectionId>,
    /// The browser after the restore: its own group session and a workspace session.
    b: Option<DeviceGroupGlue>,
    b_conn: Option<ConnectionId>,
    b_ws: Option<ClientSession>,
    b_ws_conn: Option<ConnectionId>,
    /// A (and its workspace session) is offline: neither ticks nor connects.
    a_off: bool,
    now: u64,
    backup_calls: u64,
}

impl Rig {
    fn new() -> Self {
        let now = 1_800_000_000_000;
        let a = DeviceGroupGlue::create(SERVER, GROUP, "A", &seeds(1), 1, Millis(now)).unwrap();
        let s = seeds(1);
        let ws = ClientSession::new(
            SessionConfig {
                room: RoomId(WS),
                identity: IdentityKeys::from_entropy(&s.identity),
                peer_id: 2,
                nonce_seed: [3; 32],
                entropy_seed: [4; 32],
                since_seq: 0,
                start: SessionStart::Share,
            },
            Millis(now),
        )
        .unwrap();
        Self {
            relay: Relay::new(),
            store: MemoryStore::new(),
            backups: Backups::default(),
            stored: std::collections::BTreeMap::new(),
            a,
            a_conn: None,
            ws,
            ws_conn: None,
            more: Vec::new(),
            restore: None,
            r_conn: None,
            b: None,
            b_conn: None,
            b_ws: None,
            b_ws_conn: None,
            a_off: false,
            now,
            backup_calls: 0,
        }
    }

    fn backup(&mut self, mut exchange: BackupExchange) -> BackupOutcome {
        self.backup_calls += 1;
        let connection = ConnectionId(10_000 + self.backup_calls);
        let mut message = Some(exchange.first_frame());
        while let Some(bytes) = message.take() {
            let nonce = [u8::try_from(self.backup_calls % 251).unwrap(); 32];
            for output in self.backups.receive(connection, &bytes, nonce) {
                match output {
                    RelayOutput::Send { frame, .. } => {
                        message = exchange.receive(&frame.encode()).or(message);
                    }
                    RelayOutput::Store(StoreOp::Backup(backup)) => {
                        self.stored.insert(backup.id, backup);
                    }
                    RelayOutput::Store(StoreOp::DropBackup { id }) => {
                        self.stored.remove(&id);
                    }
                    _ => {}
                }
            }
        }
        exchange.closed();
        exchange.take_outcome().unwrap()
    }

    fn route(&mut self, out: Vec<RelayOutput>) {
        let out = self.store.settle(out);
        let now = Millis(self.now);
        for output in out {
            if let RelayOutput::Send { connection, frame } = output {
                let bytes = frame.encode();
                if Some(connection) == self.a_conn {
                    self.a.received(&bytes, now);
                } else if Some(connection) == self.ws_conn {
                    self.ws.received(&bytes, now);
                } else if let Some((session, _)) =
                    self.more.iter_mut().find(|(_, c)| *c == Some(connection))
                {
                    session.received(&bytes, now);
                } else if Some(connection) == self.r_conn
                    && let Some(restore) = self.restore.as_mut()
                {
                    restore.received(&bytes, now);
                } else if Some(connection) == self.b_conn
                    && let Some(b) = self.b.as_mut()
                {
                    b.received(&bytes, now);
                } else if Some(connection) == self.b_ws_conn
                    && let Some(b_ws) = self.b_ws.as_mut()
                {
                    b_ws.received(&bytes, now);
                }
            }
        }
    }

    fn step(&mut self) -> bool {
        let now = Millis(self.now);
        let mut moved = false;
        while let Some(action) = (!self.a_off).then(|| self.a.next_action()).flatten() {
            moved = true;
            self.act(0, action);
        }
        while let Some(action) = self.b.as_mut().and_then(DeviceGroupGlue::next_action) {
            moved = true;
            self.act(3, action);
        }
        loop {
            let out = self
                .b_ws
                .as_mut()
                .map(ClientSession::drain)
                .unwrap_or_default();
            if out.is_empty() {
                break;
            }
            moved = true;
            for output in out {
                match output {
                    ClientOutput::Connect => {
                        self.act(4, TransportAction::Connect(SERVER.to_owned()));
                    }
                    ClientOutput::Send(bytes) => self.act(4, TransportAction::Send(bytes)),
                    ClientOutput::Close => self.act(4, TransportAction::Close),
                    ClientOutput::Event(_) => {}
                }
            }
        }
        for i in 0..self.more.len() {
            while !self.a_off {
                let out = self.more[i].0.drain();
                if out.is_empty() {
                    break;
                }
                moved = true;
                let who = 10 + u8::try_from(i).unwrap();
                for output in out {
                    match output {
                        ClientOutput::Connect => {
                            self.act(who, TransportAction::Connect(SERVER.to_owned()));
                        }
                        ClientOutput::Send(bytes) => self.act(who, TransportAction::Send(bytes)),
                        ClientOutput::Close => self.act(who, TransportAction::Close),
                        ClientOutput::Event(_) => {}
                    }
                }
            }
        }
        while !self.a_off {
            let out = self.ws.drain();
            if out.is_empty() {
                break;
            }
            moved = true;
            for output in out {
                match output {
                    ClientOutput::Connect => {
                        self.act(1, TransportAction::Connect(SERVER.to_owned()));
                    }
                    ClientOutput::Send(bytes) => self.act(1, TransportAction::Send(bytes)),
                    ClientOutput::Close => self.act(1, TransportAction::Close),
                    ClientOutput::Event(_) => {}
                }
            }
        }
        while let Some(action) = self
            .restore
            .as_mut()
            .and_then(RecoveryRestoreGlue::next_action)
        {
            moved = true;
            self.act(2, action);
        }
        let _ = now;
        moved
    }

    fn act(&mut self, who: u8, action: TransportAction) {
        let now = Millis(self.now);
        match action {
            TransportAction::Connect(_) => {
                let connection = self.relay.connect();
                match who {
                    0 => {
                        self.a_conn = Some(connection);
                        self.a.connected(now);
                    }
                    1 => {
                        self.ws_conn = Some(connection);
                        self.ws.connected(now);
                    }
                    3 => {
                        self.b_conn = Some(connection);
                        if let Some(b) = self.b.as_mut() {
                            b.connected(now);
                        }
                    }
                    4 => {
                        self.b_ws_conn = Some(connection);
                        if let Some(b_ws) = self.b_ws.as_mut() {
                            b_ws.connected(now);
                        }
                    }
                    w if w >= 10 => {
                        let (session, slot) = &mut self.more[usize::from(w - 10)];
                        *slot = Some(connection);
                        session.connected(now);
                    }
                    _ => {
                        self.r_conn = Some(connection);
                        if let Some(r) = self.restore.as_mut() {
                            r.connected(now);
                        }
                    }
                }
            }
            TransportAction::Send(bytes) => {
                let connection = match who {
                    0 => self.a_conn,
                    1 => self.ws_conn,
                    3 => self.b_conn,
                    4 => self.b_ws_conn,
                    w if w >= 10 => self.more[usize::from(w - 10)].1,
                    _ => self.r_conn,
                };
                if let Some(connection) = connection {
                    let out = self.relay.receive(connection, &bytes, now, [9; 32]);
                    self.route(out);
                }
            }
            TransportAction::Close => {
                let slot = match who {
                    0 => &mut self.a_conn,
                    1 => &mut self.ws_conn,
                    3 => &mut self.b_conn,
                    4 => &mut self.b_ws_conn,
                    w if w >= 10 => &mut self.more[usize::from(w - 10)].1,
                    _ => &mut self.r_conn,
                };
                if let Some(connection) = slot.take() {
                    let out = self.relay.disconnect(connection);
                    self.route(out);
                }
            }
        }
    }

    fn run(&mut self, ms: u64) {
        let end = self.now + ms;
        while self.now < end {
            self.now += 50;
            let now = Millis(self.now);
            if !self.a_off {
                self.a.tick(now);
                self.ws.tick(now);
                for (session, _) in &mut self.more {
                    session.tick(now);
                }
            }
            if let Some(r) = self.restore.as_mut() {
                r.tick(now);
            }
            if let Some(b) = self.b.as_mut() {
                b.tick(now);
            }
            if let Some(b_ws) = self.b_ws.as_mut() {
                b_ws.tick(now);
            }
            while self.step() {}
        }
    }

    /// Makes the code on A: the record, the member and its entry, and the member in the workspace.
    fn make_code(&mut self) {
        let keys = code().keys();
        let record = keys
            .seal_record(DocumentId(GROUP), SERVER, &[0x24; 24])
            .unwrap();
        let put = BackupExchange::put_sealed(keys.backup().writer().clone(), record);
        assert_eq!(self.backup(put), BackupOutcome::Done);
        let writer = keys.backup().writer();
        let entry = RecoveryCodeEntry {
            made: Some(1_800_000_000),
            used: None,
            used_for: None,
            backup_id: Some(writer.id().0),
            backup_write: Some(*writer.entropy()),
        };
        self.a
            .admit_recovery(keys.identity().identity(), entry)
            .unwrap();
        self.run(1_000);
        let group = self.a.keyring().unwrap();
        self.ws
            .admit_device(group, keys.identity().identity(), Role::Admin)
            .unwrap();
        for (session, _) in &mut self.more {
            session
                .admit_device(group, keys.identity().identity(), Role::Admin)
                .unwrap();
        }
        self.run(1_000);
    }

    fn start_restore(&mut self, text: &str) -> BackupOutcome {
        let restore = RecoveryRestoreGlue::new(
            text,
            &[9; 64],
            "Firefox",
            SERVER,
            None,
            [5; 64],
            3,
            Millis(self.now),
        )
        .unwrap();
        self.read(restore)
    }

    /// Runs the record read of `restore` and keeps it as the restore in turn.
    fn read(&mut self, mut restore: RecoveryRestoreGlue) -> BackupOutcome {
        let first = restore.read_first_frame();
        let connection = ConnectionId(20_000);
        let mut message = Some(first);
        while let Some(bytes) = message.take() {
            for output in self.backups.receive(connection, &bytes, [7; 32]) {
                if let RelayOutput::Send { frame, .. } = output {
                    message = restore.read_receive(&frame.encode()).or(message);
                }
            }
        }
        restore.read_closed();
        restore.read_done();
        let failed = restore.error().cloned();
        self.restore = Some(restore);
        failed.map_or(BackupOutcome::Done, |_| BackupOutcome::Failed)
    }
}

#[test]
fn a_restore_adds_the_browser_to_the_group_and_the_workspace_and_drops_the_keys() {
    let mut rig = Rig::new();
    rig.run(1_000);
    rig.a.switch_workspace(WS, "ws", true);
    rig.run(1_000);
    rig.make_code();
    assert_eq!(rig.a.recovery_members().len(), 1);
    // Not a device: not a row, not counted.
    let view: serde_json::Value = serde_json::from_str(&rig.a.view_json(0, &[])).unwrap();
    assert_eq!(view["rows"].as_array().unwrap().len(), 1);
    assert_eq!(view["recovery"].as_array().unwrap().len(), 1);
    assert_eq!(view["recovery"][0]["line"], "Made 15 Jan 2027");
    assert!(rig.a.is_last_device());

    rig.start_restore("7a9a9-a9a9a-9a9a9-a9a9a-9a9a9a");
    let fresh_start = rig.restore.as_ref().unwrap().error().cloned();
    assert!(
        fresh_start.is_some(),
        "a code that is not this one does not work"
    );

    let text = code().grouped().to_string();
    rig.start_restore(&text);
    assert_eq!(rig.restore.as_ref().unwrap().stage(), Stage::Group);
    rig.run(10_000);
    let restore = rig.restore.as_ref().unwrap();
    assert_eq!(restore.stage(), Stage::Done, "{:?}", restore.error());
    assert_eq!(restore.waiting(), 0);
    let device = IdentityKeys::from_entropy(&[9; 64]).identity().member;
    let group = rig.a.keyring().unwrap();
    assert_eq!(group.role(&device), Some(Role::Admin));
    let view: serde_json::Value = serde_json::from_str(&rig.a.view_json(0, &[])).unwrap();
    assert_eq!(view["rows"].as_array().unwrap().len(), 2);
    assert!(
        view["recovery"][0]["line"]
            .as_str()
            .unwrap()
            .starts_with("Used 15 Jan 2027 for Firefox"),
        "{}",
        view["recovery"][0]["line"]
    );
    // The workspace holds the browser too.
    let ws = rig.ws.keyring().unwrap();
    assert_eq!(ws.role(&device), Some(Role::Admin));
    // Finished: no recovery key is left to act with.
    assert!(!rig.restore.as_ref().unwrap().holds_keys());
    // Two sessions, the group's and the workspace's, each with its own number (R1).
    assert_eq!(rig.restore.as_ref().unwrap().sessions, 2);
}

#[test]
fn a_removed_code_restores_nothing_and_says_so_in_one_way() {
    let mut rig = Rig::new();
    rig.run(1_000);
    rig.make_code();
    let all = rig.a.recovery_members();
    rig.a.remove_recovery(&all, None).unwrap();
    rig.run(1_000);
    let writer = rig.a.take_record_delete().unwrap();
    assert_eq!(
        rig.backup(BackupExchange::delete_with(writer)),
        BackupOutcome::Done
    );
    assert_eq!(rig.a.recovery_members(), Vec::new());
    assert!(rig.a.take_record_delete().is_none());
    let text = code().grouped().to_string();
    rig.start_restore(&text);
    assert_eq!(
        rig.restore.as_ref().unwrap().error(),
        Some(&RecoveryCodeError::NoBackupForCode)
    );
    assert_eq!(rig.restore.as_ref().unwrap().stage(), Stage::Failed);
}

#[test]
fn a_new_code_replaces_the_old_one_and_the_old_one_stops_working() {
    let mut rig = Rig::new();
    rig.run(1_000);
    rig.make_code();
    let old = rig.a.recovery_members();
    // The new code (another 16 bytes): admitted first, then the old ones leave.
    let new = RecoveryCode::from_entropy([0x31; 16]).keys();
    let writer = new.backup().writer();
    let entry = RecoveryCodeEntry {
        made: Some(1_800_000_100),
        used: None,
        used_for: None,
        backup_id: Some(writer.id().0),
        backup_write: Some(*writer.entropy()),
    };
    rig.a
        .admit_recovery(new.identity().identity(), entry)
        .unwrap();
    rig.a
        .remove_recovery(&old, Some(new.identity().identity().member))
        .unwrap();
    rig.run(1_000);
    assert_eq!(
        rig.a.recovery_members(),
        vec![new.identity().identity().member]
    );
    let text = code().grouped().to_string();
    // The old record is deleted with its write key; the old code then has no backup.
    let w = rig.a.take_record_delete().unwrap();
    rig.backup(BackupExchange::delete_with(w));
    rig.start_restore(&text);
    assert_eq!(rig.restore.as_ref().unwrap().stage(), Stage::Failed);
}

#[test]
fn leaving_on_the_last_device_takes_the_code_out_first_and_queues_its_record() {
    let mut rig = Rig::new();
    rig.run(1_000);
    rig.make_code();
    assert!(rig.a.is_last_device(), "the code is no device");
    assert_eq!(rig.a.remove_recovery_before_leave().unwrap(), 1);
    rig.run(1_000);
    assert_eq!(rig.a.recovery_members(), Vec::new());
    let writer = rig
        .a
        .take_record_delete()
        .expect("its record is to be deleted");
    assert_eq!(
        rig.backup(BackupExchange::delete_with(writer)),
        BackupOutcome::Done
    );
    assert_eq!(rig.a.remove_recovery_before_leave().unwrap(), 0);
}

#[test]
fn entering_the_code_again_in_the_same_group_adds_only_where_missing() {
    let mut rig = Rig::new();
    rig.run(1_000);
    rig.a.switch_workspace(WS, "ws", true);
    rig.run(1_000);
    rig.make_code();
    // The browser was added to the group by an earlier, cut-off restore.
    let device = IdentityKeys::from_entropy(&[9; 64]).identity();
    rig.a.add_device(device, "Firefox");
    rig.run(1_000);
    let mut restore = RecoveryRestoreGlue::new(
        &code().grouped(),
        &[9; 64],
        "Firefox",
        SERVER,
        Some(DocumentId(GROUP)),
        [5; 64],
        3,
        Millis(rig.now),
    )
    .unwrap();
    let connection = ConnectionId(20_000);
    let mut message = Some(restore.read_first_frame());
    while let Some(bytes) = message.take() {
        for output in rig.backups.receive(connection, &bytes, [7; 32]) {
            if let RelayOutput::Send { frame, .. } = output {
                message = restore.read_receive(&frame.encode()).or(message);
            }
        }
    }
    restore.read_closed();
    restore.read_done();
    rig.restore = Some(restore);
    rig.run(10_000);
    assert_eq!(rig.restore.as_ref().unwrap().stage(), Stage::Done);
    assert_eq!(
        rig.ws.keyring().unwrap().role(&device.member),
        Some(Role::Admin)
    );
    // A code of this group only: another group's browser is refused.
    let other = RecoveryRestoreGlue::new(
        &code().grouped(),
        &[9; 64],
        "Firefox",
        SERVER,
        Some(DocumentId([1; 16])),
        [5; 64],
        3,
        Millis(rig.now),
    )
    .unwrap();
    let mut other = other;
    let mut message = Some(other.read_first_frame());
    while let Some(bytes) = message.take() {
        for output in rig.backups.receive(connection, &bytes, [7; 32]) {
            if let RelayOutput::Send { frame, .. } = output {
                message = other.read_receive(&frame.encode()).or(message);
            }
        }
    }
    other.read_closed();
    other.read_done();
    assert_eq!(other.error(), Some(&RecoveryCodeError::AlreadyPaired));
}

/// Architect review R1: every session a restore builds has seeds of its own, the same room in a
/// later pass too, so no wrap ephemeral can seal two epoch keys.
#[test]
fn every_session_of_a_restore_has_seeds_of_its_own() {
    let mut glue = RecoveryRestoreGlue::new(
        &code().grouped(),
        &[9; 64],
        "Firefox",
        SERVER,
        None,
        [5; 64],
        3,
        Millis(0),
    )
    .unwrap();
    let first = glue.seeds(&WS).unwrap();
    let second = glue.seeds(&WS).unwrap();
    assert_ne!(first.entropy, second.entropy, "two passes over one room");
    assert_ne!(first.nonce, second.nonce, "two passes over one room");
    let mut seen = vec![first.entropy, first.nonce, second.entropy, second.nonce];
    for room in [GROUP, WS, [1; 16], WS] {
        let seeds = glue.seeds(&room).unwrap();
        seen.extend([seeds.entropy, seeds.nonce]);
    }
    let count = seen.len();
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen.len(), count, "no two seeds of one restore are equal");
    // The last number is never taken twice: past it no session is built (architect follow-up).
    glue.sessions = u32::MAX;
    assert!(glue.seeds(&WS).is_none());
    assert!(glue.seeds(&WS).is_none());
    assert_eq!(glue.sessions, u32::MAX);
}

/// Architect review R2: the seeds (the recovery identity's entropy among them) are wiped when
/// they are dropped.

#[test]
fn seeds_are_wiped_on_drop() {
    fn wiped_on_drop<T: zeroize::ZeroizeOnDrop + zeroize::Zeroize>() {}
    wiped_on_drop::<SyncSeeds>();
    let mut held = seeds(7);
    zeroize::Zeroize::zeroize(&mut held);
    assert_eq!(held.identity, [0; 64]);
    assert_eq!(held.nonce, [0; 32]);
    assert_eq!(held.entropy, [0; 32]);
}

#[path = "recovery_restore_reload_tests.rs"]
mod reload;

#[path = "recovery_restore_join_tests.rs"]
mod join;
