//! Acceptance tests of the yccg epic's PR a0, server side: criterion 129 (listen default and
//! explicit listen), from `specs/yccg-cloud/specification.md` and ADR 7xv5 decision 5 and 6.
//! Written before the implementation was read. The binary is driven as a process.

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::{BufRead, BufReader, Read};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

fn start(args: &[&str], env: &[(&str, &str)]) -> (Child, String) {
    try_start(args, env).unwrap_or_else(|stderr| panic!("no listening line; stderr {stderr:?}"))
}

/// Starts the server; `Err` holds its stderr when it ended without a listening line (in a
/// parallel run another process may take the port between `free_port` and the server's bind).
fn try_start(args: &[&str], env: &[(&str, &str)]) -> Result<(Child, String), String> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_curvyo-sync-server"))
        .args(args)
        .envs(env.iter().copied())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    out.read_line(&mut line).unwrap();
    if line.is_empty() {
        return Err(stop(child));
    }
    let addr = line
        .trim()
        .split_once(" event=listening address=")
        .map_or_else(
            || panic!("first stdout line {line:?}"),
            |(_, r)| r.split(' ').next().unwrap_or(r),
        )
        .to_owned();
    Ok((child, addr))
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

/// The machine's own non-loopback address, found without sending a packet. None if there is none.
fn lan_address() -> Option<String> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    let ip = s.local_addr().ok()?.ip();
    if ip.is_loopback() || ip.is_unspecified() {
        None
    } else {
        Some(ip.to_string())
    }
}

/// Stop the process and return what it wrote to stderr.
fn stop(mut child: Child) -> String {
    let _ = child.kill();
    let _ = child.wait();
    let mut err = String::new();
    if let Some(mut e) = child.stderr.take() {
        let _ = e.read_to_string(&mut err);
    }
    err
}

/// Criterion 129: no listen setting means `127.0.0.1:8787`.
#[test]
fn c129_no_listen_setting_listens_on_loopback_8787() {
    let data = tempfile::tempdir().unwrap();
    let (child, addr) = start(&["--data", data.path().to_str().unwrap()], &[]);
    let listen = addr;
    stop(child);
    assert_eq!(
        listen, "127.0.0.1:8787",
        "criterion 129: the default listen is loopback 8787"
    );
}

/// Criterion 129: with the default bind a non-loopback address cannot reach the server.
#[test]
fn c129_default_listen_is_unreachable_from_the_lan() {
    let Some(lan) = lan_address() else {
        return; // no LAN interface on this machine: cannot test the non-loopback path
    };
    let data = tempfile::tempdir().unwrap();
    let (child, addr) = start(&["--data", data.path().to_str().unwrap()], &[]);
    assert_eq!(addr, "127.0.0.1:8787");
    let port = addr.rsplit(':').next().unwrap();
    let reach = TcpStream::connect_timeout(
        &format!("{lan}:{port}").parse().unwrap(),
        Duration::from_secs(2),
    );
    stop(child);
    assert!(
        reach.is_err(),
        "criterion 129: the default bind must not accept from {lan}"
    );
}

/// Criterion 129: an explicit `0.0.0.0` listen starts with no refusal, no exit code 2, no warning.
/// Run three times in a row (the criterion's wording).
#[test]
fn c129_explicit_wildcard_listen_starts_without_refusal_or_warning() {
    for round in 0..3 {
        // A taken port is no refusal of the wildcard: try another port, at most five times.
        let mut attempt = 0;
        let (_data, listen, mut child, addr) = loop {
            let port = free_port();
            let listen = format!("0.0.0.0:{port}");
            let data = tempfile::tempdir().unwrap();
            match try_start(
                &["--listen", &listen, "--data", data.path().to_str().unwrap()],
                &[],
            ) {
                Ok((child, addr)) => break (data, listen, child, addr),
                Err(stderr) if attempt < 4 && stderr.to_lowercase().contains("in use") => {
                    attempt += 1;
                }
                Err(stderr) => panic!("round {round}: the server did not start: {stderr}"),
            }
        };
        assert_eq!(addr, listen, "round {round}");
        std::thread::sleep(Duration::from_millis(800));
        let alive = child.try_wait().unwrap().is_none();
        let stderr = stop(child);
        assert!(alive, "round {round}: the server exited after the start");
        let lower = stderr.to_lowercase();
        assert!(
            !lower.contains("refus"),
            "round {round}: refusal on stderr: {stderr}"
        );
        assert!(
            !lower.contains("warn"),
            "round {round}: warning on stderr: {stderr}"
        );
        assert!(
            !lower.contains(&["hop_encrypted", "_externally"].concat()),
            "round {round}: {stderr}"
        );
    }
}

/// Criterion 129: the environment variable with a non-loopback address is used as well.
#[test]
fn c129_explicit_listen_from_environment_starts() {
    let port = free_port();
    let listen = format!("0.0.0.0:{port}");
    let data = tempfile::tempdir().unwrap();
    let (mut child, addr) = start(
        &["--data", data.path().to_str().unwrap()],
        &[("CURVYO_SYNC_LISTEN", &listen)],
    );
    assert_eq!(addr, listen);
    std::thread::sleep(Duration::from_millis(500));
    let alive = child.try_wait().unwrap().is_none();
    stop(child);
    assert!(alive);
}

/// Criterion 129: an explicit `[::]` listen is used as given.
#[test]
fn c129_explicit_ipv6_wildcard_listen_starts() {
    let port = free_port();
    let listen = format!("[::]:{port}");
    let data = tempfile::tempdir().unwrap();
    let (mut child, addr) = start(
        &["--listen", &listen, "--data", data.path().to_str().unwrap()],
        &[],
    );
    assert_eq!(addr, listen);
    std::thread::sleep(Duration::from_millis(500));
    let alive = child.try_wait().unwrap().is_none();
    let stderr = stop(child);
    assert!(alive, "exited: {stderr}");
    assert!(!stderr.to_lowercase().contains("refus"));
    let _ = Instant::now();
}

// ---- ADR 7xv5 decisions 4 and 3 (room probe): the probe against a server that does not hold the
// room must leave the data directory byte for byte as it was, and the probe sends only Hello,
// Proof and Ping (never Keyring, Push or a claim). Process-based, written from the ADR text.

use curvyo_crypto_core::IdentityKeys;
use curvyo_crypto_core::keyring::{Entry, encode_log};
use curvyo_sync_core::{
    ClientFrame, ClientOutput, ClientSession, Millis, ProbeVerdict, RoomId, RoomProbe,
    SessionConfig, SessionStart,
};
use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::tungstenite::Message;

const PROBE_ROOM: RoomId = RoomId([0x7a; 16]);

fn probe_keyring_log(keys: &IdentityKeys) -> Vec<u8> {
    let now = Millis(1_000);
    let mut session = ClientSession::new(
        SessionConfig {
            room: PROBE_ROOM,
            identity: keys.clone(),
            peer_id: 1,
            nonce_seed: [1; 32],
            entropy_seed: [2; 32],
            since_seq: 0,
            start: SessionStart::Share,
        },
        now,
    )
    .unwrap();
    session.connected(now);
    session.received(
        &curvyo_sync_core::RelayFrame::Challenge { nonce: [5; 32] }.encode(),
        now,
    );
    let entry = session
        .drain()
        .into_iter()
        .find_map(|output| match output {
            ClientOutput::Send(bytes) => match ClientFrame::decode(&bytes).ok()? {
                ClientFrame::Keyring { entry } => Entry::decode(&entry).ok(),
                _ => None,
            },
            _ => None,
        })
        .unwrap();
    encode_log(&[entry]).unwrap()
}

/// Every file under `dir` with its bytes, sorted; a directory is listed as its name.
fn snapshot(dir: &std::path::Path) -> Vec<(String, Option<Vec<u8>>)> {
    fn walk(
        root: &std::path::Path,
        dir: &std::path::Path,
        out: &mut Vec<(String, Option<Vec<u8>>)>,
    ) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if server_owned(&path) {
                continue;
            }
            let name = path.strip_prefix(root).unwrap().display().to_string();
            if path.is_dir() {
                out.push((name, None));
                walk(root, &path, out);
            } else {
                out.push((name, Some(std::fs::read(&path).unwrap())));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort();
    out
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn c128_probe_of_an_empty_server_sends_only_hello_proof_ping_and_leaves_bytes_unchanged() {
    let keys = IdentityKeys::from_entropy(&[21; 64]);
    let log = probe_keyring_log(&keys);
    let port = free_port();
    let listen = format!("127.0.0.1:{port}");
    let data = tempfile::tempdir().unwrap();
    let (mut child, addr) = start(
        &["--listen", &listen, "--data", data.path().to_str().unwrap()],
        &[],
    );
    assert_eq!(addr, listen);
    let before = snapshot(data.path());

    let mut probe = RoomProbe::new(PROBE_ROOM, keys, &log).unwrap();
    let (mut socket, _) = tokio_tungstenite::connect_async(format!("ws://{listen}/"))
        .await
        .unwrap();
    let mut sent_kinds = Vec::new();
    let first = probe.first_frame();
    sent_kinds.push(ClientFrame::decode(&first).unwrap());
    socket.send(Message::Binary(first.into())).await.unwrap();
    while probe.verdict().is_none() {
        let message = tokio::time::timeout(std::time::Duration::from_secs(5), socket.next())
            .await
            .expect("an answer within 5 s")
            .expect("the socket stays open until the verdict")
            .unwrap();
        if let Message::Binary(bytes) = message {
            for frame in probe.receive(&bytes) {
                sent_kinds.push(ClientFrame::decode(&frame).unwrap());
                socket.send(Message::Binary(frame.into())).await.unwrap();
            }
        }
    }
    assert_eq!(probe.verdict(), Some(ProbeVerdict::NotHeld));
    let _ = socket.close(None).await;
    let _ = child.kill();
    let _ = child.wait();

    for frame in &sent_kinds {
        assert!(
            matches!(
                frame,
                ClientFrame::Hello { .. } | ClientFrame::Proof { .. } | ClientFrame::Ping
            ),
            "criterion 128 / ADR 7xv5 decision 4: the probe sent a forbidden frame: {frame:?}"
        );
    }
    assert_eq!(
        snapshot(data.path()),
        before,
        "the data directory changed after a probe"
    );
}

/// The data directory's marker and lock (plan task A4), written by every start; not room data.
fn server_owned(path: &std::path::Path) -> bool {
    path.file_name().is_some_and(|n| {
        n == curvyo_sync_server::MARKER
            || n == curvyo_sync_server::LOCK
            || n == "admin.sock"
            || n == "admin.sock.d"
    })
}
