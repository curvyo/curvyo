//! A restore by code into a group with no, one or several synced workspaces, read as the page reads
//! it after the restore ended (UX review b4b pass 4, M1, a b4a fault): the room the page joins comes
//! from `WasmRecoveryRestore.group_room()` once the stage is `done`, the page joins with
//! `WasmDeviceGroup.join` and the stored identity, and a reload resumes from the strings and bytes
//! the page stored.

use super::*;

/// The browser's identity as the page keeps it (`IndexedDB` record `identity`).
const STORED: [u8; 64] = [0x5b; 64];

/// A group with a code and `workspaces` synced workspaces; a fresh browser restores with the code
/// and the restore runs to its end before the page looks (the page's 50 ms tick sees `done` first).
fn restored_into(workspaces: u8) -> Rig {
    let mut rig = Rig::new();
    rig.run(1_000);
    for i in 0..workspaces {
        if i == 0 {
            rig.a.switch_workspace(WS, "ws", true);
            continue;
        }
        let room = [0x80 + i; 16];
        let session = ClientSession::new(
            SessionConfig {
                room: RoomId(room),
                identity: IdentityKeys::from_entropy(&seeds(1).identity),
                peer_id: 20 + u64::from(i),
                nonce_seed: [30 + i; 32],
                entropy_seed: [40 + i; 32],
                since_seq: 0,
                start: SessionStart::Share,
            },
            Millis(rig.now),
        )
        .unwrap();
        rig.more.push((session, None));
        rig.a.switch_workspace(room, "ws", true);
    }
    rig.run(1_000);
    rig.make_code();
    let restore = RecoveryRestoreGlue::new(
        &code().grouped(),
        &STORED,
        "Firefox",
        SERVER,
        None,
        [5; 64],
        3,
        Millis(rig.now),
    )
    .unwrap();
    assert_eq!(rig.read(restore), BackupOutcome::Done);
    rig.run(20_000);
    rig
}

/// What the page does after the restore's `done`: the reads of `useRestoreDevices` (the words
/// `WasmRecoveryRestore` answers), then `restoreGroup` (`WasmDeviceGroup.join`: the room string
/// unhexed, the stored 64 bytes), the first write, and a reload from what was written.
fn the_page_joins_and_reloads(mut rig: Rig, workspaces: u8) {
    let restore = rig.restore.take().unwrap();
    assert_eq!(restore.stage().word(), "done", "{:?}", restore.error());
    assert_eq!(restore.waiting(), 0);
    assert!(!restore.holds_keys(), "the keys are gone at the end");
    let room = restore.group_room_text();
    assert_eq!(
        room,
        crate::session::hex(&GROUP),
        "the page reads the group room after the end"
    );
    drop(restore);

    let identity: &[u8] = &STORED;
    let seeds_of = |n: u8| SyncSeeds {
        identity: identity.try_into().unwrap(),
        nonce: [n; 32],
        entropy: [n.wrapping_add(1); 32],
    };
    let joined = DeviceGroupGlue::join(
        SERVER,
        crate::session::unhex(&room).expect("the page joins the room it read"),
        "Firefox",
        &seeds_of(60),
        7,
        Millis(rig.now),
    )
    .unwrap();
    rig.b = Some(joined);
    rig.b.as_mut().unwrap().set_browser();
    rig.run(5_000);
    let me = IdentityKeys::from_entropy(&STORED).identity().member;
    let mut b = rig.b.take().unwrap();
    assert!(!b.removed());
    assert!(b.is_online(), "the joined group is online");
    assert_eq!(b.keyring().unwrap().role(&me), Some(Role::Admin));

    // What `persist` writes: the group's files and its keys.
    let files = b.take_files().expect("the group's files are written");
    let keys = b.take_key_update().expect("the group's keys are written");
    assert!(!keys.is_empty(), "the device holds the group key");
    rig.act(3, TransportAction::Close);
    drop(b);

    let resumed = DeviceGroupGlue::resume(
        SERVER,
        crate::session::unhex(&room).unwrap(),
        &files.keyring_log,
        &files.list,
        &files.library,
        files.server_seq,
        keys,
        &seeds_of(70),
        9,
        Millis(rig.now),
    )
    .expect("the stored group resumes after a reload");
    rig.b = Some(resumed);
    rig.run(5_000);
    let b = rig.b.as_ref().unwrap();
    assert!(b.is_online(), "the resumed group is online");
    assert_eq!(b.me(), me);
    assert_eq!(b.keyring().unwrap().role(&me), Some(Role::Admin));
    let view: serde_json::Value = serde_json::from_str(&b.view_json(0, &[])).unwrap();
    assert_eq!(
        view["workspaces"].as_array().map_or(0, Vec::len),
        usize::from(workspaces)
    );
}

#[test]
fn a_restore_into_a_group_with_no_workspace_joins_after_the_end() {
    let rig = restored_into(0);
    the_page_joins_and_reloads(rig, 0);
}

#[test]
fn a_restore_into_a_group_with_one_workspace_joins_after_the_end() {
    let rig = restored_into(1);
    the_page_joins_and_reloads(rig, 1);
}

#[test]
fn a_restore_into_a_group_with_several_workspaces_joins_after_the_end() {
    let rig = restored_into(3);
    the_page_joins_and_reloads(rig, 3);
}
