//! The `curvyo-sync-server` binary as a process (`specs/0092-cooperative-editing` criteria 35
//! to 37): a flag wins over its environment variable, and SIGTERM or SIGINT closes every socket
//! with code 1012 and exits within 10 s.

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::{BufRead, BufReader, Read};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use tokio_tungstenite::tungstenite::Message;

/// Starts the binary with `args` and `env`; returns it, its stdout and the address it listens on.
fn spawn(args: &[&str], env: &[(&str, &str)]) -> (Child, BufReader<ChildStdout>, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_curvyo-sync-server"))
        .args(args)
        .envs(env.iter().copied())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    stdout.read_line(&mut line).unwrap();
    let addr = line
        .trim()
        .split_once(" event=listening address=")
        .map_or_else(
            || panic!("first line {line:?}"),
            |(_, r)| r.split(' ').next().unwrap_or(r),
        )
        .to_owned();
    (child, stdout, addr)
}

fn wait_with_limit(child: &mut Child, limit: Duration) -> Option<std::process::ExitStatus> {
    let start = Instant::now();
    while start.elapsed() < limit {
        if let Some(status) = child.try_wait().unwrap() {
            return Some(status);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = child.kill();
    None
}

fn signal(child: &Child, name: &str) {
    let status = Command::new("kill")
        .args([name, &child.id().to_string()])
        .status()
        .unwrap();
    assert!(status.success());
}

/// Criterion 35: `--listen` and `--data` win over `CURVYO_SYNC_LISTEN` and `CURVYO_SYNC_DATA`.
#[test]
fn flags_win_over_the_environment() {
    let env_data = tempfile::tempdir().unwrap();
    let flag_data = tempfile::tempdir().unwrap();
    let flag_dir = flag_data.path().join("rooms");
    let (mut child, _, addr) = spawn(
        &[
            "--listen",
            "127.0.0.1:0",
            "--data",
            flag_dir.to_str().unwrap(),
        ],
        &[
            ("CURVYO_SYNC_LISTEN", "127.0.0.1:1"),
            (
                "CURVYO_SYNC_DATA",
                env_data.path().join("rooms").to_str().unwrap(),
            ),
        ],
    );
    assert!(addr.starts_with("127.0.0.1:") && addr != "127.0.0.1:1");
    signal(&child, "-INT");
    assert!(wait_with_limit(&mut child, Duration::from_secs(10)).is_some_and(|s| s.success()));
    assert!(flag_dir.is_dir(), "the flag's data directory is used");
    assert!(!env_data.path().join("rooms").exists());
}

/// Criterion 37: SIGTERM closes every open socket with 1012 and the process exits within 10 s;
/// the log holds no client address.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn sigterm_closes_sockets_with_1012_and_exits() {
    let data = tempfile::tempdir().unwrap();
    let (mut child, mut stdout, addr) = spawn(
        &[
            "--listen",
            "127.0.0.1:0",
            "--data",
            data.path().to_str().unwrap(),
        ],
        &[],
    );
    let (mut first, _) = tokio_tungstenite::connect_async(format!("ws://{addr}/"))
        .await
        .unwrap();
    let (mut second, _) = tokio_tungstenite::connect_async(format!("ws://{addr}/"))
        .await
        .unwrap();
    let local = {
        let socket = first.get_ref();
        match socket {
            tokio_tungstenite::MaybeTlsStream::Plain(tcp) => tcp.local_addr().unwrap(),
            _ => unreachable!(),
        }
    };

    let signalled = Instant::now();
    signal(&child, "-TERM");
    for socket in [&mut first, &mut second] {
        let message = tokio::time::timeout(Duration::from_secs(10), socket.next())
            .await
            .unwrap();
        let Some(Ok(Message::Close(Some(frame)))) = message else {
            panic!("expected a close frame, got {message:?}");
        };
        assert_eq!(u16::from(frame.code), 1012);
    }
    let status = tokio::task::spawn_blocking(move || {
        let status = wait_with_limit(&mut child, Duration::from_secs(10));
        (status, child)
    })
    .await
    .unwrap()
    .0;
    assert!(status.is_some_and(|s| s.success()), "exited cleanly");
    assert!(signalled.elapsed() < Duration::from_secs(10));

    let mut rest = String::new();
    std::io::Read::read_to_string(&mut stdout, &mut rest).unwrap();
    assert!(rest.contains("shutting down"));
    assert!(
        !rest.contains(&local.to_string()),
        "no client address in the log"
    );
}

/// R-SYS-015, ADR 7xv5 decision 5: an explicit listen address is used as it is, a wildcard one
/// included: three starts in a row (flag, environment variable, both) run, bind where they say,
/// and print no refusal and no warning anywhere.
#[test]
fn an_explicit_wildcard_address_starts_without_refusal_or_warning() {
    for (args, env) in [
        (vec!["--listen", "0.0.0.0:0"], vec![]),
        (vec![], vec![("CURVYO_SYNC_LISTEN", "0.0.0.0:0")]),
        (
            vec!["--listen", "[::]:0"],
            vec![("CURVYO_SYNC_LISTEN", "0.0.0.0:0")],
        ),
    ] {
        let data = tempfile::tempdir().unwrap();
        let mut all = args.clone();
        let data_path = data.path().to_str().unwrap().to_owned();
        all.extend(["--data", &data_path]);
        let (mut child, mut stdout, addr) = spawn(&all, &env);
        assert!(
            addr.starts_with("0.0.0.0:") || addr.starts_with("[::]:"),
            "binds where it was told: {addr}"
        );
        assert!(child.try_wait().unwrap().is_none(), "still running");
        signal(&child, "-INT");
        assert!(wait_with_limit(&mut child, Duration::from_secs(10)).is_some_and(|s| s.success()));
        let mut out = String::new();
        stdout.read_to_string(&mut out).unwrap();
        let mut err = String::new();
        child
            .stderr
            .take()
            .unwrap()
            .read_to_string(&mut err)
            .unwrap();
        assert_eq!(err, "", "nothing on standard error");
        let lower = out.to_lowercase();
        for word in [
            "warn",
            "refus",
            "not encrypted",
            "hop",
            "unencrypted",
            "insecure",
        ] {
            assert!(!lower.contains(word), "{word} in {out:?}");
        }
        assert!(
            !lower.contains("only this computer"),
            "a wildcard address is not 'this computer only'"
        );
    }
}

/// With nothing configured the server binds `127.0.0.1:8787` and prints its listen line and its
/// version, nothing more about it (the public-URL line is slice a1). Skipped, with the reason printed, when this machine already holds port 8787.
#[test]
fn nothing_configured_binds_loopback_8787() {
    let data = tempfile::tempdir().unwrap();
    if std::net::TcpListener::bind("127.0.0.1:8787").is_err() {
        eprintln!("skipped: port 8787 is in use on this machine");
        return;
    }
    let (mut child, mut stdout, addr) = spawn(&["--data", data.path().to_str().unwrap()], &[]);
    assert_eq!(addr, "127.0.0.1:8787");
    let mut line = String::new();
    stdout.read_line(&mut line).unwrap();
    assert!(line.contains("version "), "{line:?}");
    assert!(!line.contains("only this computer"), "{line:?}");
    signal(&child, "-INT");
    assert!(wait_with_limit(&mut child, Duration::from_secs(10)).is_some());
    drop(stdout);
}

/// With nothing configured the server is not reachable on this host's other addresses: connecting
/// to its LAN address on the default port is refused by the network. Skipped, with the reason,
/// when the host has no non-loopback address or 8787 is taken.
#[test]
fn the_default_is_not_reachable_on_the_hosts_lan_address() {
    let Some(lan) = lan_address() else {
        eprintln!("skipped: this host has no non-loopback IPv4 address");
        return;
    };
    let data = tempfile::tempdir().unwrap();
    if std::net::TcpListener::bind("127.0.0.1:8787").is_err() {
        eprintln!("skipped: port 8787 is in use on this machine");
        return;
    }
    let (mut child, _stdout, addr) = spawn(&["--data", data.path().to_str().unwrap()], &[]);
    assert_eq!(addr, "127.0.0.1:8787");
    let refused = std::net::TcpStream::connect_timeout(
        &std::net::SocketAddr::new(lan, 8787),
        Duration::from_secs(2),
    );
    assert!(refused.is_err(), "reachable on {lan}");
    signal(&child, "-INT");
    assert!(wait_with_limit(&mut child, Duration::from_secs(10)).is_some());
}

/// This host's first non-loopback IPv4 address, found by routing a UDP socket (nothing is sent).
fn lan_address() -> Option<std::net::IpAddr> {
    let socket = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:9").ok()?;
    let ip = socket.local_addr().ok()?.ip();
    (!ip.is_loopback() && !ip.is_unspecified()).then_some(ip)
}

/// The key `hop_encrypted_externally` of the first proposal does not exist: not in the server's
/// code and not in its guide (criterion 129).
#[test]
fn no_hop_encrypted_externally_key_exists() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files: Vec<_> = [
        "sync-server",
        "cloud-operations",
        "cloud-accounts",
        "connector",
    ]
    .iter()
    .map(|g| root.join(format!("../docs/guides/{g}.md")))
    .collect();
    let mut dirs = vec![root.join("src"), root.join("tests")];
    while let Some(dir) = dirs.pop() {
        for item in std::fs::read_dir(dir).unwrap() {
            let path = item.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
            } else if path.file_name().is_some_and(|n| n != "binary.rs") {
                files.push(path);
            }
        }
    }
    for file in files {
        if let Ok(text) = std::fs::read_to_string(&file) {
            assert!(
                !text.contains("hop_encrypted_externally"),
                "{}",
                file.display()
            );
        }
    }
}

/// Criteria 1, 100 and 129 (plan task A8): the listen address set in the settings file is used
/// as it is, a wildcard one included, with no refusal and no warning; the start prints the listen
/// address, the version and that no public URL is set.
#[test]
fn a_listen_address_from_the_settings_file_is_used_as_is() {
    let data = tempfile::tempdir().unwrap();
    let file = data.path().join("cloud.toml");
    std::fs::write(&file, "listen = \"0.0.0.0:0\"\n").unwrap();
    let data_path = data.path().join("data");
    let (mut child, mut stdout, addr) = spawn(
        &[
            "--config",
            file.to_str().unwrap(),
            "--data",
            data_path.to_str().unwrap(),
        ],
        &[],
    );
    assert!(addr.starts_with("0.0.0.0:"), "{addr}");
    let mut lines = Vec::new();
    while lines.len() < 2 {
        let mut line = String::new();
        stdout.read_line(&mut line).unwrap();
        lines.push(line.trim().to_owned());
    }
    signal(&child, "-TERM");
    assert!(wait_with_limit(&mut child, Duration::from_secs(10)).is_some_and(|s| s.success()));
    assert!(lines[0].contains(" level=info event=version "), "{lines:?}");
    assert!(
        lines[1].ends_with(" msg=\"No public URL set: login and discovery are off.\""),
        "{lines:?}"
    );
    let mut rest = String::new();
    stdout.read_to_string(&mut rest).unwrap();
    assert!(!rest.to_lowercase().contains("warn"), "{rest}");
}
