//! Acceptance tests of `specs/0173-connector-network` written by the tester from the spec, black
//! box: the connector binary with a `grbl-tcp` controller against a fake GRBL on a TCP socket,
//! and the refusals of `connector.toml`. No production code is read for these.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs::{self, File};
use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const BIN: &str = env!("CARGO_BIN_EXE_curvyo-connector-server");

/// Per connection: the accept time and, if the fake closed it, the close time.
type ConnectionLog = Arc<Mutex<Vec<(Instant, Option<Instant>)>>>;

/// A fake GRBL on a socket: greets, answers a lone `?` with an Idle status line and `ok` to each
/// newline-terminated line. The first `close_first` connections are closed soon after the greeting.
struct FakeGrbl {
    port: u16,
    received: Arc<Mutex<Vec<u8>>>,
    /// Per connection: the accept time and, if the fake closed it, the close time.
    connections: ConnectionLog,
}

impl FakeGrbl {
    fn start(close_first: usize) -> FakeGrbl {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let received = Arc::new(Mutex::new(Vec::new()));
        let connections = Arc::new(Mutex::new(Vec::new()));
        let (rec, conns) = (received.clone(), connections.clone());
        std::thread::spawn(move || {
            for (index, stream) in listener.incoming().flatten().enumerate() {
                let slot = {
                    let mut conns = conns.lock().unwrap();
                    conns.push((Instant::now(), None));
                    conns.len() - 1
                };
                let (rec, conns) = (rec.clone(), conns.clone());
                std::thread::spawn(move || {
                    serve(stream, index < close_first, &rec, &conns, slot);
                });
            }
        });
        FakeGrbl {
            port,
            received,
            connections,
        }
    }

    fn connection_count(&self) -> usize {
        self.connections.lock().unwrap().len()
    }

    #[allow(clippy::naive_bytecount)]
    fn status_polls(&self) -> usize {
        self.received
            .lock()
            .unwrap()
            .iter()
            .filter(|&&b| b == b'?')
            .count()
    }
}

fn serve(
    mut stream: TcpStream,
    close_soon: bool,
    received: &Mutex<Vec<u8>>,
    connections: &Mutex<Vec<(Instant, Option<Instant>)>>,
    slot: usize,
) {
    let _ = stream.write_all(b"\r\nGrbl 1.1h ['$' for help]\r\n");
    if close_soon {
        std::thread::sleep(Duration::from_millis(300));
        let _ = stream.shutdown(Shutdown::Both);
        connections.lock().unwrap()[slot].1 = Some(Instant::now());
        return;
    }
    let mut buf = [0u8; 256];
    let mut line = Vec::new();
    loop {
        let n = match stream.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => n,
        };
        for &byte in &buf[..n] {
            received.lock().unwrap().push(byte);
            if byte == b'?' {
                let _ = stream.write_all(b"<Idle|MPos:0.000,0.000,0.000|FS:0,0>\r\n");
            } else if byte == 0x18 {
                // Soft reset: GRBL greets again.
                line.clear();
                let _ = stream.write_all(b"\r\nGrbl 1.1h ['$' for help]\r\n");
            } else if byte == b'\n' {
                let text = String::from_utf8_lossy(&line).trim().to_owned();
                line.clear();
                let reply: &[u8] = match text.as_str() {
                    "$I" => b"[VER:1.1h.20190825:]\r\n[OPT:V,15,128]\r\nok\r\n",
                    "$$" => b"$0=10\r\n$32=0\r\nok\r\n",
                    "" => b"",
                    _ => b"ok\r\n",
                };
                let _ = stream.write_all(reply);
            } else if byte != b'\r' {
                line.push(byte);
            }
        }
    }
}

/// A TCP port with nothing listening on it (bound, then released).
fn closed_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port()
}

fn write_config(state: &Path, text: &str) {
    fs::create_dir_all(state).unwrap();
    fs::write(state.join("connector.toml"), text).unwrap();
}

/// `format = 3` with a `grbl-tcp` controller; `controller` is the extra key lines of the table.
fn grbl_tcp_config(host: &str, port: u16) -> String {
    format!(
        "format = 3\nname = \"Lab Laser\"\nowner = \"Tester\"\nlisten = \"127.0.0.1:0\"\n\
         [controller]\nkind = \"grbl-tcp\"\nhost = \"{host}\"\nport = {port}\n"
    )
}

/// A running connector: its stdout and stderr go to one file, its stdin stays open.
struct Connector {
    child: Child,
    output: PathBuf,
}

impl Connector {
    fn spawn(state: &Path, output: PathBuf, envs: &[(&str, &str)]) -> Connector {
        let file = File::create(&output).unwrap();
        let copy = file.try_clone().unwrap();
        let mut command = Command::new(BIN);
        command
            .arg("--state-dir")
            .arg(state)
            .stdin(Stdio::piped())
            .stdout(file)
            .stderr(copy);
        for (key, value) in envs {
            command.env(key, value);
        }
        Connector {
            child: command.spawn().unwrap(),
            output,
        }
    }

    fn text(&self) -> String {
        fs::read_to_string(&self.output).unwrap_or_default()
    }

    fn is_running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    /// Waits for the process to end; `None` when it did not end in time.
    fn wait_exit(&mut self, timeout: Duration) -> Option<std::process::ExitStatus> {
        let start = Instant::now();
        while start.elapsed() < timeout {
            if let Ok(Some(status)) = self.child.try_wait() {
                return Some(status);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        None
    }
}

impl Drop for Connector {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn wait_until(timeout: Duration, mut condition: impl FnMut() -> bool) -> bool {
    let start = Instant::now();
    while start.elapsed() < timeout {
        if condition() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    condition()
}

fn scratch(name: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let state = dir.path().join(name);
    (dir, state)
}

// Criterion 1: the connector connects to the machine at host:port and talks GRBL to it.
#[test]
fn t0173_c01_grbl_tcp_connects_and_polls_status() {
    let grbl = FakeGrbl::start(0);
    let (dir, state) = scratch("state");
    write_config(&state, &grbl_tcp_config("127.0.0.1", grbl.port));
    let mut connector = Connector::spawn(&state, dir.path().join("run1.txt"), &[]);
    let polled = wait_until(Duration::from_secs(10), || grbl.status_polls() >= 1);
    assert!(
        polled,
        "no status poll reached the fake GRBL; received {:?}; connector: {}",
        String::from_utf8_lossy(&grbl.received.lock().unwrap()),
        connector.text()
    );
    assert!(connector.is_running(), "the connector stopped");
    assert!(
        !connector.text().contains("Cannot reach"),
        "{}",
        connector.text()
    );
}

// Criterion 4: a connection lost while idle is reconnected within 10 s; the machine comes back.
#[test]
fn t0173_c04_idle_connection_lost_is_reconnected_within_10_seconds() {
    let grbl = FakeGrbl::start(1);
    let (dir, state) = scratch("state");
    write_config(&state, &grbl_tcp_config("127.0.0.1", grbl.port));
    let mut connector = Connector::spawn(&state, dir.path().join("run4.txt"), &[]);
    let back = wait_until(Duration::from_secs(20), || grbl.connection_count() >= 2);
    assert!(back, "no second connection after the idle one was closed");
    let (closed, reopened) = {
        let conns = grbl.connections.lock().unwrap();
        (conns[0].1.expect("first connection was closed"), conns[1].0)
    };
    assert!(
        reopened.duration_since(closed) <= Duration::from_secs(10),
        "reconnect took longer than 10 s"
    );
    let polled = wait_until(Duration::from_secs(10), || grbl.status_polls() >= 1);
    assert!(
        polled,
        "no status poll on the new connection; received {:?}",
        String::from_utf8_lossy(&grbl.received.lock().unwrap())
    );
    assert!(connector.is_running());
}

// Criterion 5: an unreachable host:port at start: the connector starts, keeps trying, no panic,
// at most one attempt per second.
#[test]
fn t0173_c05_unreachable_machine_starts_and_retries_slowly() {
    let port = closed_port();
    let (dir, state) = scratch("state");
    write_config(&state, &grbl_tcp_config("127.0.0.1", port));
    let mut connector = Connector::spawn(&state, dir.path().join("run5.txt"), &[]);
    std::thread::sleep(Duration::from_millis(4000));
    assert!(
        connector.is_running(),
        "the connector exited: {}",
        connector.text()
    );
    let text = connector.text();
    assert!(!text.contains("panicked"), "{text}");
    let notices = text.matches("Cannot reach").count();
    assert!(
        notices <= 5,
        "{notices} notices in 4 s, which is a busy retry: {text}"
    );
}

// Criterion 7: invalid grbl-tcp settings are refused at start, naming the key.
#[test]
fn t0173_c07_invalid_grbl_tcp_settings_are_refused_naming_the_key() {
    let cases: [(&str, &str, &str); 5] = [
        (
            "empty host",
            "kind = \"grbl-tcp\"\nhost = \"\"\nport = 7\n",
            "host",
        ),
        (
            "port 0",
            "kind = \"grbl-tcp\"\nhost = \"127.0.0.1\"\nport = 0\n",
            "port",
        ),
        (
            "port 65536",
            "kind = \"grbl-tcp\"\nhost = \"127.0.0.1\"\nport = 65536\n",
            "port",
        ),
        (
            "baud on grbl-tcp",
            "kind = \"grbl-tcp\"\nhost = \"127.0.0.1\"\nport = 7\nbaud = 115200\n",
            "baud",
        ),
        (
            "host on grbl-serial",
            "kind = \"grbl-serial\"\nport = \"/dev/ttyUSB0\"\nhost = \"127.0.0.1\"\n",
            "host",
        ),
    ];
    for (label, controller, key) in cases {
        let (dir, state) = scratch("state");
        write_config(
            &state,
            &format!(
                "format = 3\nname = \"Lab\"\nowner = \"Tester\"\nlisten = \"127.0.0.1:0\"\n\
                 [controller]\n{controller}"
            ),
        );
        let mut connector = Connector::spawn(&state, dir.path().join("refuse.txt"), &[]);
        let status = connector
            .wait_exit(Duration::from_secs(10))
            .unwrap_or_else(|| panic!("{label}: the connector kept running"));
        assert!(!status.success(), "{label}: accepted");
        let text = connector.text();
        assert!(
            text.contains(key),
            "{label}: the message does not name `{key}`: {text}"
        );
    }
}

// Criterion 10: the controller's host is in no log or terminal line.
#[test]
fn t0173_c10_controller_host_is_in_no_log_line() {
    // 127.0.0.2 is loopback, so it is distinct from the connector's own 127.0.0.1 listen address.
    let port = closed_port();
    let (dir, state) = scratch("state");
    write_config(&state, &grbl_tcp_config("127.0.0.2", port));
    let mut connector = Connector::spawn(&state, dir.path().join("run10.txt"), &[]);
    std::thread::sleep(Duration::from_millis(3000));
    assert!(connector.is_running());
    let mut seen = Vec::new();
    for entry in fs::read_dir(&state).unwrap().flatten() {
        if entry.file_name() == "connector.toml" {
            continue;
        }
        if let Ok(text) = fs::read_to_string(entry.path()) {
            seen.push(text);
        }
    }
    for text in &seen {
        assert!(
            !text.contains("127.0.0.2"),
            "a state file holds the host: {text}"
        );
    }
}

// Criterion 10, terminal part: the connector's terminal output (its log as the owner sees it at
// start) must not carry the controller's host outside the status line.
#[test]
fn t0173_c10_terminal_output_has_no_controller_host() {
    let port = closed_port();
    let (dir, state) = scratch("state");
    write_config(&state, &grbl_tcp_config("127.0.0.2", port));
    let mut connector = Connector::spawn(&state, dir.path().join("run10t.txt"), &[]);
    std::thread::sleep(Duration::from_millis(3000));
    assert!(connector.is_running());
    let text = connector.text();
    assert!(
        !text.contains("127.0.0.2"),
        "the terminal output carries the host: {text}"
    );
}
