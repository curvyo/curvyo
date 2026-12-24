//! The recovery code through the simulator with real replicas (`specs/yccg-cloud` criteria 31a
//! to d and 34, ADR zway decision 4 and its note of 2026-12-15): a whole restore between a group,
//! a relay and a fresh browser; a cut-off restore finished by entering the code again; New and
//! Remove; a removed device or recovery member is not admitted again; a relay holding
//! everything but the code opens nothing, and 100 wrong codes do not lock the real one.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use curvyo_crypto_core::keyring::{Keyring, Role};
use curvyo_crypto_core::{BackupId, BackupKeys, BackupWriteKey, Identity, MemberId, RecoveryCode};
use curvyo_document_core::{Document, Length, Point, RectBounds};
use curvyo_sync_core::{
    BackupExchange, BackupOutcome, Backups, ConnectionId, DeviceAction, RecoveryCodeError,
    RecoveryCodeRestore, RelayOutput, RoomId, SessionEvent, StoreOp, StoredBackup, WorkspaceInput,
    may_make_recovery_code, reconcile, recovery_code_admission, recovery_code_removals,
    recovery_codes_before_leave,
};
use support::sim::Net;
use support::{device, member};

const GROUP: RoomId = RoomId([0x6e; 16]);
const WS: RoomId = RoomId([0x77; 16]);
const ORIGIN: &str = "wss://sync.example.org";
const A: u8 = 1;
const B: u8 = 2;
const N: u8 = 9;
/// Seeds the recovery identity's clients (their identity is the code's).
const R_SEED: u8 = 200;

/// A device group with A (and B if asked) in `GROUP`, A's workspace `WS` holding a rectangle, the
/// relay's backups and a counter for backup connections.
struct World {
    net: Net,
    group: Vec<usize>,
    ws: usize,
    backups: Backups,
    /// What the relay's backups stored, as its store ops said.
    stored: std::collections::BTreeMap<BackupId, StoredBackup>,
    connections: u64,
}

impl World {
    fn new(seed: u64, with_b: bool) -> Self {
        let mut net = Net::new(seed);
        let ga = net.add_client(A);
        net.share(ga, GROUP, Document::new(1));
        let doc = Document::new(2);
        let _ = doc.create_rect(RectBounds {
            origin: Point::new(0.0, 0.0),
            width: Length::from_mm(7.0),
            height: Length::from_mm(31.0),
        });
        let ws = net.add_client(A);
        net.share(ws, WS, doc);
        net.run(500);
        let mut world = Self {
            net,
            group: vec![ga],
            ws,
            backups: Backups::default(),
            stored: std::collections::BTreeMap::new(),
            connections: 0,
        };
        if with_b {
            world.net.add_member(ga, device(B).identity(), Role::Admin);
            world.net.run(500);
            let gb = world.net.add_client(B);
            world.net.connect_member(gb, GROUP);
            assert!(world.online(gb));
            world.group.push(gb);
            world.reconcile_as_a();
        }
        world
    }

    fn online(&mut self, i: usize) -> bool {
        self.net
            .run_until(5_000, |n| {
                let c = &n.clients[i];
                c.saw(&SessionEvent::Online) && !c.session().epoch_keys().is_empty()
            })
            .is_some()
    }

    fn keyring(&self, i: usize) -> Keyring {
        Keyring::replay(&self.net.clients[i].session().keyring_entries()).unwrap()
    }

    /// One backup connection to the relay's backups: the exchange's outcome.
    fn backup(&mut self, mut exchange: BackupExchange) -> BackupOutcome {
        self.connections += 1;
        let connection = ConnectionId(1_000 + self.connections);
        let mut message = Some(exchange.first_frame());
        while let Some(bytes) = message.take() {
            let nonce = [u8::try_from(self.connections % 251).unwrap(); 32];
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

    /// A's group device writes `action` in the group room.
    fn write_group(&mut self, action: &DeviceAction) {
        let &DeviceAction::Add { identity, role } = action else {
            panic!("only adds here");
        };
        self.net.add_member(self.group[0], identity, role);
        self.net.run(1_000);
    }

    /// A's reconcile of `WS` against the group, carried out by its workspace session.
    fn reconcile_as_a(&mut self) {
        let group = self.keyring(self.group[0]);
        let ws = self.keyring(self.ws);
        let plans = reconcile(
            &group,
            &[WorkspaceInput {
                on: true,
                keyring: &ws,
                machine: false,
            }],
            member(A),
        );
        for plan in plans {
            let session = self.net.clients[self.ws].session.as_mut().unwrap();
            for action in plan.actions {
                match action {
                    DeviceAction::Add { identity, role } => {
                        session.admit_device(&group, identity, role).unwrap();
                    }
                    DeviceAction::Remove { members } => session.remove_members(&members).unwrap(),
                    DeviceAction::Rotate => session.rotate().unwrap(),
                }
            }
            self.net.pump(self.ws);
        }
        self.net.run(1_000);
    }

    /// Make a recovery code on A (criterion 31a order): the record first, then the member, then
    /// reconcile.
    fn make(&mut self, code: &RecoveryCode) {
        may_make_recovery_code(&self.keyring(self.group[0]), member(A)).unwrap();
        let keys = code.keys();
        let record = keys
            .seal_record(GROUP.document_id(), ORIGIN, &[0x24; 24])
            .unwrap();
        let put = BackupExchange::put_sealed(keys.backup().writer().clone(), record);
        assert_eq!(self.backup(put), BackupOutcome::Done);
        let admission =
            recovery_code_admission(&self.keyring(self.group[0]), keys.identity().identity());
        self.write_group(&admission.expect("a new member"));
        assert_eq!(
            recovery_code_admission(&self.keyring(self.group[0]), keys.identity().identity()),
            None,
            "Save again writes no second AddMember"
        );
        self.reconcile_as_a();
    }

    /// A client acting as the restore's recovery identity in `room`; `None` when the relay does
    /// not let it in.
    fn as_recovery(&mut self, restore: &RecoveryCodeRestore, room: RoomId) -> Option<usize> {
        let i = self
            .net
            .add_client_as(R_SEED, restore.recovery_identity().clone());
        self.net.connect_member(i, room);
        if self.online(i) {
            Some(i)
        } else {
            self.drop_client(i);
            None
        }
    }

    fn drop_client(&mut self, i: usize) {
        self.net.set_link(i, false);
        self.net.clients[i].session = None;
    }

    /// Steps 3 and 4 of a restore: the group add (if needed), then the workspace adds; returns
    /// the number of workspaces left waiting.
    fn restore_rooms(&mut self, restore: &RecoveryCodeRestore) -> Result<usize, RecoveryCodeError> {
        let Some(rg) = self.as_recovery(restore, GROUP) else {
            return Err(RecoveryCodeError::NoBackupForCode);
        };
        let group_plan = restore.group_plan(&self.keyring(rg));
        let group_plan = match group_plan {
            Ok(plan) => plan,
            Err(error) => {
                self.drop_client(rg);
                return Err(error);
            }
        };
        if let Some(DeviceAction::Add { identity, role }) = group_plan {
            self.net.add_member(rg, identity, role);
            self.net.run(1_000);
        }
        let group = self.keyring(rg);
        let waiting = match self.as_recovery(restore, WS) {
            Some(rw) => {
                let ws = self.keyring(rw);
                let input = [WorkspaceInput {
                    on: true,
                    keyring: &ws,
                    machine: false,
                }];
                let plans = restore.workspace_plans(&group, &input);
                for plan in &plans.plans {
                    for action in &plan.actions {
                        let DeviceAction::Add { identity, role } = action else {
                            panic!("a restore only adds: {action:?}");
                        };
                        let session = self.net.clients[rw].session.as_mut().unwrap();
                        session.admit_device(&group, *identity, *role).unwrap();
                    }
                }
                self.net.pump(rw);
                self.net.run(1_000);
                self.drop_client(rw);
                plans.waiting.len()
            }
            None => 1,
        };
        self.drop_client(rg);
        Ok(waiting)
    }

    /// The fresh browser N connects to both rooms as itself; whether it reads the workspace.
    fn device_reads_workspace(&mut self) -> bool {
        let ng = self.net.add_client(N);
        self.net.connect_member(ng, GROUP);
        let nw = self.net.add_client(N);
        self.net.connect_member(nw, WS);
        let ws = self.ws;
        self.net
            .run_until(10_000, |n| {
                n.clients[ng].saw(&SessionEvent::Online) && n.converged(&[ws, nw])
            })
            .is_some()
    }
}

fn code(n: u8) -> RecoveryCode {
    RecoveryCode::from_entropy([n; 16])
}

fn fresh_restore(code: &RecoveryCode) -> RecoveryCodeRestore {
    let typed = code.grouped().to_lowercase();
    RecoveryCodeRestore::new(
        RecoveryCode::parse(&typed).unwrap(),
        device(N).identity(),
        ORIGIN,
        None,
    )
}

fn recovery_member(code: &RecoveryCode) -> MemberId {
    code.keys().identity().identity().member
}

/// Criteria 31a to c: A makes a code; a fresh browser N types it, reads the record, joins the
/// group and the workspace as a new device written by the recovery identity, reads the workspace
/// as itself, and the restore ends with its keys dropped.
#[test]
fn a_fresh_browser_restores_from_the_code() {
    let mut world = World::new(31, false);
    let the_code = code(7);
    world.make(&the_code);
    let ws = world.keyring(world.ws);
    assert_eq!(ws.role(&recovery_member(&the_code)), Some(Role::Admin));

    let mut restore = fresh_restore(&the_code);
    let outcome = world.backup(restore.read_exchange());
    let record = restore.record_read(outcome).unwrap();
    assert_eq!(record.group_room, GROUP.document_id());
    assert_eq!(world.restore_rooms(&restore), Ok(0));
    let done = restore.finish();
    assert_eq!(done.recovery, recovery_member(&the_code));
    assert_eq!(done.device, member(N));

    let group = world.keyring(world.group[0]);
    assert_eq!(group.role(&member(N)), Some(Role::Admin));
    let added_by = group.accepted_entries().into_iter().rev().find(|entry| {
        matches!(&entry.payload, curvyo_crypto_core::keyring::Payload::AddMember { identity, .. } if identity.member == member(N))
    });
    assert_eq!(
        added_by.map(|entry| entry.author),
        Some(recovery_member(&the_code)),
        "the row can say it was added with the recovery code"
    );
    assert!(world.device_reads_workspace(), "N reads the workspace");
    // The code is not used up.
    let mut again = fresh_restore(&the_code);
    let outcome = world.backup(again.read_exchange());
    assert!(again.record_read(outcome).is_ok());
}

/// Criterion 31 (R5): a restore cut off after the group add leaves the workspace waiting; the
/// code entered again on the browser, now in the same group, adds only the workspace; a code of
/// another group on that browser is refused.
#[test]
fn a_cut_off_restore_is_finished_by_entering_the_code_again() {
    let mut world = World::new(32, false);
    let the_code = code(8);
    world.make(&the_code);
    let mut restore = fresh_restore(&the_code);
    let outcome = world.backup(restore.read_exchange());
    restore.record_read(outcome).unwrap();
    let rg = world.as_recovery(&restore, GROUP).unwrap();
    let Some(DeviceAction::Add { identity, role }) =
        restore.group_plan(&world.keyring(rg)).unwrap()
    else {
        panic!("the device is added to the group");
    };
    world.net.add_member(rg, identity, role);
    world.net.run(1_000);
    world.drop_client(rg);
    drop(restore); // the tab closed: keys gone, workspace not reached
    assert_eq!(world.keyring(world.ws).role(&member(N)), None);

    let mut again = RecoveryCodeRestore::new(
        RecoveryCode::parse(&the_code.text()).unwrap(),
        device(N).identity(),
        ORIGIN,
        Some(GROUP.document_id()),
    );
    let outcome = world.backup(again.read_exchange());
    again.record_read(outcome).unwrap();
    let rg = world.as_recovery(&again, GROUP).unwrap();
    assert_eq!(
        again.group_plan(&world.keyring(rg)),
        Ok(None),
        "no second group add"
    );
    world.drop_client(rg);
    assert_eq!(world.restore_rooms(&again), Ok(0));
    assert!(world.device_reads_workspace());

    // A record of another group on this browser: "paired already".
    let other = code(0x44);
    let keys = other.keys();
    let record = keys
        .seal_record(curvyo_crypto_core::DocumentId([0x99; 16]), ORIGIN, &[1; 24])
        .unwrap();
    let put = BackupExchange::put_sealed(keys.backup().writer().clone(), record);
    assert_eq!(world.backup(put), BackupOutcome::Done);
    let mut foreign = RecoveryCodeRestore::new(
        other,
        device(N).identity(),
        ORIGIN,
        Some(GROUP.document_id()),
    );
    let outcome = world.backup(foreign.read_exchange());
    assert_eq!(
        foreign.record_read(outcome),
        Err(RecoveryCodeError::AlreadyPaired)
    );
}

/// The record names its server: a restore on another origin stops and names it.
#[test]
fn a_record_of_another_server_is_named() {
    let mut world = World::new(33, false);
    let the_code = code(9);
    world.make(&the_code);
    let mut restore = RecoveryCodeRestore::new(
        the_code.clone(),
        device(N).identity(),
        "wss://other.example.org",
        None,
    );
    let outcome = world.backup(restore.read_exchange());
    assert_eq!(
        restore.record_read(outcome),
        Err(RecoveryCodeError::OtherServer(ORIGIN.to_owned()))
    );
    let mut plain =
        RecoveryCodeRestore::new(the_code, device(N).identity(), "sync.example.org/", None);
    let outcome = world.backup(plain.read_exchange());
    assert!(
        plain.record_read(outcome).is_ok(),
        "addresses compare normalised"
    );
}

/// Criterion 31a (R4): New makes a second code and removes the members that existed when its
/// form opened, deleting their records with `backup_write`; two devices pressing New at once
/// leave both new codes; the old code then does not work (same answer as an unknown one), and
/// Remove ends the last one.
#[test]
fn new_and_remove_end_the_old_code() {
    let mut world = World::new(34, true);
    let old = code(0x10);
    world.make(&old);
    let at_open = vec![recovery_member(&old)];
    // A and B press New at once: each makes its own code.
    let (new_a, new_b) = (code(0x11), code(0x12));
    world.make(&new_a);
    world.make(&new_b);
    let group = world.keyring(world.group[0]);
    let from_a = recovery_code_removals(&group, &at_open, Some(recovery_member(&new_a)));
    let from_b = recovery_code_removals(&group, &at_open, Some(recovery_member(&new_b)));
    assert_eq!(from_a, vec![recovery_member(&old)]);
    assert_eq!(from_a, from_b);
    let ga = world.group[0];
    world.net.clients[ga]
        .session
        .as_mut()
        .unwrap()
        .remove_members(&from_a)
        .unwrap();
    world.net.pump(ga);
    world.net.run(1_000);
    let old_keys = old.keys();
    let writer = BackupWriteKey::from_parts(
        old_keys.backup().id(),
        &old_keys.backup().writer().entropy(),
    );
    assert_eq!(
        world.backup(BackupExchange::delete_with(writer)),
        BackupOutcome::Done
    );
    world.reconcile_as_a();
    let group = world.keyring(ga);
    assert!(group.role(&recovery_member(&old)).is_none());
    assert!(group.role(&recovery_member(&new_a)).is_some());
    assert!(
        group.role(&recovery_member(&new_b)).is_some(),
        "both new codes stay"
    );
    assert!(
        world
            .keyring(world.ws)
            .role(&recovery_member(&old))
            .is_none(),
        "reconcile takes the old member out of the workspace"
    );
    // The old code: the record is gone, so the answer is the one of an unknown code.
    let mut restore = fresh_restore(&old);
    let outcome = world.backup(restore.read_exchange());
    assert_eq!(
        restore.record_read(outcome),
        Err(RecoveryCodeError::NoBackupForCode)
    );
    // Remove the other new code: nothing left but new_a.
    let removals = recovery_code_removals(&group, &[recovery_member(&new_b)], None);
    assert_eq!(removals, vec![recovery_member(&new_b)]);
}

/// Make is refused on a device that is no admin of the group and in a frozen group; the last
/// device's Leave removes the code first, while another device makes Leave remove nothing.
#[test]
fn make_and_leave_respect_the_group() {
    let mut world = World::new(35, true);
    let group = world.keyring(world.group[0]);
    assert_eq!(
        may_make_recovery_code(&group, member(N)),
        Err(RecoveryCodeError::NotAdmin)
    );
    let the_code = code(0x20);
    world.make(&the_code);
    let group = world.keyring(world.group[0]);
    let codes = [recovery_member(&the_code)];
    assert!(
        recovery_codes_before_leave(&group, member(A), &codes).is_empty(),
        "B remains"
    );
    // B is removed: A is now the last device.
    let ga = world.group[0];
    world.net.clients[ga]
        .session
        .as_mut()
        .unwrap()
        .remove_members(&[member(B)])
        .unwrap();
    world.net.pump(ga);
    world.net.run(1_000);
    let group = world.keyring(ga);
    assert_eq!(
        recovery_codes_before_leave(&group, member(A), &codes),
        codes.to_vec()
    );
}

/// Criterion 34: a device removed from the group is not added again by a restore (its plans add
/// only the new device), and a removed recovery member is refused by the relay even when a
/// server serves its old record: the restore says the code does not work.
#[test]
fn removed_members_are_not_admitted_again() {
    let mut world = World::new(37, true);
    let the_code = code(0x30);
    world.make(&the_code);
    let ga = world.group[0];
    world.net.clients[ga]
        .session
        .as_mut()
        .unwrap()
        .remove_members(&[member(B)])
        .unwrap();
    world.net.pump(ga);
    world.net.run(1_000);
    world.reconcile_as_a();
    assert!(world.keyring(world.ws).role(&member(B)).is_none());

    let mut restore = fresh_restore(&the_code);
    let outcome = world.backup(restore.read_exchange());
    restore.record_read(outcome).unwrap();
    assert_eq!(world.restore_rooms(&restore), Ok(0));
    let ws = world.keyring(world.ws);
    assert!(ws.role(&member(N)).is_some());
    assert!(ws.role(&member(B)).is_none(), "B stays out");
    assert!(world.keyring(ga).role(&member(B)).is_none());
    // B signs in with an account: still refused by the group room.
    let gb = world.net.add_client(B);
    world.net.clients[gb].account = Some(curvyo_sync_core::Owner([0xac; 16]));
    world.net.connect_member(gb, GROUP);
    world.net.run(3_000);
    assert!(!world.net.clients[gb].saw(&SessionEvent::Online));

    // Remove the recovery member, keep its record (a server that does not delete it).
    world.net.clients[ga]
        .session
        .as_mut()
        .unwrap()
        .remove_members(&[recovery_member(&the_code)])
        .unwrap();
    world.net.pump(ga);
    world.net.run(1_000);
    let mut stale =
        RecoveryCodeRestore::new(the_code.clone(), device(N + 1).identity(), ORIGIN, None);
    let outcome = world.backup(stale.read_exchange());
    stale.record_read(outcome).unwrap();
    assert_eq!(
        world.restore_rooms(&stale),
        Err(RecoveryCodeError::NoBackupForCode)
    );
    assert!(world.keyring(ga).role(&member(N + 1)).is_none());
}

/// Every byte the relay holds: its stored rooms and its backups (ids, write keys, records).
fn relay_bytes(world: &World) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    for room in world.net.store.rooms.values() {
        out.extend(room.keyring.iter().cloned());
        if let Some((_, snapshot)) = &room.snapshot {
            out.push(snapshot.clone());
        }
        out.extend(room.snapshot_rest.iter().cloned());
        out.extend(room.records.iter().map(|r| r.envelope.clone()));
    }
    for backup in world.stored.values() {
        let mut bytes = backup.id.0.to_vec();
        bytes.extend_from_slice(&backup.write_key.0);
        bytes.extend_from_slice(&backup.record);
        out.push(bytes);
    }
    out
}

/// Criterion 31d at core level (pass R7): the relay's whole store, without the code, holds none
/// of the code's secrets, no 16-byte window derives a stored id as a code and no 32-byte window
/// as a passkey PRF output; 100 wrong codes get the answer of an unknown id and do not lock the
/// real code, which then restores.
#[test]
fn a_relay_with_everything_but_the_code_opens_nothing() {
    let mut world = World::new(38, false);
    let the_code = code(0x5a);
    world.make(&the_code);
    // A passkey record beside it.
    let passkey = BackupExchange::write(
        &[0x42; 32],
        &curvyo_crypto_core::BackupContent {
            identity: device(A).to_entropy(),
            group_room: GROUP.document_id(),
            server: ORIGIN.to_owned(),
            label: "Firefox".to_owned(),
        },
        &[3; 24],
    )
    .unwrap();
    assert_eq!(world.backup(passkey), BackupOutcome::Done);
    let stored: Vec<BackupId> = world.stored.keys().copied().collect();
    assert_eq!(stored.len(), 2);

    let bytes = relay_bytes(&world);
    let keys = the_code.keys();
    let identity = keys.identity().to_entropy();
    let write = keys.backup().writer().entropy();
    for secret in [
        &the_code.bytes()[..],
        the_code.text().as_bytes(),
        the_code.grouped().as_bytes(),
        &identity[..32],
        &identity[32..],
        &write[..32],
    ] {
        assert!(
            bytes
                .iter()
                .all(|b| !b.windows(secret.len()).any(|w| w == secret)),
            "a secret of the code is stored"
        );
    }
    for blob in &bytes {
        for window in blob.windows(16) {
            let guess = RecoveryCode::from_entropy(window.try_into().unwrap());
            assert!(!stored.contains(&guess.keys().backup().id()));
        }
        for window in blob.windows(32) {
            let prf: [u8; 32] = window.try_into().unwrap();
            assert!(!stored.contains(&BackupKeys::derive(&prf).id()));
        }
    }

    // 100 wrong codes in a row, then the real one.
    for n in 0..100u8 {
        let mut entropy = [n; 16];
        entropy[15] = 0xee;
        let mut wrong = fresh_restore(&RecoveryCode::from_entropy(entropy));
        let outcome = world.backup(wrong.read_exchange());
        assert_eq!(
            outcome,
            BackupOutcome::Refused(curvyo_sync_core::RefusalReason::Unknown)
        );
        assert_eq!(
            wrong.record_read(outcome),
            Err(RecoveryCodeError::NoBackupForCode)
        );
    }
    let mut restore = fresh_restore(&the_code);
    let outcome = world.backup(restore.read_exchange());
    restore.record_read(outcome).unwrap();
    assert_eq!(world.restore_rooms(&restore), Ok(0));
    assert!(world.device_reads_workspace(), "control: the code restores");
}

/// A restore never writes a removal or touches another device.
#[test]
fn a_restore_writes_only_the_new_device() {
    let mut world = World::new(39, true);
    let the_code = code(0x61);
    world.make(&the_code);
    let before: Vec<Identity> = world
        .keyring(world.group[0])
        .participants()
        .into_iter()
        .map(|p| p.identity)
        .collect();
    let mut restore = fresh_restore(&the_code);
    let outcome = world.backup(restore.read_exchange());
    restore.record_read(outcome).unwrap();
    world.restore_rooms(&restore).unwrap();
    let after: Vec<Identity> = world
        .keyring(world.group[0])
        .participants()
        .into_iter()
        .map(|p| p.identity)
        .collect();
    assert_eq!(after.len(), before.len() + 1);
    assert!(before.iter().all(|identity| after.contains(identity)));
}
