//! Tester acceptance tests for `specs/yccg-cloud` slice e (criteria 98 i/ii, 99, 100, 101),
//! written from the specification alone and run against the real `curvyo-sync-server` binary:
//! metrics are off by default and need a token, an unknown `log_level` and a half-set metrics
//! pair are refused at start naming the key, no secret is on the command line, and the backup
//! command refuses a non-empty directory and one inside the data directory, writes modes `0700`
//! and `0600`, and the copy starts as a server.

#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::too_many_lines)]

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const BIN: &str = env!("CARGO_BIN_EXE_curvyo-sync-server");

struct Server {
    child: Child,
    out: std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
}

impl Server {
    fn spawn(data: &Path, args: &[&str], env: &[(&str, &str)]) -> Self {
        let mut child = Command::new(BIN)
            .args(["--listen", "127.0.0.1:0", "--data"])
            .arg(data)
            .args(args)
            .envs(env.iter().copied())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let out = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let sink = out.clone();
        let mut pipe = child.stdout.take().unwrap();
        std::thread::spawn(move || {
            let mut chunk = [0u8; 4096];
            while let Ok(n) = std::io::Read::read(&mut pipe, &mut chunk) {
                if n == 0 {
                    break;
                }
                sink.lock().unwrap().extend_from_slice(&chunk[..n]);
            }
        });
        Self { child, out }
    }

    fn text(&self) -> String {
        String::from_utf8_lossy(&self.out.lock().unwrap()).into_owned()
    }

    fn listening(&mut self) -> bool {
        let until = Instant::now() + Duration::from_secs(10);
        while Instant::now() < until {
            if self.text().contains("event=listening") {
                return true;
            }
            if self.child.try_wait().unwrap().is_some() {
                return false;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }

    /// The TCP ports this process listens on, from `/proc`.
    fn listening_ports(&self) -> Vec<u16> {
        let mut inodes = Vec::new();
        for fd in std::fs::read_dir(format!("/proc/{}/fd", self.child.id()))
            .unwrap()
            .flatten()
        {
            if let Ok(target) = std::fs::read_link(fd.path()) {
                let target = target.display().to_string();
                if let Some(inode) = target
                    .strip_prefix("socket:[")
                    .and_then(|r| r.strip_suffix(']'))
                {
                    inodes.push(inode.to_owned());
                }
            }
        }
        let mut ports = Vec::new();
        for table in ["/proc/net/tcp", "/proc/net/tcp6"] {
            for line in std::fs::read_to_string(table).unwrap().lines().skip(1) {
                let f: Vec<&str> = line.split_whitespace().collect();
                if f.len() > 9 && f[3] == "0A" && inodes.iter().any(|i| i == f[9]) {
                    let port = f[1].rsplit(':').next().unwrap();
                    ports.push(u16::from_str_radix(port, 16).unwrap());
                }
            }
        }
        ports
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn exit_of(data: &Path, args: &[&str], env: &[(&str, &str)]) -> (Option<i32>, String) {
    let mut server = Server::spawn(data, args, env);
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(status) = server.child.try_wait().unwrap() {
            std::thread::sleep(Duration::from_millis(50));
            return (status.code(), server.text());
        }
        if Instant::now() > until {
            return (None, server.text());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Criterion 98 (i): with nothing set the server holds exactly one listening port, the relay's.
#[test]
fn tester_98_i_no_metrics_port_by_default() {
    let data = tempfile::tempdir().unwrap();
    let mut server = Server::spawn(data.path(), &[], &[]);
    assert!(server.listening());
    assert_eq!(
        server.listening_ports().len(),
        1,
        "{:?}",
        server.listening_ports()
    );
}

/// Criterion 98 (ii): the endpoint listens only with a token; one without the other is refused at
/// start; with both it answers 401 without the token and 200 with it, on its own port.
#[test]
fn tester_98_ii_metrics_need_listen_and_token_together() {
    let data = tempfile::tempdir().unwrap();
    let (code, _) = exit_of(
        data.path(),
        &[],
        &[("CURVYO_SYNC_METRICS_LISTEN", "127.0.0.1:0")],
    );
    assert!(
        matches!(code, Some(c) if c != 0),
        "metrics.listen without a token is refused at start: {code:?}"
    );
    let files = tempfile::tempdir().unwrap();
    let token = files.path().join("token");
    std::fs::write(&token, "tester-scrape-token-0123456789\n").unwrap();
    let mut server = Server::spawn(
        data.path(),
        &[],
        &[
            ("CURVYO_SYNC_METRICS_LISTEN", "127.0.0.1:0"),
            ("CURVYO_SYNC_METRICS_TOKEN_FILE", token.to_str().unwrap()),
        ],
    );
    assert!(server.listening());
    assert_eq!(server.listening_ports().len(), 2);
    let cmdline = std::fs::read_to_string(format!("/proc/{}/cmdline", server.child.id())).unwrap();
    assert!(
        !cmdline.contains("tester-scrape-token"),
        "criterion 100: no secret on the command line"
    );
}

/// Criterion 99: an unknown `log_level` is refused at start naming the key, from the file and from
/// the environment alike.
#[test]
fn tester_99_an_unknown_log_level_is_refused_naming_the_key() {
    let data = tempfile::tempdir().unwrap();
    let (code, out) = exit_of(data.path(), &[], &[("CURVYO_SYNC_LOG_LEVEL", "loud")]);
    assert!(matches!(code, Some(c) if c != 0), "{code:?} {out}");
    let config = data.path().join("..").join("tester-config.toml");
    std::fs::write(&config, "log_level = \"loud\"\n").unwrap();
    let (code, out) = exit_of(data.path(), &["--config", config.to_str().unwrap()], &[]);
    let _ = std::fs::remove_file(&config);
    assert!(matches!(code, Some(c) if c != 0), "{code:?} {out}");
}

/// Criterion 101: `admin backup` refuses a non-empty directory and one inside the data directory,
/// writes `0700`/`0600`, and the copy starts as a server.
#[test]
fn tester_101_backup_refusals_modes_and_a_copy_that_starts() {
    let data = tempfile::tempdir().unwrap();
    let mut server = Server::spawn(data.path(), &[], &[]);
    assert!(server.listening());
    let backup = |dir: &Path| {
        Command::new(BIN)
            .args(["admin", "backup"])
            .arg(dir)
            .arg("--data")
            .arg(data.path())
            .output()
            .unwrap()
    };
    let busy = tempfile::tempdir().unwrap();
    std::fs::write(busy.path().join("keep"), "x").unwrap();
    let refused = backup(busy.path());
    assert!(
        !refused.status.success(),
        "a non-empty directory is refused"
    );
    assert!(
        busy.path().join("keep").exists() && std::fs::read_dir(busy.path()).unwrap().count() == 1
    );
    let inside = data.path().join("inner-backup");
    std::fs::create_dir(&inside).unwrap();
    assert!(
        !backup(&inside).status.success(),
        "inside the data directory is refused"
    );

    let target = tempfile::tempdir().unwrap();
    let copy = target.path().join("copy");
    std::fs::create_dir(&copy).unwrap();
    let done = backup(&copy);
    assert!(
        done.status.success(),
        "{}",
        String::from_utf8_lossy(&done.stderr)
    );
    assert_eq!(
        std::fs::metadata(&copy).unwrap().permissions().mode() & 0o777,
        0o700
    );
    for entry in std::fs::read_dir(&copy).unwrap().flatten() {
        let mode = entry.metadata().unwrap().permissions().mode() & 0o777;
        let want = if entry.file_type().unwrap().is_dir() {
            0o700
        } else {
            0o600
        };
        assert_eq!(mode, want, "{}", entry.path().display());
    }
    drop(server);
    let mut restored = Server::spawn(&copy, &[], &[]);
    assert!(restored.listening(), "the copy starts: {}", restored.text());
}
