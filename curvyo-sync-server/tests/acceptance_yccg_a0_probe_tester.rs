//! Second tester pass, criterion 128 and ADR 7xv5 decision 4, against the real relay in-process:
//! the room probe's verdicts, the exact frames it sends, that no server is written to by it, and
//! the restore path's backup-record read. Written from the spec and ADR text; only public API.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use curvyo_crypto_core::keyring::encode_log;
use curvyo_crypto_core::{BackupContent, DocumentId};
use curvyo_document_core::Document;
use curvyo_sync_core::{
    BackupExchange, BackupOutcome, ClientFrame, ProbeVerdict, RefusalReason, RelayFrame, RoomId,
    RoomProbe,
};
use futures_util::{SinkExt, StreamExt};
use support::{Captured, Device, identity, now, run_until, start};
use tokio_tungstenite::tungstenite::Message;

const ROOM: RoomId = RoomId([0x31; 16]);
const OTHER: RoomId = RoomId([0x32; 16]);

/// Every file under `dir` with its bytes, and every directory with `None`.
fn tree(dir: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<PathBuf, Option<Vec<u8>>>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if server_owned(&path) {
                continue;
            }
            let rel = path.strip_prefix(root).unwrap().to_owned();
            if path.is_dir() {
                out.insert(rel, None);
                walk(root, &path, out);
            } else {
                match std::fs::read(&path) {
                    Ok(bytes) => out.insert(rel, Some(bytes)),
                    // A file the running server replaced between the listing and the read.
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                    Err(e) => panic!("{}: {e}", path.display()),
                };
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

/// What one probe run saw: its verdict, every frame it sent, every frame it received.
struct Seen {
    verdict: Option<ProbeVerdict>,
    sent: Vec<ClientFrame>,
    received: Vec<RelayFrame>,
}

async fn probe(url: &str, mut probe: RoomProbe, limit: Duration) -> Seen {
    let mut seen = Seen {
        verdict: None,
        sent: Vec::new(),
        received: Vec::new(),
    };
    let (mut socket, _) = tokio_tungstenite::connect_async(url).await.unwrap();
    let first = probe.first_frame();
    seen.sent.push(ClientFrame::decode(&first).unwrap());
    socket.send(Message::Binary(first.into())).await.unwrap();
    let deadline = tokio::time::Instant::now() + limit;
    while probe.verdict().is_none() {
        let Ok(next) = tokio::time::timeout_at(deadline, socket.next()).await else {
            break; // silence
        };
        match next {
            Some(Ok(Message::Binary(bytes))) => {
                seen.received.push(RelayFrame::decode(&bytes).unwrap());
                for frame in probe.receive(&bytes) {
                    seen.sent.push(ClientFrame::decode(&frame).unwrap());
                    socket.send(Message::Binary(frame.into())).await.unwrap();
                }
            }
            Some(Ok(_)) => {}
            Some(Err(_)) | None => {
                probe.closed();
                break;
            }
        }
    }
    seen.verdict = probe.verdict();
    let _ = socket.close(None).await;
    seen
}

fn assert_only_hello_proof_ping(sent: &[ClientFrame]) {
    assert_eq!(sent.len(), 3, "exactly three frames: {sent:?}");
    assert!(
        matches!(sent[0], ClientFrame::Hello { since_seq, room, .. } if since_seq == u64::MAX && room == ROOM),
        "{:?}",
        sent[0]
    );
    assert!(
        matches!(sent[1], ClientFrame::Proof { .. }),
        "{:?}",
        sent[1]
    );
    assert!(matches!(sent[2], ClientFrame::Ping), "{:?}", sent[2]);
}

/// A server holding `room` shared by device `n`; returns the device and the keyring log it stores.
async fn share(n: u8, url: &str, room: RoomId) -> (Device, Vec<u8>) {
    let mut device = Device::share(n, url, room, Document::new(100));
    assert!(
        run_until(&mut [&mut device], Duration::from_secs(10), |d| d[0]
            .is_online())
        .await
        .is_some()
    );
    // Let the server settle its writes before any directory is read.
    for _ in 0..20 {
        device.step().await;
    }
    let log = encode_log(&device.session.keyring_entries()).unwrap();
    (device, log)
}

// Criterion 128: a server that holds the room is the same cloud; the probe sends only Hello (cursor
// u64::MAX), Proof and Ping, receives no record, and writes nothing on the server.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn c128_real_relay_holding_the_room_is_the_same_cloud_and_is_not_written_to() {
    let data = tempfile::tempdir().unwrap();
    let server = start(
        "127.0.0.1:0".parse().unwrap(),
        data.path(),
        &Captured::default(),
    )
    .await;
    let url = format!("ws://{}/", server.local_addr());
    let (mut device, log) = share(1, &url, ROOM).await;
    device.edit(|d| {
        let _ = d.create_rect(curvyo_document_core::RectBounds {
            origin: curvyo_document_core::Point::new(0.0, 0.0),
            width: curvyo_document_core::Length::from_mm(5.0),
            height: curvyo_document_core::Length::from_mm(5.0),
        });
    });
    for _ in 0..40 {
        device.step().await;
    }
    let before = tree(data.path());
    assert!(!before.is_empty(), "the room is on disk");

    let found = probe(
        &url,
        RoomProbe::new(ROOM, identity(1), &log).unwrap(),
        Duration::from_secs(5),
    )
    .await;
    assert_eq!(found.verdict, Some(ProbeVerdict::SameCloud));
    assert_only_hello_proof_ping(&found.sent);
    assert!(
        matches!(found.received.first(), Some(RelayFrame::Challenge { .. })),
        "{:?}",
        found.received
    );
    assert!(
        !found
            .received
            .iter()
            .any(|f| matches!(f, RelayFrame::Record { .. })),
        "a cursor past the head must bring no record and no snapshot"
    );
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(
        tree(data.path()),
        before,
        "the probe wrote to the server's disk"
    );
    server.shutdown().await.unwrap();
}

// Criterion 128: a server that holds nothing, and a server that holds another room, stay
// byte-for-byte as they were; nothing is created; the verdict is NotHeld; frames as above.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn c128_real_relay_without_the_room_stays_byte_for_byte_unchanged() {
    // The device's own cloud, only to obtain the keyring log a device stores.
    let home = tempfile::tempdir().unwrap();
    let home_server = start(
        "127.0.0.1:0".parse().unwrap(),
        home.path(),
        &Captured::default(),
    )
    .await;
    let (_device, log) = share(1, &format!("ws://{}/", home_server.local_addr()), ROOM).await;

    let empty = tempfile::tempdir().unwrap();
    let holder = tempfile::tempdir().unwrap();
    let on_empty = start(
        "127.0.0.1:0".parse().unwrap(),
        empty.path(),
        &Captured::default(),
    )
    .await;
    let on_holder = start(
        "127.0.0.1:0".parse().unwrap(),
        holder.path(),
        &Captured::default(),
    )
    .await;
    let (_stranger, _) = share(2, &format!("ws://{}/", on_holder.local_addr()), OTHER).await;
    let _ = now();

    for (name, server, dir) in [
        ("empty", &on_empty, empty.path()),
        ("other room", &on_holder, holder.path()),
    ] {
        let before = tree(dir);
        let found = probe(
            &format!("ws://{}/", server.local_addr()),
            RoomProbe::new(ROOM, identity(1), &log).unwrap(),
            Duration::from_secs(5),
        )
        .await;
        assert_eq!(found.verdict, Some(ProbeVerdict::NotHeld), "{name}");
        assert_only_hello_proof_ping(&found.sent);
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(tree(dir), before, "{name}: the data directory changed");
        if name == "empty" {
            assert!(
                before.is_empty() || before.values().all(Option::is_none),
                "{before:?}"
            );
        }
    }
    on_empty.shutdown().await.unwrap();
    on_holder.shutdown().await.unwrap();
    home_server.shutdown().await.unwrap();
}

// Criterion 128 (removed device): the room's server says Removed, writes nothing.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn c128_real_relay_removed_device_hears_removed_and_nothing_is_written() {
    let data = tempfile::tempdir().unwrap();
    let server = start(
        "127.0.0.1:0".parse().unwrap(),
        data.path(),
        &Captured::default(),
    )
    .await;
    let url = format!("ws://{}/", server.local_addr());
    let mut a = Device::share(1, &url, ROOM, Document::new(100));
    assert!(
        run_until(&mut [&mut a], Duration::from_secs(10), |d| d[0].is_online())
            .await
            .is_some()
    );
    let secret = a.session.invite(now().unix_seconds() + 3600).unwrap();
    let mut b = Device::join(2, &url, secret);
    assert!(
        run_until(&mut [&mut a, &mut b], Duration::from_secs(10), |d| d[1]
            .is_online()
            && d[1].doc.is_some())
        .await
        .is_some()
    );
    a.session.remove(identity(2).identity().member).unwrap();
    for _ in 0..60 {
        a.step().await;
        b.step().await;
    }
    let log = encode_log(&a.session.keyring_entries()).unwrap();
    let before = tree(data.path());
    let found = probe(
        &url,
        RoomProbe::new(ROOM, identity(2), &log).unwrap(),
        Duration::from_secs(5),
    )
    .await;
    assert_eq!(found.verdict, Some(ProbeVerdict::Removed));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(tree(data.path()), before);
    server.shutdown().await.unwrap();
}

// Criterion 128 (silence, and a host that is not a relay): a peer that completes the WebSocket
// upgrade and says nothing yields no verdict within the window and the probe has sent only its
// Hello; the close that follows is "not a Curvyo server". Nothing else happens.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn c128_silence_yields_no_verdict_and_only_the_hello_was_sent() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}/", listener.local_addr().unwrap());
    let quiet = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut ws = tokio_tungstenite::accept_async(stream).await.unwrap();
        // Read whatever arrives, never answer.
        let mut got = Vec::new();
        while let Ok(Some(Ok(Message::Binary(bytes)))) =
            tokio::time::timeout(Duration::from_millis(1500), ws.next()).await
        {
            got.push(bytes.to_vec());
        }
        got
    });
    let keys = identity(1);
    let data = tempfile::tempdir().unwrap();
    let server = start(
        "127.0.0.1:0".parse().unwrap(),
        data.path(),
        &Captured::default(),
    )
    .await;
    let (_d, log) = share(1, &format!("ws://{}/", server.local_addr()), ROOM).await;
    let found = probe(
        &url,
        RoomProbe::new(ROOM, keys, &log).unwrap(),
        Duration::from_secs(1),
    )
    .await;
    assert_eq!(
        found.verdict, None,
        "silence is not a verdict (the UI's 30 s limit decides)"
    );
    assert_eq!(found.sent.len(), 1);
    assert!(matches!(found.sent[0], ClientFrame::Hello { .. }));
    let got = quiet.await.unwrap();
    assert_eq!(got.len(), 1, "the silent host received exactly one message");
    server.shutdown().await.unwrap();
}

// ---- The restore path (ADR 7xv5 decision 4 last sentence; ux-notes 3.6): the proof is a second
// read of the same backup record at the typed server. These pin what that read can and cannot
// say, against the real relay.

const PRF: [u8; 32] = [0x44; 32];

fn content(room: u8, server: &str) -> BackupContent {
    BackupContent {
        identity: identity(7).to_entropy(),
        group_room: DocumentId([room; 16]),
        server: server.to_owned(),
        label: "Bench".to_owned(),
    }
}

async fn exchange(url: &str, mut exchange: BackupExchange) -> BackupOutcome {
    let (mut socket, _) = tokio_tungstenite::connect_async(url).await.unwrap();
    socket
        .send(Message::Binary(exchange.first_frame().into()))
        .await
        .unwrap();
    while let Some(Ok(message)) = socket.next().await {
        if let Message::Binary(bytes) = message
            && let Some(answer) = exchange.receive(&bytes)
        {
            socket.send(Message::Binary(answer.into())).await.unwrap();
        }
        if exchange.finished() {
            break;
        }
    }
    exchange.closed();
    exchange.take_outcome().unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn c128_restore_second_read_changes_nothing_and_distinguishes_servers() {
    // The record as an older client wrote it: it names a plain LAN address.
    let old = tempfile::tempdir().unwrap();
    let old_server = start(
        "127.0.0.1:0".parse().unwrap(),
        old.path(),
        &Captured::default(),
    )
    .await;
    let old_url = format!("ws://{}/", old_server.local_addr());
    let plain = content(0x51, "ws://192.168.1.20:8787");
    assert_eq!(
        exchange(
            &old_url,
            BackupExchange::write(&PRF, &plain, &[1; 24]).unwrap()
        )
        .await,
        BackupOutcome::Done
    );
    let first = exchange(&old_url, BackupExchange::read(&PRF)).await;
    let BackupOutcome::Read(read) = first else {
        panic!("{first:?}")
    };
    assert_eq!(
        read.server, "ws://192.168.1.20:8787",
        "the plain address is in the record"
    );
    assert_eq!(read.group_room, DocumentId([0x51; 16]));

    // Typed server 1: holds nothing. Typed server 2: holds a record of this passkey for another room.
    let empty = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    let empty_server = start(
        "127.0.0.1:0".parse().unwrap(),
        empty.path(),
        &Captured::default(),
    )
    .await;
    let other_server = start(
        "127.0.0.1:0".parse().unwrap(),
        other.path(),
        &Captured::default(),
    )
    .await;
    let elsewhere = content(0x52, "wss://cloud.example");
    assert_eq!(
        exchange(
            &format!("ws://{}/", other_server.local_addr()),
            BackupExchange::write(&PRF, &elsewhere, &[2; 24]).unwrap()
        )
        .await,
        BackupOutcome::Done
    );
    let empty_before = tree(empty.path());
    let other_before = tree(other.path());
    let old_before = tree(old.path());

    assert_eq!(
        exchange(
            &format!("ws://{}/", empty_server.local_addr()),
            BackupExchange::read(&PRF)
        )
        .await,
        BackupOutcome::Refused(RefusalReason::Unknown),
        "a server without the record"
    );
    let at_other = exchange(
        &format!("ws://{}/", other_server.local_addr()),
        BackupExchange::read(&PRF),
    )
    .await;
    let BackupOutcome::Read(other_record) = at_other else {
        panic!("{at_other:?}")
    };
    assert_eq!(
        other_record.group_room,
        DocumentId([0x52; 16]),
        "a record naming another room"
    );
    assert_ne!(other_record.group_room, read.group_room);
    // The proof server (the same cloud) answers with the same room.
    let again = exchange(&old_url, BackupExchange::read(&PRF)).await;
    assert!(matches!(&again, BackupOutcome::Read(c) if c.group_room == read.group_room));
    tokio::time::sleep(Duration::from_millis(300)).await;

    assert_eq!(
        tree(empty.path()),
        empty_before,
        "the read created something on the empty server"
    );
    assert!(tree(empty.path()).is_empty() || tree(empty.path()).values().all(Option::is_none));
    assert_eq!(tree(other.path()), other_before);
    assert_eq!(tree(old.path()), old_before);
    old_server.shutdown().await.unwrap();
    empty_server.shutdown().await.unwrap();
    other_server.shutdown().await.unwrap();
}

/// The data directory's marker and lock (plan task A4), written by every start; not room data.
fn server_owned(path: &std::path::Path) -> bool {
    path.file_name().is_some_and(|n| {
        n == curvyo_sync_server::MARKER || n == curvyo_sync_server::LOCK || n == "admin.sock"
    })
}
