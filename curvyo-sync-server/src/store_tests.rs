//! The store against a temporary data directory: what is written reads back as an index, every
//! envelope reads back at its place, cut-short ends are dropped.

use curvyo_sync_core::{RecordKind, Relay, StoredRecord};

use super::*;
use crate::room_files::keyring_header;

const ROOM: RoomId = RoomId([0xab; 16]);

fn record(seq: u64, kind: RecordKind, fill: u8) -> StoreOp {
    StoreOp::Record {
        room: ROOM,
        record: StoredRecord {
            seq,
            kind,
            envelope: vec![fill; 40],
        },
    }
}

fn keyring(fill: u8) -> StoreOp {
    StoreOp::Keyring {
        room: ROOM,
        entry: vec![fill; 70],
    }
}

fn reopen(root: &Path) -> (Store, Vec<RoomIndex>) {
    Store::open(root).unwrap()
}

fn seqs(index: &RoomIndex) -> Vec<u64> {
    index.records.iter().map(|r| r.seq).collect()
}

fn record_bytes(store: &Store, seq: u64) -> Vec<u8> {
    store
        .read(
            ROOM,
            StoredRead::Record {
                seq,
                kind: RecordKind::Update,
            },
        )
        .unwrap()
}

fn part_bytes(store: &Store, covers_seq: u64, index: u32) -> Vec<u8> {
    store
        .read(ROOM, StoredRead::Part { covers_seq, index })
        .unwrap()
}

#[test]
fn writes_read_back_in_order() {
    let dir = tempfile::tempdir().unwrap();
    let (mut store, rooms) = Store::open(dir.path()).unwrap();
    assert_eq!(rooms.len(), 0);
    for op in [
        keyring(1),
        keyring(2),
        record(1, RecordKind::Update, 3),
        record(2, RecordKind::Asset, 4),
    ] {
        store.apply(&op).unwrap();
    }
    assert_eq!(record_bytes(&store, 2), vec![4; 40]);
    let (store, rooms) = reopen(dir.path());
    assert_eq!(rooms.len(), 1);
    assert_eq!(rooms[0].room, ROOM);
    assert_eq!(rooms[0].keyring, vec![vec![1; 70], vec![2; 70]]);
    assert_eq!(rooms[0].snapshot, None);
    assert_eq!(seqs(&rooms[0]), vec![1, 2]);
    assert_eq!(rooms[0].records[1].kind, RecordKind::Asset);
    assert_eq!(rooms[0].records[1].length, 40);
    assert_eq!(record_bytes(&store, 1), vec![3; 40]);
    assert_eq!(record_bytes(&store, 2), vec![4; 40]);
    let keyring_file = fs::read(dir.path().join(room_hex(ROOM)).join(KEYRING)).unwrap();
    assert!(keyring_file.starts_with(&keyring_header()));
}

#[test]
fn a_snapshot_replaces_the_old_one_and_prunes_the_log() {
    let dir = tempfile::tempdir().unwrap();
    let (mut store, _) = Store::open(dir.path()).unwrap();
    store.apply(&keyring(1)).unwrap();
    for seq in 1..=4 {
        store.apply(&record(seq, RecordKind::Update, 9)).unwrap();
    }
    for covers_seq in [2, 3] {
        store
            .apply(&StoreOp::Snapshot {
                room: ROOM,
                covers_seq,
                envelope: vec![7; 30],
            })
            .unwrap();
    }
    // The places moved with the prune, before and after a restart.
    assert_eq!(record_bytes(&store, 4), vec![9; 40]);
    assert_eq!(part_bytes(&store, 3, 0), vec![7; 30]);
    store.apply(&record(5, RecordKind::Update, 5)).unwrap();
    let (store, rooms) = reopen(dir.path());
    let snapshot = rooms[0].snapshot.as_ref().unwrap();
    assert_eq!((snapshot.covers_seq, snapshot.parts.clone()), (3, vec![30]));
    assert_eq!(seqs(&rooms[0]), vec![4, 5]);
    assert_eq!(record_bytes(&store, 5), vec![5; 40]);
    assert_eq!(part_bytes(&store, 3, 0), vec![7; 30]);
}

/// `specs/0095-workspace` criterion 48: a multi-part snapshot is staged, swapped in on its
/// last part, read back after a restart as its parts; a staging cut short by a restart is
/// dropped and the stored snapshot stays.
#[test]
fn snapshot_parts_survive_a_restart_and_a_cut_staging_is_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let (mut store, _) = Store::open(dir.path()).unwrap();
    store.apply(&keyring(1)).unwrap();
    for seq in 1..=3 {
        store.apply(&record(seq, RecordKind::Update, 9)).unwrap();
    }
    for (index, fill) in [(0, 5_u8), (1, 6)] {
        store
            .apply(&StoreOp::SnapshotPart {
                room: ROOM,
                covers_seq: 2,
                index,
                envelope: vec![fill; 20],
            })
            .unwrap();
    }
    store
        .apply(&StoreOp::SnapshotParts {
            room: ROOM,
            covers_seq: 2,
            count: 2,
        })
        .unwrap();
    assert_eq!(part_bytes(&store, 2, 1), vec![6; 20]);
    store
        .apply(&StoreOp::SnapshotPart {
            room: ROOM,
            covers_seq: 3,
            index: 0,
            envelope: vec![8; 20],
        })
        .unwrap();
    let (store, rooms) = reopen(dir.path());
    let snapshot = rooms[0].snapshot.as_ref().unwrap();
    assert_eq!(
        (snapshot.covers_seq, snapshot.parts.clone()),
        (2, vec![20, 20])
    );
    assert_eq!(part_bytes(&store, 2, 0), vec![5; 20]);
    assert_eq!(part_bytes(&store, 2, 1), vec![6; 20]);
    assert_eq!(seqs(&rooms[0]), vec![3]);
    assert_eq!(record_bytes(&store, 3), vec![9; 40]);
    assert!(
        !dir.path()
            .join(room_hex(ROOM))
            .join("snapshot.part")
            .exists()
    );
}

#[test]
fn a_cut_short_end_is_dropped_and_truncated() {
    let dir = tempfile::tempdir().unwrap();
    let (mut store, _) = Store::open(dir.path()).unwrap();
    store.apply(&keyring(1)).unwrap();
    store.apply(&record(1, RecordKind::Update, 3)).unwrap();
    let room = dir.path().join(room_hex(ROOM));
    let good_log = fs::read(room.join(LOG)).unwrap();
    let good_keyring = fs::read(room.join(KEYRING)).unwrap();
    let mut log = good_log.clone();
    log.extend_from_slice(&[2, 0, 0, 0, 0, 0, 0, 0, 0, 40, 0, 0, 0, 5, 5]);
    fs::write(room.join(LOG), log).unwrap();
    let mut ring = good_keyring.clone();
    ring.extend_from_slice(&[70, 0, 0, 0, 1, 2]);
    fs::write(room.join(KEYRING), ring).unwrap();
    let (cut, rooms) = reopen(dir.path());
    assert_eq!(cut.cut_rooms(), 1, "criterion 102: the start says it cut");
    assert_eq!(rooms[0].records.len(), 1);
    assert_eq!(rooms[0].keyring.len(), 1);
    assert_eq!(fs::read(room.join(LOG)).unwrap(), good_log);
    assert_eq!(fs::read(room.join(KEYRING)).unwrap(), good_keyring);
    // Appending after the repair continues a well-formed log; nothing is cut any more.
    let (mut store, _) = Store::open(dir.path()).unwrap();
    assert_eq!(store.cut_rooms(), 0);
    store.apply(&record(2, RecordKind::Update, 4)).unwrap();
    assert_eq!(reopen(dir.path()).1[0].records.len(), 2);
}

/// A write that failed half-way leaves bytes after the good length; the next append cuts them
/// off instead of appending after them (two-phase writes, A2).
#[test]
fn an_append_after_a_torn_write_starts_at_the_good_length() {
    let dir = tempfile::tempdir().unwrap();
    let (mut store, _) = Store::open(dir.path()).unwrap();
    store.apply(&keyring(1)).unwrap();
    store.apply(&record(1, RecordKind::Update, 3)).unwrap();
    let log = dir.path().join(room_hex(ROOM)).join(LOG);
    let mut torn = fs::read(&log).unwrap();
    torn.extend_from_slice(&[9; 7]);
    fs::write(&log, torn).unwrap();
    store.apply(&record(2, RecordKind::Update, 4)).unwrap();
    assert_eq!(record_bytes(&store, 2), vec![4; 40]);
    let (_, rooms) = reopen(dir.path());
    assert_eq!(seqs(&rooms[0]), vec![1, 2]);
}

#[test]
fn records_a_crash_left_behind_a_snapshot_are_skipped() {
    let dir = tempfile::tempdir().unwrap();
    let (mut store, _) = Store::open(dir.path()).unwrap();
    store.apply(&keyring(1)).unwrap();
    for seq in 1..=3 {
        store.apply(&record(seq, RecordKind::Update, 9)).unwrap();
    }
    let room = dir.path().join(room_hex(ROOM));
    let mut snapshot = 2_u64.to_le_bytes().to_vec();
    snapshot.extend_from_slice(&[7; 10]);
    fs::write(room.join(snapshot_file::SNAPSHOT), snapshot).unwrap();
    fs::write(room.join("log.tmp"), b"half").unwrap();
    let (mut store, rooms) = reopen(dir.path());
    assert_eq!(seqs(&rooms[0]), vec![3]);
    assert!(!room.join("log.tmp").exists());
    assert_eq!(part_bytes(&store, 2, 0), vec![7; 10]);
    // The next snapshot's prune drops the left-behind records with the covered ones.
    store
        .apply(&StoreOp::Snapshot {
            room: ROOM,
            covers_seq: 3,
            envelope: vec![1; 10],
        })
        .unwrap();
    assert_eq!(fs::read(room.join(LOG)).unwrap(), Vec::<u8>::new());
}

#[test]
fn a_damaged_log_is_an_error_and_foreign_entries_are_ignored() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("lost+found")).unwrap();
    fs::write(dir.path().join(".healthz"), b"").unwrap();
    let (mut store, rooms) = Store::open(dir.path()).unwrap();
    assert_eq!(rooms.len(), 0);
    store.apply(&keyring(1)).unwrap();
    let room = dir.path().join(room_hex(ROOM));
    fs::write(room.join(LOG), [1, 0, 0, 0, 0, 0, 0, 0, 9, 0, 0, 0, 0]).unwrap();
    assert!(matches!(
        Store::open(dir.path()),
        Err(StoreError::Damaged(_))
    ));
}

#[test]
fn a_room_without_a_complete_keyring_entry_is_not_a_room() {
    let dir = tempfile::tempdir().unwrap();
    let room = dir.path().join(room_hex(ROOM));
    fs::create_dir(&room).unwrap();
    fs::write(room.join(KEYRING), &keyring_header()[..2]).unwrap();
    assert_eq!(reopen(dir.path()).1.len(), 0);
    let (mut store, _) = Store::open(dir.path()).unwrap();
    store.apply(&keyring(5)).unwrap();
    assert_eq!(reopen(dir.path()).1[0].keyring, vec![vec![5; 70]]);
}

/// ADR 1zr0 decision 6: a relay restored from the scan holds no envelope in memory, and every
/// indexed envelope reads back at its place.
#[test]
fn a_restored_room_holds_no_envelope_in_memory() {
    use crate::hub::hub_tests::{genesis, identity, sealed};
    use curvyo_crypto_core::EnvelopeKind;
    let dir = tempfile::tempdir().unwrap();
    let room = RoomId([0x6d; 16]);
    let (mut store, _) = Store::open(dir.path()).unwrap();
    let ops = [
        StoreOp::Keyring {
            room,
            entry: genesis(&identity(), room),
        },
        StoreOp::Record {
            room,
            record: StoredRecord {
                seq: 1,
                kind: RecordKind::Update,
                envelope: sealed(EnvelopeKind::Update, None, 1, 50),
            },
        },
        StoreOp::Snapshot {
            room,
            covers_seq: 1,
            envelope: sealed(EnvelopeKind::Snapshot, Some(&identity()), 2, 70),
        },
        StoreOp::Record {
            room,
            record: StoredRecord {
                seq: 2,
                kind: RecordKind::Asset,
                envelope: sealed(EnvelopeKind::Asset, None, 3, 90),
            },
        },
    ];
    for op in &ops {
        store.apply(op).unwrap();
    }
    let (store, rooms) = reopen(dir.path());
    let relay = Relay::restore_index(rooms.clone()).unwrap();
    assert_eq!(relay.room(&room).unwrap().head_seq(), 2);
    let StoreOp::Snapshot { envelope, .. } = &ops[2] else {
        unreachable!()
    };
    let part = StoredRead::Part {
        covers_seq: 1,
        index: 0,
    };
    assert_eq!(&store.read(room, part).unwrap(), envelope);
    let StoreOp::Record { record, .. } = &ops[3] else {
        unreachable!()
    };
    let read = StoredRead::Record {
        seq: 2,
        kind: RecordKind::Asset,
    };
    assert_eq!(store.read(room, read).unwrap(), record.envelope);
    let missing = StoredRead::Part {
        covers_seq: 9,
        index: 0,
    };
    assert!(matches!(
        store.read(room, missing),
        Err(StoreError::Missing(_))
    ));
}

#[test]
fn room_names_are_hex() {
    assert_eq!(room_hex(RoomId([0x0f; 16])), "0f".repeat(16));
    assert_eq!(room_from_hex(&room_hex(ROOM)), Some(ROOM));
    assert_eq!(room_from_hex("AB".repeat(16).as_str()), None);
    assert_eq!(room_from_hex("lost+found"), None);
}

/// ADR 17n3 decision 7: a deletion writes the empty tombstone, then removes the room's directory;
/// `tombstones/` exists only after it; a restart reads the id back and the room is gone.
#[test]
fn a_deleted_room_leaves_an_empty_tombstone_and_nothing_else() {
    let dir = tempfile::tempdir().unwrap();
    let (mut store, _) = Store::open(dir.path()).unwrap();
    store.apply(&keyring(1)).unwrap();
    store.apply(&record(1, RecordKind::Update, 5)).unwrap();
    assert!(!dir.path().join(TOMBSTONES).exists());
    assert!(store.delete_room(ROOM).unwrap().is_none());
    let mark = dir.path().join(TOMBSTONES).join(room_hex(ROOM));
    assert_eq!(fs::read(&mark).unwrap(), Vec::<u8>::new());
    assert!(!dir.path().join(room_hex(ROOM)).exists());
    let (store, rooms) = reopen(dir.path());
    assert_eq!(rooms.len(), 0);
    assert_eq!(store.tombstones(), [ROOM]);
}

/// A failure before the commit point (here: `tombstones` is a file, not a directory) is an error,
/// leaves no tombstone and leaves the room as it was.
#[test]
fn a_deletion_that_cannot_write_its_tombstone_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (mut store, _) = Store::open(dir.path()).unwrap();
    store.apply(&keyring(1)).unwrap();
    fs::write(dir.path().join(TOMBSTONES), b"in the way").unwrap();
    assert!(store.delete_room(ROOM).is_err());
    assert!(dir.path().join(room_hex(ROOM)).join(KEYRING).exists());
    let (store, rooms) = reopen_ignoring_blocker(dir.path());
    assert_eq!(rooms.len(), 1);
    assert_eq!(store.tombstones(), []);
}

fn reopen_ignoring_blocker(root: &Path) -> (Store, Vec<RoomIndex>) {
    fs::remove_file(root.join(TOMBSTONES)).unwrap();
    reopen(root)
}
