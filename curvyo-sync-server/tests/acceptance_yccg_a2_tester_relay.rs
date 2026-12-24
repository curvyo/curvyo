//! Acceptance tests of the yccg epic's PR a2, the relay on the cloud's own origin: criteria 7
//! (the sync part of `0096` criteria 33 to 40 on the server's origin, over `localhost`), 15 (the
//! `W` leg: the cleartext bytes at the plain port on localhost, recorded by a tee in the test) and
//! 109 (through a stand-in proxy that adds forwarded headers the way nginx does), written before
//! the implementation was read (`docs/playbooks/tester.md`).
//!
//! What is NOT here: the browser's own pairing, key store and passkey steps of `0096` 33 to 40
//! (a Chromium run in the report), and the real nginx, traefik, Caddy and Kubernetes examples
//! (not installed on this machine; `specs/yccg-cloud/plan.md`, "Test environment").

#![cfg(unix)]
#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines
)]

mod support;

use std::io::Read;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener as StdListener};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use curvyo_document_core::{Document, Length, Point, RectBounds};
use curvyo_sync_core::{RecordKind, RoomId, SessionStart};
use futures_util::{SinkExt, StreamExt};
use support::{Device, converged, now, run_until};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpSocket, TcpStream};
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::{HeaderName, HeaderValue};
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;

type Buf = Arc<Mutex<Vec<u8>>>;
type Ws = WebSocketStream<TcpStream>;

// ---- the process ---------------------------------------------------------------------------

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

    fn listen_addr(&mut self) -> Option<String> {
        let deadline = Instant::now() + Duration::from_secs(5);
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
    StdListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

struct Cloud {
    proc: Proc,
    port: u16,
}

impl Cloud {
    /// Started with `--listen 127.0.0.1:<port>` (as the operator does), its data directory, and
    /// the settings as environment variables or, when `config` is given, a configuration file.
    fn start(data: &Path, env: &[(&str, &str)], config: Option<&str>) -> Self {
        let port = free_port();
        let listen = format!("127.0.0.1:{port}");
        let mut args = vec![
            "--listen".to_owned(),
            listen.clone(),
            "--data".to_owned(),
            data.to_str().unwrap().to_owned(),
        ];
        let config_dir = tempfile::tempdir().unwrap();
        if let Some(extra) = config {
            let path = config_dir.path().join("sync.toml");
            std::fs::write(&path, format!("listen = \"{listen}\"\n{extra}")).unwrap();
            args = vec![
                "--config".to_owned(),
                path.to_str().unwrap().to_owned(),
                "--data".to_owned(),
                data.to_str().unwrap().to_owned(),
            ];
        }
        let mut proc = Proc::spawn(&args, env);
        assert_eq!(proc.listen_addr().as_deref(), Some(listen.as_str()));
        std::mem::forget(config_dir);
        Self { proc, port }
    }

    fn addr(&self) -> SocketAddr {
        SocketAddr::from(([127, 0, 0, 1], self.port))
    }
}

/// A web directory with the app's index and a version file of this build.
fn web_dir() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let web = dir.path().join("web");
    std::fs::create_dir_all(&web).unwrap();
    std::fs::write(web.join("index.html"), "<!doctype html>APP-INDEX-MARK").unwrap();
    std::fs::write(web.join("version.txt"), env!("CARGO_PKG_VERSION")).unwrap();
    dir
}

fn all_bytes(dir: &Path) -> Vec<u8> {
    fn walk(dir: &Path, out: &mut Vec<u8>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.file_name().is_some_and(|n| n == "admin.sock") {
                continue;
            }
            if path.is_dir() {
                walk(&path, out);
            } else {
                out.extend(std::fs::read(&path).unwrap());
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, &mut out);
    out
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

async fn http_get(addr: SocketAddr, target: &str) -> (u16, Vec<u8>) {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    let request = format!("GET {target} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut bytes = Vec::new();
    let _ = tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut bytes)).await;
    let split = bytes.windows(4).position(|w| w == b"\r\n\r\n").unwrap_or(0);
    let status = String::from_utf8_lossy(&bytes[..split])
        .split(' ')
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    (status, bytes[(split + 4).min(bytes.len())..].to_vec())
}

// ---- the tee: the cleartext bytes between a device and the server --------------------------

/// A TCP tee on loopback. It records every byte in both directions (the "capture at the cleartext
/// port") and, when `forward` is set, behaves as a plain HTTP proxy in front of the server: it
/// appends the client's address to `X-Forwarded-For` the way nginx's `$proxy_add_x_forwarded_for`
/// does, and sets `X-Forwarded-Proto: https` and a host.
async fn tee(target: SocketAddr, forward: bool, wire: Buf) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((mut client, peer)) = listener.accept().await {
            let wire = wire.clone();
            tokio::spawn(async move {
                let mut head = Vec::new();
                if forward {
                    let mut byte = [0u8; 1];
                    while !head.ends_with(b"\r\n\r\n") {
                        match client.read(&mut byte).await {
                            Ok(1) if head.len() < 65_536 => head.push(byte[0]),
                            _ => return,
                        }
                    }
                    let text = String::from_utf8_lossy(&head).into_owned();
                    let existing = text
                        .split("\r\n")
                        .find(|l| l.to_ascii_lowercase().starts_with("x-forwarded-for:"))
                        .map(|l| l.split_once(':').unwrap().1.trim().to_owned());
                    let mut lines: Vec<String> = text
                        .trim_end_matches("\r\n\r\n")
                        .split("\r\n")
                        .filter(|l| !l.to_ascii_lowercase().starts_with("x-forwarded-for:"))
                        .map(str::to_owned)
                        .collect();
                    let chain = match existing {
                        Some(e) => format!("{e}, {}", peer.ip()),
                        None => peer.ip().to_string(),
                    };
                    lines.push(format!("X-Forwarded-For: {chain}"));
                    lines.push("X-Forwarded-Proto: https".to_owned());
                    lines.push("X-Forwarded-Host: cloud.example.test".to_owned());
                    head = (lines.join("\r\n") + "\r\n\r\n").into_bytes();
                }
                let Ok(mut server) = TcpStream::connect(target).await else {
                    return;
                };
                if !head.is_empty() {
                    wire.lock().unwrap().extend_from_slice(&head);
                    if server.write_all(&head).await.is_err() {
                        return;
                    }
                }
                let (mut cr, mut cw) = client.into_split();
                let (mut sr, mut sw) = server.into_split();
                let up_wire = wire.clone();
                let up = async move {
                    let mut buf = [0u8; 8192];
                    while let Ok(n) = cr.read(&mut buf).await {
                        if n == 0 {
                            break;
                        }
                        up_wire.lock().unwrap().extend_from_slice(&buf[..n]);
                        if sw.write_all(&buf[..n]).await.is_err() {
                            break;
                        }
                    }
                };
                let down = async move {
                    let mut buf = [0u8; 8192];
                    while let Ok(n) = sr.read(&mut buf).await {
                        if n == 0 {
                            break;
                        }
                        wire.lock().unwrap().extend_from_slice(&buf[..n]);
                        if cw.write_all(&buf[..n]).await.is_err() {
                            break;
                        }
                    }
                };
                tokio::join!(up, down);
            });
        }
    });
    addr
}

// ---- the relay clients ---------------------------------------------------------------------

fn sample_doc() -> Document {
    let doc = Document::new(100);
    let _ = doc.create_rect(rect());
    doc
}

fn rect() -> RectBounds {
    RectBounds {
        origin: Point::new(0.0, 0.0),
        width: Length::from_mm(5.0),
        height: Length::from_mm(5.0),
    }
}

/// A protocol 4 `Hello` on a fresh socket from `src`, through `target`, with `extra` headers.
async fn connect_from(
    src: Ipv4Addr,
    target: SocketAddr,
    extra: Option<(&str, &str)>,
) -> Result<Ws, String> {
    let socket = TcpSocket::new_v4().map_err(|e| e.to_string())?;
    socket
        .bind(SocketAddr::new(IpAddr::V4(src), 0))
        .map_err(|e| e.to_string())?;
    let stream = socket.connect(target).await.map_err(|e| e.to_string())?;
    let mut request = format!("ws://{target}/")
        .into_client_request()
        .map_err(|e| e.to_string())?;
    if let Some((name, value)) = extra {
        request.headers_mut().insert(
            HeaderName::from_bytes(name.as_bytes()).unwrap(),
            HeaderValue::from_str(value).unwrap(),
        );
    }
    let config = WebSocketConfig::default()
        .max_message_size(None)
        .max_frame_size(None);
    tokio_tungstenite::client_async_with_config(request, stream, Some(config))
        .await
        .map(|(ws, _)| ws)
        .map_err(|e| e.to_string())
}

/// Sends a protocol 4 `Hello` and reports whether the relay holds the socket (a `Challenge`
/// comes back within 1.5 s).
async fn held_after_hello(ws: &mut Ws) -> bool {
    use curvyo_sync_core::{ClientOutput, ClientSession, SessionConfig};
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
        now(),
    )
    .unwrap();
    session.connected(now());
    let hello = session
        .drain()
        .into_iter()
        .find_map(|o| match o {
            ClientOutput::Send(bytes) => Some(bytes),
            _ => None,
        })
        .unwrap();
    if ws.send(Message::Binary(hello.into())).await.is_err() {
        return false;
    }
    match tokio::time::timeout(Duration::from_millis(1500), ws.next()).await {
        Ok(Some(Ok(Message::Binary(bytes)))) => {
            format!("{:?}", curvyo_sync_core::RelayFrame::decode(&bytes))
                .starts_with("Ok(Challenge")
        }
        _ => false,
    }
}

// ---- criterion 7: the sync on the server's own origin ---------------------------------------

/// Criterion 7 (the sync part): with the web app served by the same server, device `A` pairs
/// with `W` over `ws://localhost:<port>/` (the origin's own address) and a change made in `W`
/// reaches `A` and back. The browser steps of `0096` 33 to 40 are not run here.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c7_pair_and_sync_on_the_servers_own_origin_with_the_web_app_served() {
    let web = web_dir();
    let data = tempfile::tempdir().unwrap();
    let mut cloud = Cloud::start(
        data.path(),
        &[("CURVYO_SYNC_WEB", web.path().join("web").to_str().unwrap())],
        None,
    );
    let (status, body) = http_get(cloud.addr(), "/").await;
    assert_eq!(
        status, 200,
        "criterion 7: the web app is served on this origin"
    );
    assert!(String::from_utf8_lossy(&body).contains("APP-INDEX-MARK"));
    let url = format!("ws://localhost:{}/", cloud.port);
    let room = RoomId([0x71; 16]);
    let mut a = Device::share(1, &url, room, sample_doc());
    assert!(
        run_until(&mut [&mut a], Duration::from_secs(10), |d| d[0].is_online())
            .await
            .is_some(),
        "criterion 7: A is admitted on localhost"
    );
    let secret = a.session.invite(now().unix_seconds() + 3_600).unwrap();
    let mut w = Device::join(2, &url, secret);
    assert!(
        run_until(&mut [&mut a, &mut w], Duration::from_secs(10), converged)
            .await
            .is_some(),
        "criterion 7: W pairs with A and converges"
    );
    w.edit(|doc| {
        let _ = doc.create_rect(rect());
    });
    assert!(
        run_until(&mut [&mut a, &mut w], Duration::from_secs(10), converged)
            .await
            .is_some(),
        "criterion 7: W's edit reaches A"
    );
    let (_, err) = cloud.proc.finish();
    assert!(!err.contains("panicked"), "criterion 7: no panic: {err}");
}

// ---- criterion 15: the W leg at the cleartext port on localhost -----------------------------

/// Criterion 15, the `W` leg: a device on `localhost` (plain `ws://`, the cleartext port) and
/// device `A` both talk through a recording tee. A marker put into synced records by both sides
/// is then searched in the data directory, the stdout and stderr of the server and every byte the
/// tee saw. The tee is the test's capture (no packet capture is possible on this machine).
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c15_w_leg_at_the_cleartext_port_on_localhost_holds_no_marker_at_rest_or_on_the_wire() {
    let marker = b"SECRET-NAME-7731";
    let data = tempfile::tempdir().unwrap();
    let web = web_dir();
    let mut cloud = Cloud::start(
        data.path(),
        &[("CURVYO_SYNC_WEB", web.path().join("web").to_str().unwrap())],
        None,
    );
    let wire = Buf::default();
    let tee_addr = tee(cloud.addr(), false, wire.clone()).await;
    let url = format!("ws://localhost:{}/", tee_addr.port());
    let room = RoomId([0xe2; 16]);
    let mut a = Device::share(1, &url, room, sample_doc());
    assert!(
        run_until(&mut [&mut a], Duration::from_secs(10), |d| d[0].is_online())
            .await
            .is_some()
    );
    let secret = a.session.invite(now().unix_seconds() + 3_600).unwrap();
    let mut w = Device::join(2, &url, secret);
    assert!(
        run_until(&mut [&mut a, &mut w], Duration::from_secs(10), converged)
            .await
            .is_some(),
        "W pairs through the tee"
    );
    let mut payload = b"prefix ".to_vec();
    payload.extend_from_slice(marker);
    w.session.push(RecordKind::Asset, payload).unwrap();
    w.edit(|doc| {
        let _ = doc.create_rect(rect());
    });
    let _ = run_until(&mut [&mut a, &mut w], Duration::from_secs(4), |_| false).await;
    assert!(!wire.lock().unwrap().is_empty(), "the tee captured nothing");
    assert!(
        !all_bytes(data.path()).is_empty(),
        "the server stored nothing: the search would prove nothing"
    );
    let (out, err) = cloud.proc.finish();
    assert!(
        !contains(&all_bytes(data.path()), marker),
        "criterion 15: the marker is on disk"
    );
    assert!(!contains(out.as_bytes(), marker), "criterion 15: stdout");
    assert!(!contains(err.as_bytes(), marker), "criterion 15: stderr");
    assert!(
        !contains(&wire.lock().unwrap(), marker),
        "criterion 15: the marker is in the cleartext bytes at the port"
    );
}

// ---- criterion 109: the stand-in proxy ------------------------------------------------------

async fn held_count_through(
    target: SocketAddr,
    src: Ipv4Addr,
    count: usize,
    forged: impl Fn(usize) -> String,
) -> usize {
    let mut sockets = Vec::new();
    for i in 0..count {
        let value = forged(i);
        if let Ok(ws) = connect_from(src, target, Some(("X-Forwarded-For", &value))).await {
            sockets.push(ws);
        }
    }
    let mut held = 0;
    for ws in &mut sockets {
        if held_after_hello(ws).await {
            held += 1;
        }
    }
    held
}

/// Criterion 109 through a stand-in proxy: the server trusts `127.0.0.1` (the tee) only. 20
/// sockets from client `127.0.0.2` each carry a forged `X-Forwarded-For`; the proxy appends the
/// real client address, so the right-most untrusted entry is `127.0.0.2` and 16 of the 20 are
/// held. Client `127.0.0.3` behind the same proxy is a different address and is admitted.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c109_stand_in_proxy_counts_the_real_client_and_ignores_forged_headers() {
    let data = tempfile::tempdir().unwrap();
    let web = web_dir();
    let cloud = Cloud::start(
        data.path(),
        &[],
        Some(&format!(
            "web = \"{}\"\ntrusted_proxies = [\"127.0.0.1/32\"]\n",
            web.path().join("web").to_str().unwrap()
        )),
    );
    let wire = Buf::default();
    let via = tee(cloud.addr(), true, wire).await;
    let held = held_count_through(via, Ipv4Addr::new(127, 0, 0, 2), 20, |i| {
        format!("198.51.100.{i}")
    })
    .await;
    assert_eq!(
        held, 16,
        "criterion 109: the forged headers were trusted or the proxy's client was not counted (held {held})"
    );
    let other = held_count_through(via, Ipv4Addr::new(127, 0, 0, 3), 4, |_| {
        "203.0.113.9".to_owned()
    })
    .await;
    assert_eq!(
        other, 4,
        "criterion 109: another client behind the stand-in proxy is limited with the first (held {other})"
    );
}

/// Criterion 109: a proxy that is not listed gets no forwarded trust. The tee is not in
/// `trusted_proxies` here, so the server sees the tee's address `127.0.0.1` as the client and
/// all 20 forged-header sockets count together (16 held).
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c109_unlisted_stand_in_proxy_gives_no_forwarded_trust() {
    let data = tempfile::tempdir().unwrap();
    let cloud = Cloud::start(data.path(), &[], Some("trusted_proxies = []\n"));
    let wire = Buf::default();
    let via = tee(cloud.addr(), true, wire).await;
    let held = held_count_through(via, Ipv4Addr::new(127, 0, 0, 2), 20, |i| {
        format!("198.51.100.{i}")
    })
    .await;
    assert_eq!(
        held, 16,
        "criterion 109: an unlisted proxy's forwarded header was trusted (held {held})"
    );
}
