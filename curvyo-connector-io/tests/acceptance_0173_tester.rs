//! Acceptance tests of `specs/0173-connector-network` slice 2 written by the tester, black box:
//! the connector binary advertises through a fake Avahi (a zbus service written for these tests)
//! on a private `dbus-daemon`, reached through `DBUS_SYSTEM_BUS_ADDRESS`. No real Avahi runs.
//! The binary is `target/debug/curvyo-connector-server` (build the server crate first).
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs::{self, File};
use std::future::Future;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

use zbus::OwnedObjectPath;

const SERVER_PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../target/debug/curvyo-connector-server"
);
const AVAHI_NAME: &str = "org.freedesktop.Avahi";
const SERVER_OBJECT: &str = "/";
const SERVICE_TYPE: &str = "_curvyo-conn._tcp";

/// Runs a future to its end on the calling thread (the zbus runtime serves on its own threads).
fn block_on<F: Future>(future: F) -> F::Output {
    let mut context = Context::from_waker(Waker::noop());
    let mut future = std::pin::pin!(future);
    loop {
        if let Poll::Ready(value) = future.as_mut().poll(&mut context) {
            return value;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// A private `dbus-daemon` on a socket of its own; its address goes to the connector.
struct PrivateBus {
    child: Child,
    address: String,
}

impl PrivateBus {
    fn start() -> PrivateBus {
        let mut child = Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--print-address=1"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("dbus-daemon is needed for these tests");
        let mut line = String::new();
        BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        PrivateBus {
            child,
            address: line.trim().to_owned(),
        }
    }
}

impl Drop for PrivateBus {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn record(log: &Path, line: &str) {
    let mut text = fs::read_to_string(log).unwrap_or_default();
    text.push_str(line);
    text.push('\n');
    fs::write(log, text).unwrap();
}

/// The `org.freedesktop.Avahi.Server` object: entry groups are created at `/group/<n>`.
struct FakeServer {
    log: PathBuf,
    next: Arc<AtomicU32>,
}

#[zbus::interface(name = "org.freedesktop.Avahi.Server")]
#[allow(clippy::unused_self)]
impl FakeServer {
    fn get_version_string(&self) -> String {
        "fake-avahi 0.8".to_owned()
    }

    fn get_state(&self) -> i32 {
        2
    }

    async fn entry_group_new(
        &self,
        #[zbus(object_server)] server: &zbus::ObjectServer,
    ) -> zbus::fdo::Result<OwnedObjectPath> {
        let number = self.next.fetch_add(1, Ordering::SeqCst);
        let path = format!("/group/{number}");
        record(&self.log, &format!("EntryGroupNew {path}"));
        server
            .at(
                path.as_str(),
                FakeGroup {
                    path: path.clone(),
                    log: self.log.clone(),
                },
            )
            .await
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))?;
        OwnedObjectPath::try_from(path).map_err(|e| zbus::fdo::Error::Failed(e.to_string()))
    }
}

/// An `org.freedesktop.Avahi.EntryGroup`; every call is logged with its path.
struct FakeGroup {
    path: String,
    log: PathBuf,
}

#[zbus::interface(name = "org.freedesktop.Avahi.EntryGroup")]
impl FakeGroup {
    // zbus decodes the TXT list into an owned argument, so it cannot be a borrowed slice.
    #[allow(clippy::too_many_arguments, clippy::needless_pass_by_value)]
    fn add_service(
        &self,
        interface: i32,
        protocol: i32,
        flags: u32,
        name: &str,
        service_type: &str,
        domain: &str,
        host: &str,
        port: u16,
        txt: Vec<Vec<u8>>,
    ) {
        let records: Vec<String> = txt
            .iter()
            .map(|r| String::from_utf8_lossy(r).into_owned())
            .collect();
        record(
            &self.log,
            &format!(
                "AddService {} if={interface} proto={protocol} flags={flags} name={name:?} \
                 type={service_type:?} domain={domain:?} host={host:?} port={port} txt={records:?}",
                self.path
            ),
        );
    }

    fn commit(&self) {
        record(&self.log, &format!("Commit {}", self.path));
    }

    fn free(&self) {
        record(&self.log, &format!("Free {}", self.path));
    }
}

/// A fake Avahi on the private bus; dropping it releases the name (Avahi going away).
struct FakeAvahi {
    _connection: zbus::Connection,
    log: PathBuf,
}

impl FakeAvahi {
    fn start(bus: &PrivateBus, log: PathBuf) -> FakeAvahi {
        fs::write(&log, "").unwrap();
        let connection = block_on(async {
            zbus::connection::Builder::address(bus.address.as_str())
                .serve_at(
                    SERVER_OBJECT,
                    FakeServer {
                        log: log.clone(),
                        next: Arc::new(AtomicU32::new(1)),
                    },
                )
                .name(AVAHI_NAME)
                .build()
                .await
                .unwrap()
        });
        FakeAvahi {
            _connection: connection,
            log,
        }
    }

    fn events(&self) -> Vec<String> {
        fs::read_to_string(&self.log)
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }
}

/// The connector as a process: stdout and stderr to one file, stdin kept open.
struct Connector {
    child: Child,
    output: PathBuf,
}

impl Connector {
    fn spawn(state: &Path, output: PathBuf, bus: &str) -> Connector {
        let file = File::create(&output).unwrap();
        let copy = file.try_clone().unwrap();
        let child = Command::new(SERVER_PATH)
            .arg("--state-dir")
            .arg(state)
            // A free port for configs without a `listen` (maintenance mode, no connector.toml):
            // the default 7447 may be taken by another run. A connector.toml `listen` still wins.
            .arg("--listen")
            .arg("0.0.0.0:0")
            .env("DBUS_SYSTEM_BUS_ADDRESS", bus)
            .stdin(Stdio::piped())
            .stdout(file)
            .stderr(copy)
            .spawn()
            .expect("build the server crate first: target/debug/curvyo-connector-server");
        Connector { child, output }
    }

    fn text(&self) -> String {
        fs::read_to_string(&self.output).unwrap_or_default()
    }

    fn is_running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    /// The listen port from the `Listening on ...` line: `addr:port` or `all addresses, port N`.
    fn port(&self) -> Option<u16> {
        self.text()
            .lines()
            .find_map(|l| l.strip_prefix("Listening on "))
            .and_then(|rest| {
                let tail = rest.rsplit(' ').next().unwrap_or(rest);
                tail.rsplit(':').next().and_then(|p| p.trim().parse().ok())
            })
    }

    fn stop_with_sigint(&mut self) {
        let _ = Command::new("kill")
            .args(["-INT", &self.child.id().to_string()])
            .status();
    }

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

/// A configuration that listens on all interfaces (so it may advertise) with `extra` lines.
fn advertising_config(name: &str, extra: &str) -> String {
    format!(
        "format = 3\nname = \"{name}\"\nowner = \"Tester\"\nlisten = \"0.0.0.0:0\"\n{extra}\
         [controller]\nkind = \"fake\"\n"
    )
}

fn write_config(state: &Path, text: &str) {
    fs::create_dir_all(state).unwrap();
    fs::write(state.join("connector.toml"), text).unwrap();
}

fn registrations(events: &[String]) -> Vec<&String> {
    events
        .iter()
        .filter(|e| e.starts_with("AddService"))
        .collect()
}

fn admin_log(state: &Path) -> String {
    fs::read_to_string(state.join("admin.log")).unwrap_or_default()
}

fn wait_for_commit(avahi: &FakeAvahi) -> bool {
    wait_until(Duration::from_secs(15), || {
        avahi.events().iter().any(|e| e.starts_with("Commit"))
    })
}

fn txt_keys(add: &str) -> Vec<String> {
    let start = add.find("txt=").expect("a TXT list") + 4;
    let list = &add[start..];
    let mut keys = Vec::new();
    for part in list.split('"').filter(|p| p.contains('=')) {
        keys.push(part.split('=').next().unwrap().to_owned());
    }
    keys
}

fn txt_value(add: &str, key: &str) -> Option<String> {
    let start = add.find("txt=").expect("a TXT list") + 4;
    add[start..]
        .split('"')
        .find_map(|p| p.strip_prefix(&format!("{key}=")))
        .map(str::to_owned)
}

// Criterion 12: advertise on (absent) registers exactly one `_curvyo-conn._tcp` service with the
// connector's name and listen port, and commits it.
#[test]
fn t0173_c12_one_service_with_name_and_listen_port_is_committed() {
    let bus = PrivateBus::start();
    let avahi = FakeAvahi::start(&bus, tempfile::tempdir().unwrap().keep().join("avahi.log"));
    let dir = tempfile::tempdir().unwrap();
    let state = dir.path().join("state");
    write_config(&state, &advertising_config("Lab Laser", ""));
    let mut connector = Connector::spawn(&state, dir.path().join("out.txt"), &bus.address);
    assert!(wait_for_commit(&avahi), "no commit: {}", connector.text());
    let events = avahi.events();
    let adds = registrations(&events);
    assert_eq!(adds.len(), 1, "{events:?}");
    let add = adds[0];
    assert!(add.contains(&format!("type=\"{SERVICE_TYPE}\"")), "{add}");
    assert!(add.contains("name=\"Lab Laser\""), "{add}");
    let port = connector
        .port()
        .expect("the connector printed its listen port");
    assert!(
        add.contains(&format!("port={port} ")),
        "port {port} not in {add}"
    );
    assert!(connector.is_running());
}

// Criterion 13: the TXT records are exactly name, proto and txtvers=1.
#[test]
fn t0173_c13_txt_records_are_exactly_name_proto_and_txtvers() {
    let bus = PrivateBus::start();
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("avahi.log");
    let avahi = FakeAvahi::start(&bus, log);
    let state = dir.path().join("state");
    write_config(&state, &advertising_config("Lab Laser", ""));
    let _connector = Connector::spawn(&state, dir.path().join("out.txt"), &bus.address);
    assert!(wait_for_commit(&avahi));
    let events = avahi.events();
    let add = registrations(&events)[0].clone();
    let mut keys = txt_keys(&add);
    keys.sort();
    assert_eq!(keys, vec!["name", "proto", "txtvers"], "{add}");
    assert_eq!(txt_value(&add, "txtvers").as_deref(), Some("1"));
    assert_eq!(txt_value(&add, "name").as_deref(), Some("Lab Laser"));
    assert!(txt_value(&add, "proto").is_some_and(|p| p.parse::<u32>().is_ok()));
}

// Criterion 14: on SIGINT the entry group is freed before the connector exits.
#[test]
fn t0173_c14_sigint_frees_the_entry_group_before_exit() {
    let bus = PrivateBus::start();
    let dir = tempfile::tempdir().unwrap();
    let avahi = FakeAvahi::start(&bus, dir.path().join("avahi.log"));
    let state = dir.path().join("state");
    write_config(&state, &advertising_config("Lab Laser", ""));
    let mut connector = Connector::spawn(&state, dir.path().join("out.txt"), &bus.address);
    assert!(wait_for_commit(&avahi));
    connector.stop_with_sigint();
    let status = connector.wait_exit(Duration::from_secs(10));
    assert!(status.is_some(), "the connector did not exit on SIGINT");
    let events = avahi.events();
    assert!(
        events.iter().any(|e| e.starts_with("Free")),
        "no Free before exit: {events:?}"
    );
}

// Criterion 15: a restart with another name and port replaces the entry; no duplicate is left.
#[test]
fn t0173_c15_restart_replaces_the_entry_without_a_duplicate() {
    let bus = PrivateBus::start();
    let dir = tempfile::tempdir().unwrap();
    let avahi = FakeAvahi::start(&bus, dir.path().join("avahi.log"));
    let state = dir.path().join("state");
    write_config(&state, &advertising_config("Old Name", ""));
    let mut first = Connector::spawn(&state, dir.path().join("first.txt"), &bus.address);
    assert!(wait_for_commit(&avahi));
    first.stop_with_sigint();
    assert!(first.wait_exit(Duration::from_secs(10)).is_some());
    write_config(&state, &advertising_config("New Name", ""));
    let _second = Connector::spawn(&state, dir.path().join("second.txt"), &bus.address);
    assert!(wait_until(Duration::from_secs(15), || {
        registrations(&avahi.events()).len() >= 2
    }));
    // Replay the log: live entries are the AddService paths not yet freed.
    let mut live: Vec<String> = Vec::new();
    for event in avahi.events() {
        if let Some(rest) = event.strip_prefix("AddService ") {
            live.push(rest.split(' ').next().unwrap().to_owned());
        } else if let Some(path) = event.strip_prefix("Free ") {
            live.retain(|p| p != path);
        }
    }
    assert_eq!(live.len(), 1, "live entries after restart: {live:?}");
    let events = avahi.events();
    let names: Vec<&String> = events
        .iter()
        .filter(|e| e.starts_with("AddService"))
        .collect();
    assert!(names.last().unwrap().contains("name=\"New Name\""));
}

// Criterion 16: no Avahi on the bus: the connector starts and serves, one `advertise-unavailable`
// line in admin.log, and nothing on the terminal at the default level.
#[test]
fn t0173_c16_no_avahi_starts_serving_with_one_admin_line() {
    let dir = tempfile::tempdir().unwrap();
    let state = dir.path().join("state");
    write_config(&state, &advertising_config("Lab Laser", ""));
    let mut connector = Connector::spawn(
        &state,
        dir.path().join("out.txt"),
        "unix:path=/nonexistent/curvyo-no-bus",
    );
    assert!(wait_until(Duration::from_secs(10), || connector
        .port()
        .is_some()));
    std::thread::sleep(Duration::from_secs(2));
    assert!(
        connector.is_running(),
        "the connector exited: {}",
        connector.text()
    );
    let log = admin_log(&state);
    let lines = log
        .lines()
        .filter(|l| l.contains("advertise-unavailable"))
        .count();
    assert_eq!(lines, 1, "admin.log: {log}");
    assert!(
        !connector.text().to_lowercase().contains("error"),
        "terminal: {}",
        connector.text()
    );
}

// Criterion 17: Avahi disappears while the connector runs: it keeps running, one admin line, no loop.
#[test]
fn t0173_c17_avahi_disappearing_is_one_admin_line_and_no_loop() {
    let bus = PrivateBus::start();
    let dir = tempfile::tempdir().unwrap();
    let avahi = FakeAvahi::start(&bus, dir.path().join("avahi.log"));
    let state = dir.path().join("state");
    write_config(&state, &advertising_config("Lab Laser", ""));
    let mut connector = Connector::spawn(&state, dir.path().join("out.txt"), &bus.address);
    assert!(wait_for_commit(&avahi));
    drop(avahi);
    std::thread::sleep(Duration::from_secs(5));
    assert!(
        connector.is_running(),
        "the connector exited when Avahi went: {}",
        connector.text()
    );
    let log = admin_log(&state);
    let lines = log.lines().filter(|l| l.contains("advertise")).count();
    assert_eq!(lines, 1, "admin.log: {log}");
}

// Criterion 18: advertise = false registers nothing and writes no advertise-unavailable line.
#[test]
fn t0173_c18_advertise_false_registers_nothing() {
    let bus = PrivateBus::start();
    let dir = tempfile::tempdir().unwrap();
    let avahi = FakeAvahi::start(&bus, dir.path().join("avahi.log"));
    let state = dir.path().join("state");
    write_config(
        &state,
        &advertising_config("Lab Laser", "advertise = false\n"),
    );
    let mut connector = Connector::spawn(&state, dir.path().join("out.txt"), &bus.address);
    assert!(wait_until(Duration::from_secs(10), || connector
        .port()
        .is_some()));
    std::thread::sleep(Duration::from_secs(3));
    assert!(connector.is_running());
    assert!(avahi.events().is_empty(), "{:?}", avahi.events());
    assert!(!admin_log(&state).contains("advertise-unavailable"));
}

// Criterion 20 as amended by crx6 slice 4: maintenance mode (no connector.toml) announces
// itself with exactly name, proto, txtvers and `setup=open`.
#[test]
fn t0173_c20_maintenance_mode_announces_setup_open() {
    let bus = PrivateBus::start();
    let dir = tempfile::tempdir().unwrap();
    let avahi = FakeAvahi::start(&bus, dir.path().join("avahi.log"));
    let state = dir.path().join("state");
    fs::create_dir_all(&state).unwrap();
    let mut connector = Connector::spawn(&state, dir.path().join("out.txt"), &bus.address);
    assert!(wait_for_commit(&avahi), "no commit: {}", connector.text());
    assert!(connector.is_running());
    let events = avahi.events();
    let adds = registrations(&events);
    assert_eq!(adds.len(), 1, "{events:?}");
    let mut keys = txt_keys(adds[0]);
    keys.sort();
    assert_eq!(
        keys,
        vec!["name", "proto", "setup", "txtvers"],
        "{}",
        adds[0]
    );
    assert_eq!(txt_value(adds[0], "setup").as_deref(), Some("open"));
}

// Criterion 28: a loopback-only listen does not advertise, and admin.log says so in one line.
#[test]
fn t0173_c28_loopback_listen_does_not_advertise() {
    let bus = PrivateBus::start();
    let dir = tempfile::tempdir().unwrap();
    let avahi = FakeAvahi::start(&bus, dir.path().join("avahi.log"));
    let state = dir.path().join("state");
    write_config(
        &state,
        "format = 3\nname = \"Lab Laser\"\nowner = \"Tester\"\nlisten = \"127.0.0.1:0\"\n\
         [controller]\nkind = \"fake\"\n",
    );
    let mut connector = Connector::spawn(&state, dir.path().join("out.txt"), &bus.address);
    assert!(wait_until(Duration::from_secs(10), || connector
        .port()
        .is_some()));
    std::thread::sleep(Duration::from_secs(2));
    assert!(connector.is_running());
    assert!(
        avahi.events().is_empty(),
        "loopback registered: {:?}",
        avahi.events()
    );
    let log = admin_log(&state);
    assert_eq!(
        log.lines()
            .filter(|l| l.to_lowercase().contains("advertise"))
            .count(),
        1,
        "admin.log: {log}"
    );
}
