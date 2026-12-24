//! Acceptance tests of the yccg epic's PR a1, server side, through the real binary and real
//! sockets: criteria 6, 8, 9, 10, 15, 16, 109 and 112 of `specs/yccg-cloud/specification.md`,
//! written before the implementation was read (`docs/playbooks/tester.md`).
//!
//! Source addresses `127.0.0.2` and `127.0.0.3` stand for other computers: no packet capture is
//! possible on this machine (`specs/yccg-cloud/plan.md`, "Test environment"), so the capture of
//! criterion 15 is a tee in the test, a TCP proxy that records every byte in both directions.

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::too_many_lines)]

mod support;

use std::io::Read;
use std::net::{IpAddr, SocketAddr, TcpListener as StdListener};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use curvyo_crypto_core::IdentityKeys;
use curvyo_crypto_core::keyring::{Entry, encode_log};
use curvyo_document_core::{Document, Length, Point, RectBounds};
use curvyo_sync_core::{
    BackupExchange, ClientFrame, ClientOutput, ClientSession, InviteSecret, ProbeVerdict,
    RecordKind, RelayFrame, RoomId, RoomProbe, SessionConfig, SessionEvent, SessionStart,
};
use futures_util::future::join_all;
use futures_util::{SinkExt, StreamExt};
use support::{Device, converged, identity, now, run_until};
use tokio::net::{TcpListener, TcpSocket, TcpStream};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::{HeaderName, HeaderValue};
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

type Buf = Arc<Mutex<Vec<u8>>>;
type Ws = WebSocketStream<TcpStream>;

// ---- the process ---------------------------------------------------------------------------

/// One running `curvyo-sync-server`; its output is collected by reader threads so a full pipe
/// never blocks it, and the process is killed on drop.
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

    /// Kills the process and returns what it wrote to stdout and stderr.
    fn finish(&mut self) -> (String, String) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        std::thread::sleep(Duration::from_millis(100));
        (text(&self.out), text(&self.err))
    }

    fn cpu_ms(&self) -> u64 {
        let stat = std::fs::read_to_string(format!("/proc/{}/stat", self.child.id())).unwrap();
        let fields: Vec<&str> = stat
            .rsplit(')')
            .next()
            .unwrap()
            .split_whitespace()
            .collect();
        // Fields 14 and 15 of proc(5) (utime, stime) in clock ticks, 100 per second on Linux.
        let utime: u64 = fields[11].parse().unwrap();
        let stime: u64 = fields[12].parse().unwrap();
        (utime + stime) * 10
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

/// A server on a free loopback port over `data`, started with `--listen` as the operator would.
struct Cloud {
    proc: Proc,
    addr: SocketAddr,
}

impl Cloud {
    fn start(data: &Path) -> Self {
        Self::start_with_env(data, &[])
    }

    /// Starts with extra environment settings (`CURVYO_SYNC_<KEY>`), as the operator would.
    fn start_with_env(data: &Path, env: &[(&str, &str)]) -> Self {
        let listen = format!("127.0.0.1:{}", free_port());
        let mut proc = Proc::spawn(
            &[
                "--listen".to_owned(),
                listen.clone(),
                "--data".to_owned(),
                data.to_str().unwrap().to_owned(),
            ],
            env,
        );
        assert_eq!(proc.listen_addr().as_deref(), Some(listen.as_str()));
        Self {
            proc,
            addr: listen.parse().unwrap(),
        }
    }

    fn url(&self) -> String {
        format!("ws://{}/", self.addr)
    }
}

/// Every file under `dir` with its bytes; a directory is listed with `None`.
fn tree(dir: &Path) -> Vec<(String, Option<Vec<u8>>)> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, Option<Vec<u8>>)>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.file_name().is_some_and(|n| n == "admin.sock") {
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

/// Every byte under `dir`, concatenated (for the marker search).
fn all_bytes(dir: &Path) -> Vec<u8> {
    tree(dir)
        .into_iter()
        .filter_map(|(_, bytes)| bytes)
        .flatten()
        .collect()
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

/// `GET /healthz` over plain HTTP: the status and the body.
async fn healthz(addr: SocketAddr) -> (u16, String) {
    {
        let (s, b) = support::http_get(addr, "/healthz").await;
        (s, b.trim().to_owned())
    }
}

// ---- wire helpers --------------------------------------------------------------------------

/// The Debug text of a relay frame (`Challenge { .. }`, `Refused(..)`, ...), or why it failed.
fn frame_debug(bytes: &[u8]) -> String {
    match RelayFrame::decode(bytes) {
        Ok(frame) => format!("{frame:?}"),
        Err(error) => format!("Undecodable({error:?})"),
    }
}

/// The variant name at the start of a Debug text.
fn variant(debug: &str) -> &str {
    debug
        .split(|c: char| !c.is_alphanumeric())
        .next()
        .unwrap_or("")
}

/// What a raw client saw: a relay frame or the close.
#[derive(Debug, Clone)]
enum Seen {
    Frame(String),
    Closed,
}

/// Reads what the server sends for `window`; ends at a close.
async fn read_for(ws: &mut Ws, window: Duration) -> Vec<Seen> {
    let start = Instant::now();
    let mut out = Vec::new();
    loop {
        let left = window.saturating_sub(start.elapsed());
        if left.is_zero() {
            break;
        }
        match tokio::time::timeout(left, ws.next()).await {
            Err(_) => break,
            Ok(Some(Ok(Message::Binary(bytes)))) => out.push(Seen::Frame(frame_debug(&bytes))),
            Ok(Some(Ok(Message::Close(_)) | Err(_)) | None) => {
                out.push(Seen::Closed);
                break;
            }
            Ok(Some(Ok(_))) => {}
        }
    }
    out
}

/// Opens a WebSocket from the local source address `src` to the server at `target`.
async fn connect_from(
    src: &str,
    target: SocketAddr,
    extra: Option<(&str, &str)>,
) -> Result<Ws, String> {
    let socket = TcpSocket::new_v4().map_err(|e| e.to_string())?;
    socket
        .bind(SocketAddr::new(src.parse::<IpAddr>().unwrap(), 0))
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

/// A keyring log that makes a `RoomProbe` of `keys` (the probe needs one to start).
fn keyring_log(keys: &IdentityKeys) -> Vec<u8> {
    let now = curvyo_sync_core::Millis(1_000);
    let mut session = ClientSession::new(
        SessionConfig {
            room: RoomId([0; 16]),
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
    session.received(&RelayFrame::Challenge { nonce: [5; 32] }.encode(), now);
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

/// What a raw client saw while it answered the challenge with `RoomProbe` frames. With `forge`,
/// the last byte of every proof is flipped, so the signature cannot verify. Returns the frames
/// seen, the time to the close (if one came) and the probe's verdict.
async fn probe_session(
    src: &str,
    target: SocketAddr,
    room: RoomId,
    keys: IdentityKeys,
    log: Option<Vec<u8>>,
    forge: bool,
    window: Duration,
) -> Result<(Vec<Seen>, Option<Duration>, Option<ProbeVerdict>), String> {
    let log = log.unwrap_or_else(|| keyring_log(&keys));
    let mut probe = RoomProbe::new(room, keys, &log).unwrap();
    let mut ws = connect_from(src, target, None).await?;
    let started = Instant::now();
    // A protocol 3 client: the probe speaks protocol 5 since c2 stage 3, so its `Hello` is said
    // in 3 here, as these tests were written for.
    let first = match ClientFrame::decode(&probe.first_frame()) {
        Ok(ClientFrame::Hello {
            room,
            since_seq,
            identity,
            ..
        }) => ClientFrame::Hello {
            protocol: 3,
            room,
            since_seq,
            identity,
        }
        .encode(),
        _ => probe.first_frame(),
    };
    ws.send(Message::Binary(first.into()))
        .await
        .map_err(|e| e.to_string())?;
    let mut seen = Vec::new();
    let mut closed_at = None;
    while started.elapsed() < window {
        let left = window.saturating_sub(started.elapsed());
        match tokio::time::timeout(left, ws.next()).await {
            Err(_) => break,
            Ok(Some(Ok(Message::Binary(bytes)))) => {
                seen.push(Seen::Frame(frame_debug(&bytes)));
                for mut frame in probe.receive(&bytes) {
                    if forge
                        && ClientFrame::decode(&frame)
                            .is_ok_and(|f| matches!(f, ClientFrame::Proof { .. }))
                    {
                        let last = frame.len() - 1;
                        frame[last] ^= 0xff;
                    }
                    if ws.send(Message::Binary(frame.into())).await.is_err() {
                        break;
                    }
                }
            }
            Ok(Some(Ok(Message::Close(_)) | Err(_)) | None) => {
                seen.push(Seen::Closed);
                closed_at = Some(started.elapsed());
                break;
            }
            Ok(Some(Ok(_))) => {}
        }
    }
    Ok((seen, closed_at, probe.verdict()))
}

/// A device's own identity keys by number (the support helper's identities).
fn keys(n: u8) -> IdentityKeys {
    identity(n)
}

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

/// A device that records what the relay sends and never interprets it (no replica, so random
/// asset bytes cannot trip the support replica's import).
struct Plain {
    session: ClientSession,
    url: String,
    socket: Option<WebSocketStream<MaybeTlsStream<TcpStream>>>,
    events: Vec<SessionEvent>,
}

impl Plain {
    fn new(n: u8, url: &str, room: RoomId, start: SessionStart) -> Self {
        let config = SessionConfig {
            room,
            identity: identity(n),
            peer_id: u64::from(n),
            nonce_seed: [n.wrapping_mul(7).wrapping_add(1); 32],
            entropy_seed: [n.wrapping_mul(11).wrapping_add(2); 32],
            since_seq: 0,
            start,
        };
        Self {
            session: ClientSession::new(config, now()).unwrap(),
            url: url.to_owned(),
            socket: None,
            events: Vec::new(),
        }
    }

    fn online(&self) -> bool {
        self.session.is_online()
    }

    async fn step(&mut self) {
        self.carry().await;
        let mut lost = false;
        if let Some(socket) = self.socket.as_mut() {
            loop {
                match tokio::time::timeout(Duration::from_millis(2), socket.next()).await {
                    Err(_) => break,
                    Ok(Some(Ok(Message::Binary(bytes)))) => self.session.received(&bytes, now()),
                    Ok(Some(Ok(Message::Close(_)) | Err(_)) | None) => {
                        lost = true;
                        break;
                    }
                    Ok(Some(Ok(_))) => {}
                }
            }
        }
        if lost {
            self.socket = None;
            self.session.disconnected(now());
        }
        self.session.tick(now());
        self.carry().await;
    }

    async fn carry(&mut self) {
        loop {
            let outputs = self.session.drain();
            if outputs.is_empty() {
                return;
            }
            for output in outputs {
                match output {
                    ClientOutput::Connect => {
                        match tokio_tungstenite::connect_async_with_config(
                            self.url.as_str(),
                            Some(
                                WebSocketConfig::default()
                                    .max_message_size(None)
                                    .max_frame_size(None),
                            ),
                            false,
                        )
                        .await
                        {
                            Ok((socket, _)) => {
                                self.socket = Some(socket);
                                self.session.connected(now());
                            }
                            Err(_) => self.session.disconnected(now()),
                        }
                    }
                    ClientOutput::Send(bytes) => {
                        let failed = match self.socket.as_mut() {
                            Some(socket) => {
                                socket.send(Message::Binary(bytes.into())).await.is_err()
                            }
                            None => false,
                        };
                        if failed {
                            self.socket = None;
                            self.session.disconnected(now());
                        }
                    }
                    ClientOutput::Close => {
                        if let Some(mut socket) = self.socket.take() {
                            let _ = socket.close(None).await;
                        }
                    }
                    ClientOutput::Event(event) => self.events.push(event),
                }
            }
        }
    }
}

/// Steps `client` until `done` holds or `limit` passes.
async fn settle(client: &mut Plain, limit: Duration, done: impl Fn(&Plain) -> bool) -> bool {
    let start = Instant::now();
    while start.elapsed() < limit {
        if done(client) {
            return true;
        }
        client.step().await;
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    done(client)
}

/// Steps `member` and `joiner` until the joiner satisfies `done`: the member answers the joiner's waiting frames.
async fn settle_both(
    member: &mut Plain,
    joiner: &mut Plain,
    limit: Duration,
    done: impl Fn(&Plain) -> bool,
) -> bool {
    let start = Instant::now();
    while start.elapsed() < limit {
        if done(joiner) {
            return true;
        }
        member.step().await;
        joiner.step().await;
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    done(joiner)
}

// ---- criterion 6 and 112: the slice 1 flow works over loopback, with no provider ------------

/// Criterion 6 (`0096` criteria 1 to 32 hold over `ws://127.0.0.1`) and criterion 112 (no
/// provider and no admin named: everything works as today, nothing is shown as an error).
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c6_c112_pair_and_sync_over_loopback_on_the_real_binary_without_provider() {
    let data = tempfile::tempdir().unwrap();
    let mut cloud = Cloud::start(data.path());
    let url = cloud.url();
    let room = RoomId([0x61; 16]);
    let mut a = Device::share(1, &url, room, sample_doc());
    assert!(
        run_until(&mut [&mut a], Duration::from_secs(10), |d| d[0].is_online())
            .await
            .is_some(),
        "criterion 6: A is admitted"
    );
    let secret: InviteSecret = a.session.invite(now().unix_seconds() + 3_600).unwrap();
    let mut b = Device::join(2, &url, secret);
    assert!(
        run_until(&mut [&mut a, &mut b], Duration::from_secs(10), converged)
            .await
            .is_some(),
        "criterion 6: B pairs and converges with A"
    );
    a.edit(|doc| {
        let _ = doc.create_rect(rect());
    });
    assert!(
        run_until(&mut [&mut a, &mut b], Duration::from_secs(10), converged)
            .await
            .is_some(),
        "criterion 6: A's edit reaches B"
    );
    b.edit(|doc| {
        let _ = doc.create_rect(rect());
    });
    assert!(
        run_until(&mut [&mut a, &mut b], Duration::from_secs(10), converged)
            .await
            .is_some(),
        "criterion 6: B's edit reaches A"
    );
    assert_eq!(healthz(cloud.addr).await, (200, "ok".to_owned()));
    let (out, err) = cloud.proc.finish();
    for stream in [&out, &err] {
        let lower = stream.to_lowercase();
        assert!(
            !lower.contains("error"),
            "criterion 112: an error line: {stream}"
        );
        assert!(!lower.contains("panic"), "criterion 112: a panic: {stream}");
        assert!(
            !lower.contains("provider"),
            "criterion 112: a provider is asked for: {stream}"
        );
    }
}

// ---- criterion 8: a stranger gets nothing and is cut off within 10 s -----------------------

/// Criterion 8 (nightly: it waits for the 10 s admission limit). A stranger who answers the
/// challenge without being a member, or sends garbage, receives no room data, sees the same
/// answers for an existing and a missing room, and is closed within 10 s; `/healthz` says only ok.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c8_stranger_gets_no_room_data_no_difference_and_is_closed_within_10_s() {
    let data = tempfile::tempdir().unwrap();
    let cloud = Cloud::start(data.path());
    let url = cloud.url();
    let existing = RoomId([0x81; 16]);
    let missing = RoomId([0x82; 16]);
    let mut a = Device::share(1, &url, existing, sample_doc());
    assert!(
        run_until(&mut [&mut a], Duration::from_secs(10), |d| d[0].is_online())
            .await
            .is_some()
    );
    let (seen_existing, closed_existing, _) = probe_session(
        "127.0.0.1",
        cloud.addr,
        existing,
        keys(9),
        None,
        false,
        Duration::from_secs(12),
    )
    .await
    .unwrap();
    let (seen_missing, closed_missing, _) = probe_session(
        "127.0.0.1",
        cloud.addr,
        missing,
        keys(9),
        None,
        false,
        Duration::from_secs(12),
    )
    .await
    .unwrap();
    let answers = |seen: &[Seen]| -> Vec<String> {
        seen.iter()
            .map(|s| match s {
                Seen::Frame(d) => variant(d).to_owned(),
                Seen::Closed => "Closed".to_owned(),
            })
            .collect()
    };
    for (label, seen) in [("existing", &seen_existing), ("missing", &seen_missing)] {
        for s in seen {
            if let Seen::Frame(d) = s {
                assert!(
                    matches!(variant(d), "Challenge" | "Refused"),
                    "criterion 8: a stranger on the {label} room received {d}"
                );
            }
        }
    }
    assert_eq!(
        answers(&seen_existing),
        answers(&seen_missing),
        "criterion 8: the answers differ between an existing and a missing room: {seen_existing:?} / {seen_missing:?}"
    );
    for (label, closed) in [("existing", closed_existing), ("missing", closed_missing)] {
        let closed =
            closed.unwrap_or_else(|| panic!("criterion 8: the {label} stranger was not closed"));
        assert!(
            closed <= Duration::from_secs(10),
            "criterion 8: closed after {closed:?}"
        );
    }
    // Garbage instead of the challenge answer.
    let mut garbage = connect_from("127.0.0.1", cloud.addr, None).await.unwrap();
    garbage
        .send(Message::Binary(vec![0xff; 256].into()))
        .await
        .unwrap();
    let seen = read_for(&mut garbage, Duration::from_secs(12)).await;
    assert!(
        seen.iter().any(|s| matches!(s, Seen::Closed)),
        "criterion 8: garbage was not closed within 12 s: {seen:?}"
    );
    for s in &seen {
        if let Seen::Frame(d) = s {
            assert!(
                !matches!(variant(d), "Welcome" | "Catchup" | "Keyring"),
                "criterion 8: {d}"
            );
        }
    }
    assert_eq!(healthz(cloud.addr).await, (200, "ok".to_owned()));
}

// ---- criterion 9: connection and admission limits per source address -----------------------

/// Criterion 9: 200 idle unauthenticated connections from `127.0.0.2` hold 16 and refuse the rest
/// with a named reason; a device of another address joins within 2 s during the flood and the
/// change reaches the other device within 5 s. Also prints the server's CPU time (no budget is
/// written in the criterion; the plan asks for CPU time, never wall time; run with --no-capture).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn c9_200_idle_sockets_hold_16_refuse_the_rest_and_another_address_is_unaffected() {
    let data = tempfile::tempdir().unwrap();
    let cloud = Cloud::start(data.path());
    let url = cloud.url();
    let room = RoomId([0x91; 16]);
    let mut a = Device::share(1, &url, room, sample_doc());
    assert!(
        run_until(&mut [&mut a], Duration::from_secs(10), |d| d[0].is_online())
            .await
            .is_some()
    );
    let cpu_before = cloud.proc.cpu_ms();
    let mut sockets = Vec::new();
    let mut connect_refused = 0;
    for _ in 0..200 {
        match flood_socket("127.0.0.2", cloud.addr, None).await {
            Ok(ws) => sockets.push(ws),
            Err(_) => connect_refused += 1,
        }
    }
    let observed: Vec<(Ws, Vec<Seen>)> = join_all(sockets.into_iter().map(|mut ws| async move {
        let seen = read_for(&mut ws, Duration::from_millis(1500)).await;
        (ws, seen)
    }))
    .await;
    let mut held = 0;
    let mut refused = connect_refused;
    for (_, seen) in &observed {
        let only_challenge = !seen.is_empty()
            && seen
                .iter()
                .all(|s| matches!(s, Seen::Frame(d) if variant(d) == "Challenge"));
        if only_challenge {
            held += 1;
        } else {
            refused += 1;
            let named = seen
                .iter()
                .any(|s| matches!(s, Seen::Frame(d) if d.contains("Rate")));
            assert!(
                named,
                "criterion 9: a refused connection has no named reason: {seen:?}"
            );
        }
    }
    assert_eq!(held, 16, "criterion 9: held connections of one address");
    assert_eq!(
        refused, 184,
        "criterion 9: refused connections of one address"
    );

    // A device of another address joins during the flood.
    let mut c = Device::join(
        3,
        &url,
        a.session.invite(now().unix_seconds() + 3_600).unwrap(),
    );
    assert!(
        run_until(&mut [&mut a, &mut c], Duration::from_secs(2), |d| d[1]
            .is_online())
        .await
        .is_some(),
        "criterion 9: a device of another address is not admitted within 2 s during the flood"
    );
    assert!(
        run_until(&mut [&mut a, &mut c], Duration::from_secs(5), converged)
            .await
            .is_some(),
        "criterion 9: the joined device does not converge within 5 s"
    );
    a.edit(|doc| {
        let _ = doc.create_rect(rect());
    });
    assert!(
        run_until(&mut [&mut a, &mut c], Duration::from_secs(5), converged)
            .await
            .is_some(),
        "criterion 9: the change does not reach the other device within 5 s"
    );
    eprintln!(
        "criterion 9 CPU: server process {} ms during the 200 sockets (before the flood {} ms)",
        cloud.proc.cpu_ms() - cpu_before,
        cpu_before
    );
    drop(observed);
}

/// Criterion 9, second half: 30 failed proofs from one address refuse that address for 60 s with a
/// named reason, a device of another address is unaffected.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c9_thirty_bad_proofs_refuse_the_address_and_not_the_others() {
    let data = tempfile::tempdir().unwrap();
    let cloud = Cloud::start(data.path());
    let url = cloud.url();
    let room = RoomId([0x92; 16]);
    let mut a = Device::share(1, &url, room, sample_doc());
    assert!(
        run_until(&mut [&mut a], Duration::from_secs(10), |d| d[0].is_online())
            .await
            .is_some()
    );
    for attempt in 0..40 {
        let result = probe_session(
            "127.0.0.2",
            cloud.addr,
            room,
            keys(1),
            None,
            true,
            Duration::from_secs(3),
        )
        .await;
        if let Ok((_, _, verdict)) = result {
            assert_ne!(
                format!("{verdict:?}"),
                "Some(Held)",
                "attempt {attempt}: a forged proof was held"
            );
        }
    }
    let (seen, _, verdict) = probe_session(
        "127.0.0.2",
        cloud.addr,
        room,
        keys(1),
        None,
        false,
        Duration::from_secs(3),
    )
    .await
    .unwrap();
    assert_ne!(
        format!("{verdict:?}"),
        "Some(Held)",
        "criterion 9: a valid proof from a refused address was held: {seen:?}"
    );
    assert!(
        seen.iter().any(|s| matches!(s, Seen::Closed)
            || matches!(s, Seen::Frame(d) if d.contains("Rate") || d.contains("Refused"))),
        "criterion 9: the refused address got no named reason: {seen:?}"
    );
    let mut d = Device::join(
        4,
        &url,
        a.session.invite(now().unix_seconds() + 3_600).unwrap(),
    );
    assert!(
        run_until(&mut [&mut a, &mut d], Duration::from_secs(5), converged)
            .await
            .is_some(),
        "criterion 9: a device of another address is affected by the refusals"
    );
}

// ---- criterion 10: size and rate limits ----------------------------------------------------

/// Criterion 10, rate: a burst of 1,500 records from one device is refused in part with the
/// reason `Rate`; the other device of the room stays online and nothing else changes.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c10_record_rate_is_refused_with_rate_and_other_devices_stay_online() {
    let data = tempfile::tempdir().unwrap();
    // A small burst and a slow refill make the refusal certain, whatever the load of the machine.
    let cloud = Cloud::start_with_env(
        data.path(),
        &[
            ("CURVYO_SYNC_LIMITS_RECORD_BURST", "10"),
            ("CURVYO_SYNC_LIMITS_RECORDS_PER_SECOND", "1"),
        ],
    );
    let url = cloud.url();
    let room = RoomId([0xa1; 16]);
    let mut a = Device::share(1, &url, room, sample_doc());
    assert!(
        run_until(&mut [&mut a], Duration::from_secs(10), |d| d[0].is_online())
            .await
            .is_some()
    );
    let mut b = Device::join(
        2,
        &url,
        a.session.invite(now().unix_seconds() + 3_600).unwrap(),
    );
    assert!(
        run_until(&mut [&mut a, &mut b], Duration::from_secs(10), converged)
            .await
            .is_some()
    );
    for _ in 0..1_500 {
        a.edit(|doc| {
            let _ = doc.create_rect(rect());
        });
    }
    let _ = run_until(&mut [&mut a, &mut b], Duration::from_secs(4), |_| false).await;
    assert!(
        a.events.iter().any(|e| format!("{e:?}").contains("Rate")),
        "criterion 10: no record was refused with the reason Rate"
    );
    assert!(
        b.is_online(),
        "criterion 10: the other device of the room lost its connection"
    );
    assert_eq!(healthz(cloud.addr).await, (200, "ok".to_owned()));
}

/// Criterion 10, size: a binary message of 65 MiB from an unauthenticated stranger is refused
/// (the connection is closed), nothing is written to the data directory and the room is unaffected.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c10_message_over_64_mib_is_refused_and_writes_nothing() {
    let data = tempfile::tempdir().unwrap();
    let cloud = Cloud::start(data.path());
    let url = cloud.url();
    let room = RoomId([0xa2; 16]);
    let mut a = Device::share(1, &url, room, sample_doc());
    assert!(
        run_until(&mut [&mut a], Duration::from_secs(10), |d| d[0].is_online())
            .await
            .is_some()
    );
    // The room's first records are still being written when the device reports online: wait
    // until the data directory stands still, so only the stranger's message can change it.
    let mut before = tree(data.path());
    for _ in 0..40 {
        let _ = run_until(&mut [&mut a], Duration::from_millis(250), |_| false).await;
        let now = tree(data.path());
        if now == before {
            break;
        }
        before = now;
    }
    let mut big = connect_from("127.0.0.3", cloud.addr, None).await.unwrap();
    let _ = big.send(Message::Binary(vec![0u8; 65 << 20].into())).await;
    let seen = read_for(&mut big, Duration::from_secs(10)).await;
    assert!(
        seen.iter().any(|s| matches!(s, Seen::Closed)) || big.next().await.is_none(),
        "criterion 10: the 65 MiB message was not refused: {seen:?}"
    );
    assert_eq!(
        tree(data.path()),
        before,
        "criterion 10: the data directory changed"
    );
    assert!(
        a.is_online(),
        "criterion 10: the room's device lost its connection"
    );
    assert_eq!(healthz(cloud.addr).await, (200, "ok".to_owned()));
}

// ---- gap probes from the implementer's report ---------------------------------------------

/// Gap: a 20 MiB record served over sockets, byte-equal to a device that joins after it was
/// stored (the plan asks for a 20 MB snapshot over a socket; this is the record path).
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn gap_20_mib_record_is_served_over_a_socket_byte_equal() {
    let data = tempfile::tempdir().unwrap();
    let cloud = Cloud::start(data.path());
    let url = cloud.url();
    let room = RoomId([0xb1; 16]);
    let mut a = Plain::new(1, &url, room, SessionStart::Share);
    assert!(settle(&mut a, Duration::from_secs(10), Plain::online).await);
    let payload: Vec<u8> = (0..(20usize << 20))
        .map(|i| u8::try_from(i.wrapping_mul(31) % 251).unwrap())
        .collect();
    a.session.push(RecordKind::Asset, payload.clone()).unwrap();
    assert!(settle(&mut a, Duration::from_secs(10), |c| c.session.is_online()).await);
    let secret = a.session.invite(now().unix_seconds() + 3_600).unwrap();
    let mut b = Plain::new(2, &url, room, SessionStart::Join(secret));
    let arrived = settle_both(&mut a, &mut b, Duration::from_secs(60), |c| {
        c.events.iter().any(|e| {
            matches!(e, SessionEvent::Remote { kind: RecordKind::Asset, bytes, .. } if bytes.as_slice() == payload.as_slice())
        })
    })
    .await;
    assert!(
        arrived,
        "gap: the 20 MiB record did not reach a joining device byte-equal"
    );
}

/// Gap: a device that stops reading (the reader that never drains) does not hold the server: a
/// second device keeps syncing, `/healthz` answers and the writer stays online.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn gap_a_reader_that_never_drains_does_not_stall_the_room() {
    let data = tempfile::tempdir().unwrap();
    let cloud = Cloud::start(data.path());
    let url = cloud.url();
    let room = RoomId([0xc1; 16]);
    let mut a = Device::share(1, &url, room, sample_doc());
    assert!(
        run_until(&mut [&mut a], Duration::from_secs(10), |d| d[0].is_online())
            .await
            .is_some()
    );
    let mut stuck = Device::join(
        2,
        &url,
        a.session.invite(now().unix_seconds() + 3_600).unwrap(),
    );
    assert!(
        run_until(&mut [&mut a, &mut stuck], Duration::from_secs(10), |d| d[1]
            .is_online())
        .await
        .is_some()
    );
    // `stuck` is never stepped again: its socket is not read.
    for _ in 0..40 {
        a.session
            .push(RecordKind::Asset, vec![7u8; 1 << 20])
            .unwrap();
        let _ = run_until(&mut [&mut a], Duration::from_millis(100), |_| false).await;
    }
    let _ = run_until(&mut [&mut a], Duration::from_secs(3), |_| false).await;
    assert!(
        a.is_online(),
        "gap: the writer lost its connection while another reader is stuck"
    );
    assert_eq!(healthz(cloud.addr).await, (200, "ok".to_owned()));
}

/// Gap: the old-protocol client, the room probe (which always speaks protocol 3), gets the held
/// verdict from the protocol 4 relay and never receives a `Nack` frame.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn gap_protocol_3_probe_is_held_and_never_sees_a_nack() {
    let data = tempfile::tempdir().unwrap();
    let cloud = Cloud::start(data.path());
    let url = cloud.url();
    let room = RoomId([0xd1; 16]);
    let mut a = Device::share(1, &url, room, sample_doc());
    assert!(
        run_until(&mut [&mut a], Duration::from_secs(10), |d| d[0].is_online())
            .await
            .is_some()
    );
    let (seen, _, verdict) = probe_session(
        "127.0.0.1",
        cloud.addr,
        room,
        keys(1),
        Some(encode_log(&a.session.keyring_entries()).unwrap()),
        false,
        Duration::from_secs(8),
    )
    .await
    .unwrap();
    assert_eq!(
        format!("{verdict:?}"),
        "Some(SameCloud)",
        "the probe of a member: {seen:?}"
    );
    for s in &seen {
        if let Seen::Frame(d) = s {
            assert_ne!(
                variant(d),
                "Nack",
                "an old-protocol client received a Nack: {d}"
            );
        }
    }
}

// ---- criterion 15 and 16 -------------------------------------------------------------------

/// Criterion 15, server side: a marker in an asset and in the document is found nowhere: not in the
/// data directory, not in the logs, not in the bytes a tee captures between the device and the port.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c15_marker_is_in_no_data_directory_log_or_wire_byte() {
    let marker = b"SECRET-NAME-7731";
    let data = tempfile::tempdir().unwrap();
    let mut cloud = Cloud::start(data.path());
    // The tee: the device talks to it, it forwards to the server and records everything.
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let tee_addr = listener.local_addr().unwrap();
    let wire = Buf::default();
    let wire_sink = wire.clone();
    let target = cloud.addr;
    tokio::spawn(async move {
        while let Ok((mut client, _)) = listener.accept().await {
            let sink = wire_sink.clone();
            tokio::spawn(async move {
                let Ok(mut server) = TcpStream::connect(target).await else {
                    return;
                };
                let (mut cr, mut cw) = client.split();
                let (mut sr, mut sw) = server.split();
                let up = async {
                    let mut buf = [0u8; 8192];
                    while let Ok(n) = tokio::io::AsyncReadExt::read(&mut cr, &mut buf).await {
                        if n == 0 {
                            break;
                        }
                        sink.lock().unwrap().extend_from_slice(&buf[..n]);
                        if tokio::io::AsyncWriteExt::write_all(&mut sw, &buf[..n])
                            .await
                            .is_err()
                        {
                            break;
                        }
                    }
                };
                let down = async {
                    let mut buf = [0u8; 8192];
                    while let Ok(n) = tokio::io::AsyncReadExt::read(&mut sr, &mut buf).await {
                        if n == 0 {
                            break;
                        }
                        sink.lock().unwrap().extend_from_slice(&buf[..n]);
                        if tokio::io::AsyncWriteExt::write_all(&mut cw, &buf[..n])
                            .await
                            .is_err()
                        {
                            break;
                        }
                    }
                };
                tokio::join!(up, down);
            });
        }
    });
    let url = format!("ws://{tee_addr}/");
    let room = RoomId([0xe1; 16]);
    let mut a = Device::share(1, &url, room, sample_doc());
    assert!(
        run_until(&mut [&mut a], Duration::from_secs(10), |d| d[0].is_online())
            .await
            .is_some()
    );
    let mut payload = b"prefix ".to_vec();
    payload.extend_from_slice(marker);
    a.session.push(RecordKind::Asset, payload).unwrap();
    a.edit(|doc| {
        let _ = doc.create_rect(rect());
    });
    let _ = run_until(&mut [&mut a], Duration::from_secs(4), |_| false).await;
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
    assert!(
        !contains(out.as_bytes(), marker),
        "criterion 15: the marker is in stdout"
    );
    assert!(
        !contains(err.as_bytes(), marker),
        "criterion 15: the marker is in stderr"
    );
    assert!(
        !contains(&wire.lock().unwrap(), marker),
        "criterion 15: the marker is in the cleartext WebSocket bytes at the port"
    );
}

/// Criterion 16: a writer whose data directory is read-only is told that the server cannot store;
/// the server stays up, serves `/healthz` and serves reads to a device that joins afterwards.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c16_read_only_store_refuses_the_writer_and_serves_reads() {
    use std::os::unix::fs::PermissionsExt;
    fn set_mode(dir: &Path, dir_mode: u32, file_mode: u32) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                set_mode(&path, dir_mode, file_mode);
                std::fs::set_permissions(&path, std::fs::Permissions::from_mode(dir_mode)).unwrap();
            } else {
                std::fs::set_permissions(&path, std::fs::Permissions::from_mode(file_mode))
                    .unwrap();
            }
        }
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(dir_mode)).unwrap();
    }
    let data = tempfile::tempdir().unwrap();
    let cloud = Cloud::start(data.path());
    let url = cloud.url();
    let room = RoomId([0xf1; 16]);
    let mut a = Device::share(1, &url, room, sample_doc());
    assert!(
        run_until(&mut [&mut a], Duration::from_secs(10), |d| d[0].is_online())
            .await
            .is_some()
    );
    let secret = a.session.invite(now().unix_seconds() + 3_600).unwrap();
    // Device 2 is paired before the disk goes read-only; it later reconnects as a member.
    let mut b = Device::join(2, &url, secret);
    assert!(
        run_until(&mut [&mut a, &mut b], Duration::from_secs(10), converged)
            .await
            .is_some()
    );
    let keyring = b.session.keyring_entries();
    let epoch_keys = b.session.epoch_keys();
    set_mode(data.path(), 0o555, 0o444);
    if std::fs::write(data.path().join("probe-write"), b"x").is_ok() {
        // Running as root: a read-only mode does not stop the writes, so the test proves nothing.
        std::fs::remove_file(data.path().join("probe-write")).ok();
        set_mode(data.path(), 0o755, 0o644);
        eprintln!("criterion 16 not run: the process can write read-only directories (root?)");
        return;
    }
    a.edit(|doc| {
        let _ = doc.create_rect(rect());
    });
    let _ = run_until(&mut [&mut a], Duration::from_secs(6), |_| false).await;
    let told = a
        .events
        .iter()
        .any(|e| format!("{e:?}").contains("NotStored"));
    assert!(
        told,
        "criterion 16: the writer was not told that the server cannot store"
    );
    // Plan A9: `/healthz` answers ok or 503 ("not ready"); the server must stay up either way.
    let (status, body) = healthz(cloud.addr).await;
    assert!(
        (status == 200 && body == "ok") || (status == 503 && body == "not ready"),
        "criterion 16: the server is not up: {status} {body}"
    );
    let mut reader = Device::start(
        2,
        &url,
        room,
        SessionStart::Member {
            keyring,
            epoch_keys,
        },
    );
    let served = run_until(&mut [&mut reader], Duration::from_secs(10), |d| {
        d[0].is_online()
    })
    .await
    .is_some();
    assert!(
        served,
        "criterion 16: a read-only server does not admit a reader"
    );
    set_mode(data.path(), 0o755, 0o644);
}

// ---- criterion 109: forwarded headers -------------------------------------------------------

/// Starts a server whose config file names `trusted` as the proxy addresses.
fn start_with_trusted(data: &Path, trusted: &[&str]) -> Cloud {
    let config_dir = tempfile::tempdir().unwrap();
    let config = config_dir.path().join("sync.toml");
    let list: Vec<String> = trusted.iter().map(|t| format!("\"{t}\"")).collect();
    let port = free_port();
    std::fs::write(
        &config,
        format!(
            "listen = \"127.0.0.1:{port}\"\ntrusted_proxies = [{}]\n",
            list.join(", ")
        ),
    )
    .unwrap();
    let mut proc = Proc::spawn(
        &[
            "--config".to_owned(),
            config.to_str().unwrap().to_owned(),
            "--data".to_owned(),
            data.to_str().unwrap().to_owned(),
        ],
        &[],
    );
    let listen = format!("127.0.0.1:{port}");
    assert_eq!(
        proc.listen_addr().as_deref(),
        Some(listen.as_str()),
        "the config file starts the server"
    );
    Cloud {
        proc,
        addr: listen.parse().unwrap(),
    }
}

/// Opens `count` unauthenticated sockets from `src`, each with `xff`, and returns how many were
/// held after 1.5 s (no close and no refusal) and kept open.
async fn hold_count(
    cloud: &Cloud,
    src: &str,
    count: usize,
    xff: impl Fn(usize) -> String,
) -> usize {
    let mut sockets = Vec::new();
    for i in 0..count {
        let value = xff(i);
        if let Ok(ws) = flood_socket(src, cloud.addr, Some(("X-Forwarded-For", &value))).await {
            sockets.push(ws);
        }
    }
    let seen: Vec<(Ws, Vec<Seen>)> = join_all(sockets.into_iter().map(|mut ws| async move {
        let s = read_for(&mut ws, Duration::from_millis(1500)).await;
        (ws, s)
    }))
    .await;
    let held = seen
        .iter()
        .filter(|(_, s)| {
            s.iter()
                .all(|x| matches!(x, Seen::Frame(d) if variant(d) == "Challenge"))
                && !s.is_empty()
        })
        .count();
    drop(seen);
    held
}

/// Criterion 109: with no trusted proxy, a forged `X-Forwarded-For` is ignored and the real source
/// address is the one limited (20 sockets from one address with 20 different forged addresses hold 16).
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c109_forged_header_from_an_unlisted_peer_is_ignored() {
    let data = tempfile::tempdir().unwrap();
    let cloud = start_with_trusted(data.path(), &[]);
    let held = hold_count(&cloud, "127.0.0.2", 20, |i| format!("198.51.100.{i}")).await;
    assert_eq!(
        held, 16,
        "criterion 109: forged addresses were trusted (held {held})"
    );
}

/// Criterion 109: a listed proxy's header is used; the right-most entry that is not itself a proxy
/// is the client (`203.0.113.1, 127.0.0.3` from the proxy `127.0.0.3` is the client `203.0.113.1`),
/// so 20 sockets for that client hold 16 and a different client from the same proxy is unaffected.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c109_listed_proxy_chain_counts_the_right_most_untrusted_entry() {
    let data = tempfile::tempdir().unwrap();
    let cloud = start_with_trusted(data.path(), &["127.0.0.3/32"]);
    let held = hold_count(&cloud, "127.0.0.3", 20, |_| {
        "203.0.113.1, 127.0.0.3".to_owned()
    })
    .await;
    assert_eq!(
        held, 16,
        "criterion 109: the proxy chain was not walked (held {held})"
    );
    let other = hold_count(&cloud, "127.0.0.3", 4, |_| "203.0.113.2".to_owned()).await;
    assert_eq!(
        other, 4,
        "criterion 109: another client behind the same proxy is limited"
    );
}

/// Criterion 109 edge cases from a listed proxy: a malformed entry falls back to the peer address
/// (all 20 count together: 16 held), a forged header from the unlisted `127.0.0.2` next to it is
/// ignored, and an IPv4-mapped IPv6 entry is one address.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c109_malformed_and_mapped_entries_from_a_listed_proxy() {
    let data = tempfile::tempdir().unwrap();
    let cloud = start_with_trusted(data.path(), &["127.0.0.3/32"]);
    let malformed = hold_count(&cloud, "127.0.0.3", 20, |_| "not-an-address".to_owned()).await;
    assert_eq!(
        malformed, 16,
        "a malformed header must count the peer (held {malformed})"
    );
    let mapped = hold_count(&cloud, "127.0.0.3", 20, |_| "::ffff:203.0.113.7".to_owned()).await;
    assert_eq!(
        mapped, 16,
        "an IPv4-mapped entry must be one address (held {mapped})"
    );
    let forged = hold_count(&cloud, "127.0.0.2", 20, |_| "203.0.113.9".to_owned()).await;
    assert_eq!(
        forged, 16,
        "a forged header from an unlisted peer was trusted (held {forged})"
    );
}

/// Criterion 109 CIDR edges: `127.0.0.0/24` lists `127.0.0.3`, while `127.0.1.0/24` does not, so
/// the same forged header is trusted in the first case only.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c109_cidr_edges_decide_who_is_a_proxy() {
    let data = tempfile::tempdir().unwrap();
    let inside = start_with_trusted(data.path(), &["127.0.0.0/24"]);
    let held_inside = hold_count(&inside, "127.0.0.3", 20, |i| format!("198.51.100.{i}")).await;
    assert_eq!(
        held_inside, 20,
        "127.0.0.3 is inside 127.0.0.0/24 and must be a proxy"
    );
    drop(inside);
    let data2 = tempfile::tempdir().unwrap();
    let outside = start_with_trusted(data2.path(), &["127.0.1.0/24"]);
    let held_outside = hold_count(&outside, "127.0.0.3", 20, |i| format!("198.51.100.{i}")).await;
    assert_eq!(
        held_outside, 16,
        "127.0.0.3 is outside 127.0.1.0/24 and must not be a proxy"
    );
}

/// A stranger's socket that sends a `Hello` for an unused room, so the relay answers with its
/// challenge (held sockets) or refuses it (the rate limit). Used by the flood tests.
async fn flood_socket(
    src: &str,
    target: SocketAddr,
    extra: Option<(&str, &str)>,
) -> Result<Ws, String> {
    let mut ws = connect_from(src, target, extra).await?;
    let hello = protocol_4_hello(RoomId([0x10; 16]));
    ws.send(Message::Binary(hello.into()))
        .await
        .map_err(|e| e.to_string())?;
    Ok(ws)
}

/// The first frame of a protocol 4 session (what the app sends first).
fn protocol_4_hello(room: RoomId) -> Vec<u8> {
    let mut session = ClientSession::new(
        SessionConfig {
            room,
            identity: identity(9),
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
    session
        .drain()
        .into_iter()
        .find_map(|o| match o {
            ClientOutput::Send(bytes) => Some(bytes),
            _ => None,
        })
        .unwrap()
}

/// Control for the 20 MiB gap: the same path with a 1 KiB asset. If this passes and the 20 MiB one
/// does not, the size is the cause; if both fail, the asset record path itself does not reach a joiner.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn control_1_kib_asset_reaches_a_joiner() {
    let data = tempfile::tempdir().unwrap();
    let cloud = Cloud::start(data.path());
    let url = cloud.url();
    let room = RoomId([0xb2; 16]);
    let mut a = Plain::new(1, &url, room, SessionStart::Share);
    assert!(settle(&mut a, Duration::from_secs(10), Plain::online).await);
    let payload: Vec<u8> = (0..1024usize)
        .map(|i| u8::try_from(i.wrapping_mul(31) % 251).unwrap())
        .collect();
    a.session.push(RecordKind::Asset, payload.clone()).unwrap();
    let _ = settle(&mut a, Duration::from_secs(5), |_| false).await;
    let secret = a.session.invite(now().unix_seconds() + 3_600).unwrap();
    let mut b = Plain::new(2, &url, room, SessionStart::Join(secret));
    let arrived = settle_both(&mut a, &mut b, Duration::from_secs(20), |c| {
        c.events.iter().any(|e| {
            matches!(e, SessionEvent::Remote { kind: RecordKind::Asset, bytes, .. } if bytes.as_slice() == payload.as_slice())
        })
    })
    .await;
    assert!(
        arrived,
        "control: a 1 KiB asset did not reach a joining device"
    );
}

// ---- fix round, 2026-12-11 (ADR 17n3 decision 6, ADR 49wc decisions 2 and 3, ADR rz9m decision 1)

/// A client refused with the rate reason before admission is admitted later, once the connections
/// of its address that are held have closed (the reconnect of the app is a new connection).
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c9_refused_client_is_admitted_once_the_held_connections_close() {
    let data = tempfile::tempdir().unwrap();
    let cloud = Cloud::start(data.path());
    let room = RoomId([0x93; 16]);
    let mut a = Device::share(1, &cloud.url(), room, sample_doc());
    assert!(
        run_until(&mut [&mut a], Duration::from_secs(10), |d| d[0].is_online())
            .await
            .is_some()
    );
    let mut held = Vec::new();
    for _ in 0..16 {
        held.push(flood_socket("127.0.0.2", cloud.addr, None).await.unwrap());
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    let mut refused = flood_socket("127.0.0.2", cloud.addr, None).await.unwrap();
    let seen = read_for(&mut refused, Duration::from_millis(1500)).await;
    assert!(
        seen.iter()
            .any(|s| matches!(s, Seen::Frame(d) if d.contains("Rate"))),
        "the 17th connection of one address is not refused with the rate reason: {seen:?}"
    );
    drop(held);
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let (seen, _, verdict) = probe_session(
        "127.0.0.2",
        cloud.addr,
        room,
        keys(1),
        Some(encode_log(&a.session.keyring_entries()).unwrap()),
        false,
        Duration::from_secs(5),
    )
    .await
    .unwrap();
    assert_eq!(
        format!("{verdict:?}"),
        "Some(SameCloud)",
        "a refused client is not admitted once the slots are free: {seen:?}"
    );
}

/// A protocol 3 client refused at the limit is closed without any frame: it never receives a
/// protocol 4 frame (ADR 17n3 decision 6).
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c9_protocol_3_client_refused_at_the_limit_is_closed_without_a_frame() {
    let data = tempfile::tempdir().unwrap();
    let cloud = Cloud::start(data.path());
    let room = RoomId([0x94; 16]);
    let mut a = Device::share(1, &cloud.url(), room, sample_doc());
    assert!(
        run_until(&mut [&mut a], Duration::from_secs(10), |d| d[0].is_online())
            .await
            .is_some()
    );
    let mut held = Vec::new();
    for _ in 0..16 {
        held.push(flood_socket("127.0.0.2", cloud.addr, None).await.unwrap());
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    let (seen, closed, _) = probe_session(
        "127.0.0.2",
        cloud.addr,
        room,
        keys(9),
        None,
        false,
        Duration::from_secs(4),
    )
    .await
    .unwrap();
    assert!(
        !seen.iter().any(|s| matches!(s, Seen::Frame(_))),
        "a protocol 3 client refused at the limit got a frame: {seen:?}"
    );
    assert!(
        closed.is_some(),
        "a protocol 3 client refused at the limit was not closed: {seen:?}"
    );
    drop(held);
}

/// A silent backup write (a `BackupBegin`, ADR 0040 decision 13, and then nothing; a `BackupGet` is answered at once) counts against its address like any
/// unauthenticated connection and is closed within 10 s; the 17th connection of that address is
/// refused with the rate reason while it is held (ADR 49wc decision 3, criterion 9). Nightly: it waits 10 s.
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn c9_silent_backup_connection_counts_and_is_closed_within_10_s() {
    let data = tempfile::tempdir().unwrap();
    let cloud = Cloud::start(data.path());
    let room = RoomId([0x95; 16]);
    let mut a = Device::share(1, &cloud.url(), room, sample_doc());
    assert!(
        run_until(&mut [&mut a], Duration::from_secs(10), |d| d[0].is_online())
            .await
            .is_some()
    );
    let mut held = Vec::new();
    for _ in 0..15 {
        held.push(flood_socket("127.0.0.2", cloud.addr, None).await.unwrap());
    }
    let mut backup = connect_from("127.0.0.2", cloud.addr, None).await.unwrap();
    let started = Instant::now();
    backup
        .send(Message::Binary(
            BackupExchange::delete(&[0x5a; 32]).first_frame().into(),
        ))
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(500)).await;
    let mut seventeenth = flood_socket("127.0.0.2", cloud.addr, None).await.unwrap();
    let refused = read_for(&mut seventeenth, Duration::from_millis(1500)).await;
    // Both results are asserted at the end, so the closure time is reported even when the count fails.
    let counted = refused
        .iter()
        .any(|s| matches!(s, Seen::Frame(d) if d.contains("Rate")));
    let seen = read_for(&mut backup, Duration::from_secs(12)).await;
    let took = started.elapsed();
    assert!(
        seen.iter().any(|s| matches!(s, Seen::Closed)),
        "the silent backup connection was not closed: {seen:?}"
    );
    assert!(
        took <= Duration::from_secs(10),
        "the silent backup connection closed after {took:?}"
    );
    assert!(
        counted,
        "the backup connection did not count against its address: {refused:?}"
    );
    drop(held);
}
