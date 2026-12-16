//! A restore by code as the page runs it (UX review b4a B1): the restore is opened with the 64
//! bytes the page keeps as this browser's identity, and afterwards the browser's own sessions,
//! built only from what the page persists, are the member the restore added; also after a reload
//! and with no other device online.

use curvyo_ui_core::devices_text as texts;

use super::*;

/// The browser's identity as the page keeps it (`IndexedDB` record `identity`): secret entropy,
/// the same bytes `WasmDeviceGroup.join` takes.
const STORED: [u8; 64] = [0x5a; 64];

fn browser_seeds(n: u8) -> SyncSeeds {
    SyncSeeds {
        identity: STORED,
        nonce: [n; 32],
        entropy: [n.wrapping_add(1); 32],
    }
}

/// The restore as `WasmRecoveryRestore.open` builds it from the page's arguments.
fn opened_by_the_page(text: &str, now: u64) -> RecoveryRestoreGlue {
    RecoveryRestoreGlue::new(
        text,
        &STORED,
        "Firefox",
        SERVER,
        None,
        [5; 64],
        3,
        Millis(now),
    )
    .unwrap()
}

fn view(glue: &DeviceGroupGlue) -> serde_json::Value {
    serde_json::from_str(&glue.view_json(0, &[])).unwrap()
}

/// A group with a code and one synced workspace; A and its workspace session then go offline, so
/// no other device is online during the restore; the restore runs to its end.
fn restored_with_no_device_online() -> Rig {
    let mut rig = Rig::new();
    rig.run(1_000);
    rig.a.switch_workspace(WS, "ws", true);
    rig.run(1_000);
    rig.make_code();
    // A and its workspace session go offline: no other device is online during the restore.
    rig.act(0, TransportAction::Close);
    rig.act(1, TransportAction::Close);
    rig.a.disconnected(Millis(rig.now));
    rig.ws.disconnected(Millis(rig.now));
    rig.a_off = true;

    let restore = opened_by_the_page(&code().grouped(), rig.now);
    assert_eq!(rig.read(restore), BackupOutcome::Done);
    rig.run(10_000);
    let restore = rig.restore.as_ref().unwrap();
    assert_eq!(restore.stage(), Stage::Done, "{:?}", restore.error());
    assert_eq!(restore.waiting(), 0);
    // The restore's connection is closed once it ended (UX review b4a Major 5).
    assert_eq!(rig.r_conn, None, "the restore's connection is closed");
    rig
}

/// The browser's own sessions as the page starts them after the restore: the group with the
/// stored identity, then the synced workspace's room.
fn browser_joins(rig: &mut Rig) {
    // The page joins the group with its stored identity (`useDevices` `restoreGroup`) and marks
    // itself a browser (`attachGroup`).
    let mut b = DeviceGroupGlue::join(
        SERVER,
        GROUP,
        "Firefox",
        &browser_seeds(40),
        7,
        Millis(rig.now),
    )
    .unwrap();
    b.set_browser();
    rig.b = Some(b);
    rig.run(5_000);
    let b = rig.b.as_ref().unwrap();
    assert!(
        !b.removed(),
        "the group does not refuse the restored browser"
    );
    assert!(
        b.is_online(),
        "the restored browser's group session is online"
    );
    let me = IdentityKeys::from_entropy(&STORED).identity().member;
    assert_eq!(b.me(), me);
    assert_eq!(b.keyring().unwrap().role(&me), Some(Role::Admin));
    let shown = view(b);
    assert_eq!(shown["online"], true);
    assert_eq!(shown["rows"][0]["own"], true);
    assert_eq!(shown["rows"][0]["browser"], true);
    // The synced workspace arrives in the list, and its room lets the browser in.
    assert_eq!(shown["workspaces"][0]["on"], true);
    let mut b_ws = ClientSession::new(
        SessionConfig {
            room: RoomId(WS),
            identity: IdentityKeys::from_entropy(&STORED),
            peer_id: 8,
            nonce_seed: [41; 32],
            entropy_seed: [42; 32],
            since_seq: 0,
            start: SessionStart::Member {
                keyring: Vec::new(),
                epoch_keys: Vec::new(),
            },
        },
        Millis(rig.now),
    )
    .unwrap();
    b_ws.connected(Millis(rig.now));
    rig.b_ws = Some(b_ws);
    rig.run(5_000);
    let b_ws = rig.b_ws.as_ref().unwrap();
    assert!(
        b_ws.is_online(),
        "the workspace arrives with no other device online"
    );
    assert!(
        !b_ws.epoch_keys().is_empty(),
        "the browser holds the workspace's key"
    );
}

#[test]
fn the_member_a_code_restore_adds_is_the_browser_its_stored_group_resumes_as() {
    let mut rig = restored_with_no_device_online();
    browser_joins(&mut rig);
    let me = IdentityKeys::from_entropy(&STORED).identity().member;

    // A reload: new sessions from what the page persisted (the group's files, its keys and the
    // stored identity) only.
    let mut b = rig.b.take().unwrap();
    let files = b.take_files().unwrap();
    let keys = b.take_key_update().unwrap();
    rig.act(3, TransportAction::Close);
    drop(b);
    let resumed = DeviceGroupGlue::resume(
        SERVER,
        GROUP,
        &files.keyring_log,
        &files.list,
        &files.library,
        files.server_seq,
        keys,
        &browser_seeds(50),
        9,
        Millis(rig.now),
    )
    .unwrap();
    rig.b = Some(resumed);
    rig.run(5_000);
    let b = rig.b.as_ref().unwrap();
    assert!(!b.removed());
    assert!(b.is_online(), "the resumed group is online after a reload");

    // A comes back: the browser's row is online, drawn as a browser, and the code's row names it.
    rig.a_off = false;
    rig.run(10_000);
    let shown = view(&rig.a);
    let hex_me = crate::session::hex(&me.0);
    let row = shown["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["member"] == hex_me.as_str())
        .expect("A lists the restored browser");
    assert_eq!(row["browser"], true, "drawn as a browser");
    assert_eq!(row["seen"], texts::seen_text(true, None, 0, 0, true));
    assert!(
        shown["recovery"][0]["line"]
            .as_str()
            .unwrap()
            .starts_with("Used 15 Jan 2027 for Firefox"),
        "{}",
        shown["recovery"][0]["line"]
    );
}

/// UX review b4a Major 1: the code's record, made on a signed-in device, is linked to the account
/// with the write key the devices list holds, so `/api/account` lists it and Delete my account
/// deletes it (`links.json` is what `Backups::links` holds).
#[test]
fn a_code_made_while_signed_in_is_linked_to_the_account_by_its_list_entry() {
    use curvyo_sync_core::Owner;
    const ACCOUNT: [u8; 16] = [0xac; 16];
    let mut rig = Rig::new();
    rig.run(1_000);
    rig.make_code();
    let writers = rig.a.recovery_writers();
    assert_eq!(writers.len(), 1, "the list holds the code's write key");
    let id = writers[0].id();
    assert!(rig.stored.contains_key(&id), "the record is the one stored");
    let mut link = BackupExchange::link(writers[0].clone(), ACCOUNT);
    let connection = ConnectionId(30_000);
    let mut message = Some(link.first_frame());
    while let Some(bytes) = message.take() {
        for output in rig
            .backups
            .receive_as(connection, Some(Owner(ACCOUNT)), &bytes, [8; 32])
        {
            if let RelayOutput::Send { frame, .. } = output {
                message = link.receive(&frame.encode()).or(message);
            }
        }
    }
    link.closed();
    assert_eq!(link.take_outcome(), Some(BackupOutcome::Done));
    assert_eq!(rig.backups.links().get(&id), Some(&Owner(ACCOUNT)));
    assert_eq!(rig.backups.listed(Owner(ACCOUNT)).len(), 1);
}

/// UX review b4a Major 5: every end of a restore (failed, given up, finished) closes its
/// connection, and nothing reopens it.
#[test]
fn every_end_of_a_restore_closes_its_connection() {
    let mut rig = Rig::new();
    rig.run(1_000);
    rig.a.switch_workspace(WS, "ws", true);
    rig.run(1_000);
    rig.make_code();

    // Failed: a code that does not work. The read's own socket is the page's; the glue asks for
    // the room connection to close too and never connects.
    rig.read(opened_by_the_page(
        "7a9a9-a9a9a-9a9a9-a9a9a-9a9a9a",
        rig.now,
    ));
    let restore = rig.restore.as_mut().unwrap();
    assert_eq!(restore.stage(), Stage::Failed);
    assert_eq!(restore.next_action(), Some(TransportAction::Close));
    restore.tick(Millis(rig.now + 60_000));
    assert_eq!(
        restore.next_action(),
        None,
        "a failed restore never connects"
    );

    // Given up while in the group step: closed, and quiet afterwards.
    rig.read(opened_by_the_page(&code().grouped(), rig.now));
    let restore = rig.restore.as_mut().unwrap();
    assert_eq!(restore.stage(), Stage::Group);
    assert!(matches!(
        restore.next_action(),
        Some(TransportAction::Connect(_))
    ));
    restore.give_up();
    assert_eq!(restore.next_action(), Some(TransportAction::Close));
    restore.tick(Millis(rig.now + 60_000));
    assert_eq!(
        restore.next_action(),
        None,
        "a given-up restore never connects"
    );

    // Finished: the relay holds no connection of the restore.
    rig.r_conn = None;
    rig.read(opened_by_the_page(&code().grouped(), rig.now));
    rig.run(10_000);
    assert_eq!(rig.restore.as_ref().unwrap().stage(), Stage::Done);
    assert_eq!(rig.r_conn, None);
    let restore = rig.restore.as_mut().unwrap();
    restore.tick(Millis(rig.now + 60_000));
    assert_eq!(
        restore.next_action(),
        None,
        "a finished restore never connects"
    );
}

/// UX review b4a Minor 8: making and removing the code shows no device notice (17.2: no notice).
#[test]
fn making_and_removing_the_code_shows_no_device_notice() {
    let mut rig = Rig::new();
    rig.run(1_000);
    while rig.a.take_notice().is_some() {}
    rig.make_code();
    assert_eq!(
        rig.a.take_notice(),
        None,
        "no notice for the code's admission"
    );
    let all = rig.a.recovery_members();
    rig.a.remove_recovery(&all, None).unwrap();
    rig.run(1_000);
    assert_eq!(rig.a.recovery_members(), Vec::new());
    assert_eq!(
        rig.a.take_notice(),
        None,
        "no notice for the code's removal"
    );
}

/// The facts of one synced workspace the recovery member is still in after its removal from the
/// group: the 0096 removal lines must not treat it as a device (UX review b4a pass 2, M2).
fn facts_with_the_code_member() -> Vec<crate::session::DeviceFacts> {
    let code_member = crate::session::hex(&code().keys().identity().identity().member.0);
    vec![crate::session::DeviceFacts {
        id: "77".repeat(16),
        name: "Laser".to_owned(),
        state: crate::session::OwnState::InSync,
        members: vec![code_member],
        ..crate::session::DeviceFacts::default()
    }]
}

fn assert_no_removal_lines(glue: &DeviceGroupGlue, what: &str) {
    let shown: serde_json::Value =
        serde_json::from_str(&glue.view_json(0, &facts_with_the_code_member())).unwrap();
    assert_eq!(shown["alerts"], serde_json::json!([]), "{what}: no alert");
    let removing = shown["rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["removing"] == true)
        .count();
    assert_eq!(removing, 0, "{what}: no removal-incomplete row");
}

/// UX review b4a pass 2, M2 and m5: removing the recovery member is no device removal for the
/// removal lines or the notices, on the maker's device and on a restored browser.
#[test]
fn removing_the_code_member_is_no_device_removal_for_lines_or_notices() {
    let mut rig = restored_with_no_device_online();
    browser_joins(&mut rig);
    rig.a_off = false;
    rig.run(10_000);
    while rig.a.take_notice().is_some() {}
    // The restoring browser itself saw no device added while it came in (m1).
    let b = rig.b.as_mut().unwrap();
    assert_eq!(
        b.take_notice(),
        None,
        "m1: nothing to tell the restoring browser"
    );
    // Remove on the restored browser (a reloaded or restored session knows the code only from
    // its list).
    let all = b.recovery_members();
    assert_eq!(all.len(), 1);
    b.remove_recovery(&all, None).unwrap();
    rig.run(5_000);
    let b = rig.b.as_mut().unwrap();
    assert_eq!(b.take_notice(), None, "m5: no notice after Remove");
    assert_no_removal_lines(b, "browser after Remove");
    // The maker's device sees the same.
    assert_eq!(rig.a.take_notice(), None, "no notice on the maker");
    assert_no_removal_lines(&rig.a, "maker after the other device's Remove");
}

/// M2 on the device that makes and removes the code itself (the removal ends in the group's
/// keyring while the workspace still lists the member).
#[test]
fn the_makers_remove_shows_no_removal_lines() {
    let mut rig = Rig::new();
    rig.run(1_000);
    rig.make_code();
    let all = rig.a.recovery_members();
    rig.a.remove_recovery(&all, None).unwrap();
    rig.run(1_000);
    assert_no_removal_lines(&rig.a, "maker after Remove");
}

/// UX review b4a pass 2, m6: the maker's own row keeps its name after a restore that ran while
/// it was offline.
#[test]
fn the_makers_own_row_keeps_its_name_after_a_restore_while_it_was_offline() {
    let mut rig = restored_with_no_device_online();
    browser_joins(&mut rig);
    rig.a_off = false;
    rig.run(10_000);
    let shown = view(&rig.a);
    let own = shown["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["own"] == true)
        .unwrap();
    assert_eq!(own["label"], "A");
}

/// UX review b4a pass 3, m1: a browser that learns the group for the first time (a restore) tells
/// no member it finds as "added": the keyring reaches it entry by entry, before the list, so an
/// earlier device (here "Pixel") was told as added in the real run. A member added after the
/// browser's first complete catch-up is still news.
#[test]
fn a_restoring_browser_does_not_announce_the_members_it_finds() {
    let mut rig = Rig::new();
    rig.run(1_000);
    let pixel = IdentityKeys::from_entropy(&[0x33; 64]).identity();
    rig.a.add_device(pixel, "Pixel");
    rig.run(1_000);
    rig.make_code();
    rig.a.switch_workspace(WS, "ws", true);
    rig.run(1_000);
    let restore = opened_by_the_page(&code().grouped(), rig.now);
    assert_eq!(rig.read(restore), BackupOutcome::Done);
    rig.run(10_000);
    browser_joins(&mut rig);
    rig.run(5_000);
    let b = rig.b.as_mut().unwrap();
    assert_eq!(b.take_notice(), None, "the members found are no news");
    assert!(b.list().label(&pixel.member.0).is_some(), "Pixel is listed");

    // A device added afterwards is told.
    let tablet = IdentityKeys::from_entropy(&[0x44; 64]).identity();
    rig.a.add_device(tablet, "Tablet");
    rig.run(5_000);
    let b = rig.b.as_mut().unwrap();
    assert_eq!(b.take_notice(), Some(texts::device_added_notice("Tablet")));
}

/// UX review b4a pass 3, m5 and m7: the view names every code this session has seen, also after
/// its removal, so the page can keep it out of the workspace history and counts.
#[test]
fn the_view_names_the_codes_it_has_seen_also_after_their_removal() {
    let mut rig = Rig::new();
    rig.run(1_000);
    assert_eq!(view(&rig.a)["codes"], serde_json::json!([]));
    rig.make_code();
    let member = crate::session::hex(&code().keys().identity().identity().member.0);
    assert_eq!(view(&rig.a)["codes"], serde_json::json!([member]));
    let all = rig.a.recovery_members();
    rig.a.remove_recovery(&all, None).unwrap();
    rig.run(1_000);
    assert_eq!(view(&rig.a)["recovery"], serde_json::json!([]));
    assert_eq!(view(&rig.a)["codes"], serde_json::json!([member]));
}

/// UX review b4a pass 3, N3: the restore itself writes the restored browser's kind with its name,
/// so a device that never sees the browser's own session (the maker, back online later) draws it
/// as a browser, not as the desktop it is not.
#[test]
fn the_restore_writes_the_kind_of_the_browser_it_adds() {
    let mut rig = restored_with_no_device_online();
    rig.a_off = false;
    rig.run(10_000);
    let me = IdentityKeys::from_entropy(&STORED).identity().member;
    let hex_me = crate::session::hex(&me.0);
    let shown = view(&rig.a);
    let row = shown["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["member"] == hex_me.as_str())
        .expect("A lists the restored browser");
    assert_eq!(
        row["browser"], true,
        "drawn as a browser without its own session"
    );
    assert_eq!(row["label"], "Firefox");
}

/// UX review b4a pass 3, m6: the device that opens a pairing (its group is created and the peer
/// added before the first connection) writes its own name before it admits the peer; written
/// after, the admission had made the group two devices and the name waited for an entry nobody
/// would write ("A device this device", and "A device" on every other device).
#[test]
fn the_opener_stores_its_own_name_when_it_adds_a_device_before_it_was_online() {
    let mut rig = Rig::new();
    let pixel = IdentityKeys::from_entropy(&[0x33; 64]).identity();
    rig.a.add_device(pixel, "Pixel");
    rig.run(2_000);
    let me = rig.a.me();
    assert!(rig.a.has_member(&pixel.member));
    assert_eq!(
        rig.a.list().label(&me.0).as_deref(),
        Some("A"),
        "A's name is in the list"
    );
    assert_eq!(
        rig.a.list().label(&pixel.member.0).as_deref(),
        Some("Pixel")
    );
    let own = view(&rig.a)["rows"][0].clone();
    assert_eq!(own["own"], true);
    assert_eq!(own["label"], "A");
}

/// Makes a second code on A and takes the first one out (New): the restoring browser then learns
/// both admissions and the removal of the old one.
fn replace_the_code(rig: &mut Rig, entropy: u8) -> RecoveryCode {
    let new = RecoveryCode::from_entropy([entropy; 16]);
    let keys = new.keys();
    let record = keys
        .seal_record(DocumentId(GROUP), SERVER, &[entropy; 24])
        .unwrap();
    let put = BackupExchange::put_sealed(keys.backup().writer().clone(), record);
    assert_eq!(rig.backup(put), BackupOutcome::Done);
    let writer = keys.backup().writer();
    let entry = RecoveryCodeEntry {
        made: Some(1_800_000_100),
        used: None,
        used_for: None,
        backup_id: Some(writer.id().0),
        backup_write: Some(*writer.entropy()),
    };
    let old = rig.a.recovery_members();
    rig.a
        .admit_recovery(keys.identity().identity(), entry)
        .unwrap();
    rig.a
        .remove_recovery(&old, Some(keys.identity().identity().member))
        .unwrap();
    rig.run(2_000);
    let group = rig.a.keyring().unwrap();
    rig.ws
        .admit_device(group, keys.identity().identity(), Role::Admin)
        .unwrap();
    rig.run(1_000);
    new
}

/// UX review b4a fourth pass, M6: a restore that follows a New learns the old code's admission
/// and removal while it learns the group; a device announces no removal it finds then, and never
/// a removed recovery member.
#[test]
fn a_restoring_browser_announces_no_removal_it_finds_while_learning_the_group() {
    let mut rig = Rig::new();
    rig.run(1_000);
    rig.a.switch_workspace(WS, "ws", true);
    rig.run(1_000);
    rig.make_code();
    let new = replace_the_code(&mut rig, 0x31);
    let restore = opened_by_the_page(&new.grouped(), rig.now);
    assert_eq!(rig.read(restore), BackupOutcome::Done);
    rig.run(10_000);
    browser_joins(&mut rig);
    rig.run(5_000);
    let b = rig.b.as_mut().unwrap();
    let mut told = Vec::new();
    while let Some(notice) = b.take_notice() {
        told.push(notice);
    }
    assert_eq!(
        told,
        Vec::<String>::new(),
        "no removal found while learning"
    );
}

/// UX review b4a fourth pass, M7: what a device knew is what it saved when it stopped. Devices
/// added while it was closed are told once it is back and has the list; a device it already knew
/// is not.
#[test]
fn a_device_that_was_closed_while_others_were_added_is_told_after_it_resumes() {
    let mut rig = Rig::new();
    rig.run(1_000);
    let pixel = IdentityKeys::from_entropy(&[0x33; 64]).identity();
    rig.a.add_device(pixel, "Pixel");
    rig.run(1_000);
    rig.a.switch_workspace(WS, "ws", true);
    rig.run(1_000);
    rig.make_code();
    let restore = opened_by_the_page(&code().grouped(), rig.now);
    assert_eq!(rig.read(restore), BackupOutcome::Done);
    rig.run(10_000);
    browser_joins(&mut rig);
    rig.run(5_000);

    // The browser stops (a restart): its files and keys are what it knows.
    let mut b = rig.b.take().unwrap();
    let files = b.take_files().unwrap();
    let keys = b.take_key_update().unwrap();
    rig.act(3, TransportAction::Close);
    drop(b);
    // Two devices are added while it is closed.
    let tablet = IdentityKeys::from_entropy(&[0x44; 64]).identity();
    let phone = IdentityKeys::from_entropy(&[0x55; 64]).identity();
    rig.a.add_device(tablet, "Tablet");
    rig.a.add_device(phone, "Phone");
    rig.run(5_000);

    let resumed = DeviceGroupGlue::resume(
        SERVER,
        GROUP,
        &files.keyring_log,
        &files.list,
        &files.library,
        files.server_seq,
        keys,
        &browser_seeds(50),
        9,
        Millis(rig.now),
    )
    .unwrap();
    rig.b = Some(resumed);
    rig.run(5_000);
    let b = rig.b.as_mut().unwrap();
    let mut told = Vec::new();
    while let Some(notice) = b.take_notice() {
        told.push(notice);
    }
    told.sort();
    assert_eq!(
        told,
        vec![
            texts::device_added_notice("Phone"),
            texts::device_added_notice("Tablet")
        ],
        "the two devices added while closed, and not Pixel"
    );
}
