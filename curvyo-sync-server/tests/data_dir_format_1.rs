//! A data directory written by the relay before the cloud (plan task A4, criterion 14): the
//! fixture `tests/fixtures/data-dir-format-1/` was written by the `main` binary of 2026-12-11
//! (`de7e9a50c`) before the store changed; its two rooms' epoch keys are in
//! `data-dir-format-1.keys` (test keys, worthless). The new server opens it as is, adds only its
//! marker and lock, and the rooms' devices sync on; a directory of a newer format and a second
//! process are refused. Since plan task B1.0 the current format is 3: the unmarked fixture is opened
//! as is and marked 3, a directory marked 1 (cloud slices a1 to a3) or 2 (slice a4) is migrated by
//! rewriting its marker alone, and format 4 is refused. Since plan stage 1 of c2/c3 the current
//! format is 4: 1, 2 and 3 migrate by their marker and format 5 is refused. Since stage d2a of
//! slice d (task D2a.4) the current format is 5: 1 to 4 migrate by their marker (the golden
//! format 4 directory `data-dir-format-4-tagged/` opens byte-identical but the marker) and format
//! 6 is refused.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use curvyo_crypto_core::EpochKey;
use curvyo_crypto_core::keyring::decode_log;
use curvyo_document_core::{Length, Point, RectBounds};
use curvyo_sync_core::{RoomId, SessionEvent, SessionStart};
use curvyo_sync_server::{LOCK, MARKER, room_hex};
use support::{Captured, Device, run_until, start};

const ROOMS: [(u8, RoomId); 2] = [(1, RoomId([0xa1; 16])), (2, RoomId([0xb2; 16]))];

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/data-dir-format-1")
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for item in fs::read_dir(from).unwrap() {
        let path = item.unwrap().path();
        let target = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copy_dir(&path, &target);
        } else {
            fs::copy(&path, &target).unwrap();
        }
    }
}

/// Every file under `dir`, by its path relative to `dir`, with its bytes.
fn files(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for item in fs::read_dir(dir).unwrap() {
            let path = item.unwrap().path();
            if path.file_name().is_some_and(|n| n == "admin.sock") {
                continue;
            }
            if path.is_dir() {
                walk(root, &path, out);
            } else {
                let relative = path.strip_prefix(root).unwrap().to_owned();
                out.insert(relative, fs::read(&path).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

/// The epoch key recorded for device `name` ("a" or "b").
fn epoch_key(name: &str) -> EpochKey {
    let keys = fs::read_to_string(fixture().with_extension("keys")).unwrap();
    let line = keys
        .lines()
        .find(|l| l.starts_with(&format!("{name} 0 ")))
        .unwrap();
    let hex = line.rsplit(' ').next().unwrap();
    let mut bytes = [0; 32];
    for (i, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap();
    }
    EpochKey::from_bytes(bytes)
}

/// Criterion 14: the fixture opens as is; every room file is byte-identical after the start and
/// after a sync; the only new files are the marker and the lock; each room's device reconnects
/// with its stored keys, receives the snapshot and the records, and its next edit is stored.
#[tokio::test(flavor = "multi_thread")]
async fn a_format_1_directory_opens_as_is_and_its_rooms_sync_on() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture(), dir.path());
    let before = files(dir.path());
    let log = Captured::default();
    let server = start("127.0.0.1:0".parse().unwrap(), dir.path(), &log).await;
    let printed = String::from_utf8(log.bytes()).unwrap();
    assert!(
        printed.contains("data directory opened as is, format 5"),
        "{printed}"
    );
    let after = files(dir.path());
    let added: Vec<&PathBuf> = after.keys().filter(|p| !before.contains_key(*p)).collect();
    assert_eq!(added, vec![&PathBuf::from(MARKER), &PathBuf::from(LOCK)]);
    assert_eq!(after[&PathBuf::from(MARKER)], b"format = 5\n");
    assert!(
        !dir.path().join("tombstones").exists(),
        "created at the first deletion"
    );
    assert!(
        !dir.path().join("accounts").exists(),
        "created at the first settings change"
    );
    for (path, bytes) in &before {
        assert_eq!(after.get(path), Some(bytes), "{} changed", path.display());
    }

    let url = format!("ws://{}/", server.local_addr());
    for ((n, room), name) in ROOMS.into_iter().zip(["a", "b"]) {
        let keyring = fs::read(dir.path().join(room_hex(room)).join("keyring.log")).unwrap();
        let start = SessionStart::Member {
            keyring: decode_log(&keyring).unwrap(),
            epoch_keys: vec![(0, epoch_key(name))],
        };
        let mut device = Device::start(n, &url, room, start);
        let caught_up = run_until(&mut [&mut device], Duration::from_secs(20), |d| {
            d[0].is_online() && d[0].doc.is_some()
        })
        .await;
        assert!(
            caught_up.is_some(),
            "room {name} syncs: {:?}",
            device.events
        );
        assert!(!device.events.contains(&SessionEvent::UpdateRejected));
        if name == "a" {
            assert_eq!(files(dir.path()), after, "a catch-up writes nothing");
        }
        device.edit(|doc| {
            let _ = doc.create_rect(RectBounds {
                origin: Point::new(1.0, 1.0),
                width: Length::from_mm(2.0),
                height: Length::from_mm(2.0),
            });
        });
        let stored = run_until(&mut [&mut device], Duration::from_secs(10), |d| {
            d[0].events
                .iter()
                .any(|e| matches!(e, SessionEvent::Acked { .. }))
        })
        .await;
        assert!(stored.is_some(), "room {name} stores a new edit");
    }
    server.shutdown().await.unwrap();
}

fn spawn(data: &Path) -> std::process::Child {
    Command::new(env!("CARGO_BIN_EXE_curvyo-sync-server"))
        .args(["--listen", "127.0.0.1:0", "--data", data.to_str().unwrap()])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

/// Waits up to 10 s for `child` to exit; its code, its standard error and its standard output.
fn exited(child: &mut std::process::Child) -> (Option<i32>, String, String) {
    for _ in 0..500 {
        if let Some(status) = child.try_wait().unwrap() {
            let mut err = String::new();
            child
                .stderr
                .take()
                .unwrap()
                .read_to_string(&mut err)
                .unwrap();
            let mut out = String::new();
            if let Some(mut stdout) = child.stdout.take() {
                stdout.read_to_string(&mut out).unwrap();
            }
            return (status.code(), err, out);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = child.kill();
    (None, String::new(), String::new())
}

/// ADR rz9m decision 1: a directory marked with a newer format is refused with its message and
/// nothing in it is touched.
#[test]
fn a_newer_format_is_refused_and_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture(), dir.path());
    fs::write(dir.path().join(MARKER), "format = 6\n").unwrap();
    let before = files(dir.path());
    let mut child = spawn(dir.path());
    let (code, err, out) = exited(&mut child);
    assert_ne!(code, Some(0));
    assert!(
        err.contains("this data directory was written by a newer Curvyo cloud (format 6)"),
        "{err}"
    );
    // The first version checked only the files that were there before and the exit code, so it
    // missed the new `lock` file and the listen line (fix round of PR a1).
    assert!(!out.contains("listening on"), "{out}");
    assert_eq!(
        files(dir.path()),
        before,
        "nothing written, the lock file neither"
    );
}

/// ADR rz9m decision 1 (plan task Q3): the fixture marked `format = 1`, as the cloud slices a1 to
/// a3 left their directories, is migrated to 3 under the lock: every room file is byte-identical
/// afterwards, the marker is the only file that changed, the lock the only one added, the start
/// says what it did, and the rooms' devices sync on.
#[tokio::test(flavor = "multi_thread")]
async fn a_marked_format_1_directory_is_migrated_by_its_marker_alone() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture(), dir.path());
    fs::write(dir.path().join(MARKER), "format = 1\n").unwrap();
    let before = files(dir.path());
    let log = Captured::default();
    let server = start("127.0.0.1:0".parse().unwrap(), dir.path(), &log).await;
    let printed = String::from_utf8(log.bytes()).unwrap();
    assert!(
        printed.contains(
            "data directory migrated from format 1 to format 5: only its marker was rewritten"
        ),
        "{printed}"
    );
    let after = files(dir.path());
    let added: Vec<&PathBuf> = after.keys().filter(|p| !before.contains_key(*p)).collect();
    assert_eq!(added, vec![&PathBuf::from(LOCK)]);
    assert_eq!(after[&PathBuf::from(MARKER)], b"format = 5\n");
    for (path, bytes) in before
        .iter()
        .filter(|(p, _)| p.as_path() != Path::new(MARKER))
    {
        assert_eq!(after.get(path), Some(bytes), "{} changed", path.display());
    }
    let url = format!("ws://{}/", server.local_addr());
    let (n, room) = ROOMS[0];
    let keyring = fs::read(dir.path().join(room_hex(room)).join("keyring.log")).unwrap();
    let start = SessionStart::Member {
        keyring: decode_log(&keyring).unwrap(),
        epoch_keys: vec![(0, epoch_key("a"))],
    };
    let mut device = Device::start(n, &url, room, start);
    let caught_up = run_until(&mut [&mut device], Duration::from_secs(20), |d| {
        d[0].is_online() && d[0].doc.is_some()
    })
    .await;
    assert!(
        caught_up.is_some(),
        "the room syncs on: {:?}",
        device.events
    );
    server.shutdown().await.unwrap();
}

/// ADR rz9m note 2026-12-14 (plan task B1.0): a directory of slice a4 (marked `format = 2`, with
/// `accounts/accounts.json` of the a4 text and a tombstone) is migrated to 3 by its marker alone:
/// the settings file, the tombstone and every room file are byte-identical afterwards, the lock
/// is the only file added, and the start says what it did. No `sessions.json` or `audit.log` is
/// created.
#[tokio::test(flavor = "multi_thread")]
async fn a_marked_format_2_directory_is_migrated_by_its_marker_alone() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture(), dir.path());
    fs::write(dir.path().join(MARKER), "format = 2\n").unwrap();
    let a4 = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../curvyo-account-core/tests/fixtures/accounts_v1_settings.json");
    fs::create_dir(dir.path().join("accounts")).unwrap();
    fs::copy(a4, dir.path().join("accounts/accounts.json")).unwrap();
    fs::create_dir(dir.path().join("tombstones")).unwrap();
    fs::write(dir.path().join("tombstones").join("c3".repeat(16)), b"").unwrap();
    let before = files(dir.path());
    let log = Captured::default();
    let server = start("127.0.0.1:0".parse().unwrap(), dir.path(), &log).await;
    let printed = String::from_utf8(log.bytes()).unwrap();
    assert!(
        printed.contains(
            "data directory migrated from format 2 to format 5: only its marker was rewritten"
        ),
        "{printed}"
    );
    let after = files(dir.path());
    let added: Vec<&PathBuf> = after.keys().filter(|p| !before.contains_key(*p)).collect();
    assert_eq!(added, vec![&PathBuf::from(LOCK)]);
    assert_eq!(after[&PathBuf::from(MARKER)], b"format = 5\n");
    for (path, bytes) in before
        .iter()
        .filter(|(p, _)| p.as_path() != Path::new(MARKER))
    {
        assert_eq!(after.get(path), Some(bytes), "{} changed", path.display());
    }
    server.shutdown().await.unwrap();
}

/// ADR rz9m note 2026-12-22 (plan stage 1 of c2/c3): a directory of format 3 (the fixture's rooms,
/// an `accounts/accounts.json` and a tombstone, marked `format = 3`) is migrated to 4 by its
/// marker alone: every other file is byte-identical, the lock is the only file added, no
/// `snapshots/`, `staged/` or `blobs/` is created, and the start prints the line of ux-notes 20.9.
#[tokio::test(flavor = "multi_thread")]
async fn a_marked_format_3_directory_is_migrated_by_its_marker_alone() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture(), dir.path());
    fs::write(dir.path().join(MARKER), "format = 3\n").unwrap();
    let settings = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../curvyo-account-core/tests/fixtures/accounts_v1_settings.json");
    fs::create_dir(dir.path().join("accounts")).unwrap();
    fs::copy(settings, dir.path().join("accounts/accounts.json")).unwrap();
    fs::create_dir(dir.path().join("tombstones")).unwrap();
    fs::write(dir.path().join("tombstones").join("c3".repeat(16)), b"").unwrap();
    let before = files(dir.path());
    let log = Captured::default();
    let server = start("127.0.0.1:0".parse().unwrap(), dir.path(), &log).await;
    let printed = String::from_utf8(log.bytes()).unwrap();
    assert!(
        printed.contains(
            "data directory migrated from format 3 to format 5: only its marker was rewritten"
        ),
        "{printed}"
    );
    let after = files(dir.path());
    let added: Vec<&PathBuf> = after.keys().filter(|p| !before.contains_key(*p)).collect();
    assert_eq!(added, vec![&PathBuf::from(LOCK)]);
    assert_eq!(after[&PathBuf::from(MARKER)], b"format = 5\n");
    for (path, bytes) in before
        .iter()
        .filter(|(p, _)| p.as_path() != Path::new(MARKER))
    {
        assert_eq!(after.get(path), Some(bytes), "{} changed", path.display());
    }
    server.shutdown().await.unwrap();
}

/// ADR rz9m note 2026-12-23 (task D2a.4, criterion 86): the golden format 4 directory with a
/// tagged room, its snapshots and a blob is migrated to 5 by its marker alone: every other file
/// is byte-identical and the lock is the only file added. (Its room files are the store's golden
/// bytes, not a room a server replays, so the directory is opened as the server opens it first.)
#[test]
fn the_format_4_golden_directory_is_migrated_to_5_by_its_marker_alone() {
    let dir = tempfile::tempdir().unwrap();
    let golden =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/data-dir-format-4-tagged");
    copy_dir(&golden, dir.path());
    let before = files(dir.path());
    assert_eq!(before[&PathBuf::from(MARKER)], b"format = 4\n");
    let opened = curvyo_sync_server::DataDir::open(dir.path()).unwrap();
    assert_eq!(
        opened.opened,
        curvyo_sync_server::Opened::Migrated { from: 4 }
    );
    drop(opened);
    let after = files(dir.path());
    let added: Vec<&PathBuf> = after.keys().filter(|p| !before.contains_key(*p)).collect();
    assert_eq!(added, vec![&PathBuf::from(LOCK)]);
    assert_eq!(after[&PathBuf::from(MARKER)], b"format = 5\n");
    for (path, bytes) in before
        .iter()
        .filter(|(p, _)| p.as_path() != Path::new(MARKER))
    {
        assert_eq!(after.get(path), Some(bytes), "{} changed", path.display());
    }
}

/// The same migration on a directory a server replays: the fixture's rooms marked `format = 4`
/// start, print the migration line of format 4 and keep every other byte.
#[tokio::test(flavor = "multi_thread")]
async fn a_marked_format_4_directory_is_migrated_by_its_marker_alone() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture(), dir.path());
    fs::write(dir.path().join(MARKER), "format = 4\n").unwrap();
    let before = files(dir.path());
    let log = Captured::default();
    let server = start("127.0.0.1:0".parse().unwrap(), dir.path(), &log).await;
    let printed = String::from_utf8(log.bytes()).unwrap();
    assert!(
        printed.contains(
            "data directory migrated from format 4 to format 5: only its marker was rewritten"
        ),
        "{printed}"
    );
    server.shutdown().await.unwrap();
    let after = files(dir.path());
    assert_eq!(after[&PathBuf::from(MARKER)], b"format = 5\n");
    for (path, bytes) in before
        .iter()
        .filter(|(p, _)| p.as_path() != Path::new(MARKER))
    {
        assert_eq!(after.get(path), Some(bytes), "{} changed", path.display());
    }
}

/// ADR 1zr0 decision 7: a second process on the same directory is refused while the first runs.
#[cfg(unix)]
#[test]
fn a_second_process_is_refused_by_the_lock() {
    let dir = tempfile::tempdir().unwrap();
    let mut first = spawn(dir.path());
    let mut lines = BufReader::new(first.stdout.take().unwrap()).lines();
    while let Some(Ok(line)) = lines.next() {
        if line.contains("startup scan done") {
            break;
        }
    }
    let mut second = spawn(dir.path());
    let (code, err, out) = exited(&mut second);
    let _ = first.kill();
    let _ = first.wait();
    assert_ne!(code, Some(0));
    assert!(
        !out.contains("listening on"),
        "the second process listened: {out}"
    );
    assert!(
        err.contains("another curvyo-sync-server uses this data directory"),
        "{err}"
    );
}
