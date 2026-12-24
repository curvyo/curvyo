//! Acceptance tests of cloud PR a4 "Room full and delete from server" (`specs/yccg-cloud`,
//! criteria 11, 12, 13, 16 and the a4 part of 17; the guide `docs/guides/sync-server.md`).
//!
//! Written by the tester from the specification and the guide before the implementation was read.
//! Black box: the real `curvyo-sync-server` binary, its admin command over `<data>/admin.sock`,
//! the data directory on disk and plain HTTP on loopback.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_precision_loss,
    clippy::format_collect,
    clippy::collapsible_if,
    clippy::too_many_lines
)]
use std::fs::{self, File};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use curvyo_document_core::{Document, Length, Point, RectBounds};
use curvyo_sync_core::{
    NackReason, RefusalReason, RoomId, SessionError, SessionEvent, SessionStart,
};
use support::{Device, converged, now, run_until};
use tempfile::TempDir;

mod support;

/// The name the tests put into a document (criterion 15's marker, in the name).
const NAME_MARKER: &str = "SECRET-NAME-7731";

/// The server binary built for this test run.
fn server_bin() -> &'static str {
    env!("CARGO_BIN_EXE_curvyo-sync-server")
}

/// A free loopback port (bound and released; the race with another process is accepted).
fn free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind a free port");
    listener.local_addr().expect("local addr").port()
}

/// A running server on its own data directory; killed on drop.
struct Server {
    child: Child,
    port: u16,
    log: PathBuf,
}

impl Server {
    /// Starts the server on `data` with discovery off and waits until `/healthz` answers `ok`.
    fn start(data: &Path, log: &Path) -> Server {
        let port = free_port();
        let out = File::create(log).expect("create the log file");
        let err = out.try_clone().expect("clone the log file");
        let child = Command::new(server_bin())
            .arg("--data")
            .arg(data)
            .arg("--listen")
            .arg(format!("127.0.0.1:{port}"))
            .arg("--discovery")
            .arg("false")
            .stdin(Stdio::null())
            .stdout(Stdio::from(out))
            .stderr(Stdio::from(err))
            .spawn()
            .expect("start curvyo-sync-server");
        let mut server = Server {
            child,
            port,
            log: log.to_path_buf(),
        };
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            if let Some((status, body)) = http_get(port, "/healthz") {
                if status == 200 && body.trim() == "ok" {
                    break;
                }
            }
            if let Ok(Some(status)) = server.child.try_wait() {
                panic!(
                    "server exited early with {status}: {}",
                    read_text(&server.log)
                );
            }
            assert!(Instant::now() < deadline, "server not ready within 30 s");
            sleep(Duration::from_millis(100));
        }
        server
    }

    /// The relay's WebSocket address on loopback.
    fn url(&self) -> String {
        format!("ws://127.0.0.1:{}/", self.port)
    }

    /// Stops the server with SIGTERM (the documented way) and waits for it.
    fn stop(&mut self) {
        let _ = Command::new("kill")
            .arg("-TERM")
            .arg(self.child.id().to_string())
            .status();
        let deadline = Instant::now() + Duration::from_secs(20);
        while Instant::now() < deadline {
            if let Ok(Some(_)) = self.child.try_wait() {
                return;
            }
            sleep(Duration::from_millis(100));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// `GET path` over plain HTTP on loopback; `None` when nothing answers.
fn http_get(port: u16, path: &str) -> Option<(u16, String)> {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n"
    )
    .ok()?;
    let mut raw = String::new();
    stream.read_to_string(&mut raw).ok()?;
    let status = raw
        .lines()
        .next()?
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()?;
    let body = raw.split("\r\n\r\n").nth(1).unwrap_or("").to_string();
    Some((status, body))
}

/// Runs `curvyo-sync-server admin <args> --data <data>` and returns its output.
fn admin(data: &Path, args: &[&str]) -> Output {
    Command::new(server_bin())
        .arg("admin")
        .args(args)
        .arg("--data")
        .arg(data)
        .stdin(Stdio::null())
        .output()
        .expect("run the admin command")
}

fn text(out: &[u8]) -> String {
    String::from_utf8_lossy(out).into_owned()
}

fn read_text(path: &Path) -> String {
    fs::read(path).map(|b| text(&b)).unwrap_or_default()
}

/// A room id as the admin command prints it: 32 hex characters, which no room of this test has.
const UNKNOWN_ROOM: &str = "00000000000000000000000000000a4f";

fn fresh_dirs() -> (TempDir, PathBuf, PathBuf) {
    let root = TempDir::new().expect("temp dir");
    let data = root.path().join("data");
    fs::create_dir(&data).expect("create the data directory");
    let log = root.path().join("server.log");
    (root, data, log)
}

// Criterion 13: the operator's command. The server is running for the commands to reach it.

#[test]
fn a4_c13_admin_rooms_prints_the_header_and_no_names() {
    let (_root, data, log) = fresh_dirs();
    let _server = Server::start(&data, &log);
    let out = admin(&data, &["rooms"]);
    assert_eq!(out.status.code(), Some(0), "stderr: {}", text(&out.stderr));
    let stdout = text(&out.stdout);
    let header = stdout.lines().next().unwrap_or("");
    for column in ["ROOM", "SIZE", "RECORDS", "DEVICES", "LAST ACTIVITY"] {
        assert!(header.contains(column), "header lacks {column}: {header:?}");
    }
}

#[test]
fn a4_c13_admin_settings_lists_both_quotas_and_a_set_survives_a_restart() {
    let (_root, data, log) = fresh_dirs();
    let mut server = Server::start(&data, &log);

    let listed = admin(&data, &["settings"]);
    assert_eq!(
        listed.status.code(),
        Some(0),
        "stderr: {}",
        text(&listed.stderr)
    );
    let listed = text(&listed.stdout).to_lowercase();
    assert!(
        listed.contains("room quota"),
        "room quota not listed: {listed:?}"
    );
    assert!(
        listed.contains("total quota"),
        "total quota not listed: {listed:?}"
    );

    let set = admin(&data, &["settings", "set", "room_quota", "5GB"]);
    assert_eq!(set.status.code(), Some(0), "stderr: {}", text(&set.stderr));
    assert!(
        text(&set.stdout).contains("Room quota is now 5 GB."),
        "answer: {}",
        text(&set.stdout)
    );

    server.stop();
    let _again = Server::start(&data, &log);
    let start_lines = read_text(&log);
    assert!(
        start_lines.contains("room quota 5000000000 bytes"),
        "the restarted server did not read the quota: {start_lines}"
    );
}

#[test]
fn a4_c13_admin_settings_set_refuses_a_quota_below_one_megabyte() {
    let (_root, data, log) = fresh_dirs();
    let _server = Server::start(&data, &log);
    let out = admin(&data, &["settings", "set", "room_quota", "500kB"]);
    assert_ne!(out.status.code(), Some(0), "a 500 kB quota was accepted");
    assert!(
        read_text(&log).contains("room quota 2000000000 bytes"),
        "the quota changed after a refused set"
    );
}

#[test]
fn a4_c13_delete_room_with_a_wrong_confirmation_deletes_nothing_and_exits_2() {
    let (_root, data, log) = fresh_dirs();
    let _server = Server::start(&data, &log);
    let other = "ffffffffffffffffffffffffffffffff";
    let out = admin(&data, &["delete-room", UNKNOWN_ROOM, "--confirm", other]);
    assert_eq!(
        out.status.code(),
        Some(2),
        "exit code; stderr: {}",
        text(&out.stderr)
    );
    let all = format!("{}{}", text(&out.stdout), text(&out.stderr));
    assert!(
        all.contains("The confirmation does not match the room id. Nothing was deleted."),
        "message: {all}"
    );
}

#[test]
fn a4_c13_delete_room_without_the_typed_confirmation_is_refused() {
    let (_root, data, log) = fresh_dirs();
    let _server = Server::start(&data, &log);
    let out = admin(&data, &["delete-room", UNKNOWN_ROOM]);
    assert_ne!(
        out.status.code(),
        Some(0),
        "delete-room ran without --confirm"
    );
}

#[test]
fn a4_c13_delete_room_of_an_unknown_id_says_so_and_exits_1() {
    let (_root, data, log) = fresh_dirs();
    let _server = Server::start(&data, &log);
    let out = admin(
        &data,
        &["delete-room", UNKNOWN_ROOM, "--confirm", UNKNOWN_ROOM],
    );
    assert_eq!(out.status.code(), Some(1), "stderr: {}", text(&out.stderr));
    let all = format!("{}{}", text(&out.stdout), text(&out.stderr));
    assert!(
        all.contains(&format!("No room {UNKNOWN_ROOM} on this server.")),
        "message: {all}"
    );
}

#[test]
fn a4_c13_admin_without_a_running_server_says_so() {
    let (_root, data, _log) = fresh_dirs();
    let out = admin(&data, &["rooms"]);
    assert_eq!(out.status.code(), Some(1), "stderr: {}", text(&out.stderr));
    let all = format!("{}{}", text(&out.stdout), text(&out.stderr));
    assert!(
        all.contains(&format!(
            "No Curvyo cloud is running on {}.",
            data.display()
        )),
        "message: {all}"
    );
}

#[test]
fn a4_c13_admin_socket_is_mode_0600() {
    let (_root, data, log) = fresh_dirs();
    let _server = Server::start(&data, &log);
    let mode = fs::metadata(data.join("admin.sock"))
        .expect("admin.sock exists while the server runs")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, 0o600, "admin.sock mode");
}

// Criterion 13 and the guide: the start line and the log hold no names (the server has none).
#[test]
fn a4_c13_start_line_and_log_hold_no_document_or_device_names() {
    let (_root, data, log) = fresh_dirs();
    let _server = Server::start(&data, &log);
    let _ = admin(&data, &["rooms"]);
    let log_text = read_text(&log);
    assert!(!log_text.contains("SECRET-NAME-"), "marker in the log");
    assert!(
        log_text.contains("listening on"),
        "start line missing: {log_text}"
    );
}

// ---- helpers of the protocol tests (real clients, the real binary) ----------------------------

const TEN_SECONDS: Duration = Duration::from_secs(10);

/// A document with one rectangle named by the marker.
fn marked_doc() -> Document {
    let doc = Document::new(100);
    let id = doc.create_rect(RectBounds {
        origin: Point::new(0.0, 0.0),
        width: Length::from_mm(5.0),
        height: Length::from_mm(5.0),
    });
    doc.rename_node(id, NAME_MARKER).unwrap();
    doc
}

fn plain_doc() -> Document {
    Document::new(100)
}

/// Adds `count` small rectangles in one edit: one record of about `count` times 80 bytes.
fn bulk(device: &mut Device, count: usize) {
    device.edit(|doc| {
        for i in 0..count {
            let _ = doc.create_rect(RectBounds {
                origin: Point::new(i as f64, 0.0),
                width: Length::from_mm(1.0),
                height: Length::from_mm(1.0),
            });
        }
    });
}

fn one_rect(device: &mut Device, x: f64) {
    device.edit(|doc| {
        let _ = doc.create_rect(RectBounds {
            origin: Point::new(x, x),
            width: Length::from_mm(1.0),
            height: Length::from_mm(1.0),
        });
    });
}

fn has(device: &Device, wanted: impl Fn(&SessionEvent) -> bool) -> bool {
    device.events.iter().any(wanted)
}

fn acked(device: &Device) -> usize {
    device
        .events
        .iter()
        .filter(|e| matches!(e, SessionEvent::Acked { .. }))
        .count()
}

fn is_full(event: &SessionEvent) -> bool {
    matches!(
        event,
        SessionEvent::NotStored {
            reason: NackReason::Full,
            ..
        }
    )
}

fn is_store_refusal(event: &SessionEvent) -> bool {
    matches!(
        event,
        SessionEvent::NotStored {
            reason: NackReason::Store,
            ..
        }
    )
}

fn is_deleted(event: &SessionEvent) -> bool {
    matches!(event, SessionEvent::Deleted { .. })
}

/// The room is deleted on the server, as the device learns it: the session's `Deleted` event, or
/// the relay's refusal of the id (`Refused(Deleted)`), which the session reports as `Deleted`.
fn is_deleted_or_refused(event: &SessionEvent) -> bool {
    is_deleted(event) || matches!(event, SessionEvent::Refused(RefusalReason::Deleted))
}

/// The room's directory name: its id in lower-case hex.
fn room_hex(room: RoomId) -> String {
    room.0.iter().map(|b| format!("{b:02x}")).collect()
}

fn room_dir(data: &Path, room: RoomId) -> PathBuf {
    data.join(room_hex(room))
}

/// Every file below `dir`, as (path, bytes); unreadable entries (sockets) are skipped.
fn all_files(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(all_files(&path));
        } else if let Ok(bytes) = fs::read(&path) {
            out.push((path, bytes));
        }
    }
    out
}

fn contains_bytes(haystack: &[u8], needle: &str) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle.as_bytes())
}

/// Waits until `path` no longer exists, up to `limit`; whether it went.
async fn gone_within(path: &Path, limit: Duration) -> bool {
    let deadline = Instant::now() + limit;
    while path.exists() {
        if Instant::now() >= deadline {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    true
}

/// Steps the devices for `span` without a condition.
async fn settle(devices: &mut [&mut Device], span: Duration) {
    let _ = run_until(devices, span, |_| false).await;
}

/// Makes every regular file and directory below `dir` read-only, as a read-only disk would.
fn make_read_only(dir: &Path) {
    set_modes(dir, 0o444, 0o555);
}

/// Gives write permissions back to every file and directory below `dir`.
fn restore(dir: &Path) {
    set_modes(dir, 0o644, 0o755);
}

fn set_modes(dir: &Path, file_mode: u32, dir_mode: u32) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            set_modes(&path, file_mode, dir_mode);
            let _ = fs::set_permissions(&path, fs::Permissions::from_mode(dir_mode));
        } else {
            let _ = fs::set_permissions(&path, fs::Permissions::from_mode(file_mode));
        }
    }
}

/// Restores write permissions when dropped, so the temp dir can be removed after a failure.
struct Writable(PathBuf);

impl Drop for Writable {
    fn drop(&mut self) {
        restore(&self.0);
    }
}

fn http_get_status(port: u16, path: &str) -> Option<u16> {
    http_get(port, path).map(|(status, _)| status)
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().flatten() {
        let path = entry.path();
        let target = to.join(entry.file_name());
        if path.is_dir() {
            copy_dir(&path, &target);
        } else {
            fs::copy(&path, &target).unwrap();
        }
    }
}

// ---- criterion 11: the room quota, through real clients ----------------------------------------

/// Criterion 11: a write over the room quota is refused as "full"; the other device keeps
/// syncing what fits; nothing stored is lost; raising the quota resumes writing without re-pairing.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn a4_c11_a_full_room_refuses_the_write_keeps_what_fits_and_resumes_when_raised() {
    let (_root, data, log) = fresh_dirs();
    let server = Server::start(&data, &log);
    let url = server.url();
    let set = admin(&data, &["settings", "set", "room_quota", "1MB"]);
    assert_eq!(set.status.code(), Some(0), "stderr: {}", text(&set.stderr));

    let room = RoomId([0xa4; 16]);
    let mut a = Device::share(1, &url, room, plain_doc());
    assert!(
        run_until(&mut [&mut a], TEN_SECONDS, |d| d[0].is_online())
            .await
            .is_some(),
        "A comes online"
    );
    let secret = a.session.invite(now().unix_seconds() + 3_600).unwrap();
    let mut b = Device::join(2, &url, secret);
    assert!(
        run_until(&mut [&mut a, &mut b], TEN_SECONDS, converged)
            .await
            .is_some(),
        "B converges with A before the quota is reached"
    );

    // About 40 KB per record until the server refuses one as "room is full".
    for _ in 0..60 {
        bulk(&mut a, 2000);
        settle(&mut [&mut a, &mut b], Duration::from_millis(300)).await;
        if has(&a, is_full) {
            break;
        }
    }
    assert!(
        has(&a, is_full),
        "criterion 11: no write was refused as full"
    );

    // The usage the server reports is the quota, and what is stored fits in it.
    let usage = a.events.iter().rev().find_map(|e| match e {
        SessionEvent::Usage { used, quota } => Some((*used, *quota)),
        _ => None,
    });
    let (used, quota) = usage.expect("criterion 11: the usage is reported to the session");
    assert_eq!(quota, 1_000_000, "the quota set by the admin is reported");
    assert!(used <= quota, "stored {used} bytes over the quota {quota}");

    // The other device keeps syncing what fits: its small edit is acknowledged.
    let acked_before = acked(&b);
    one_rect(&mut b, 9.0);
    let _ = run_until(&mut [&mut a, &mut b], TEN_SECONDS, |d| {
        acked(d[1]) > acked_before
    })
    .await;
    assert!(
        acked(&b) > acked_before,
        "criterion 11: B's small edit was not stored while A's was refused"
    );

    // Raise the quota: A resumes its refused record without re-pairing.
    let raised = admin(&data, &["settings", "set", "room_quota", "5GB"]);
    assert_eq!(
        raised.status.code(),
        Some(0),
        "stderr: {}",
        text(&raised.stderr)
    );
    let resumed = run_until(&mut [&mut a, &mut b], Duration::from_secs(60), converged).await;
    eprintln!("time from the raise to convergence: {resumed:?}");
    assert!(
        resumed.is_some(),
        "criterion 11: after the raise A's and B's documents converge"
    );
    assert!(a.is_online(), "A stayed connected, no re-pairing");
    assert!(
        !has(&a, |e| matches!(e, SessionEvent::Refused(_))),
        "A was refused after the raise"
    );
}

// ---- criterion 12: delete from server, through real clients ------------------------------------

/// Criterion 12: a non-admin is refused; the admin's deletion removes the room's files within 60 s
/// and leaves a tombstone; a stranger who knows the id cannot create the room again; an offline
/// device is told "deleted" on its next connect.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn a4_c12_delete_from_server_removes_files_and_tombstones_the_id() {
    let (_root, data, log) = fresh_dirs();
    let server = Server::start(&data, &log);
    let url = server.url();
    let room = RoomId([0xd7; 16]);
    let mut a = Device::share(1, &url, room, marked_doc());
    assert!(
        run_until(&mut [&mut a], TEN_SECONDS, |d| d[0].is_online())
            .await
            .is_some(),
        "A comes online"
    );
    let secret = a.session.invite(now().unix_seconds() + 3_600).unwrap();
    let mut b = Device::join(2, &url, secret);
    assert!(
        run_until(&mut [&mut a, &mut b], TEN_SECONDS, converged)
            .await
            .is_some(),
        "B converges"
    );
    let dir = room_dir(&data, room);
    assert!(
        dir.join("keyring.log").exists(),
        "the room has its keyring before"
    );
    assert!(dir.join("log").exists(), "the room has its log before");

    // A non-admin is refused by the session before anything is sent.
    assert_eq!(
        b.session.delete_room(),
        Err(SessionError::NotAdmin),
        "criterion 12: a non-admin is refused"
    );
    assert!(dir.exists(), "a refused deletion removed the room");

    // B goes offline and keeps its keys for its return.
    let b_keyring = b.session.keyring_entries();
    let b_keys = b.session.epoch_keys();
    drop(b);
    settle(&mut [&mut a], Duration::from_millis(300)).await;

    // The admin deletes the room.
    a.session.delete_room().expect("the admin may delete");
    assert!(
        run_until(&mut [&mut a], TEN_SECONDS, |d| has(d[0], is_deleted))
            .await
            .is_some(),
        "criterion 12: A is told the room is deleted"
    );
    assert!(
        gone_within(&dir, Duration::from_secs(60)).await,
        "criterion 12: the room's directory is still there after 60 s"
    );
    let leftovers: Vec<String> = fs::read_dir(&dir)
        .map(|r| {
            r.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    assert!(leftovers.is_empty(), "files left: {leftovers:?}");
    assert!(
        data.join("tombstones").join(room_hex(room)).exists(),
        "the id leaves a tombstone (guide: tombstones/<room id>)"
    );

    // A stranger who knows the id cannot create the room again.
    let mut stranger = Device::share(9, &url, room, plain_doc());
    let refused = run_until(&mut [&mut stranger], TEN_SECONDS, |d| {
        has(d[0], is_deleted_or_refused)
    })
    .await
    .is_some();
    eprintln!(
        "stranger events: {:?}; close codes: {:?}",
        stranger.events, stranger.close_codes
    );
    assert!(
        refused,
        "criterion 12: the stranger is not refused with deleted"
    );
    settle(&mut [&mut stranger], Duration::from_secs(2)).await;
    assert!(
        !dir.exists(),
        "the stranger re-created the room's directory"
    );

    // The offline device is told "deleted" on its next connect.
    let mut returning = Device::start(
        2,
        &url,
        room,
        SessionStart::Member {
            keyring: b_keyring,
            epoch_keys: b_keys,
        },
    );
    assert!(
        run_until(&mut [&mut returning], TEN_SECONDS, |d| has(
            d[0],
            is_deleted_or_refused
        ))
        .await
        .is_some(),
        "criterion 12: the offline device is told deleted on its next connect"
    );
}

// ---- criterion 13: the command reaches a room, and no name leaves the server -------------------

/// Criterion 13: the admin command lists the room with id, size, records, devices and last
/// activity; the command output, the log and every file of the data directory hold no marker.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn a4_c13_admin_rooms_lists_the_room_and_no_marker_reaches_disk_or_output() {
    let (_root, data, log) = fresh_dirs();
    let server = Server::start(&data, &log);
    let url = server.url();
    let room = RoomId([0x13; 16]);
    let mut a = Device::share(1, &url, room, marked_doc());
    assert!(
        run_until(&mut [&mut a], TEN_SECONDS, |d| d[0].is_online())
            .await
            .is_some(),
        "A comes online"
    );
    let secret = a.session.invite(now().unix_seconds() + 3_600).unwrap();
    let mut b = Device::join(2, &url, secret);
    assert!(
        run_until(&mut [&mut a, &mut b], TEN_SECONDS, converged)
            .await
            .is_some(),
        "B converges"
    );
    one_rect(&mut a, 3.0);
    assert!(
        run_until(&mut [&mut a, &mut b], TEN_SECONDS, converged)
            .await
            .is_some(),
        "the second edit reaches B"
    );

    let out = admin(&data, &["rooms"]);
    assert_eq!(out.status.code(), Some(0), "stderr: {}", text(&out.stderr));
    let stdout = text(&out.stdout);
    let hex = room_hex(room);
    let row = stdout
        .lines()
        .find(|l| l.starts_with(&hex))
        .unwrap_or_else(|| panic!("criterion 13: the room is not listed: {stdout}"));
    assert!(
        row.contains("kB") || row.contains("MB") || row.contains(" B"),
        "no size in the row: {row}"
    );
    assert!(
        row.contains('-') && row.contains(':'),
        "no last activity (date and time) in the row: {row}"
    );

    let output = format!("{stdout}{}", text(&out.stderr));
    assert!(
        !output.contains(NAME_MARKER),
        "the marker reached the admin output"
    );
    let hits: Vec<PathBuf> = all_files(&data)
        .into_iter()
        .filter(|(_, bytes)| contains_bytes(bytes, NAME_MARKER))
        .map(|(p, _)| p)
        .collect();
    assert!(
        hits.is_empty(),
        "criterion 15: the marker is in the data directory: {hits:?}"
    );
    assert!(
        !read_text(&log).contains(NAME_MARKER),
        "the marker is in the log"
    );
}

/// Criterion 13: `delete-room` with the right confirmation deletes the named room, and a device
/// connected to it is told.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn a4_c13_admin_delete_room_with_the_confirmation_deletes_and_tells_devices() {
    let (_root, data, log) = fresh_dirs();
    let server = Server::start(&data, &log);
    let url = server.url();
    let room = RoomId([0x5e; 16]);
    let mut a = Device::share(1, &url, room, marked_doc());
    assert!(
        run_until(&mut [&mut a], TEN_SECONDS, |d| d[0].is_online())
            .await
            .is_some(),
        "A comes online"
    );
    let hex = room_hex(room);
    let out = admin(&data, &["delete-room", &hex, "--confirm", &hex]);
    assert_eq!(out.status.code(), Some(0), "stderr: {}", text(&out.stderr));
    let said = text(&out.stdout);
    assert!(
        said.contains(&format!("Deleted room {hex} ("))
            && said.contains("Its devices are told when they connect."),
        "answer: {said}"
    );
    assert!(
        run_until(&mut [&mut a], TEN_SECONDS, |d| has(d[0], is_deleted))
            .await
            .is_some(),
        "criterion 13: the connected device is told"
    );
    assert!(
        gone_within(&room_dir(&data, room), Duration::from_secs(60)).await,
        "the room's directory is still there after 60 s"
    );
}

// ---- criterion 16: read-only disk ---------------------------------------------------------------

/// Criterion 16: with the data directory read-only, a write is answered "the server cannot store";
/// the server stays up and a returning device still reads the stored content.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn a4_c16_read_only_data_refuses_the_write_and_the_server_keeps_serving_reads() {
    let (_root, data, log) = fresh_dirs();
    let mut server = Server::start(&data, &log);
    let url = server.url();
    let room = RoomId([0x16; 16]);
    let mut a = Device::share(1, &url, room, marked_doc());
    assert!(
        run_until(&mut [&mut a], TEN_SECONDS, |d| d[0].is_online())
            .await
            .is_some(),
        "A comes online"
    );
    let secret = a.session.invite(now().unix_seconds() + 3_600).unwrap();
    let mut b = Device::join(2, &url, secret);
    assert!(
        run_until(&mut [&mut a, &mut b], TEN_SECONDS, converged)
            .await
            .is_some(),
        "B converges before the disk goes read-only"
    );
    let before = b.doc().export_json().unwrap();
    let keyring = b.session.keyring_entries();
    let keys = b.session.epoch_keys();
    drop(b);
    settle(&mut [&mut a], Duration::from_millis(300)).await;

    let _restore = Writable(data.clone());
    make_read_only(&data);
    one_rect(&mut a, 5.0);
    assert!(
        run_until(&mut [&mut a], TEN_SECONDS, |d| has(d[0], is_store_refusal))
            .await
            .is_some(),
        "criterion 16: the writer is not told the server cannot store"
    );
    assert!(
        server.child.try_wait().unwrap().is_none(),
        "criterion 16: the server stopped"
    );
    assert!(
        http_get_status(server.port, "/healthz").is_some(),
        "criterion 16: the server does not answer"
    );

    let mut reader = Device::start(
        2,
        &url,
        room,
        SessionStart::Member {
            keyring,
            epoch_keys: keys,
        },
    );
    assert!(
        run_until(&mut [&mut reader], TEN_SECONDS, |d| d[0].is_online())
            .await
            .is_some(),
        "criterion 16: a read is not served"
    );
    let _ = run_until(&mut [&mut reader], Duration::from_secs(5), |d| {
        d[0].doc
            .as_ref()
            .is_some_and(|doc| doc.export_json().unwrap() == before)
    })
    .await;
    assert!(
        reader
            .doc
            .as_ref()
            .is_some_and(|doc| doc.export_json().unwrap() == before),
        "criterion 16: the stored content is not what a returning device reads"
    );
}

// ---- the data directory's format (the guide's upgrade note) --------------------------------------

/// The guide: a directory marked `format = 1` is migrated at the start: its marker is rewritten to
/// format 3 and nothing else is changed; the start line says so.
#[test]
fn a4_guide_format_1_directory_is_migrated_by_its_marker_alone() {
    let root = TempDir::new().unwrap();
    let data = root.path().join("data");
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/data-dir-format-1");
    copy_dir(&fixture, &data);
    fs::write(data.join("curvyo-data.toml"), "format = 1\n").unwrap();
    let before = all_files(&data);
    let log = root.path().join("server.log");
    let _server = Server::start(&data, &log);
    let marker = fs::read_to_string(data.join("curvyo-data.toml")).unwrap();
    assert!(marker.contains("format = 5"), "marker: {marker}");
    assert!(
        read_text(&log).contains(
            "data directory migrated from format 1 to format 5: only its marker was rewritten"
        ),
        "the start line: {}",
        read_text(&log)
    );
    for (path, bytes) in before {
        if path.ends_with("curvyo-data.toml") || path.ends_with("lock") {
            continue;
        }
        assert_eq!(
            fs::read(&path).unwrap(),
            bytes,
            "{} was changed",
            path.display()
        );
    }
}

/// The guide: a directory written by a newer format is refused, and nothing in it changes.
#[test]
fn a4_guide_a_newer_format_directory_is_refused_unchanged() {
    let root = TempDir::new().unwrap();
    let data = root.path().join("data");
    fs::create_dir(&data).unwrap();
    fs::write(data.join("curvyo-data.toml"), "format = 6\n").unwrap();
    let before = all_files(&data);
    let out = Command::new(server_bin())
        .arg("--data")
        .arg(&data)
        .arg("--listen")
        .arg(format!("127.0.0.1:{}", free_port()))
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_ne!(out.status.code(), Some(0), "a newer directory was opened");
    let all = format!("{}{}", text(&out.stdout), text(&out.stderr));
    assert!(
        all.contains("written by a newer Curvyo cloud (format 6)"),
        "message: {all}"
    );
    assert_eq!(all_files(&data), before, "the refused directory changed");
}

// ---- the guide's text for this PR -----------------------------------------------------------------

/// The guide names the commands, the defaults and the statements of this PR; the commands are the
/// ones the tests above run.
#[test]
fn a4_guide_describes_quota_deletion_the_admin_command_and_the_format_2_upgrade() {
    // The guide was split into four in stage e3 (criterion 106); the text is in the four.
    let guide: String = [
        "sync-server",
        "cloud-operations",
        "cloud-accounts",
        "connector",
    ]
    .iter()
    .map(|g| {
        fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../docs/guides/{g}.md")),
        )
        .unwrap()
    })
    .collect();
    for wanted in [
        "## Room size, quotas and the admin command",
        "## Deleting a room",
        "### Upgrading the data directory (format 1, 2, 3 or 4 to 5)",
        "curvyo-sync-server admin rooms",
        "curvyo-sync-server admin delete-room <room id> --confirm <room id>",
        "curvyo-sync-server admin settings set room_quota 5GB",
        "2 GB per room",
        "tombstones/",
        "data directory migrated from format 1 to format 5: only its marker was rewritten",
        "the server cannot store",
    ] {
        assert!(guide.contains(wanted), "the guide lacks: {wanted}");
    }
}

/// The helpers that the read-only test relies on: a marker is found, and permissions can be
/// taken away and given back.
#[test]
fn a4_helpers_find_the_marker_and_toggle_permissions() {
    let root = TempDir::new().unwrap();
    let file = root.path().join("f");
    fs::write(&file, NAME_MARKER).unwrap();
    assert!(contains_bytes(&fs::read(&file).unwrap(), NAME_MARKER));
    assert!(!contains_bytes(b"no marker here", NAME_MARKER));
    make_read_only(root.path());
    assert!(
        fs::write(&file, b"x").is_err(),
        "the read-only helper left the file writable"
    );
    restore(root.path());
    fs::write(&file, b"x").unwrap();
}

/// Criterion 12 and UX 7.5: after a deletion the device's local copy can be shared again, and that
/// makes a new room with a new id, which syncs; the deleted id stays refused.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn a4_c12_sharing_again_after_a_deletion_makes_a_new_room() {
    let (_root, data, log) = fresh_dirs();
    let server = Server::start(&data, &log);
    let url = server.url();
    let old = RoomId([0x0c; 16]);
    let mut a = Device::share(1, &url, old, marked_doc());
    assert!(
        run_until(&mut [&mut a], TEN_SECONDS, |d| d[0].is_online())
            .await
            .is_some(),
        "A comes online"
    );
    a.session.delete_room().expect("the admin may delete");
    assert!(
        run_until(&mut [&mut a], TEN_SECONDS, |d| has(d[0], is_deleted))
            .await
            .is_some(),
        "A is told the room is deleted"
    );
    assert!(
        gone_within(&room_dir(&data, old), Duration::from_secs(60)).await,
        "the old room's directory is still there after 60 s"
    );

    // The local copy is kept (the replica still reads) and is shared again under a new id.
    let kept = a.doc().export_json().unwrap();
    assert!(!kept.is_empty(), "the local copy is gone");
    let new = RoomId([0x0d; 16]);
    let mut again = Device::share(1, &url, new, marked_doc());
    assert!(
        run_until(&mut [&mut again], TEN_SECONDS, |d| d[0].is_online())
            .await
            .is_some(),
        "criterion 12: the shared-again room comes online"
    );
    assert!(
        room_dir(&data, new).exists(),
        "the new room has no directory"
    );
    assert!(
        !room_dir(&data, old).exists(),
        "the deleted room came back under its id"
    );
}
