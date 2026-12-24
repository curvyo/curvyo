//! Acceptance tests of the yccg epic's PR a1, the start, the data directory and the configuration:
//! criteria 1 and 14 of `specs/yccg-cloud/specification.md`, plus the configuration edges of
//! criterion 100 and plan task A8. Written before the implementation was read; the binary is
//! driven as a process, the fixture is `tests/fixtures/data-dir-format-1` (recorded from `main`).

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type Buf = Arc<Mutex<Vec<u8>>>;

/// One `curvyo-sync-server` process with its output collected; killed on drop.
struct Proc {
    child: Child,
    out: Buf,
    err: Buf,
}

fn drain(mut pipe: impl Read + Send + 'static) -> Buf {
    let buf = Buf::default();
    let sink = buf.clone();
    std::thread::spawn(move || {
        let mut chunk = [0u8; 4096];
        loop {
            match pipe.read(&mut chunk) {
                Ok(0) | Err(_) => break,
                Ok(n) => sink.lock().unwrap().extend_from_slice(&chunk[..n]),
            }
        }
    });
    buf
}

fn text(buf: &Buf) -> String {
    String::from_utf8_lossy(&buf.lock().unwrap()).into_owned()
}

fn args(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

impl Proc {
    fn spawn(args: &[String], env: &[(&str, &str)]) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_curvyo-sync-server"))
            .args(args)
            .envs(env.iter().copied())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let out = drain(child.stdout.take().unwrap());
        let err = drain(child.stderr.take().unwrap());
        Self { child, out, err }
    }

    /// The address named on the listen line, or `None` when the process exits first.
    fn listen_addr(&mut self) -> Option<String> {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let found = text(&self.out).lines().find_map(|l| {
                l.split_once(" event=listening address=")
                    .map(|(_, r)| r.split(' ').next().unwrap_or(r))
                    .map(str::to_owned)
            });
            if let Some(addr) = found {
                return Some(addr.trim().to_owned());
            }
            if self.child.try_wait().unwrap().is_some() || Instant::now() > deadline {
                return None;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Waits up to `limit` for the process to end by itself.
    fn exit_within(&mut self, limit: Duration) -> Option<ExitStatus> {
        let deadline = Instant::now() + limit;
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                return Some(status);
            }
            if Instant::now() > deadline {
                return None;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn alive(&mut self) -> bool {
        self.child.try_wait().unwrap().is_none()
    }

    /// Kills the process and returns what it wrote to stdout and stderr.
    fn finish(&mut self) -> (String, String) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        std::thread::sleep(Duration::from_millis(100));
        (text(&self.out), text(&self.err))
    }
}

impl Drop for Proc {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

/// The fixture copied into a fresh directory; returns the directory handle and the data path.
fn fixture_copy() -> (tempfile::TempDir, PathBuf) {
    fn copy(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let target = to.join(entry.file_name());
            if entry.path().is_dir() {
                copy(&entry.path(), &target);
            } else {
                std::fs::copy(entry.path(), target).unwrap();
            }
        }
    }
    let root = tempfile::tempdir().unwrap();
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/data-dir-format-1");
    let data = root.path().join("data");
    copy(&source, &data);
    (root, data)
}

/// Every file under `dir` by relative name; directories map to `None`.
fn tree(dir: &Path) -> BTreeMap<String, Option<Vec<u8>>> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Option<Vec<u8>>>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.file_name().is_some_and(|n| n == "admin.sock") {
                continue;
            }
            let name = path.strip_prefix(root).unwrap().display().to_string();
            if path.is_dir() {
                out.insert(name, None);
                walk(root, &path, out);
            } else {
                out.insert(name, Some(std::fs::read(&path).unwrap()));
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

/// Plain HTTP `GET` on a loopback address, with the body; `None` when nothing answers.
fn get(addr: &str, path: &str) -> Option<String> {
    let mut stream = TcpStream::connect(addr).ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(3))).ok()?;
    stream
        .write_all(
            format!("GET {path} HTTP/1.1\r\nHost: relay\r\nConnection: close\r\n\r\n").as_bytes(),
        )
        .ok()?;
    let mut response = String::new();
    stream.read_to_string(&mut response).ok()?;
    response
        .split_once("\r\n\r\n")
        .map(|(_, body)| body.trim().to_owned())
}

// ---- criterion 1: the start -----------------------------------------------------------------

/// Criterion 1: one command with no TLS option and no listen setting starts on `127.0.0.1:8787`,
/// prints its listen address, its version and "No public URL set: login and discovery are off.",
/// stays running, answers on loopback only, and speaks no TLS. (Port 8787 must be free.)
#[test]
fn c1_no_settings_starts_on_loopback_8787_with_the_start_lines() {
    let data = tempfile::tempdir().unwrap();
    let mut proc = Proc::spawn(&args(&["--data", data.path().to_str().unwrap()]), &[]);
    assert_eq!(
        proc.listen_addr().as_deref(),
        Some("127.0.0.1:8787"),
        "criterion 1: the default listen address"
    );
    std::thread::sleep(Duration::from_secs(1));
    assert!(
        proc.alive(),
        "criterion 1: the server stays running with no further setup"
    );
    let (out, err) = proc.finish();
    assert!(
        out.contains(env!("CARGO_PKG_VERSION")),
        "criterion 1: the version is not printed: {out}"
    );
    assert!(
        out.contains("No public URL set: login and discovery are off."),
        "criterion 1: the public URL line is not the one the criterion names: {out}"
    );
    assert!(
        !err.to_lowercase().contains("error"),
        "criterion 1: stderr: {err}"
    );
    // Re-check the loopback default by behaviour in a second run.
    let mut again = Proc::spawn(&args(&["--data", data.path().to_str().unwrap()]), &[]);
    assert_eq!(again.listen_addr().as_deref(), Some("127.0.0.1:8787"));
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(
        get("127.0.0.1:8787", "/healthz").as_deref(),
        Some("ok"),
        "criterion 1: the loopback address answers"
    );
    assert!(
        TcpStream::connect_timeout(&"127.0.0.2:8787".parse().unwrap(), Duration::from_secs(2))
            .is_err(),
        "criterion 1: the default listen answers on another address of 127.0.0.0/8"
    );
    // No TLS: a TLS ClientHello gets no TLS answer (the first byte of a handshake reply is 0x16).
    let mut tls = TcpStream::connect("127.0.0.1:8787").unwrap();
    tls.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
    tls.write_all(&[0x16, 0x03, 0x01, 0x00, 0x05, 0x01, 0x00, 0x00, 0x01, 0x00])
        .unwrap();
    let mut reply = [0u8; 16];
    let n = tls.read(&mut reply).unwrap_or(0);
    assert!(
        n == 0 || reply[0] != 0x16,
        "criterion 1: the server answered a TLS handshake: {:02x?}",
        &reply[..n]
    );
}

/// Criterion 1 with a public URL from the environment: the URL is printed and the "no public URL"
/// line is not.
#[test]
fn c1_public_url_from_the_environment_is_printed() {
    let data = tempfile::tempdir().unwrap();
    let listen = format!("127.0.0.1:{}", free_port());
    let mut proc = Proc::spawn(
        &args(&["--data", data.path().to_str().unwrap()]),
        &[
            ("CURVYO_SYNC_LISTEN", &listen),
            ("CURVYO_SYNC_PUBLIC_URL", "https://cloud.example"),
            ("CURVYO_SYNC_DISCOVERY", "false"),
        ],
    );
    assert_eq!(proc.listen_addr().as_deref(), Some(listen.as_str()));
    std::thread::sleep(Duration::from_millis(300));
    let (out, _) = proc.finish();
    assert!(
        out.contains("https://cloud.example"),
        "criterion 1: the URL is not printed: {out}"
    );
    assert!(
        !out.contains("No public URL set"),
        "criterion 1: the no-URL line with a URL: {out}"
    );
}

// ---- criterion 14: the data directory -------------------------------------------------------

/// Criterion 14: a directory written by the current relay opens unchanged: every room file is
/// byte-identical after the start, the start prints "opened as is", and the only new files are the
/// marker and the lock.
#[test]
fn c14_fixture_opens_as_is_and_every_room_file_stays_byte_identical() {
    let (_root, data) = fixture_copy();
    let before = tree(&data);
    let listen = format!("127.0.0.1:{}", free_port());
    let mut proc = Proc::spawn(
        &args(&["--listen", &listen, "--data", data.to_str().unwrap()]),
        &[],
    );
    assert_eq!(
        proc.listen_addr().as_deref(),
        Some(listen.as_str()),
        "criterion 14: the fixture starts"
    );
    std::thread::sleep(Duration::from_millis(300));
    let (out, err) = proc.finish();
    assert!(
        out.to_lowercase().contains("opened as is"),
        "criterion 14: the start does not say the data was opened as is: {out}"
    );
    assert!(
        !err.to_lowercase().contains("error"),
        "criterion 14: stderr: {err}"
    );
    let after = tree(&data);
    for (name, bytes) in &before {
        if let Some(bytes) = bytes {
            assert_eq!(
                after.get(name),
                Some(&Some(bytes.clone())),
                "criterion 14: room file {name} changed or vanished"
            );
        }
    }
    let new: Vec<&String> = after.keys().filter(|k| !before.contains_key(*k)).collect();
    for name in &new {
        assert!(
            *name == "curvyo-data.toml" || *name == "lock",
            "criterion 14: an unexpected new file {name}"
        );
    }
    let marker = after
        .get("curvyo-data.toml")
        .and_then(Clone::clone)
        .expect("criterion 14: the marker is written");
    let marker = String::from_utf8(marker).unwrap();
    assert!(
        marker.lines().any(|l| l.trim() == "format = 5"),
        "criterion 14: the marker says {marker:?}, not format 5 (plan task B1.0 raised it, D2a.4 again)"
    );
}

/// Criterion 14: a directory with a newer format number is refused with a message; nothing is
/// opened, nothing is rewritten and the marker keeps its text.
#[test]
fn c14_newer_format_is_refused_and_nothing_changes() {
    for newer in ["format = 6\n", "format = 99\n"] {
        let (_root, data) = fixture_copy();
        std::fs::write(data.join("curvyo-data.toml"), newer).unwrap();
        let before = tree(&data);
        let listen = format!("127.0.0.1:{}", free_port());
        let mut proc = Proc::spawn(
            &args(&["--listen", &listen, "--data", data.to_str().unwrap()]),
            &[],
        );
        let status = proc.exit_within(Duration::from_secs(5));
        let (out, err) = proc.finish();
        assert!(
            status.is_some_and(|s| !s.success()),
            "criterion 14: a directory of {newer:?} was accepted: {out}"
        );
        assert!(
            !out.contains("listening on"),
            "criterion 14: it listened: {out}"
        );
        assert!(
            !out.to_lowercase().contains("opened as is"),
            "criterion 14: opened as is: {out}"
        );
        assert!(
            !err.trim().is_empty(),
            "criterion 14: no message for {newer:?}"
        );
        assert_eq!(
            tree(&data),
            before,
            "criterion 14: the refused directory was changed"
        );
    }
}

/// Criterion 14: a second process on the same directory is refused by the lock, and the first one
/// keeps serving.
#[test]
fn c14_second_process_is_refused_by_the_lock() {
    let (_root, data) = fixture_copy();
    let first_listen = format!("127.0.0.1:{}", free_port());
    let mut first = Proc::spawn(
        &args(&["--listen", &first_listen, "--data", data.to_str().unwrap()]),
        &[],
    );
    assert_eq!(first.listen_addr().as_deref(), Some(first_listen.as_str()));
    let second_listen = format!("127.0.0.1:{}", free_port());
    let mut second = Proc::spawn(
        &args(&["--listen", &second_listen, "--data", data.to_str().unwrap()]),
        &[],
    );
    let status = second.exit_within(Duration::from_secs(5));
    let (out, err) = second.finish();
    assert!(
        status.is_some_and(|s| !s.success()),
        "criterion 14: a second process ran on the same data directory: {out} {err}"
    );
    assert!(
        !out.contains("listening on"),
        "criterion 14: the second process listened"
    );
    assert!(first.alive(), "criterion 14: the first process stopped");
    assert_eq!(
        get(&first_listen, "/healthz").as_deref(),
        Some("ok"),
        "criterion 14: the first process no longer answers"
    );
}

// ---- configuration edges (criterion 100, plan A8) -------------------------------------------

/// Precedence: flag over environment over file, each alone when the higher ones are absent.
#[test]
fn c100_precedence_is_flag_then_environment_then_file() {
    let config_dir = tempfile::tempdir().unwrap();
    let file_listen = format!("127.0.0.1:{}", free_port());
    let env_listen = format!("127.0.0.1:{}", free_port());
    let flag_listen = format!("127.0.0.1:{}", free_port());
    let config = config_dir.path().join("sync.toml");
    std::fs::write(&config, format!("listen = \"{file_listen}\"\n")).unwrap();
    let config_str = config.to_str().unwrap();

    let data = tempfile::tempdir().unwrap();
    let data_str = data.path().to_str().unwrap();
    let mut all = Proc::spawn(
        &args(&[
            "--config",
            config_str,
            "--listen",
            &flag_listen,
            "--data",
            data_str,
        ]),
        &[("CURVYO_SYNC_LISTEN", &env_listen)],
    );
    assert_eq!(
        all.listen_addr().as_deref(),
        Some(flag_listen.as_str()),
        "the flag wins"
    );
    all.finish();

    let data2 = tempfile::tempdir().unwrap();
    let mut env_only = Proc::spawn(
        &args(&[
            "--config",
            config_str,
            "--data",
            data2.path().to_str().unwrap(),
        ]),
        &[("CURVYO_SYNC_LISTEN", &env_listen)],
    );
    assert_eq!(
        env_only.listen_addr().as_deref(),
        Some(env_listen.as_str()),
        "the environment beats the file"
    );
    env_only.finish();

    let data3 = tempfile::tempdir().unwrap();
    let mut file_only = Proc::spawn(
        &args(&[
            "--config",
            config_str,
            "--data",
            data3.path().to_str().unwrap(),
        ]),
        &[],
    );
    assert_eq!(
        file_only.listen_addr().as_deref(),
        Some(file_listen.as_str()),
        "the file is used alone"
    );
    file_only.finish();
}

/// An unknown key in the configuration file is refused with its name.
#[test]
fn c100_unknown_key_is_refused_by_name() {
    let config_dir = tempfile::tempdir().unwrap();
    let config = config_dir.path().join("sync.toml");
    std::fs::write(&config, "bogus_setting = 1\n").unwrap();
    let data = tempfile::tempdir().unwrap();
    let mut proc = Proc::spawn(
        &args(&[
            "--config",
            config.to_str().unwrap(),
            "--data",
            data.path().to_str().unwrap(),
        ]),
        &[],
    );
    let status = proc.exit_within(Duration::from_secs(5));
    let (out, err) = proc.finish();
    assert!(
        status.is_some_and(|s| !s.success()),
        "an unknown key was accepted: {out}"
    );
    assert!(
        err.contains("bogus_setting"),
        "the unknown key is not named: {err}"
    );
    assert!(!out.contains("listening on"));
}

/// A public URL with a path, a bare scheme or an empty host is refused at start.
#[test]
fn c100_public_url_with_a_path_or_no_host_is_refused() {
    for bad in [
        "https://cloud.example/curvyo",
        "https://",
        "ftp://cloud.example",
        "cloud.example",
    ] {
        let data = tempfile::tempdir().unwrap();
        let mut proc = Proc::spawn(
            &args(&["--data", data.path().to_str().unwrap()]),
            &[
                ("CURVYO_SYNC_LISTEN", &format!("127.0.0.1:{}", free_port())),
                ("CURVYO_SYNC_PUBLIC_URL", bad),
                ("CURVYO_SYNC_DISCOVERY", "false"),
            ],
        );
        let status = proc.exit_within(Duration::from_secs(5));
        let (out, _) = proc.finish();
        assert!(
            status.is_some_and(|s| !s.success()),
            "public_url {bad:?} was accepted: {out}"
        );
        assert!(!out.contains("listening on"), "public_url {bad:?} listened");
    }
}

/// Bad values are refused: an invalid listen address and an invalid trusted proxy entry.
#[test]
fn c100_invalid_listen_and_invalid_trusted_proxy_are_refused() {
    let data = tempfile::tempdir().unwrap();
    let mut bad_listen = Proc::spawn(
        &args(&["--data", data.path().to_str().unwrap()]),
        &[("CURVYO_SYNC_LISTEN", "not an address")],
    );
    assert!(
        bad_listen
            .exit_within(Duration::from_secs(5))
            .is_some_and(|s| !s.success())
    );
    bad_listen.finish();

    let config_dir = tempfile::tempdir().unwrap();
    let config = config_dir.path().join("sync.toml");
    std::fs::write(&config, "trusted_proxies = [\"not-a-cidr\"]\n").unwrap();
    let data2 = tempfile::tempdir().unwrap();
    let mut bad_proxy = Proc::spawn(
        &args(&[
            "--config",
            config.to_str().unwrap(),
            "--data",
            data2.path().to_str().unwrap(),
        ]),
        &[],
    );
    let status = bad_proxy.exit_within(Duration::from_secs(5));
    let (out, _) = bad_proxy.finish();
    assert!(
        status.is_some_and(|s| !s.success()),
        "a bad trusted proxy was accepted: {out}"
    );
}

/// A secret is never accepted on the command line: an unknown flag is refused, and the value does
/// not come back on any output.
#[test]
fn c100_a_secret_on_the_command_line_is_refused_and_not_echoed() {
    let data = tempfile::tempdir().unwrap();
    let mut proc = Proc::spawn(
        &args(&[
            "--data",
            data.path().to_str().unwrap(),
            "--client-secret=hunter2-7731",
        ]),
        &[],
    );
    let status = proc.exit_within(Duration::from_secs(5));
    let (out, err) = proc.finish();
    assert!(
        status.is_some_and(|s| !s.success()),
        "a secret flag was accepted: {out}"
    );
    assert!(
        !out.contains("hunter2-7731") && !err.contains("hunter2-7731"),
        "the secret was echoed: {out} {err}"
    );
}

/// Fix round (2026-12-11): `http://` as a public URL is refused for a non-loopback host (a
/// public URL is https for a real host); `http://localhost` is accepted.
#[test]
fn c1_http_public_url_is_refused_for_a_non_loopback_host_only() {
    for bad in ["http://cloud.example", "http://192.0.2.10:8787"] {
        let data = tempfile::tempdir().unwrap();
        let mut proc = Proc::spawn(
            &args(&["--data", data.path().to_str().unwrap()]),
            &[
                ("CURVYO_SYNC_LISTEN", &format!("127.0.0.1:{}", free_port())),
                ("CURVYO_SYNC_PUBLIC_URL", bad),
                ("CURVYO_SYNC_DISCOVERY", "false"),
            ],
        );
        let status = proc.exit_within(Duration::from_secs(5));
        let (out, _) = proc.finish();
        assert!(
            status.is_some_and(|s| !s.success()),
            "public_url {bad:?} was accepted: {out}"
        );
    }
    let data = tempfile::tempdir().unwrap();
    let listen = format!("127.0.0.1:{}", free_port());
    let mut ok = Proc::spawn(
        &args(&["--data", data.path().to_str().unwrap()]),
        &[
            ("CURVYO_SYNC_LISTEN", &listen),
            ("CURVYO_SYNC_PUBLIC_URL", "http://localhost:8787"),
            ("CURVYO_SYNC_DISCOVERY", "false"),
        ],
    );
    assert_eq!(ok.listen_addr().as_deref(), Some(listen.as_str()));
    std::thread::sleep(Duration::from_millis(300));
    let (out, _) = ok.finish();
    assert!(
        out.contains("http://localhost:8787"),
        "the loopback http URL is not accepted: {out}"
    );
}

/// Fix round (2026-12-11): `name`, `web`, `log_level` and `discovery` are not settings yet and are
/// refused in the configuration file as unknown keys, each by its name.
/// (a2: `name` and `web` became settings; a3: `discovery` did; e1: `log_level` did, and an unknown
/// level is refused naming the key, criterion 99; mechanical edits by the implementer.)
#[test]
#[allow(clippy::single_element_loop)]
fn c100_settings_without_a_feature_are_refused_as_unknown_keys() {
    for line in ["log_level = \"verbose\""] {
        let key = line.split(' ').next().unwrap();
        let config_dir = tempfile::tempdir().unwrap();
        let config = config_dir.path().join("sync.toml");
        std::fs::write(&config, format!("{line}\n")).unwrap();
        let data = tempfile::tempdir().unwrap();
        let mut proc = Proc::spawn(
            &args(&[
                "--config",
                config.to_str().unwrap(),
                "--data",
                data.path().to_str().unwrap(),
            ]),
            &[],
        );
        let status = proc.exit_within(Duration::from_secs(5));
        let (out, err) = proc.finish();
        assert!(
            status.is_some_and(|s| !s.success()),
            "`{line}` was accepted: {out}"
        );
        assert!(
            err.contains(key),
            "`{key}` is not named in the refusal: {err}"
        );
    }
}
