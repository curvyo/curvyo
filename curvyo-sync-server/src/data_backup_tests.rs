//! The backup's cut and copy against a temporary data directory (criterion 101): what the store
//! writes after the cut is not in the copy, the copy opens as a data directory with the same
//! index, the modes are the data directory's, refusals leave everything as it was, and an
//! interrupted copy is no data directory.

use std::os::unix::fs::PermissionsExt;

use curvyo_sync_core::{RecordKind, RoomId, StoreOp, StoredRecord};

use super::*;
use crate::{DataDir, DataDirError};

const ROOM: RoomId = RoomId([0xab; 16]);
const OTHER: RoomId = RoomId([0xcd; 16]);

fn record(room: RoomId, seq: u64, fill: u8) -> StoreOp {
    StoreOp::Record {
        room,
        record: StoredRecord {
            seq,
            kind: RecordKind::Update,
            envelope: vec![fill; 40],
        },
    }
}

fn keyring(room: RoomId, fill: u8) -> StoreOp {
    StoreOp::Keyring {
        room,
        entry: vec![fill; 70],
    }
}

/// A data directory with two rooms, an account file and an audit log, opened as the server does.
fn served() -> (tempfile::TempDir, DataDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let data_dir = DataDir::open(dir.path()).unwrap();
    let (mut store, _) = Store::open(dir.path()).unwrap();
    for op in [
        keyring(ROOM, 1),
        record(ROOM, 1, 2),
        record(ROOM, 2, 3),
        keyring(OTHER, 4),
        record(OTHER, 1, 5),
    ] {
        store.apply(&op).unwrap();
    }
    let accounts = dir.path().join("accounts");
    fs::create_dir(&accounts).unwrap();
    fs::write(accounts.join("accounts.json"), "{\"format\": 3}").unwrap();
    fs::write(accounts.join("audit.log"), "line one\nline tw").unwrap();
    (dir, data_dir, store)
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[test]
fn the_copy_holds_the_cut_and_opens_as_a_data_directory() {
    let (dir, _lock, mut store) = served();
    let cut = take_cut(&store, 1_766_498_531).unwrap();
    assert_eq!(cut.rooms, 2);
    // Written after the cut: neither in the copy.
    store.apply(&record(ROOM, 3, 9)).unwrap();
    store.apply(&keyring(ROOM, 8)).unwrap();
    store.delete_room(OTHER).unwrap();
    let out = tempfile::tempdir().unwrap();
    let target = out.path().join("copy");
    write(&cut, &target, &|| false).unwrap();
    let links = cut.links.clone();
    drop(cut);
    assert!(!links.exists(), "the links go with the cut");
    assert!(!target.join(UNFINISHED).exists());
    assert_eq!(
        fs::read_to_string(target.join(MARKER)).unwrap(),
        format!("format = {DATA_FORMAT}\n")
    );
    assert_eq!(
        fs::read_to_string(target.join("accounts/audit.log")).unwrap(),
        "line one\n",
        "a line written half is not copied"
    );
    for left in [LOCK, crate::admin_socket::ADMIN_SOCKET] {
        assert!(!target.join(left).exists(), "{left}");
    }
    assert_eq!(mode(&target), 0o700);
    assert_eq!(mode(&target.join("accounts")), 0o700);
    assert_eq!(mode(&target.join("accounts/accounts.json")), 0o600);
    assert_eq!(mode(&target.join(MARKER)), 0o600);
    // Restore is starting on the copy: the index is the cut's.
    let opened = DataDir::open(&target).unwrap();
    assert_eq!(opened.opened, crate::Opened::Current);
    let (_, rooms) = Store::open(&target).unwrap();
    let seqs: Vec<(RoomId, Vec<u64>, usize)> = rooms
        .iter()
        .map(|r| {
            (
                r.room,
                r.records.iter().map(|x| x.seq).collect(),
                r.keyring.len(),
            )
        })
        .collect();
    assert_eq!(seqs, vec![(ROOM, vec![1, 2], 1), (OTHER, vec![1], 1)]);
    drop(dir);
}

#[test]
fn a_target_that_is_not_empty_or_inside_the_data_directory_is_refused() {
    let (dir, _lock, _store) = served();
    let out = tempfile::tempdir().unwrap();
    fs::write(out.path().join("x"), "").unwrap();
    assert_eq!(
        check_target(out.path(), dir.path()),
        Err(BackupError::NotEmpty)
    );
    assert_eq!(
        check_target(&dir.path().join("inside"), dir.path()),
        Err(BackupError::InsideData)
    );
    assert_eq!(
        check_target(&dir.path().join("accounts/../in"), dir.path()),
        Err(BackupError::InsideData)
    );
    let empty = tempfile::tempdir().unwrap();
    assert_eq!(check_target(empty.path(), dir.path()), Ok(()));
    assert_eq!(check_target(&empty.path().join("new"), dir.path()), Ok(()));
}

#[test]
fn an_interrupted_copy_is_no_data_directory() {
    let (_dir, _lock, store) = served();
    let cut = take_cut(&store, 0).unwrap();
    let out = tempfile::tempdir().unwrap();
    let asked = std::cell::Cell::new(0);
    let stop = || {
        asked.set(asked.get() + 1);
        asked.get() > 2
    };
    assert!(matches!(
        write(&cut, out.path(), &stop),
        Err(BackupError::Write(_))
    ));
    assert!(out.path().join(UNFINISHED).exists());
    assert!(!out.path().join(MARKER).exists());
    assert!(matches!(
        DataDir::open(out.path()),
        Err(DataDirError::UnfinishedBackup)
    ));
}
