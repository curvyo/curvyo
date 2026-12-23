//! The store's tagged files of data directory format 4 (ADR rz9m and ADR 17n3 notes 2026-12-22):
//! log kinds 2 and 3, `snapshots/`, `blobs/`, per-tag pruning and compaction, a crash during a
//! compaction, and the golden directory `tests/fixtures/data-dir-format-4-tagged/`.

use std::collections::BTreeMap;

use curvyo_sync_core::{RecordKind, StoredRecord, StreamTag};

use super::*;
use crate::stream_files::tag_hex;

const ROOM: RoomId = RoomId([0xab; 16]);
const T1: StreamTag = [0x11; 16];
const T2: StreamTag = [0x22; 16];
const ZERO: StreamTag = [0; 16];

fn record(seq: u64, tag: StreamTag, kind: RecordKind, fill: u8) -> StoreOp {
    let record = StoredRecord {
        seq,
        kind,
        envelope: vec![fill; 40],
    };
    if tag == ZERO {
        StoreOp::Record { room: ROOM, record }
    } else {
        StoreOp::TaggedRecord {
            room: ROOM,
            tag,
            record,
        }
    }
}

fn tag_snapshot(tag: StreamTag, covers_seq: u64, fill: u8) -> [StoreOp; 2] {
    [
        StoreOp::TaggedSnapshotPart {
            room: ROOM,
            tag,
            covers_seq,
            index: 0,
            envelope: vec![fill; 30],
        },
        StoreOp::TaggedSnapshotParts {
            room: ROOM,
            tag,
            covers_seq,
            count: 1,
        },
    ]
}

fn write(root: &Path, ops: &[StoreOp]) -> Store {
    let (mut store, _) = Store::open(root).unwrap();
    store
        .apply(&StoreOp::Keyring {
            room: ROOM,
            entry: vec![1; 70],
        })
        .unwrap();
    for op in ops {
        store.apply(op).unwrap();
    }
    store
}

fn room_index(root: &Path) -> (Store, RoomIndex) {
    let (store, mut rooms) = Store::open(root).unwrap();
    assert_eq!(rooms.len(), 1);
    (store, rooms.remove(0))
}

fn tagged_seqs(index: &RoomIndex) -> Vec<(u64, StreamTag)> {
    index.records.iter().map(|r| (r.seq, r.tag)).collect()
}

fn log_len(root: &Path) -> u64 {
    fs::metadata(root.join(room_hex(ROOM)).join(LOG))
        .unwrap()
        .len()
}

/// Tagged records go to `log` as kinds 2 and 3 with their tag; blobs to `blobs/<tag hex>`; all of
/// it reads back after a restart.
#[test]
fn tagged_records_and_blobs_read_back() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = write(
        dir.path(),
        &[
            record(1, ZERO, RecordKind::Update, 1),
            record(2, T1, RecordKind::Update, 2),
            record(3, T2, RecordKind::Asset, 3),
        ],
    );
    store
        .apply(&StoreOp::Blob {
            room: ROOM,
            tag: T2,
            envelope: vec![9; 12],
        })
        .unwrap();
    drop(store);
    let log = fs::read(dir.path().join(room_hex(ROOM)).join(LOG)).unwrap();
    assert_eq!(log.len(), (13 + 40) + 2 * (29 + 40));
    assert_eq!(log[8], 0, "untagged update");
    assert_eq!(log[53 + 8], 2, "tagged update");
    assert_eq!(&log[53 + 13..53 + 29], &T1);
    assert_eq!(log[122 + 8], 3, "tagged asset");
    let (store, index) = room_index(dir.path());
    assert_eq!(tagged_seqs(&index), [(1, ZERO), (2, T1), (3, T2)]);
    assert_eq!(index.blobs, [(T2, 12)]);
    let read = |r| store.read(ROOM, r).unwrap();
    assert_eq!(
        read(StoredRead::TaggedRecord {
            tag: T2,
            seq: 3,
            kind: RecordKind::Asset
        }),
        vec![3; 40]
    );
    assert_eq!(read(StoredRead::Blob { tag: T2 }), vec![9; 12]);
    assert!(store.read(ROOM, StoredRead::Blob { tag: T1 }).is_err());
}

/// A tagged snapshot drops only its own stream's records; when the dead records are more than
/// half of the file, `log` is rewritten with the live ones.
#[test]
fn a_tagged_snapshot_prunes_its_stream_and_compacts_the_log() {
    let dir = tempfile::tempdir().unwrap();
    let mut ops = vec![
        record(1, T1, RecordKind::Update, 1),
        record(2, T2, RecordKind::Update, 2),
        record(3, T1, RecordKind::Update, 3),
        record(4, ZERO, RecordKind::Update, 4),
    ];
    ops.extend(tag_snapshot(T1, 3, 0x51));
    let store = write(dir.path(), &ops);
    drop(store);
    assert_eq!(log_len(dir.path()), (29 + 40) + (13 + 40), "compacted");
    let (store, index) = room_index(dir.path());
    assert_eq!(tagged_seqs(&index), [(2, T2), (4, ZERO)]);
    assert_eq!(index.streams.len(), 1);
    assert_eq!(index.streams[0].0, T1);
    assert_eq!(index.streams[0].1.covers_seq, 3);
    assert_eq!(
        store
            .read(
                ROOM,
                StoredRead::TaggedPart {
                    tag: T1,
                    covers_seq: 3,
                    index: 0
                }
            )
            .unwrap(),
        vec![0x51; 30]
    );
    assert!(
        dir.path()
            .join(room_hex(ROOM))
            .join("snapshots")
            .join(tag_hex(&T1))
            .is_file()
    );
    assert!(
        !dir.path()
            .join(room_hex(ROOM))
            .join("staged")
            .join(tag_hex(&T1))
            .exists()
    );
}

/// Dead records under half of the file stay in it until a compaction, but leave the index at
/// once and at every restart; an untagged snapshot leaves tagged records alone.
#[test]
fn scattered_dead_records_wait_and_untagged_snapshots_keep_tagged_records() {
    let dir = tempfile::tempdir().unwrap();
    let mut ops = vec![
        record(1, T2, RecordKind::Update, 1),
        record(2, T1, RecordKind::Update, 2),
        record(3, T2, RecordKind::Update, 3),
        record(4, T2, RecordKind::Update, 4),
        record(5, ZERO, RecordKind::Update, 5),
    ];
    ops.extend(tag_snapshot(T1, 2, 0x52));
    ops.push(StoreOp::Snapshot {
        room: ROOM,
        covers_seq: 5,
        envelope: vec![0x53; 20],
    });
    let store = write(dir.path(), &ops);
    drop(store);
    assert_eq!(
        log_len(dir.path()),
        4 * (29 + 40) + (13 + 40),
        "records 2 and 5 are dead but stay in the file: less than half of it, not a prefix"
    );
    let (store, index) = room_index(dir.path());
    assert_eq!(tagged_seqs(&index), [(1, T2), (3, T2), (4, T2)]);
    assert_eq!(index.snapshot.as_ref().unwrap().covers_seq, 5);
    let read = |seq| {
        store
            .read(
                ROOM,
                StoredRead::TaggedRecord {
                    tag: T2,
                    seq,
                    kind: RecordKind::Update,
                },
            )
            .unwrap()
    };
    assert_eq!(read(4), vec![4; 40]);
}

/// A crash during a compaction leaves the old `log` and a `log.tmp` (or the new `log`): the
/// start removes the temporary files of `log`, `snapshots/` and `blobs/` and the staged parts,
/// and the index is the same as before.
#[test]
fn a_crash_during_compaction_leaves_the_old_log() {
    let dir = tempfile::tempdir().unwrap();
    let mut ops = vec![
        record(1, T2, RecordKind::Update, 1),
        record(2, T1, RecordKind::Update, 2),
        record(3, T2, RecordKind::Update, 3),
    ];
    ops.extend(tag_snapshot(T1, 2, 0x52));
    ops.push(StoreOp::TaggedSnapshotPart {
        room: ROOM,
        tag: T2,
        covers_seq: 3,
        index: 0,
        envelope: vec![7; 10],
    });
    drop(write(dir.path(), &ops));
    let (_, before) = room_index(dir.path());
    let room = dir.path().join(room_hex(ROOM));
    fs::write(room.join("log.tmp"), [0xee; 50]).unwrap();
    fs::write(
        room.join("snapshots").join(format!("{}.tmp", tag_hex(&T2))),
        [1; 9],
    )
    .unwrap();
    fs::create_dir_all(room.join("blobs")).unwrap();
    fs::write(
        room.join("blobs").join(format!("{}.tmp", tag_hex(&T2))),
        [1; 9],
    )
    .unwrap();
    let (store, after) = room_index(dir.path());
    assert_eq!(tagged_seqs(&after), tagged_seqs(&before));
    assert_eq!(tagged_seqs(&after), [(1, T2), (3, T2)]);
    assert!(!room.join("log.tmp").exists());
    assert!(!room.join("staged").exists(), "the cut upload is dropped");
    assert_eq!(fs::read_dir(room.join("snapshots")).unwrap().count(), 1);
    assert_eq!(fs::read_dir(room.join("blobs")).unwrap().count(), 0);
    assert_eq!(after.blobs, []);
    drop(store);
}

/// Every file under `dir` with its bytes, by relative path.
fn files(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for item in fs::read_dir(dir).unwrap() {
            let path = item.unwrap().path();
            if path.is_dir() {
                walk(root, &path, out);
            } else {
                out.insert(
                    path.strip_prefix(root).unwrap().to_owned(),
                    fs::read(&path).unwrap(),
                );
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

/// The golden directory of format 4 with a tagged room: this store writes it byte for byte and
/// reads it back; regenerate with `CURVYO_UPDATE_GOLDEN=1`.
#[test]
fn the_format_4_golden_directory_reads_back() {
    let fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/data-dir-format-4-tagged");
    let dir = tempfile::tempdir().unwrap();
    let mut ops = vec![
        record(1, ZERO, RecordKind::Update, 1),
        record(2, T1, RecordKind::Update, 2),
        record(3, T2, RecordKind::Asset, 3),
        record(4, T1, RecordKind::Update, 4),
        record(5, ZERO, RecordKind::Asset, 5),
    ];
    // Two tag snapshots (architect review 1 of c2, note 10): T1's prunes its record 2, T2's
    // covers nothing of it.
    ops.extend(tag_snapshot(T1, 2, 0x51));
    ops.extend(tag_snapshot(T2, 2, 0x52));
    ops.push(StoreOp::Blob {
        room: ROOM,
        tag: T2,
        envelope: vec![9; 12],
    });
    drop(write(dir.path(), &ops));
    fs::write(dir.path().join("curvyo-data.toml"), "format = 4\n").unwrap();
    let written = files(dir.path());
    if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_some() {
        let _ = fs::remove_dir_all(&fixture);
        for (path, bytes) in &written {
            let target = fixture.join(path);
            fs::create_dir_all(target.parent().unwrap()).unwrap();
            fs::write(target, bytes).unwrap();
        }
    }
    assert_eq!(files(&fixture), written, "data-dir-format-4-tagged differs");
    let (store, index) = room_index(&fixture);
    // Log kinds 0 to 3: untagged update and asset, tagged update and asset.
    assert_eq!(
        tagged_seqs(&index),
        [(1, ZERO), (3, T2), (4, T1), (5, ZERO)]
    );
    let kinds: Vec<RecordKind> = index.records.iter().map(|r| r.kind).collect();
    assert_eq!(
        kinds,
        [
            RecordKind::Update,
            RecordKind::Asset,
            RecordKind::Update,
            RecordKind::Asset
        ]
    );
    let streams: Vec<StreamTag> = index.streams.iter().map(|(t, _)| *t).collect();
    assert_eq!(streams, [T1, T2]);
    assert_eq!(index.blobs, [(T2, 12)]);
    assert_eq!(
        store.read(ROOM, StoredRead::Blob { tag: T2 }).unwrap(),
        vec![9; 12]
    );
}

/// Architect review 1 of c2, should 5: a tagged snapshot that covers no record leaves `log` as it
/// is: not copied, not replaced (its inode stays).
#[cfg(unix)]
#[test]
fn a_snapshot_that_prunes_nothing_does_not_rewrite_the_log() {
    use std::os::unix::fs::MetadataExt;
    let dir = tempfile::tempdir().unwrap();
    let ops = [
        record(1, T1, RecordKind::Update, 1),
        record(2, T1, RecordKind::Update, 2),
    ];
    let mut store = write(dir.path(), &ops);
    let log = dir.path().join(room_hex(ROOM)).join(LOG);
    let inode = fs::metadata(&log).unwrap().ino();
    let len = log_len(dir.path());
    for op in tag_snapshot(T2, 2, 9) {
        store.apply(&op).unwrap();
    }
    assert_eq!(fs::metadata(&log).unwrap().ino(), inode, "not rewritten");
    assert_eq!(log_len(dir.path()), len);
}
