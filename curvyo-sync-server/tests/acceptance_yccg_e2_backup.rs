//! `curvyo-sync-server admin backup` and the restore over a real server (`specs/yccg-cloud`
//! criterion 101, plan E2.1): the copy is written while devices write, the command prints UX notes
//! 23.2's lines, refuses a non-empty directory and one inside the data directory, the copy has the
//! data directory's modes, and a server started on the copy brings every device back with no loss
//! and no pairing: every document holds what it held before the restore, and a device that joins
//! afterwards reads all of it. The 20-room run is nightly (`e2_nightly_...`).

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::Duration;

use curvyo_document_core::{Document, Length, NodeId, Point, RectBounds};
use curvyo_sync_core::RoomId;
use support::admin_cli::command;
use support::{Captured, Device, converged, now, run_until, start};

fn rect(doc: &Document, x: f64) -> NodeId {
    doc.create_rect(RectBounds {
        origin: Point::new(x, 0.0),
        width: Length::from_mm(5.0),
        height: Length::from_mm(5.0),
    })
}

/// One room's three devices: `A` shared it, `B` and `W` joined by invite.
struct Room {
    devices: Vec<Device>,
}

impl Room {
    fn all(&mut self) -> Vec<&mut Device> {
        self.devices.iter_mut().collect()
    }
}

async fn settle(rooms: &mut [Room], what: &str) {
    for (r, room) in rooms.iter_mut().enumerate() {
        let mut all = room.all();
        let done = run_until(&mut all, Duration::from_secs(60), |d| {
            d.iter().all(|x| x.is_online() && x.session.waiting() == 0) && converged(d)
        })
        .await;
        assert!(done.is_some(), "room {r}: {what}");
    }
}

async fn open_rooms(url: &str, count: u8) -> Vec<Room> {
    let mut rooms = Vec::new();
    for r in 0..count {
        let doc = Document::new(100);
        rect(&doc, 0.0);
        let n = 3 * r + 1;
        let mut a = Device::share(n, url, RoomId([0x40 + r; 16]), doc);
        assert!(
            run_until(&mut [&mut a], Duration::from_secs(10), |d| d[0].is_online())
                .await
                .is_some()
        );
        let mut devices = vec![a];
        for joiner in [n + 1, n + 2] {
            let secret = devices[0]
                .session
                .invite(now().unix_seconds() + 3_600)
                .unwrap();
            devices.push(Device::join(joiner, url, secret));
            let mut all: Vec<&mut Device> = devices.iter_mut().collect();
            assert!(
                run_until(&mut all, Duration::from_secs(20), converged)
                    .await
                    .is_some()
            );
        }
        rooms.push(Room { devices });
    }
    rooms
}

/// Every device of every room edits once.
fn edit_all(rooms: &mut [Room], round: u32) {
    for room in rooms.iter_mut() {
        for (i, device) in room.devices.iter_mut().enumerate() {
            let x = f64::from(round) * 10.0 + f64::from(u32::try_from(i).unwrap());
            device.edit(|d| rect(d, x));
        }
    }
}

async fn step_all(rooms: &mut [Room]) {
    for room in rooms.iter_mut() {
        for device in &mut room.devices {
            device.step().await;
        }
    }
}

fn mode(path: &Path) -> u32 {
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

/// The whole run: `count` rooms, a backup under writes, more writes, the restore.
async fn backup_and_restore(count: u8) {
    let data = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let copy = out.path().join("copy");
    let log = Captured::default();
    let server = start("127.0.0.1:0".parse().unwrap(), data.path(), &log).await;
    let addr = server.local_addr();
    let url = format!("ws://{addr}/");
    let mut rooms = open_rooms(&url, count).await;
    edit_all(&mut rooms, 1);
    settle(&mut rooms, "before the backup").await;

    // The backup while every device keeps writing.
    let args = format!("backup {}", copy.display());
    let data_path = data.path().to_owned();
    let backup = tokio::spawn(async move { command(&data_path, &args).await });
    let mut round = 2;
    while !backup.is_finished() {
        edit_all(&mut rooms, round);
        round += 1;
        step_all(&mut rooms).await;
    }
    let (code, stdout, stderr) = backup.await.unwrap();
    assert_eq!(code, 0, "{stdout}{stderr}");
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 2, "{stdout}");
    let rooms_word = if count == 1 { "1 room" } else { "rooms" };
    assert!(
        lines[0].starts_with("Backing up ")
            && lines[0].contains(rooms_word)
            && lines[0].ends_with(&format!(" to {} while serving", copy.display())),
        "{}",
        lines[0]
    );
    assert!(
        lines[1].starts_with(&format!("Backup written: {count} rooms, "))
            && lines[1].contains(", consistent at ")
            && lines[1].ends_with(" UTC"),
        "{}",
        lines[1]
    );
    assert_eq!(mode(&copy), 0o700);
    for entry in walk(&copy) {
        let want = if entry.is_dir() { 0o700 } else { 0o600 };
        assert_eq!(mode(&entry), want, "{}", entry.display());
    }

    // Written after the backup: on the old server only, and on the devices.
    edit_all(&mut rooms, 100);
    settle(&mut rooms, "after the backup").await;
    let before: Vec<Vec<u8>> = rooms
        .iter()
        .map(|room| room.devices[0].doc().export_json().unwrap())
        .collect();
    server.shutdown().await.unwrap();
    for room in &mut rooms {
        let mut all = room.all();
        let gone = run_until(&mut all, Duration::from_secs(10), |d| {
            d.iter().all(|x| !x.is_online())
        })
        .await;
        assert!(gone.is_some(), "every device saw the old server go");
    }

    // The restore: a server on the copy, at the same address.
    let log2 = Captured::default();
    let restored = start(addr, &copy, &log2).await;
    settle(&mut rooms, "after the restore, without pairing").await;
    for (r, room) in rooms.iter().enumerate() {
        for device in &room.devices {
            assert_eq!(
                device.doc().export_json().unwrap(),
                before[r],
                "room {r}: no loss"
            );
        }
    }
    // A device that reads a restored room from its start gets everything.
    for (r, room) in rooms.iter_mut().enumerate() {
        let secret = room.devices[0]
            .session
            .invite(now().unix_seconds() + 3_600)
            .unwrap();
        let n = 200 + u8::try_from(r).unwrap();
        room.devices.push(Device::join(n, &url, secret));
    }
    settle(&mut rooms, "a joiner after the restore").await;
    for (r, room) in rooms.iter().enumerate() {
        let joiner = room.devices.last().unwrap();
        assert_eq!(joiner.doc().export_json().unwrap(), before[r], "room {r}");
    }
    restored.shutdown().await.unwrap();
}

fn walk(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(walk(&path));
        }
        found.push(path);
    }
    found
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn e2_backup_under_writes_and_a_restore_without_loss_or_pairing() {
    backup_and_restore(2).await;
}

/// Plan E2.1: 20 rooms under writes, three devices each (nightly: it runs longer than 10 s).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn e2_nightly_twenty_rooms_under_writes_restore_with_every_document_equal() {
    backup_and_restore(20).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn e2_a_directory_that_is_not_empty_or_inside_the_data_directory_is_refused() {
    let data = tempfile::tempdir().unwrap();
    let log = Captured::default();
    let server = start("127.0.0.1:0".parse().unwrap(), data.path(), &log).await;
    let out = tempfile::tempdir().unwrap();
    std::fs::write(out.path().join("old"), "x").unwrap();
    let (code, stdout, stderr) =
        command(data.path(), &format!("backup {}", out.path().display())).await;
    assert_eq!((code, stdout.as_str()), (1, ""));
    assert_eq!(
        stderr,
        format!(
            "{} is not empty. Choose an empty directory.\n",
            out.path().display()
        )
    );
    let inside = data.path().join("copy");
    let (code, _, stderr) = command(data.path(), &format!("backup {}", inside.display())).await;
    assert_eq!(code, 1);
    assert_eq!(
        stderr,
        format!(
            "{} is inside the data directory. Choose a directory outside it.\n",
            inside.display()
        )
    );
    assert!(!inside.exists(), "nothing was written");
    server.shutdown().await.unwrap();
}
