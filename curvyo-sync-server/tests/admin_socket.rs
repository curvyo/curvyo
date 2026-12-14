//! The operator's admin socket and command over a real server (plan task Q4, criteria 12 and 13,
//! ADR 1zr0 note 2026-12-13 decision 5): the socket is `0600`, answers one JSON line with one JSON
//! line, lists ids, sizes and counts and nothing else, deletes a room, changes a quota that is in
//! force at once and survives a restart; the command refuses a wrong confirmation locally.

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use curvyo_document_core::Document;
use curvyo_sync_core::{NackReason, RecordKind, RoomId, SessionEvent};
use curvyo_sync_server::{ADMIN_SOCKET, room_hex};
use support::{Captured, Device, run_until, start};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixStream;

const ROOM_A: RoomId = RoomId([0xa1; 16]);
const ROOM_B: RoomId = RoomId([0xb2; 16]);
/// Text a device keeps in its documents and pushes: no admin output may hold it.
const NAME_MARKER: &str = "ZQX-NAME-7731";
const CONTENT_MARKER: &[u8] = b"ZQX-CONTENT-4242";

/// One request line over the socket; the one reply line.
async fn line(data: &Path, request: &str) -> String {
    let mut stream = UnixStream::connect(data.join(ADMIN_SOCKET)).await.unwrap();
    stream
        .write_all(format!("{request}\n").as_bytes())
        .await
        .unwrap();
    let mut reply = String::new();
    stream.read_to_string(&mut reply).await.unwrap();
    assert!(reply.ends_with('\n'), "one line: {reply:?}");
    assert_eq!(reply.matches('\n').count(), 1, "one line: {reply:?}");
    reply.trim_end().to_owned()
}

/// The real binary's `admin` command: code, standard output, standard error.
async fn command(data: &Path, args: &str) -> (i32, String, String) {
    let data = data.to_owned();
    let args = args.to_owned();
    tokio::task::spawn_blocking(move || {
        let output = Command::new(env!("CARGO_BIN_EXE_curvyo-sync-server"))
            .arg("admin")
            .args(args.split_whitespace())
            .args(["--data", data.to_str().unwrap()])
            .output()
            .unwrap();
        (
            output.status.code().unwrap(),
            String::from_utf8(output.stdout).unwrap(),
            String::from_utf8(output.stderr).unwrap(),
        )
    })
    .await
    .unwrap()
}

async fn online(device: &mut Device) {
    assert!(
        run_until(&mut [device], Duration::from_secs(10), |d| d[0].is_online())
            .await
            .is_some()
    );
}

fn acked(device: &Device) -> usize {
    device
        .events
        .iter()
        .filter(|e| matches!(e, SessionEvent::Acked { .. }))
        .count()
}

async fn push(device: &mut Device, bytes: Vec<u8>, acks: usize) {
    device.session.push(RecordKind::Asset, bytes).unwrap();
    assert!(
        run_until(&mut [device], Duration::from_secs(10), |d| acked(d[0])
            >= acks)
        .await
        .is_some(),
        "the push is stored"
    );
}

/// Two rooms with content, each with a marker in what the device keeps and pushes.
async fn two_rooms(url: &str) -> (Device, Device) {
    let mut a = Device::share(1, url, ROOM_A, Document::new(100));
    let mut b = Device::share(2, url, ROOM_B, Document::new(100));
    online(&mut a).await;
    online(&mut b).await;
    let mut payload = CONTENT_MARKER.to_vec();
    payload.extend_from_slice(NAME_MARKER.as_bytes());
    push(&mut a, payload.clone(), 1).await;
    push(&mut a, payload.clone(), 2).await;
    push(&mut b, payload, 1).await;
    (a, b)
}

/// Criterion 13: `rooms` lists each room by id with size, record count, device count and last
/// activity, newest first; no line of the socket or the command holds a name or a content marker;
/// the socket is `0600`, left no temporary file and is gone after the shutdown.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_socket_lists_rooms_without_a_name_and_is_private() {
    let data = tempfile::tempdir().unwrap();
    let log = Captured::default();
    let server = start("127.0.0.1:0".parse().unwrap(), data.path(), &log).await;
    let url = format!("ws://{}/", server.local_addr());
    let socket = data.path().join(ADMIN_SOCKET);
    let mode = std::fs::metadata(&socket).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600, "the socket is the owner's alone");
    assert!(!data.path().join("admin.sock.d").exists());
    let (_a, _b) = two_rooms(&url).await;

    let reply = line(data.path(), r#"{"command":"rooms"}"#).await;
    let value: serde_json::Value = serde_json::from_str(&reply).unwrap();
    assert_eq!(value["ok"], true);
    let rooms = value["rooms"].as_array().unwrap();
    assert_eq!(rooms.len(), 2);
    let find = |id: RoomId| {
        rooms
            .iter()
            .find(|r| r["room"] == room_hex(id))
            .unwrap_or_else(|| panic!("{reply}"))
    };
    assert_eq!(find(ROOM_A)["records"], 2);
    assert_eq!(find(ROOM_B)["records"], 1);
    assert_eq!(find(ROOM_A)["devices"], 1);
    assert!(find(ROOM_A)["bytes"].as_u64().unwrap() > find(ROOM_B)["bytes"].as_u64().unwrap());
    assert!(find(ROOM_A)["last_activity"].as_u64().unwrap() > 1_700_000_000);
    for row in rooms {
        let mut keys: Vec<&String> = row.as_object().unwrap().keys().collect();
        keys.sort();
        assert_eq!(
            keys,
            [
                "account",
                "bytes",
                "devices",
                "group",
                "last_activity",
                "records",
                "room"
            ]
        );
    }

    let (code, out, err) = command(data.path(), "rooms").await;
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(out.starts_with("ROOM  "), "{out}");
    assert_eq!(
        out.lines().count(),
        3,
        "a header and a line per room: {out}"
    );
    assert!(out.contains(&room_hex(ROOM_A)) && out.contains(&room_hex(ROOM_B)));
    for text in [reply.as_str(), out.as_str(), err.as_str()] {
        assert!(!text.contains(NAME_MARKER), "{text}");
        assert!(!text.contains("ZQX-CONTENT"), "{text}");
    }

    server.shutdown().await.unwrap();
    assert!(!socket.exists(), "the socket is removed at shutdown");
    let printed = String::from_utf8(log.bytes()).unwrap();
    assert!(!printed.contains(NAME_MARKER));
}

/// A socket left by a process that died is replaced at the next start; bad lines get their words.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bad_requests_get_their_words_and_a_stale_socket_is_replaced() {
    let data = tempfile::tempdir().unwrap();
    std::fs::write(data.path().join(ADMIN_SOCKET), b"left by a crash").unwrap();
    // A private directory left by a crash between the bind and the rename.
    std::fs::create_dir_all(data.path().join("admin.sock.d")).unwrap();
    std::fs::write(data.path().join("admin.sock.d").join(ADMIN_SOCKET), b"left").unwrap();
    let log = Captured::default();
    let server = start("127.0.0.1:0".parse().unwrap(), data.path(), &log).await;
    assert!(!data.path().join("admin.sock.d").exists());
    let reply = line(data.path(), r#"{"command":"settings"}"#).await;
    assert_eq!(
        reply,
        r#"{"ok":true,"settings":{"room_quota":2000000000,"total_quota":null,"login":"off","grace_days":30,"grace_end":null,"create_on_first_login":false},"effective_login":{"login":"off","off_because":null},"rooms":{"total":0,"unlinked":0,"unlinked_bytes":0}}"#
    );
    let unknown = format!(
        r#"{{"command":"delete-room","room":"{}"}}"#,
        room_hex(ROOM_A)
    );
    for (request, word) in [
        (unknown.as_str(), "unknown-room"),
        ("not json", "invalid"),
        (r#"{"command":"delete-room","room":"nope"}"#, "invalid"),
        (r#"{"command":"reset-password"}"#, "unknown-command"),
        (
            r#"{"command":"settings-set","key":"room_quota","value":999999}"#,
            "invalid",
        ),
        (
            r#"{"command":"settings-set","key":"room_quota","value":null}"#,
            "invalid",
        ),
    ] {
        assert_eq!(
            line(data.path(), request).await,
            format!(r#"{{"ok":false,"error":"{word}"}}"#),
            "{request}"
        );
    }
    // A line over 64 KiB is invalid, not a hang.
    let oversized = format!(r#"{{"command":"rooms","pad":"{}"}}"#, "x".repeat(70_000));
    assert_eq!(
        line(data.path(), &oversized).await,
        r#"{"ok":false,"error":"invalid"}"#
    );
    assert!(
        !data.path().join("accounts").exists(),
        "refused settings write nothing"
    );
    server.shutdown().await.unwrap();
}

/// Criterion 12: the operator deletes a room by id; its device is told `deleted`, the directory
/// is gone, the id is a tombstone and `rooms` no longer lists it; the command prints the texts of
/// UX notes 7.6.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_operator_deletes_a_room_by_id() {
    let data = tempfile::tempdir().unwrap();
    let log = Captured::default();
    let server = start("127.0.0.1:0".parse().unwrap(), data.path(), &log).await;
    let url = format!("ws://{}/", server.local_addr());
    let (mut a, _b) = two_rooms(&url).await;
    let hex = room_hex(ROOM_A);

    let unknown = "0".repeat(32);
    let (code, out, err) = command(
        data.path(),
        &format!("delete-room {unknown} --confirm {unknown}"),
    )
    .await;
    assert_eq!((code, out.as_str()), (1, ""));
    assert_eq!(err, format!("No room {unknown} on this server.\n"));

    let (code, out, err) =
        command(data.path(), &format!("delete-room {hex} --confirm {hex}")).await;
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(
        out.starts_with(&format!("Deleted room {hex} ("))
            && out.ends_with("). Its devices are told when they connect.\n"),
        "{out}"
    );
    assert!(!data.path().join(&hex).exists());
    assert!(data.path().join("tombstones").join(&hex).is_file());
    assert!(
        run_until(&mut [&mut a], Duration::from_secs(10), |d| {
            d[0].events
                .iter()
                .any(|e| matches!(e, SessionEvent::Deleted { requested: false }))
        })
        .await
        .is_some(),
        "the connected device is told"
    );
    let rooms = line(data.path(), r#"{"command":"rooms"}"#).await;
    assert!(
        !rooms.contains(&hex) && rooms.contains(&room_hex(ROOM_B)),
        "{rooms}"
    );
    server.shutdown().await.unwrap();
}

/// A confirmation that does not match is refused by the command itself, exit 2, and sends nothing:
/// the room is still there.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_wrong_confirmation_sends_nothing() {
    let data = tempfile::tempdir().unwrap();
    let log = Captured::default();
    let server = start("127.0.0.1:0".parse().unwrap(), data.path(), &log).await;
    let url = format!("ws://{}/", server.local_addr());
    let (_a, _b) = two_rooms(&url).await;
    let hex = room_hex(ROOM_A);
    let wrong = room_hex(ROOM_B);
    let (code, out, err) =
        command(data.path(), &format!("delete-room {hex} --confirm {wrong}")).await;
    assert_eq!((code, out.as_str()), (2, ""));
    assert_eq!(
        err,
        "The confirmation does not match the room id. Nothing was deleted.\n"
    );
    assert!(data.path().join(&hex).is_dir());
    assert!(!data.path().join("tombstones").exists());
    assert!(
        line(data.path(), r#"{"command":"rooms"}"#)
            .await
            .contains(&hex)
    );
    server.shutdown().await.unwrap();
}

/// Criterion 11 with the operator: a room at its quota is refused `full`; the operator raises the
/// quota and the next push lands without a restart; the setting is on disk in the golden text and
/// is in force again after a restart; the command prints "Room quota is now 5 MB.".
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_raised_quota_is_in_force_at_once_and_survives_a_restart() {
    let data = tempfile::tempdir().unwrap();
    let log = Captured::default();
    let server = start("127.0.0.1:0".parse().unwrap(), data.path(), &log).await;
    let url = format!("ws://{}/", server.local_addr());
    let (code, out, err) = command(data.path(), "settings set room_quota 1MB").await;
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(out, "Room quota is now 1 MB.\n");
    let mut a = Device::share(1, &url, ROOM_A, Document::new(100));
    online(&mut a).await;
    push(&mut a, vec![7; 600_000], 1).await;
    a.session.push(RecordKind::Asset, vec![8; 600_000]).unwrap();
    assert!(
        run_until(&mut [&mut a], Duration::from_secs(10), |d| {
            d[0].events.iter().any(|e| {
                matches!(
                    e,
                    SessionEvent::NotStored {
                        reason: NackReason::Full,
                        ..
                    }
                )
            })
        })
        .await
        .is_some(),
        "the room is full"
    );

    let (code, out, err) = command(data.path(), "settings set room_quota 5MB").await;
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(out, "Room quota is now 5 MB.\n");
    // The device holds the refused push for a minute or until a `Usage` shows room; the relay
    // tells a connection at most once a minute, so this test connects again (a `Usage` right after
    // the `Welcome`) instead of waiting; the simulator tests run the minute.
    a.session.resync();
    assert!(
        run_until(&mut [&mut a], Duration::from_secs(10), |d| acked(d[0]) >= 2)
            .await
            .is_some(),
        "the held push is stored"
    );
    push(&mut a, vec![9; 600_000], 3).await;
    let (code, out, _) = command(data.path(), "settings set total_quota 100MB").await;
    assert_eq!((code, out.as_str()), (0, "Total quota is now 100 MB.\n"));
    let (code, out, _) = command(data.path(), "settings").await;
    assert_eq!(
        (code, out.as_str()),
        (
            0,
            "Room quota: 5 MB\nTotal quota: 100 MB\nLogin: off\nGrace period: 30 days\nAccounts at first sign-in: not created\n"
        )
    );

    let golden = "{\n  \"format\": 1,\n  \"settings\": {\n    \"room_quota\": 5000000,\n    \"total_quota\": 100000000,\n    \"login\": \"off\",\n    \"grace_days\": 30,\n    \"grace_end\": null,\n    \"create_on_first_login\": false\n  },\n  \"accounts\": []\n}\n";
    let file = data.path().join("accounts").join("accounts.json");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), golden);
    let (code, out, _) = command(data.path(), "settings set total_quota off").await;
    assert_eq!((code, out.as_str()), (0, "Total quota is now off.\n"));
    let (code, _, err) = command(data.path(), "settings set room_quota 100kB").await;
    assert_eq!(code, 2, "{err}");
    assert!(err.ends_with("Nothing was changed.\n"), "{err}");
    let (code, _, err) = command(data.path(), "settings set room_quota off").await;
    assert_eq!(code, 2, "{err}");

    let addr = server.local_addr();
    server.shutdown().await.unwrap();
    let server = start(addr, data.path(), &log).await;
    let printed = String::from_utf8(log.bytes()).unwrap();
    assert!(
        printed.contains("room quota 5000000 bytes, total quota off"),
        "{printed}"
    );
    server.shutdown().await.unwrap();
}

/// Without a running server the command says so, exit 1.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn with_no_server_the_command_says_so() {
    let data = tempfile::tempdir().unwrap();
    let (code, out, err) = command(data.path(), "rooms").await;
    assert_eq!((code, out.as_str()), (1, ""));
    assert_eq!(
        err,
        format!("No Curvyo cloud is running on {}.\n", data.path().display())
    );
}
