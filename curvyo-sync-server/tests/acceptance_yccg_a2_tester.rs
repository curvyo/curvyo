//! Acceptance tests of the yccg epic's PR a2, the HTTP surface of the server: criteria 2, 3, 4
//! (the TLS handshake part), 129 and the well-known and header rules of criterion 4, 120 and 129
//! of `specs/yccg-cloud/specification.md`, written before the implementation was read
//! (`docs/playbooks/tester.md`). Real binary, real sockets, raw HTTP bytes so that the request
//! target is exactly what the test wrote (no client library normalises `..`).
//!
//! Loopback is a /8, so `127.0.0.2` is "another computer" where that matters. No browser runs
//! here; the Chromium journey is in the report, not in this file.

#![cfg(unix)]
#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines
)]

mod support;

use std::io::Read;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener as StdListener, UdpSocket};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpSocket, TcpStream};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::http::Response;

type Buf = Arc<Mutex<Vec<u8>>>;

// ---- the process ---------------------------------------------------------------------------

/// One running `curvyo-sync-server`; its output is drained by threads and it is killed on drop.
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

    /// The address of the listen line, or `None` when the process exits first.
    fn listen_addr(&mut self) -> Option<String> {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            let out = text(&self.out);
            if let Some(addr) = out.lines().find_map(|l| {
                l.split_once(" event=listening address=")
                    .map(|(_, r)| r.split(' ').next().unwrap_or(r))
            }) {
                return Some(addr.trim().to_owned());
            }
            if self.child.try_wait().unwrap().is_some() || Instant::now() > deadline {
                return None;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Kills the process and returns what it wrote to stdout and stderr.
    fn finish(&mut self) -> (String, String) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        std::thread::sleep(Duration::from_millis(100));
        (text(&self.out), text(&self.err))
    }

    fn still_running(&mut self) -> bool {
        self.child.try_wait().unwrap().is_none()
    }
}

impl Drop for Proc {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn free_port() -> u16 {
    StdListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

/// A running server: its listen address and the process.
struct Cloud {
    proc: Proc,
    addr: SocketAddr,
}

/// Starts one server on `listen` with `data` and the given settings as `CURVYO_SYNC_<KEY>`
/// environment variables, the way an operator sets them (the `--listen` flag as in `0096`).
/// Starts the server on a free port of `host`. A port that another test takes in the meantime makes
/// the process exit, so the start is retried on a new port.
fn spawn_on_free_port(data: &Path, env: &[(&str, &str)], host: &str) -> Cloud {
    for _ in 0..8 {
        let port = free_port();
        let listen = format!("{host}:{port}");
        let mut proc = Proc::spawn(
            &[
                "--listen".to_owned(),
                listen.clone(),
                "--data".to_owned(),
                data.to_str().unwrap().to_owned(),
            ],
            env,
        );
        if proc.listen_addr().as_deref() == Some(listen.as_str()) {
            let parsed: SocketAddr = listen.parse().unwrap();
            let addr = if parsed.ip().is_unspecified() {
                SocketAddr::new(Ipv4Addr::LOCALHOST.into(), parsed.port())
            } else {
                parsed
            };
            return Cloud { proc, addr };
        }
    }
    panic!("no free port could be bound on {host}");
}

/// `GET /healthz` body, retried for up to 20 s (a loaded machine answers late).
async fn healthz_retrying(addr: SocketAddr) -> String {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if let Some(reply) = raw(addr, &get_request(b"/healthz")).await {
            return reply.body_text().trim().to_owned();
        }
        assert!(Instant::now() < deadline, "no answer on {addr} within 20 s");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

fn start_loopback(data: &Path, env: &[(&str, &str)]) -> Cloud {
    spawn_on_free_port(data, env, "127.0.0.1")
}

// ---- the web directory fixture -------------------------------------------------------------

/// A web directory with a real-looking app, a secret outside it, and every kind of file the
/// traversal tests need. `version` is written to `version.txt` when given.
struct Fixture {
    root: tempfile::TempDir,
}

impl Fixture {
    fn new(version: Option<&str>) -> Self {
        let root = tempfile::tempdir().unwrap();
        let web = root.path().join("web");
        std::fs::create_dir_all(web.join("assets")).unwrap();
        std::fs::create_dir_all(web.join("emptydir")).unwrap();
        std::fs::write(
            web.join("index.html"),
            "<!doctype html><title>Curvyo</title>INDEX-MARK",
        )
        .unwrap();
        std::fs::write(
            web.join("assets/index-DiRsjYbX.js"),
            "console.log('APP-MARK')",
        )
        .unwrap();
        std::fs::write(
            web.join("assets/curvyo_bg-1a2b3c4d.wasm"),
            b"\0asm\x01\0\0\0WASM-MARK",
        )
        .unwrap();
        std::fs::write(web.join("LICENSE"), "LICENSE-MARK").unwrap();
        std::fs::write(web.join(".hidden"), "HIDDEN-MARK").unwrap();
        std::fs::write(web.join("notes.xyz"), "XYZ-MARK").unwrap();
        std::fs::write(web.join("emptydir/dir-child.js"), "CHILD-MARK").unwrap();
        std::fs::write(
            root.path().join("outside-secret.txt"),
            "OUTSIDE-SECRET-MARK",
        )
        .unwrap();
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(
                root.path().join("outside-secret.txt"),
                web.join("escape.txt"),
            )
            .unwrap();
            std::os::unix::fs::symlink(root.path(), web.join("escapedir")).unwrap();
        }
        if let Some(version) = version {
            std::fs::write(web.join("version.txt"), version).unwrap();
        }
        Self { root }
    }

    fn web(&self) -> PathBuf {
        self.root.path().join("web")
    }

    fn web_str(&self) -> String {
        self.web().to_str().unwrap().to_owned()
    }
}

// ---- raw HTTP ------------------------------------------------------------------------------

struct Reply {
    status: u16,
    head: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Reply {
    fn values(&self, name: &str) -> Vec<String> {
        self.headers
            .iter()
            .filter(|(k, _)| k == &name.to_ascii_lowercase())
            .map(|(_, v)| v.clone())
            .collect()
    }

    fn body_text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// Decodes a `Transfer-Encoding: chunked` body; a truncated body yields what arrived.
fn dechunk(mut data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    while let Some(pos) = find(data, b"\r\n") {
        let line = String::from_utf8_lossy(&data[..pos]).into_owned();
        let size =
            usize::from_str_radix(line.split(';').next().unwrap_or("0").trim(), 16).unwrap_or(0);
        data = &data[pos + 2..];
        if size == 0 {
            break;
        }
        if data.len() < size {
            out.extend_from_slice(data);
            break;
        }
        out.extend_from_slice(&data[..size]);
        data = &data[(size + 2).min(data.len())..];
    }
    out
}

fn parse(bytes: &[u8]) -> Option<Reply> {
    let split = find(bytes, b"\r\n\r\n")?;
    let head = String::from_utf8_lossy(&bytes[..split]).into_owned();
    let rest = &bytes[split + 4..];
    let mut lines = head.split("\r\n");
    let status = lines.next()?.split(' ').nth(1)?.parse().ok()?;
    let headers: Vec<(String, String)> = lines
        .filter_map(|l| {
            l.split_once(':')
                .map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_owned()))
        })
        .collect();
    let chunked = headers
        .iter()
        .any(|(k, v)| k == "transfer-encoding" && v.contains("chunked"));
    let body = if chunked {
        dechunk(rest)
    } else {
        rest.to_vec()
    };
    Some(Reply {
        status,
        head,
        headers,
        body,
    })
}

/// Sends raw bytes and reads until the server closes; `None` when nothing parses.
async fn raw(addr: SocketAddr, request: &[u8]) -> Option<Reply> {
    let mut stream = tokio::time::timeout(Duration::from_secs(5), TcpStream::connect(addr))
        .await
        .ok()?
        .ok()?;
    stream.write_all(request).await.ok()?;
    let mut bytes = Vec::new();
    let _ = tokio::time::timeout(Duration::from_secs(10), stream.read_to_end(&mut bytes)).await;
    parse(&bytes)
}

/// `GET <target>` where `target` is sent byte for byte.
fn get_request(target: &[u8]) -> Vec<u8> {
    let mut out = b"GET ".to_vec();
    out.extend_from_slice(target);
    out.extend_from_slice(b" HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
    out
}

async fn get(addr: SocketAddr, target: &str) -> Reply {
    raw(addr, &get_request(target.as_bytes()))
        .await
        .unwrap_or_else(|| panic!("no HTTP answer for {target}"))
}

/// The one foreign origin the policy allows in `connect-src` (Frage fhad A, 2026-12-12).
const MODEL_ORIGIN: &str = "https://models.curvyo.org";

/// The security headers every answer must carry (criterion 4 and ADR 49wc decisions 4 and 6).
/// `hsts` says whether HSTS is expected for this server.
fn check_security_headers(kind: &str, reply: &Reply, hsts: bool) {
    let csp = reply.values("content-security-policy");
    assert_eq!(csp.len(), 1, "{kind}: one Content-Security-Policy header");
    let csp = &csp[0];
    let directives: Vec<(&str, Vec<&str>)> = csp
        .split(';')
        .map(str::trim)
        .filter(|d| !d.is_empty())
        .map(|d| {
            let mut parts = d.split_whitespace();
            (parts.next().unwrap(), parts.collect())
        })
        .collect();
    let connect = directives
        .iter()
        .find(|(name, _)| *name == "connect-src")
        .unwrap_or_else(|| panic!("{kind}: connect-src is missing from {csp}"));
    // Accepted second pass: `blob:` (a page's own object URL, no network request). Frage fhad A
    // (2026-12-12): exactly one foreign origin, the AI model host. Nothing else that names a
    // network origin or scheme (`data:`, `http:`, other `https:` hosts, `ws:`, `wss:`, `*`).
    assert!(
        connect.1.contains(&"'self'")
            && connect
                .1
                .iter()
                .all(|t| *t == "'self'" || *t == "blob:" || *t == MODEL_ORIGIN),
        "{kind}: connect-src is 'self', blob: and {MODEL_ORIGIN} only: {csp}"
    );
    assert_eq!(
        connect.1.iter().filter(|t| **t == MODEL_ORIGIN).count(),
        1,
        "{kind}: exactly one foreign origin, {MODEL_ORIGIN}: {csp}"
    );
    assert!(
        directives
            .iter()
            .any(|(name, v)| *name == "default-src" && v == &vec!["'self'"]),
        "{kind}: default-src 'self': {csp}"
    );
    // No other origin anywhere in the policy: every source is a keyword, a scheme-only data or
    // blob source, or 'self'; the model host is allowed in connect-src only. A host, a
    // `http:`/`ws:` scheme or a wildcard fails.
    for (name, sources) in &directives {
        for source in sources {
            let ok = source.starts_with('\'')
                || *source == "data:"
                || *source == "blob:"
                || (*name == "connect-src" && *source == MODEL_ORIGIN);
            assert!(
                ok,
                "{kind}: {name} names another source {source:?} in {csp}"
            );
        }
    }
    let script = directives
        .iter()
        .find(|(name, _)| *name == "script-src")
        .map(|(_, v)| v.clone())
        .unwrap_or_default();
    assert!(
        script.contains(&"'self'")
            && !script.contains(&"'unsafe-inline'")
            && !script.contains(&"'unsafe-eval'"),
        "{kind}: script-src is 'self' with wasm-unsafe-eval at most: {csp}"
    );
    assert!(
        script.contains(&"'wasm-unsafe-eval'"),
        "{kind}: script-src allows the wasm module (ADR 1zr0): {csp}"
    );
    assert!(
        directives
            .iter()
            .any(|(name, v)| *name == "frame-ancestors" && v == &vec!["'none'"]),
        "{kind}: frame-ancestors 'none': {csp}"
    );
    assert_eq!(
        reply.values("x-content-type-options"),
        vec!["nosniff".to_owned()],
        "{kind}: X-Content-Type-Options: nosniff"
    );
    let referrer = reply.values("referrer-policy");
    assert_eq!(referrer.len(), 1, "{kind}: one Referrer-Policy");
    assert!(
        !referrer[0].is_empty(),
        "{kind}: Referrer-Policy has a value"
    );
    assert!(
        reply.values("set-cookie").is_empty(),
        "{kind}: no Set-Cookie in slice a: {:?}",
        reply.values("set-cookie")
    );
    let hsts_values = reply.values("strict-transport-security");
    if hsts {
        assert_eq!(hsts_values.len(), 1, "{kind}: HSTS is sent over https");
        let value = hsts_values[0].to_ascii_lowercase();
        assert!(
            value.contains("max-age=31536000"),
            "{kind}: HSTS max-age is one year: {value}"
        );
    } else {
        assert!(
            hsts_values.is_empty(),
            "{kind}: HSTS must not be sent without an https public URL: {hsts_values:?}"
        );
    }
    for value in &hsts_values {
        let value = value.to_ascii_lowercase();
        assert!(
            !value.contains("includesubdomains"),
            "{kind}: no includeSubDomains: {value}"
        );
        assert!(!value.contains("preload"), "{kind}: no preload: {value}");
    }
}

/// A minimal TLS 1.2 `ClientHello`, the first bytes a TLS client sends.
fn client_hello() -> Vec<u8> {
    let mut hello = vec![0x03, 0x03];
    hello.extend_from_slice(&[0x11; 32]);
    hello.push(0);
    hello.extend_from_slice(&[0x00, 0x02, 0x00, 0x2f]);
    hello.extend_from_slice(&[0x01, 0x00]);
    hello.extend_from_slice(&[0x00, 0x00]);
    let hello_len = u32::try_from(hello.len()).unwrap().to_be_bytes();
    let mut handshake = vec![0x01];
    handshake.extend_from_slice(&hello_len[1..]);
    handshake.extend(hello);
    let record_len = u16::try_from(handshake.len()).unwrap().to_be_bytes();
    let mut record = vec![0x16, 0x03, 0x01];
    record.extend_from_slice(&record_len);
    record.extend(handshake);
    record
}

// ---- WebSocket -----------------------------------------------------------------------------

async fn upgrade(addr: SocketAddr, path: &str) -> Result<Response<Option<Vec<u8>>>, String> {
    tokio_tungstenite::connect_async(format!("ws://{addr}{path}"))
        .await
        .map(|(_ws, response)| response)
        .map_err(|e| e.to_string())
}

/// The first relay frame a fresh socket gets after a protocol 4 `Hello` is a `Challenge`.
async fn relay_answers(addr: SocketAddr) -> bool {
    use futures_util::{SinkExt, StreamExt};
    let Ok((mut ws, _)) = tokio_tungstenite::connect_async(format!("ws://{addr}/")).await else {
        return false;
    };
    let hello = hello_bytes();
    if ws.send(Message::Binary(hello.into())).await.is_err() {
        return false;
    }
    let next = tokio::time::timeout(Duration::from_secs(5), ws.next()).await;
    let _ = ws.close(None).await;
    match next {
        Ok(Some(Ok(Message::Binary(bytes)))) => {
            format!("{:?}", curvyo_sync_core::RelayFrame::decode(&bytes))
                .starts_with("Ok(Challenge")
        }
        _ => false,
    }
}

/// The bytes of a protocol 4 `Hello` (what the app sends first), from the relay's own rules.
fn hello_bytes() -> Vec<u8> {
    use curvyo_sync_core::{ClientOutput, ClientSession, RoomId, SessionConfig, SessionStart};
    let mut session = ClientSession::new(
        SessionConfig {
            room: RoomId([0x10; 16]),
            identity: support::identity(9),
            peer_id: 9,
            nonce_seed: [9; 32],
            entropy_seed: [10; 32],
            since_seq: 0,
            start: SessionStart::Share,
        },
        support::now(),
    )
    .unwrap();
    session.connected(support::now());
    session
        .drain()
        .into_iter()
        .find_map(|o| match o {
            ClientOutput::Send(bytes) => Some(bytes),
            _ => None,
        })
        .unwrap()
}

// ---- tests: the web app and its files (criterion 2, 3) -------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c2_web_app_is_served_from_the_web_directory_with_the_right_types() {
    let fixture = Fixture::new(Some(env!("CARGO_PKG_VERSION")));
    let data = tempfile::tempdir().unwrap();
    let mut cloud = start_loopback(data.path(), &[("CURVYO_SYNC_WEB", &fixture.web_str())]);
    let index = get(cloud.addr, "/").await;
    assert_eq!(index.status, 200, "criterion 2: the web app loads at /");
    assert!(index.body_text().contains("INDEX-MARK"));
    assert!(index.values("content-type")[0].starts_with("text/html"));
    assert!(
        index.values("cache-control")[0].contains("no-cache"),
        "index.html is revalidated: {:?}",
        index.values("cache-control")
    );
    let index2 = get(cloud.addr, "/index.html").await;
    assert_eq!(index2.status, 200, "/index.html is the same page");
    let script = get(cloud.addr, "/assets/index-DiRsjYbX.js").await;
    assert_eq!(script.status, 200);
    assert!(script.body_text().contains("APP-MARK"));
    assert!(
        script.values("content-type")[0].starts_with("text/javascript")
            || script.values("content-type")[0].starts_with("application/javascript")
    );
    assert!(
        script.values("cache-control")[0].contains("immutable"),
        "a hashed name is immutable: {:?}",
        script.values("cache-control")
    );
    let wasm = get(cloud.addr, "/assets/curvyo_bg-1a2b3c4d.wasm").await;
    assert_eq!(wasm.status, 200);
    assert_eq!(
        wasm.values("content-type"),
        vec!["application/wasm".to_owned()],
        "streaming compile needs application/wasm"
    );
    check_security_headers("200 index", &index, false);
    let (_, err) = cloud.proc.finish();
    assert!(!err.contains("panicked"), "the server did not panic: {err}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c2_traversal_and_encodings_never_leave_the_web_directory() {
    let fixture = Fixture::new(Some(env!("CARGO_PKG_VERSION")));
    let data = tempfile::tempdir().unwrap();
    let cloud = start_loopback(data.path(), &[("CURVYO_SYNC_WEB", &fixture.web_str())]);
    let attacks: Vec<&[u8]> = vec![
        b"/../outside-secret.txt",
        b"/..%2foutside-secret.txt",
        b"/%2e%2e/outside-secret.txt",
        b"/%2e%2e%2foutside-secret.txt",
        b"/%2E%2E/outside-secret.txt",
        b"/%252e%252e/outside-secret.txt",
        b"/..%252foutside-secret.txt",
        b"/..\\outside-secret.txt",
        b"/%5c..%5coutside-secret.txt",
        b"//outside-secret.txt",
        b"/assets/../../outside-secret.txt",
        b"/assets/..%2f..%2foutside-secret.txt",
        b"/escape.txt",
        b"/escapedir/outside-secret.txt",
        b"/%2e%2e",
        b"/?/../outside-secret.txt",
        b"http://evil.example/../outside-secret.txt",
    ];
    for target in attacks {
        let reply = raw(cloud.addr, &get_request(target))
            .await
            .unwrap_or_else(|| panic!("no answer for {}", String::from_utf8_lossy(target)));
        assert!(
            !reply.body_text().contains("OUTSIDE-SECRET-MARK"),
            "criterion 2: {} served a file outside the web directory",
            String::from_utf8_lossy(target)
        );
    }
    // A decoded `%2e%2e` that is not a traversal (double-encoded) must not find the file either.
    let double = get(cloud.addr, "/%252e%252e/outside-secret.txt").await;
    assert_ne!(double.status, 200, "double-encoded traversal is not a file");
    assert!(healthz(cloud.addr).await.1 == "ok", "the server stays up");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c2_nul_backslash_and_absolute_targets_are_refused() {
    let fixture = Fixture::new(Some(env!("CARGO_PKG_VERSION")));
    let data = tempfile::tempdir().unwrap();
    let cloud = start_loopback(data.path(), &[("CURVYO_SYNC_WEB", &fixture.web_str())]);
    for target in [
        &b"/index.html%00.txt"[..],
        &b"/index.html%00"[..],
        &b"/escape.txt%00"[..],
    ] {
        let reply = raw(cloud.addr, &get_request(target)).await;
        if let Some(reply) = reply {
            assert!(
                !reply.body_text().contains("OUTSIDE-SECRET-MARK"),
                "a NUL-truncated target leaked the outside file"
            );
            if target == b"/index.html%00" {
                // A NUL is not part of a file name: the truncated name must not be read as
                // index.html by a C-string path (a probe; reported if it is).
                assert_ne!(
                    reply.status, 200,
                    "probe: index.html%00 is served as index.html (C-string truncation)"
                );
            }
        }
    }
    // A raw NUL byte in the request line is not HTTP: no 200 may follow.
    let raw_nul = raw(
        cloud.addr,
        b"GET /index.html\x00 HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n",
    )
    .await;
    assert!(raw_nul.is_none_or(|r| r.status != 200 || !r.body_text().contains("OUTSIDE")));
    // Absolute-form target naming another host still answers from this server only.
    let abs = get(cloud.addr, "http://evil.example/index.html").await;
    assert!(!abs.body_text().contains("OUTSIDE-SECRET-MARK"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c2_hidden_files_extensionless_unknown_and_directories_are_not_served() {
    let fixture = Fixture::new(Some(env!("CARGO_PKG_VERSION")));
    let data = tempfile::tempdir().unwrap();
    let cloud = start_loopback(data.path(), &[("CURVYO_SYNC_WEB", &fixture.web_str())]);
    for (target, marker) in [
        ("/.hidden", "HIDDEN-MARK"),
        ("/%2ehidden", "HIDDEN-MARK"),
        ("/LICENSE", "LICENSE-MARK"),
        ("/notes.xyz", "XYZ-MARK"),
    ] {
        let reply = get(cloud.addr, target).await;
        assert_ne!(reply.status, 200, "{target} must not be served");
        assert!(
            !reply.body_text().contains(marker),
            "{target} leaked its content"
        );
    }
    for target in ["/emptydir/", "/emptydir", "/assets/", "/assets", "/"] {
        let reply = get(cloud.addr, target).await;
        let body = reply.body_text();
        assert!(
            !body.contains("dir-child.js") && !body.contains("index-DiRsjYbX.js") || target == "/",
            "{target} lists the directory"
        );
        assert!(
            !body.contains("<title>Index of") && !body.to_lowercase().contains("directory listing"),
            "{target} is an autoindex"
        );
    }
    // Hidden files also in the directory of the web app do not show in the root's answer.
    let root = get(cloud.addr, "/").await;
    assert!(!root.body_text().contains("HIDDEN-MARK"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c2_long_targets_do_not_break_the_server() {
    let fixture = Fixture::new(Some(env!("CARGO_PKG_VERSION")));
    let data = tempfile::tempdir().unwrap();
    let mut cloud = start_loopback(data.path(), &[("CURVYO_SYNC_WEB", &fixture.web_str())]);
    let long_name = format!("/{}.js", "a".repeat(8000));
    let reply = raw(cloud.addr, &get_request(long_name.as_bytes())).await;
    if let Some(reply) = reply {
        assert_ne!(reply.status, 200, "a long unknown name is not a file");
    }
    let long_path = format!("/{}/x.js", "seg/".repeat(3000));
    if let Some(reply) = raw(cloud.addr, &get_request(long_path.as_bytes())).await {
        assert_ne!(reply.status, 200);
    }
    assert_eq!(
        healthz(cloud.addr).await.1,
        "ok",
        "still answering after long targets"
    );
    assert!(cloud.proc.still_running());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c2_methods_other_than_get_and_head_change_nothing() {
    let fixture = Fixture::new(Some(env!("CARGO_PKG_VERSION")));
    let data = tempfile::tempdir().unwrap();
    let cloud = start_loopback(data.path(), &[("CURVYO_SYNC_WEB", &fixture.web_str())]);
    let head = raw(
        cloud.addr,
        b"HEAD / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
    )
    .await
    .expect("HEAD answers");
    assert_eq!(head.status, 200, "HEAD / answers like GET");
    assert!(head.body.is_empty(), "HEAD has no body");
    check_security_headers("HEAD /", &head, false);
    let post = raw(
        cloud.addr,
        b"POST / HTTP/1.1\r\nHost: localhost\r\nContent-Length: 1\r\nConnection: close\r\n\r\nx",
    )
    .await;
    if let Some(post) = post {
        assert!(post.status >= 400, "POST / is refused, got {}", post.status);
        assert!(!post.body_text().contains("INDEX-MARK"));
    }
    let put = raw(
        cloud.addr,
        b"PUT /index.html HTTP/1.1\r\nHost: localhost\r\nContent-Length: 5\r\nConnection: close\r\n\r\nPWNED",
    )
    .await;
    if let Some(put) = put {
        assert!(put.status >= 400, "PUT is refused, got {}", put.status);
    }
    let delete = raw(
        cloud.addr,
        b"DELETE /assets/index-DiRsjYbX.js HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
    )
    .await;
    if let Some(delete) = delete {
        assert!(delete.status >= 400);
    }
    let on_disk = std::fs::read_to_string(fixture.web().join("index.html")).unwrap();
    assert!(
        on_disk.contains("INDEX-MARK"),
        "a PUT did not change index.html"
    );
    assert!(
        fixture.web().join("assets/index-DiRsjYbX.js").exists(),
        "DELETE removed nothing"
    );
    let options = get(cloud.addr, "/").await;
    assert!(
        options.values("access-control-allow-origin").is_empty(),
        "no CORS header"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c2_websocket_upgrade_on_root_still_reaches_the_relay() {
    let fixture = Fixture::new(Some(env!("CARGO_PKG_VERSION")));
    let data = tempfile::tempdir().unwrap();
    let cloud = start_loopback(data.path(), &[("CURVYO_SYNC_WEB", &fixture.web_str())]);
    let response = upgrade(cloud.addr, "/")
        .await
        .expect("the upgrade on / succeeds");
    assert_eq!(response.status().as_u16(), 101);
    assert!(
        relay_answers(cloud.addr).await,
        "the relay answers a protocol 4 Hello on / with a Challenge"
    );
    let headers: Vec<String> = response
        .headers()
        .iter()
        .map(|(k, _)| k.as_str().to_owned())
        .collect();
    assert!(
        headers.iter().any(|h| h == "content-security-policy"),
        "the 101 carries the CSP"
    );
}

/// The version file of the web directory: a missing or a foreign one is a notice page, and the
/// relay keeps working (criterion 2 and ADR 1zr0 decision 3).
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c2_missing_or_foreign_version_gets_a_notice_and_the_relay_keeps_working() {
    for version in [None, Some("0.0.0-foreign")] {
        let fixture = Fixture::new(version);
        let data = tempfile::tempdir().unwrap();
        let cloud = start_loopback(data.path(), &[("CURVYO_SYNC_WEB", &fixture.web_str())]);
        let index = get(cloud.addr, "/").await;
        assert_ne!(index.status, 200, "{version:?}: the app is not served");
        assert!(!index.body_text().contains("INDEX-MARK"));
        assert!(
            index.values("content-type")[0].starts_with("text/html"),
            "{version:?}: the notice is a page"
        );
        check_security_headers("notice", &index, false);
        assert_eq!(
            healthz(cloud.addr).await.1,
            "ok",
            "{version:?}: healthz still ok"
        );
        assert!(
            relay_answers(cloud.addr).await,
            "{version:?}: the relay keeps working behind the notice"
        );
        let app_file = get(cloud.addr, "/assets/index-DiRsjYbX.js").await;
        assert_ne!(
            app_file.status, 200,
            "{version:?}: no file of the app is served"
        );
    }
}

// ---- tests: the headers on every kind of answer (criterion 4, ADR 49wc) --------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c4_headers_on_every_answer_kind_without_https() {
    let fixture = Fixture::new(Some(env!("CARGO_PKG_VERSION")));
    let data = tempfile::tempdir().unwrap();
    let cloud = start_loopback(data.path(), &[("CURVYO_SYNC_WEB", &fixture.web_str())]);
    check_security_headers("200", &get(cloud.addr, "/").await, false);
    check_security_headers("404", &get(cloud.addr, "/nope.xyz").await, false);
    check_security_headers("healthz", &get(cloud.addr, "/healthz").await, false);
    check_security_headers(
        "well-known",
        &get(cloud.addr, "/.well-known/curvyo-cloud").await,
        false,
    );
    let refused = raw(
        cloud.addr,
        b"PUT / HTTP/1.1\r\nHost: x\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
    )
    .await;
    if let Some(refused) = refused {
        check_security_headers("405", &refused, false);
    }
    let response = upgrade(cloud.addr, "/").await.unwrap();
    let mut seen = Vec::new();
    for (name, value) in response.headers() {
        seen.push((
            name.as_str().to_owned(),
            value.to_str().unwrap_or("").to_owned(),
        ));
    }
    let as_reply = Reply {
        status: 101,
        head: String::new(),
        headers: seen,
        body: Vec::new(),
    };
    check_security_headers("101 upgrade", &as_reply, false);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c4_headers_on_the_503_notice_page() {
    let fixture = Fixture::new(None);
    let data = tempfile::tempdir().unwrap();
    let cloud = start_loopback(data.path(), &[("CURVYO_SYNC_WEB", &fixture.web_str())]);
    let notice = get(cloud.addr, "/").await;
    check_security_headers("notice", &notice, false);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c4_hsts_only_with_an_https_public_url_and_never_subdomains_or_preload() {
    let fixture = Fixture::new(Some(env!("CARGO_PKG_VERSION")));
    let data = tempfile::tempdir().unwrap();
    let cloud = start_loopback(
        data.path(),
        &[
            ("CURVYO_SYNC_WEB", &fixture.web_str()),
            ("CURVYO_SYNC_PUBLIC_URL", "https://cloud.example.test"),
            ("CURVYO_SYNC_DISCOVERY", "false"),
        ],
    );
    check_security_headers("200 https", &get(cloud.addr, "/").await, true);
    check_security_headers("healthz https", &get(cloud.addr, "/healthz").await, true);
    check_security_headers(
        "well-known https",
        &get(cloud.addr, "/.well-known/curvyo-cloud").await,
        true,
    );
    check_security_headers("404 https", &get(cloud.addr, "/nope.xyz").await, true);
}

/// Criterion 4 (aligned 2026-12-11): an `http://` public URL for a loopback host starts with login
/// off, sends no HSTS, and the well-known document names it.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c4_http_localhost_public_url_starts_with_login_off_and_no_hsts() {
    let fixture = Fixture::new(Some(env!("CARGO_PKG_VERSION")));
    let data = tempfile::tempdir().unwrap();
    let cloud = start_loopback(
        data.path(),
        &[
            ("CURVYO_SYNC_WEB", &fixture.web_str()),
            ("CURVYO_SYNC_PUBLIC_URL", "http://localhost"),
            ("CURVYO_SYNC_DISCOVERY", "false"),
        ],
    );
    check_security_headers("200 http localhost", &get(cloud.addr, "/").await, false);
    let body = no_space(
        &get(cloud.addr, "/.well-known/curvyo-cloud")
            .await
            .body_text(),
    );
    assert!(
        body.contains("\"login\":\"off\""),
        "login stays off: {body}"
    );
    assert!(
        body.contains("\"public_url\":\"http://localhost\""),
        "{body}"
    );
}

/// Criterion 4 (aligned 2026-12-11): any other `http://` public URL is refused at start with a
/// message that names the key `public_url`.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c4_http_public_url_for_another_host_is_refused_at_start_naming_public_url() {
    let data = tempfile::tempdir().unwrap();
    let listen = format!("127.0.0.1:{}", free_port());
    let mut proc = Proc::spawn(
        &[
            "--listen".to_owned(),
            listen,
            "--data".to_owned(),
            data.path().to_str().unwrap().to_owned(),
        ],
        &[
            ("CURVYO_SYNC_PUBLIC_URL", "http://cloud.example.test"),
            ("CURVYO_SYNC_DISCOVERY", "false"),
        ],
    );
    let deadline = Instant::now() + Duration::from_secs(10);
    let status = loop {
        if let Some(status) = proc.child.try_wait().unwrap() {
            break status;
        }
        assert!(
            Instant::now() < deadline,
            "the server did not refuse the start"
        );
        std::thread::sleep(Duration::from_millis(20));
    };
    let (out, err) = proc.finish();
    assert!(!status.success(), "criterion 4: the start is refused");
    assert!(
        !out.contains("listening on"),
        "criterion 4: it did not listen: {out}"
    );
    assert!(
        err.contains("public_url"),
        "criterion 4: the message names public_url: {err}"
    );
}

/// Criterion 4: a request to the port gets HTTP and never TLS. A TLS `ClientHello` is answered by
/// nothing or by HTTP text, never by a TLS record.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c4_a_tls_handshake_to_the_port_gets_no_tls_answer() {
    let data = tempfile::tempdir().unwrap();
    let cloud = start_loopback(data.path(), &[]);
    let mut stream = TcpStream::connect(cloud.addr).await.unwrap();
    stream.write_all(&client_hello()).await.unwrap();
    let mut answer = Vec::new();
    let _ = tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut answer)).await;
    assert!(
        answer.first().is_none_or(|b| *b != 0x16 && *b != 0x15),
        "criterion 4: a TLS record came back: {:?}",
        answer.iter().take(8).collect::<Vec<_>>()
    );
    assert!(
        !answer.windows(2).any(|w| w == [0x16, 0x03]),
        "no ServerHello bytes"
    );
    assert_eq!(
        healthz(cloud.addr).await.1,
        "ok",
        "the server stays up after the handshake"
    );
}

/// Criterion 4: with login off no account or cookie route answers, even with an http public URL.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c4_no_account_or_cookie_route_answers_with_login_off() {
    let data = tempfile::tempdir().unwrap();
    let cloud = start_loopback(data.path(), &[]);
    for path in [
        "/login",
        "/auth/login",
        "/oauth/callback",
        "/auth/callback",
        "/api/login",
        "/api/session",
        "/account",
        "/admin",
        "/.well-known/openid-configuration",
    ] {
        let reply = get(cloud.addr, path).await;
        assert!(
            !(200..300).contains(&reply.status),
            "criterion 4: {path} answers {} with login off",
            reply.status
        );
        assert!(
            reply.values("set-cookie").is_empty(),
            "{path} sets a cookie"
        );
    }
}

// ---- tests: the well-known document (criterion 4, ADR 1zr0 decision 2) ---------------------

fn no_space(body: &str) -> String {
    body.chars().filter(|c| !c.is_whitespace()).collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c4_well_known_document_has_its_fields_and_nothing_else() {
    let data = tempfile::tempdir().unwrap();
    let cloud = start_loopback(data.path(), &[("CURVYO_SYNC_NAME", "WorkshopCloud")]);
    let reply = get(cloud.addr, "/.well-known/curvyo-cloud").await;
    assert_eq!(reply.status, 200);
    assert!(reply.values("content-type")[0].starts_with("application/json"));
    let body = no_space(&reply.body_text());
    assert!(
        body.starts_with('{') && body.ends_with('}'),
        "a JSON object: {body}"
    );
    assert!(
        body.contains("\"name\":\"WorkshopCloud\""),
        "name is the setting: {body}"
    );
    assert!(
        body.contains("\"protocols\":["),
        "protocols is an array: {body}"
    );
    assert!(
        body.contains("\"login\":\"off\""),
        "login is off by default: {body}"
    );
    assert!(
        !body.contains("public_url"),
        "no public_url without one: {body}"
    );
    for forbidden in [
        "token", "secret", "key", "user", "document", "room", "address", "hostname",
    ] {
        assert!(
            !body
                .to_ascii_lowercase()
                .contains(&format!("\"{forbidden}")),
            "the document holds a {forbidden} field: {body}"
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c4_well_known_names_the_public_url_when_one_is_set() {
    let data = tempfile::tempdir().unwrap();
    let cloud = start_loopback(
        data.path(),
        &[
            ("CURVYO_SYNC_NAME", "WorkshopCloud"),
            ("CURVYO_SYNC_PUBLIC_URL", "https://cloud.example.test"),
            ("CURVYO_SYNC_DISCOVERY", "false"),
        ],
    );
    let body = no_space(
        &get(cloud.addr, "/.well-known/curvyo-cloud")
            .await
            .body_text(),
    );
    assert!(
        body.contains("\"public_url\":\"https://cloud.example.test\""),
        "public_url is the setting: {body}"
    );
}

// ---- tests: ADR 1zr0 and 49wc notes (second pass) ------------------------------------------

/// A `%` that is not followed by two hex digits is refused (1zr0 decision 3); the server stays up.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c2_a_percent_escape_that_is_not_two_hex_digits_is_refused() {
    let fixture = Fixture::new(Some(env!("CARGO_PKG_VERSION")));
    let data = tempfile::tempdir().unwrap();
    let cloud = start_loopback(data.path(), &[("CURVYO_SYNC_WEB", &fixture.web_str())]);
    for target in [
        &b"/%"[..],
        &b"/%2"[..],
        &b"/%zz"[..],
        &b"/%g1index.html"[..],
        &b"/index.html%2"[..],
        &b"/index%2Gx.html"[..],
        &b"/assets/index-DiRsjYbX%.js"[..],
    ] {
        let reply = raw(cloud.addr, &get_request(target))
            .await
            .unwrap_or_else(|| panic!("no answer for {}", String::from_utf8_lossy(target)));
        assert!(
            reply.status >= 400,
            "a malformed escape in {} was answered with {}",
            String::from_utf8_lossy(target),
            reply.status
        );
        assert!(!reply.body_text().contains("INDEX-MARK"));
    }
    assert_eq!(healthz_retrying(cloud.addr).await, "ok");
}

/// The default `name`: the host of an https public URL, else "Curvyo cloud" (49wc decision 10).
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c4_default_name_is_the_public_url_host_or_curvyo_cloud() {
    let data = tempfile::tempdir().unwrap();
    let plain = start_loopback(data.path(), &[]);
    let body = get(plain.addr, "/.well-known/curvyo-cloud")
        .await
        .body_text();
    assert!(
        body.contains("\"name\":\"Curvyo cloud\""),
        "default name: {body}"
    );
    let data2 = tempfile::tempdir().unwrap();
    let named = start_loopback(
        data2.path(),
        &[
            ("CURVYO_SYNC_PUBLIC_URL", "https://cloud.example.test"),
            ("CURVYO_SYNC_DISCOVERY", "false"),
        ],
    );
    let body = no_space(
        &get(named.addr, "/.well-known/curvyo-cloud")
            .await
            .body_text(),
    );
    assert!(
        body.contains("\"name\":\"cloud.example.test\""),
        "name from public_url: {body}"
    );
}

/// The machine's host name appears in no HTTP answer (ADR 49wc decision 10; the spec is silent).
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c4_the_machine_host_name_appears_in_no_http_answer() {
    let host = std::fs::read_to_string("/proc/sys/kernel/hostname")
        .unwrap_or_default()
        .trim()
        .to_owned();
    assert!(!host.is_empty(), "the host name could not be read");
    let fixture = Fixture::new(Some(env!("CARGO_PKG_VERSION")));
    let data = tempfile::tempdir().unwrap();
    let cloud = start_loopback(data.path(), &[("CURVYO_SYNC_WEB", &fixture.web_str())]);
    for target in [
        "/",
        "/healthz",
        "/.well-known/curvyo-cloud",
        "/nope.xyz",
        "/assets/index-DiRsjYbX.js",
    ] {
        let reply = get(cloud.addr, target).await;
        let all = format!("{}{}", reply.head, reply.body_text());
        assert!(
            !all.to_ascii_lowercase()
                .contains(&host.to_ascii_lowercase()),
            "{target} names the machine's host name {host}"
        );
    }
}

/// The helper itself: it refuses a `connect-src` that names any network origin or scheme but
/// the model host, and the model host in any other directive.
#[test]
fn helper_refuses_connect_src_that_names_a_network_source() {
    for csp in [
        "default-src 'self'; connect-src 'self' https://evil.example",
        "default-src 'self'; connect-src 'self' https://models.curvyo.org https://evil.example",
        "default-src 'self'; connect-src 'self' https://huggingface.co",
        "default-src 'self'; img-src 'self' https://models.curvyo.org; connect-src 'self'",
        "default-src 'self'; connect-src 'self' https://models.curvyo.org.evil.example",
        "default-src 'self'; connect-src 'self' data:",
        "default-src 'self'; connect-src 'self' wss://relay.example",
        "default-src 'self'; connect-src 'self' ws:",
        "default-src 'self'; connect-src *",
        "default-src 'self'; connect-src 'self' http:",
    ] {
        let reply = Reply {
            status: 200,
            head: String::new(),
            headers: vec![
                ("content-security-policy".to_owned(), csp.to_owned()),
                ("x-content-type-options".to_owned(), "nosniff".to_owned()),
                ("referrer-policy".to_owned(), "no-referrer".to_owned()),
            ],
            body: Vec::new(),
        };
        let refused = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            check_security_headers("self-test", &reply, false);
        }));
        assert!(refused.is_err(), "the helper accepted {csp}");
    }
}

// ---- tests: criterion 129, the listen address -----------------------------------------------

/// Criterion 129: an explicit wildcard listen address starts without refusal or warning, three
/// times in a row, and the loopback answer still works. Load-independent: a port taken by another
/// test is retried, and the loopback answer is awaited for up to 20 s.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c129_explicit_wildcard_listen_starts_three_times_without_warning() {
    for round in 0..3 {
        let data = tempfile::tempdir().unwrap();
        let mut cloud = spawn_on_free_port(data.path(), &[], "0.0.0.0");
        assert_eq!(
            healthz_retrying(cloud.addr).await,
            "ok",
            "round {round}: loopback answers"
        );
        assert!(cloud.proc.still_running(), "round {round}: no exit");
        let (out, err) = cloud.proc.finish();
        let all = format!("{out}{err}").to_ascii_lowercase();
        assert!(
            !all.contains("warn"),
            "round {round}: a warning at start: {all}"
        );
        assert!(
            !all.contains("refus"),
            "round {round}: a refusal at start: {all}"
        );
    }
}

/// Criterion 129: with no listen setting the server listens on loopback only, and a plain LAN
/// address of this machine gets no answer (criterion 2, third case).
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c2_plain_lan_address_gets_no_answer_with_the_default_listen() {
    let Some(lan) = lan_address() else {
        eprintln!("SKIP: no non-loopback address on this host");
        return;
    };
    let data = tempfile::tempdir().unwrap();
    let cloud = start_loopback(data.path(), &[]);
    let target = SocketAddr::new(IpAddr::V4(lan), cloud.addr.port());
    let answer = tokio::time::timeout(Duration::from_secs(3), TcpStream::connect(target)).await;
    let connected = matches!(answer, Ok(Ok(_)));
    assert!(
        !connected,
        "criterion 2: the LAN address {lan} accepted a connection"
    );
}

/// Criterion 2 (aligned 2026-12-11): with nothing configured only `127.0.0.1` answers, so
/// `[::1]` gets no connection.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c2_default_listen_does_not_answer_on_ipv6_loopback() {
    let data = tempfile::tempdir().unwrap();
    let cloud = start_loopback(data.path(), &[]);
    let v6 = SocketAddr::new(IpAddr::V6(std::net::Ipv6Addr::LOCALHOST), cloud.addr.port());
    let answered = tokio::time::timeout(Duration::from_secs(3), TcpStream::connect(v6)).await;
    assert!(
        !matches!(answered, Ok(Ok(_))),
        "criterion 2: [::1] answers although the listen address is not set to it"
    );
}

/// Criterion 2 (aligned 2026-12-11): `--listen [::1]:<port>` makes `[::1]` answer.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c2_explicit_ipv6_listen_address_answers_on_ipv6_loopback() {
    let data = tempfile::tempdir().unwrap();
    let cloud = spawn_on_free_port(data.path(), &[], "[::1]");
    assert_eq!(
        healthz_retrying(cloud.addr).await,
        "ok",
        "criterion 2: [::1] answers"
    );
}

/// The address of this host that is not loopback, found without sending a packet.
fn lan_address() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:9").ok()?;
    match socket.local_addr().ok()?.ip() {
        IpAddr::V4(v4) if !v4.is_loopback() && !v4.is_unspecified() => Some(v4),
        _ => None,
    }
}

async fn healthz(addr: SocketAddr) -> (u16, String) {
    let reply = get(addr, "/healthz").await;
    (reply.status, reply.body_text().trim().to_owned())
}

/// Connects a plain socket from a given source address (for the TCP helpers of other tests).
#[allow(dead_code)]
async fn connect_from(src: Ipv4Addr, target: SocketAddr) -> std::io::Result<TcpStream> {
    let socket = TcpSocket::new_v4()?;
    socket.bind(SocketAddr::new(IpAddr::V4(src), 0))?;
    socket.connect(target).await
}
