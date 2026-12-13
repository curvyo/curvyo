//! Acceptance tests of `specs/yccg-cloud` PR a3 "Desktop finds the cloud" (criteria 5, 6 and 130 as
//! far as the server and the discovery path see them, R-SYS-007 and R-SYS-015 for the announcement).
//! Written by the tester from the specification and ADR 49wc decisions 9 and 10 before the
//! implementation was read. The private `dbus-daemon` and the fake Avahi are the shared helper of
//! `tests/support/dbus_bus.rs`; the browse goes through `curvyo-dnssd-io`'s public API.
//!
//! What is not here, and why: the desktop app's list, confirm and the `/.well-known` read live in
//! `curvyo-app`'s `pub(crate)` functions (`cloud_discover.rs`), which no black-box test can call;
//! their checks exist only as that module's own unit tests (see the tester report).
#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines,
    clippy::needless_pass_by_value
)]
#![cfg(target_os = "linux")]

#[path = "support/dbus_bus.rs"]
mod dbus_bus;
mod support;

use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use curvyo_dnssd_io::{Browser, Bus, Event, Record};
use curvyo_document_core::{Document, Length, Point, RectBounds};
use curvyo_sync_core::RoomId;
use curvyo_sync_core::discovery::read_txt;
use dbus_bus::{FakeAvahi, PrivateBus};
use support::{Device, converged, now, run_until};

const SERVICE: &str = "_curvyo-cloud._tcp";

// ---- helpers ------------------------------------------------------------------------------

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn bus_env(bus: &PrivateBus) -> (String, String) {
    ("DBUS_SYSTEM_BUS_ADDRESS".to_owned(), bus.address.clone())
}

fn env(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

/// A running `curvyo-sync-server` process with its stdout read by a thread and its stderr
/// collected into a string.
struct Cloud {
    child: Child,
    lines: Receiver<String>,
    err: Arc<Mutex<String>>,
    port: u16,
}

impl Cloud {
    /// Starts the binary on `127.0.0.1:port` with `data` and the given environment, without
    /// waiting for anything.
    fn spawn(data: &Path, env: &[(String, String)], port: u16) -> Self {
        let listen = format!("127.0.0.1:{port}");
        let mut child = Command::new(env!("CARGO_BIN_EXE_curvyo-sync-server"))
            .args(["--listen", &listen, "--data", data.to_str().unwrap()])
            .envs(env.iter().map(|(k, v)| (k.as_str(), v.as_str())))
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let stdout = child.stdout.take().unwrap();
        let (tx, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        let err = Arc::new(Mutex::new(String::new()));
        let mut stderr = child.stderr.take().unwrap();
        let sink = Arc::clone(&err);
        std::thread::spawn(move || {
            let mut text = String::new();
            let _ = stderr.read_to_string(&mut text);
            *sink.lock().unwrap() = text;
        });
        Self {
            child,
            lines,
            err,
            port,
        }
    }

    /// Started: the first line says it listens on its address.
    fn start(data: &Path, env: &[(String, String)]) -> Self {
        let port = free_port();
        let cloud = Self::spawn(data, env, port);
        let first = cloud
            .lines
            .recv_timeout(Duration::from_secs(15))
            .expect("the server prints its listen line");
        assert!(
            first.starts_with(&format!(
                "curvyo-sync-server: listening on 127.0.0.1:{port}"
            )),
            "first line: {first}"
        );
        cloud
    }

    fn addr(&self) -> SocketAddr {
        SocketAddr::from(([127, 0, 0, 1], self.port))
    }

    /// The process's exit status when it ends within `limit`, else `None`.
    fn exit_within(&mut self, limit: Duration) -> Option<ExitStatus> {
        let until = Instant::now() + limit;
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                return Some(status);
            }
            if Instant::now() >= until {
                return None;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Kills the process and returns what it wrote to stderr.
    fn stop(mut self) -> String {
        let _ = self.child.kill();
        let _ = self.child.wait();
        std::thread::sleep(Duration::from_millis(150));
        self.err.lock().unwrap().clone()
    }
}

impl Drop for Cloud {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// One raw HTTP/1.1 GET on loopback: the whole response as text (status line, headers, body).
fn raw_get(addr: SocketAddr, path: &str) -> String {
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(5)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let request = format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).unwrap();
    let mut bytes = Vec::new();
    let _ = stream.read_to_end(&mut bytes);
    String::from_utf8_lossy(&bytes).into_owned()
}

fn status_of(response: &str) -> u16 {
    response
        .split(' ')
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0)
}

/// One `AddService` the fake Avahi recorded: `AddService <label>|<type>|<port>|<txt,...>`.
#[derive(Debug, Clone)]
struct Ann {
    label: String,
    kind: String,
    port: u16,
    txt: Vec<String>,
}

fn announced(calls: &[String]) -> Option<Ann> {
    calls
        .iter()
        .find_map(|c| c.strip_prefix("AddService "))
        .map(|rest| {
            let parts: Vec<&str> = rest.splitn(4, '|').collect();
            Ann {
                label: parts[0].to_owned(),
                kind: parts[1].to_owned(),
                port: parts[2].parse().unwrap(),
                txt: parts[3].split(',').map(str::to_owned).collect(),
            }
        })
}

fn wait_announced(avahi: &FakeAvahi) -> Ann {
    let calls = avahi.wait_for("AddService ");
    announced(&calls).expect("an AddService call")
}

fn txt_bytes(ann: &Ann) -> Vec<Vec<u8>> {
    ann.txt.iter().map(|s| s.as_bytes().to_vec()).collect()
}

fn key_of(txt: &str) -> &str {
    txt.split_once('=').map_or(txt, |(k, _)| k)
}

fn value_of<'a>(ann: &'a Ann, key: &str) -> Option<&'a str> {
    ann.txt
        .iter()
        .find_map(|t| t.strip_prefix(key).and_then(|r| r.strip_prefix('=')))
}

fn https_cloud_env(bus: &PrivateBus, public_url: &str, name: &str) -> Vec<(String, String)> {
    let mut e = env(&[
        ("CURVYO_SYNC_PUBLIC_URL", public_url),
        ("CURVYO_SYNC_NAME", name),
    ]);
    e.push(bus_env(bus));
    e
}

/// Waits for a browse `Found` event of `label` within `limit`.
fn next_found(rx: &Receiver<Event>, label: &str, limit: Duration) -> Option<Record> {
    let until = Instant::now() + limit;
    loop {
        let left = until.checked_duration_since(Instant::now())?;
        match rx.recv_timeout(left) {
            Ok(Event::Found {
                label: l, record, ..
            }) if l == label => return Some(record),
            Ok(Event::Failed(reason)) => panic!("the browse failed: {reason:?}"),
            Ok(_) => {}
            Err(_) => return None,
        }
    }
}

fn sample_doc() -> Document {
    let doc = Document::new(100);
    let _ = doc.create_rect(RectBounds {
        origin: Point::new(0.0, 0.0),
        width: Length::from_mm(5.0),
        height: Length::from_mm(5.0),
    });
    doc
}

// ---- criterion 130 and 5: what the server announces ----------------------------------------

/// Criterion 130 and 5: with a `public_url` the server announces `_curvyo-cloud._tcp` with TXT
/// exactly `txtvers`, `proto`, `name` and `url`, nothing else.
#[test]
fn c130_public_url_announces_exactly_four_txt_keys_and_the_https_url() {
    let bus = PrivateBus::start();
    let avahi = FakeAvahi::start(&bus);
    let data = tempfile::tempdir().unwrap();
    let cloud = Cloud::start(
        data.path(),
        &https_cloud_env(&bus, "https://cloud.example.org", "Workshop"),
    );
    let ann = wait_announced(&avahi);
    assert_eq!(
        ann.label, "Workshop",
        "the instance is named by the setting"
    );
    assert_eq!(ann.kind, SERVICE, "criterion 130: the service type");
    assert_eq!(
        ann.port, 443,
        "criterion 130: the port of the public URL, not the listen port"
    );
    assert_ne!(
        ann.port, cloud.port,
        "criterion 130: never the server's own port"
    );
    let mut keys: Vec<&str> = ann.txt.iter().map(|t| key_of(t)).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        ["name", "proto", "txtvers", "url"],
        "criterion 130: TXT is exactly these four keys, got {:?}",
        ann.txt
    );
    assert_eq!(value_of(&ann, "txtvers"), Some("1"));
    assert_eq!(value_of(&ann, "name"), Some("Workshop"));
    assert_eq!(value_of(&ann, "url"), Some("https://cloud.example.org"));
    assert!(
        value_of(&ann, "proto").is_some_and(|p| p.parse::<u32>().is_ok_and(|n| n >= 1)),
        "proto is the newest relay protocol, got {:?}",
        ann.txt
    );
    let _ = cloud.stop();
}

/// Criterion 130: an explicit port in the public URL is the port announced.
#[test]
fn c130_an_explicit_public_port_is_the_announced_port() {
    let bus = PrivateBus::start();
    let avahi = FakeAvahi::start(&bus);
    let data = tempfile::tempdir().unwrap();
    let cloud = Cloud::start(
        data.path(),
        &https_cloud_env(&bus, "https://cloud.example.org:9443", "Workshop"),
    );
    let ann = wait_announced(&avahi);
    assert_eq!(ann.port, 9443, "criterion 130: the public URL's port");
    assert_eq!(
        value_of(&ann, "url"),
        Some("https://cloud.example.org:9443")
    );
    let _ = cloud.stop();
}

/// Criterion 5 and 130: an IPv6 literal public URL is announced with its port and URL as given.
#[test]
fn c130_an_ipv6_literal_public_url_is_announced_with_its_port() {
    let bus = PrivateBus::start();
    let avahi = FakeAvahi::start(&bus);
    let data = tempfile::tempdir().unwrap();
    let mut e = https_cloud_env(&bus, "https://[2001:db8::1]:8443", "Workshop");
    e.retain(|(k, _)| k != "CURVYO_SYNC_NAME");
    let cloud = Cloud::start(data.path(), &e);
    let ann = wait_announced(&avahi);
    assert_eq!(ann.port, 8443, "criterion 130: the IPv6 URL's port");
    assert_eq!(value_of(&ann, "url"), Some("https://[2001:db8::1]:8443"));
    let _ = cloud.stop();
}

/// Criterion 5 (edge): an internationalised host. The server refuses the Unicode form at start with
/// the message naming `public_url` (a clear refusal, no panic, nothing announced), and the ASCII
/// (punycode) form of the same host is announced as an https URL.
#[test]
fn c5_an_idn_public_url_is_refused_clearly_in_unicode_and_announced_in_punycode() {
    let bus = PrivateBus::start();
    let avahi = FakeAvahi::start(&bus);
    let data = tempfile::tempdir().unwrap();
    let mut refused = Cloud::spawn(
        data.path(),
        &https_cloud_env(&bus, "https://bücher.example", "Workshop"),
        free_port(),
    );
    let status = refused
        .exit_within(Duration::from_secs(10))
        .expect("the unicode URL is refused at start");
    assert!(!status.success(), "criterion 5: refused, not started");
    let stderr = refused.stop();
    assert!(
        stderr.contains("public_url"),
        "the refusal names the key: {stderr}"
    );
    assert!(!stderr.contains("panicked"), "{stderr}");
    assert!(
        announced(&avahi.calls()).is_none(),
        "nothing announced for a refused URL"
    );

    let data2 = tempfile::tempdir().unwrap();
    let cloud = Cloud::start(
        data2.path(),
        &https_cloud_env(&bus, "https://xn--bcher-kva.example", "Workshop"),
    );
    let ann = wait_announced(&avahi);
    assert_eq!(
        value_of(&ann, "url"),
        Some("https://xn--bcher-kva.example"),
        "criterion 5: the URL as given"
    );
    let _ = cloud.stop();
}

/// Criterion 130: no `public_url`, nothing announced, not even the plain port.
#[test]
fn c130_no_public_url_announces_nothing() {
    let bus = PrivateBus::start();
    let avahi = FakeAvahi::start(&bus);
    let data = tempfile::tempdir().unwrap();
    let mut e = env(&[("CURVYO_SYNC_NAME", "Workshop")]);
    e.push(bus_env(&bus));
    let cloud = Cloud::start(data.path(), &e);
    std::thread::sleep(Duration::from_millis(1500));
    let calls = avahi.calls();
    assert!(
        !calls
            .iter()
            .any(|c| c.starts_with("AddService") || c.starts_with("Commit")),
        "criterion 130: no public URL, nothing announced: {calls:?}"
    );
    let _ = cloud.stop();
}

/// Criterion 130: `discovery` off, nothing announced even with a `public_url`.
#[test]
fn c130_discovery_off_announces_nothing() {
    let bus = PrivateBus::start();
    let avahi = FakeAvahi::start(&bus);
    let data = tempfile::tempdir().unwrap();
    let mut e = https_cloud_env(&bus, "https://cloud.example.org", "Workshop");
    e.push(("CURVYO_SYNC_DISCOVERY".to_owned(), "false".to_owned()));
    let cloud = Cloud::start(data.path(), &e);
    std::thread::sleep(Duration::from_millis(1500));
    let calls = avahi.calls();
    assert!(
        !calls
            .iter()
            .any(|c| c.starts_with("AddService") || c.starts_with("Commit")),
        "criterion 130: discovery off, nothing announced: {calls:?}"
    );
    let _ = cloud.stop();
}

/// Criterion 130 and ADR 49wc decision 10: an `http://` loopback public URL is no address for
/// another computer; nothing is announced, and the server starts.
#[test]
fn c130_http_loopback_public_url_announces_nothing_and_starts() {
    let bus = PrivateBus::start();
    let avahi = FakeAvahi::start(&bus);
    let data = tempfile::tempdir().unwrap();
    let port = free_port();
    let mut e = env(&[(
        "CURVYO_SYNC_PUBLIC_URL",
        &format!("http://localhost:{port}"),
    )]);
    e.push(bus_env(&bus));
    let cloud = Cloud::start(data.path(), &e);
    std::thread::sleep(Duration::from_millis(1500));
    let calls = avahi.calls();
    assert!(
        !calls.iter().any(|c| c.starts_with("AddService")),
        "criterion 130: loopback http announces nothing: {calls:?}"
    );
    let _ = cloud.stop();
}

/// Criterion 130: without a D-Bus bus the server still starts and serves; the health route answers
/// "ok" only.
#[test]
fn c130_without_a_bus_the_server_starts_and_serves() {
    let data = tempfile::tempdir().unwrap();
    let e = https_cloud_env_no_bus("https://cloud.example.org");
    let cloud = Cloud::start(data.path(), &e);
    // The health route answers 503 "not ready" until the store thread has reported in, so a busy
    // machine gets a few tries.
    let mut health = raw_get(cloud.addr(), "/healthz");
    for _ in 0..50 {
        if status_of(&health) == 200 {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
        health = raw_get(cloud.addr(), "/healthz");
    }
    assert_eq!(
        status_of(&health),
        200,
        "criterion 130: serves without a bus: {health}"
    );
    let body = health.split("\r\n\r\n").nth(1).unwrap_or("").trim();
    assert_eq!(
        body, "ok",
        "criterion 1 and 8: healthz says only ok: {health}"
    );
    let stderr = cloud.stop();
    assert!(
        !stderr.contains("panicked"),
        "no panic without a bus: {stderr}"
    );
}

fn https_cloud_env_no_bus(public_url: &str) -> Vec<(String, String)> {
    let mut e = env(&[("CURVYO_SYNC_PUBLIC_URL", public_url)]);
    e.push((
        "DBUS_SYSTEM_BUS_ADDRESS".to_owned(),
        "unix:path=/nonexistent-curvyo-a3/bus".to_owned(),
    ));
    e
}

/// Criterion 130 (every field): the announcement holds no machine host name, no user name and no
/// document or data path.
#[test]
fn c130_the_announcement_holds_no_machine_user_document_or_data_path() {
    let bus = PrivateBus::start();
    let avahi = FakeAvahi::start(&bus);
    let data = tempfile::tempdir().unwrap();
    let data_path = data.path().to_str().unwrap().to_owned();
    let cloud = Cloud::start(
        data.path(),
        &https_cloud_env(&bus, "https://cloud.example.org", "Workshop"),
    );
    let ann = wait_announced(&avahi);
    let hostname = std::fs::read_to_string("/etc/hostname")
        .map(|s| s.trim().to_owned())
        .unwrap_or_default();
    let user = std::env::var("USER").unwrap_or_default();
    let joined = ann.txt.join(" ");
    assert!(
        !joined.contains(&data_path),
        "criterion 130: data path in TXT: {joined}"
    );
    if hostname.len() >= 3 {
        assert!(
            !joined.contains(&hostname),
            "criterion 130: host name in TXT: {joined}"
        );
    }
    if user.len() >= 3 {
        assert!(
            !joined.contains(&user),
            "criterion 130: user name in TXT: {joined}"
        );
    }
    assert!(
        !joined.contains("SECRET"),
        "no token or key in TXT: {joined}"
    );
    let _ = cloud.stop();
}

/// Criterion 5 and 130 (name): a 64-character name of multi-byte text is announced and served whole.
#[test]
fn c5_a_64_character_multibyte_name_is_announced_and_served_whole() {
    let bus = PrivateBus::start();
    let avahi = FakeAvahi::start(&bus);
    let data = tempfile::tempdir().unwrap();
    let name = "ß".repeat(64);
    let cloud = Cloud::start(
        data.path(),
        &https_cloud_env(&bus, "https://cloud.example.org", &name),
    );
    let ann = wait_announced(&avahi);
    assert_eq!(
        value_of(&ann, "name"),
        Some(name.as_str()),
        "criterion 5: the name as set"
    );
    let wk = raw_get(cloud.addr(), "/.well-known/curvyo-cloud");
    assert_eq!(status_of(&wk), 200);
    assert!(
        wk.contains(&name),
        "criterion 5: well-known holds the name whole: {wk}"
    );
    let _ = cloud.stop();
}

/// Criterion 5 (edge): a 65-character name is refused at start or cut to 64; it is never announced
/// longer than 64 characters.
#[test]
fn c5_a_65_character_name_is_refused_or_cut_never_announced_longer() {
    let bus = PrivateBus::start();
    let avahi = FakeAvahi::start(&bus);
    let data = tempfile::tempdir().unwrap();
    let name = "n".repeat(65);
    let mut cloud = Cloud::spawn(
        data.path(),
        &https_cloud_env(&bus, "https://cloud.example.org", &name),
        free_port(),
    );
    if let Some(status) = cloud.exit_within(Duration::from_secs(4)) {
        assert!(!status.success(), "a refused name is a failed start");
        let stderr = cloud.stop();
        assert!(!stderr.contains("panicked"), "{stderr}");
        return;
    }
    std::thread::sleep(Duration::from_millis(800));
    let calls = avahi.calls();
    if let Some(ann) = announced(&calls) {
        let shown = value_of(&ann, "name").unwrap_or("");
        assert!(
            shown.chars().count() <= 64,
            "criterion 5: name longer than 64: {shown}"
        );
    }
    let _ = cloud.stop();
}

/// Criterion 5 (hostile input to the cloud's own name): a control character and a 10 000 character
/// name never crash the server, and no raw control byte reaches the well-known document.
#[test]
fn c5_hostile_names_never_crash_and_never_reach_the_document_raw() {
    for name in ["a\u{1}b".to_owned(), "x".repeat(10_000)] {
        let bus = PrivateBus::start();
        let _avahi = FakeAvahi::start(&bus);
        let data = tempfile::tempdir().unwrap();
        let mut cloud = Cloud::spawn(
            data.path(),
            &https_cloud_env(&bus, "https://cloud.example.org", &name),
            free_port(),
        );
        if cloud.exit_within(Duration::from_secs(3)).is_none() {
            let wk = raw_get(cloud.addr(), "/.well-known/curvyo-cloud");
            let body = wk.split("\r\n\r\n").nth(1).unwrap_or("");
            assert!(
                !body
                    .bytes()
                    .any(|b| b < 0x20 && b != b'\n' && b != b'\r' && b != b'\t'),
                "criterion 5: raw control byte in the document"
            );
        }
        let stderr = cloud.stop();
        assert!(
            !stderr.contains("panicked"),
            "the server panicked on a hostile name: {stderr}"
        );
    }
}

/// Criterion 5: the well-known document names only the cloud's name and its public URL; the
/// answer carries no cookie and no redirect.
#[test]
fn c5_the_well_known_document_carries_name_and_url_and_no_cookie_or_redirect() {
    let bus = PrivateBus::start();
    let _avahi = FakeAvahi::start(&bus);
    let data = tempfile::tempdir().unwrap();
    let data_path = data.path().to_str().unwrap().to_owned();
    let cloud = Cloud::start(
        data.path(),
        &https_cloud_env(&bus, "https://cloud.example.org", "Workshop"),
    );
    let wk = raw_get(cloud.addr(), "/.well-known/curvyo-cloud");
    assert_eq!(status_of(&wk), 200, "{wk}");
    let lower = wk.to_ascii_lowercase();
    assert!(
        !lower.contains("set-cookie:"),
        "criterion 5: no cookie: {wk}"
    );
    assert!(!lower.contains("location:"), "no redirect: {wk}");
    assert!(
        wk.contains("https://cloud.example.org"),
        "the public URL: {wk}"
    );
    assert!(wk.contains("Workshop"), "the name: {wk}");
    assert!(!wk.contains(&data_path), "no data path: {wk}");
    let _ = cloud.stop();
}

// ---- criterion 5: listing and the nothing-contacted rule -----------------------------------

/// Criterion 5 (listing): a cloud the server announces is found by the browse within 10 s of the
/// announcement, with its name and its https URL in the TXT records.
#[test]
fn c5_listing_finds_the_announced_cloud_within_10_seconds() {
    let bus = PrivateBus::start();
    let avahi = FakeAvahi::start(&bus);
    let data = tempfile::tempdir().unwrap();
    let cloud = Cloud::start(
        data.path(),
        &https_cloud_env(&bus, "https://cloud.example.org", "Workshop"),
    );
    let ann = wait_announced(&avahi);
    let announced_at = Instant::now();
    let (tx, rx) = mpsc::channel();
    let browser = Browser::start(
        Bus::Address(bus.address.clone()),
        SERVICE.to_owned(),
        Duration::from_secs(12),
        move |e| {
            let _ = tx.send(e);
        },
    );
    avahi.wait_for("ServiceBrowserNew");
    avahi.serve(
        &ann.label,
        "127.0.0.1",
        ann.port,
        &ann.txt.iter().map(String::as_str).collect::<Vec<_>>(),
        false,
    );
    avahi.item_new(&ann.label, 0);
    avahi.all_for_now();
    let limit = Duration::from_secs(10).saturating_sub(announced_at.elapsed());
    let record = next_found(&rx, "Workshop", limit)
        .expect("criterion 5: the cloud is listed within 10 s of the announcement");
    let txt: Vec<Vec<u8>> = record.txt.clone();
    let read = read_txt(&txt).expect("a readable cloud TXT");
    assert_eq!(
        read.name.as_deref(),
        Some("Workshop"),
        "criterion 5: name shown"
    );
    assert_eq!(
        read.url.as_deref(),
        Some("https://cloud.example.org"),
        "criterion 5: https address shown"
    );
    browser.stop();
    let _ = cloud.stop();
}

/// Criterion 5 (R-SYS-007): listing clouds sends nothing to them. A counting listener on loopback is
/// announced both as `https://` and as `http://`; the browse lists both and the listener sees no
/// connection.
#[test]
fn c5_listing_sends_no_connection_to_any_listed_cloud() {
    let bus = PrivateBus::start();
    let avahi = FakeAvahi::start(&bus);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    let (tx, rx) = mpsc::channel();
    let browser = Browser::start(
        Bus::Address(bus.address.clone()),
        SERVICE.to_owned(),
        Duration::from_secs(12),
        move |e| {
            let _ = tx.send(e);
        },
    );
    avahi.wait_for("ServiceBrowserNew");
    let https = format!("url=https://127.0.0.1:{port}");
    let plain = format!("url=http://127.0.0.1:{port}");
    let base = ["txtvers=1", "proto=4", "name=Count"];
    let mut txt_https = base.to_vec();
    txt_https.push(&https);
    let mut txt_plain = base.to_vec();
    txt_plain.push(&plain);
    avahi.serve("Secure", "127.0.0.1", port, &txt_https, false);
    avahi.serve("Plain", "127.0.0.1", port, &txt_plain, false);
    avahi.item_new("Secure", 0);
    avahi.item_new("Plain", 0);
    avahi.all_for_now();
    assert!(
        next_found(&rx, "Secure", Duration::from_secs(10)).is_some(),
        "listed"
    );
    assert!(
        next_found(&rx, "Plain", Duration::from_secs(10)).is_some(),
        "listed"
    );
    std::thread::sleep(Duration::from_millis(500));
    assert!(
        matches!(listener.accept(), Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock),
        "criterion 5 and R-SYS-007: listing made a connection"
    );
    browser.stop();
}

// ---- criterion 6: two devices, one found by discovery, one typed -------------------------

/// Criterion 6 (protocol level): device `A` is typed, device `B` takes its address from the browse
/// result of the announcement and both sync a record through the same cloud. The test cloud is
/// plain loopback behind no proxy: the TLS hop of the real path is not exercised here.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c6_a_typed_and_a_discovered_device_sync_through_one_cloud() {
    let bus = PrivateBus::start();
    let avahi = FakeAvahi::start(&bus);
    let data = tempfile::tempdir().unwrap();
    let cloud = Cloud::start(
        data.path(),
        &https_cloud_env(&bus, "https://cloud.example.org", "Workshop"),
    );
    let ann = wait_announced(&avahi);
    let (tx, rx) = mpsc::channel();
    let browser = Browser::start(
        Bus::Address(bus.address.clone()),
        SERVICE.to_owned(),
        Duration::from_secs(12),
        move |e| {
            let _ = tx.send(e);
        },
    );
    avahi.wait_for("ServiceBrowserNew");
    // The resolve answers with the loopback address and the cloud's listen port: the only address
    // this harness can dial (no TLS in the test).
    avahi.serve(
        &ann.label,
        "127.0.0.1",
        cloud.port,
        &ann.txt.iter().map(String::as_str).collect::<Vec<_>>(),
        false,
    );
    avahi.item_new(&ann.label, 0);
    avahi.all_for_now();
    let record = next_found(&rx, "Workshop", Duration::from_secs(10)).expect("found");
    browser.stop();
    let discovered = format!("ws://{}:{}/", record.ip, record.port);
    let typed = format!("ws://127.0.0.1:{}/", cloud.port);

    let room = RoomId([0x3a; 16]);
    let mut a = Device::share(1, &typed, room, sample_doc());
    assert!(
        run_until(&mut [&mut a], Duration::from_secs(10), |d| d[0].is_online())
            .await
            .is_some(),
        "A comes online"
    );
    let secret = a.session.invite(now().unix_seconds() + 3_600).unwrap();
    let mut b = Device::join(2, &discovered, secret);
    assert!(
        run_until(&mut [&mut a, &mut b], Duration::from_secs(10), converged)
            .await
            .is_some(),
        "criterion 6: the discovered device B pairs with A and converges"
    );
    b.edit(|doc| {
        let _ = doc.create_rect(RectBounds {
            origin: Point::new(1.0, 1.0),
            width: Length::from_mm(3.0),
            height: Length::from_mm(3.0),
        });
    });
    assert!(
        run_until(&mut [&mut a, &mut b], Duration::from_secs(10), converged)
            .await
            .is_some(),
        "criterion 6: B's record reaches A"
    );
    let stderr = cloud.stop();
    assert!(!stderr.contains("panicked"), "{stderr}");
}

// ---- the pure helpers used above are checked against the spec's own words ------------------

/// The TXT key reader of the server's announcement reads every value the test uses.
#[test]
fn the_test_helpers_read_the_four_keys() {
    let ann = Ann {
        label: "L".into(),
        kind: SERVICE.into(),
        port: 443,
        txt: vec!["txtvers=1".into(), "url=https://x.example".into()],
    };
    assert_eq!(value_of(&ann, "url"), Some("https://x.example"));
    assert_eq!(value_of(&ann, "proto"), None);
}
