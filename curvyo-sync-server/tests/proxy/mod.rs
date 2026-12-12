//! The proxy harness's client (`specs/yccg-cloud` W5, ADR 49wc decision 8): it reaches the cloud
//! through an entry point (a proxy, or the stand-in below), loads the web app, runs the relay
//! protocol over the socket with real sessions and checks which source address the server
//! counts. The TLS of a real proxy is in front of the entry point (CI bridges it with `socat`,
//! `.github/workflows/proxy-examples.yml`), so the client itself speaks plain HTTP.

#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::missing_panics_doc
)]

use std::net::{IpAddr, SocketAddr};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use curvyo_crypto_core::IdentityKeys;
use curvyo_sync_core::{
    ClientOutput, ClientSession, MAX_MESSAGE_LEN, Millis, RoomId, SessionConfig, SessionEvent,
    SessionStart,
};
use futures_util::{SinkExt, StreamExt};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpSocket, TcpStream};
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;

pub type Socket = WebSocketStream<TcpStream>;

/// The largest record a session pushes (`ClientSession::push` keeps 1,024 bytes for the
/// envelope and the frame): the harness's message just under `MAX_MESSAGE_LEN`.
pub const LARGEST_RECORD: usize = MAX_MESSAGE_LEN - 1025;

/// Where the client dials: an address, the source address to dial from, and the `Host` it names.
#[derive(Debug, Clone)]
pub struct Entry {
    pub connect: SocketAddr,
    pub bind: Option<IpAddr>,
    pub host: String,
}

impl Entry {
    /// A TCP connection from the entry's source address.
    pub async fn tcp(&self) -> std::io::Result<TcpStream> {
        let socket = if self.connect.is_ipv4() {
            TcpSocket::new_v4()?
        } else {
            TcpSocket::new_v6()?
        };
        if let Some(bind) = self.bind {
            socket.bind(SocketAddr::new(bind, 0))?;
        }
        socket.connect(self.connect).await
    }

    /// A WebSocket on `/` that takes messages up to the relay's limit.
    pub async fn socket(&self) -> Result<Socket, String> {
        let stream = self.tcp().await.map_err(|e| e.to_string())?;
        let request = format!("ws://{}/", self.host)
            .into_client_request()
            .map_err(|e| e.to_string())?;
        let config = WebSocketConfig::default()
            .max_message_size(Some(MAX_MESSAGE_LEN + 1))
            .max_frame_size(Some(MAX_MESSAGE_LEN + 1));
        tokio_tungstenite::client_async_with_config(request, stream, Some(config))
            .await
            .map(|(socket, _)| socket)
            .map_err(|e| e.to_string())
    }

    /// `GET path`: status, headers with lower-case names, body.
    pub async fn get(&self, path: &str) -> (u16, Vec<(String, String)>, Vec<u8>) {
        let mut stream = self.tcp().await.unwrap();
        let request = format!(
            "GET {path} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n\r\n",
            self.host
        );
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut raw = Vec::new();
        stream.read_to_end(&mut raw).await.unwrap();
        let split = raw.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        let head = String::from_utf8_lossy(&raw[..split]).into_owned();
        let mut lines = head.split("\r\n");
        let status = lines
            .next()
            .unwrap()
            .split(' ')
            .nth(1)
            .unwrap()
            .parse()
            .unwrap();
        let headers = lines
            .filter_map(|line| line.split_once(':'))
            .map(|(n, v)| (n.trim().to_ascii_lowercase(), v.trim().to_owned()))
            .collect();
        (status, headers, raw[split + 4..].to_vec())
    }
}

/// The entries of a real proxy from the environment, or `None` (the test then has nothing to
/// run): `CURVYO_PROXY_ENTRIES` two `address:port` reaching the proxy from two different source
/// addresses, `CURVYO_PROXY_HOST` the public host name.
pub fn real_entries() -> Option<[Entry; 2]> {
    let entries = std::env::var("CURVYO_PROXY_ENTRIES").ok()?;
    let host = std::env::var("CURVYO_PROXY_HOST").ok()?;
    let mut parsed = entries.split(',').map(|e| Entry {
        connect: e.trim().parse().unwrap(),
        bind: None,
        host: host.clone(),
    });
    Some([parsed.next()?, parsed.next()?])
}

pub fn now() -> Millis {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    Millis(u64::try_from(since.as_millis()).unwrap())
}

fn bytes(n: u8, salt: u8) -> [u8; 32] {
    std::array::from_fn(|i| {
        n.wrapping_mul(97)
            .wrapping_add(salt.wrapping_mul(13))
            .wrapping_add(u8::try_from(i).unwrap())
    })
}

/// One session over its own socket through an entry.
pub struct Client {
    pub session: ClientSession,
    pub events: Vec<SessionEvent>,
    /// How often the socket was lost.
    pub drops: usize,
    socket: Option<Socket>,
    entry: Entry,
}

impl Client {
    pub fn new(n: u8, entry: &Entry, room: RoomId, start: SessionStart) -> Self {
        let entropy: [u8; 64] =
            std::array::from_fn(|i| n.wrapping_mul(31).wrapping_add(u8::try_from(i).unwrap()));
        let config = SessionConfig {
            room,
            identity: IdentityKeys::from_entropy(&entropy),
            peer_id: u64::from(n),
            nonce_seed: bytes(n, 1),
            entropy_seed: bytes(n, 2),
            since_seq: 0,
            start,
        };
        Self {
            session: ClientSession::new(config, now()).unwrap(),
            events: Vec::new(),
            drops: 0,
            socket: None,
            entry: entry.clone(),
        }
    }

    pub fn online(&self) -> bool {
        self.session.is_online()
    }

    /// One turn: the session's requests, what arrived, the tick (and with it the `Ping`).
    pub async fn step(&mut self) {
        self.carry_out().await;
        while let Some(socket) = self.socket.as_mut() {
            match tokio::time::timeout(Duration::from_millis(2), socket.next()).await {
                Err(_) => break,
                Ok(Some(Ok(Message::Binary(bytes)))) => self.session.received(&bytes, now()),
                Ok(Some(Ok(Message::Close(_)) | Err(_)) | None) => self.lost(),
                Ok(Some(Ok(_))) => {}
            }
            self.carry_out().await;
        }
        self.session.tick(now());
        self.carry_out().await;
    }

    fn lost(&mut self) {
        self.socket = None;
        self.drops += 1;
        self.session.disconnected(now());
    }

    async fn carry_out(&mut self) {
        loop {
            let outputs = self.session.drain();
            if outputs.is_empty() {
                return;
            }
            for output in outputs {
                match output {
                    ClientOutput::Connect => match self.entry.socket().await {
                        Ok(socket) => {
                            self.socket = Some(socket);
                            self.session.connected(now());
                        }
                        Err(_) => self.session.disconnected(now()),
                    },
                    ClientOutput::Send(bytes) => {
                        if let Some(socket) = self.socket.as_mut()
                            && socket.send(Message::Binary(bytes.into())).await.is_err()
                        {
                            self.lost();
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

/// Steps the clients until `done` holds; `false` after `limit`.
pub async fn settle(
    clients: &mut [&mut Client],
    limit: Duration,
    done: impl Fn(&[&mut Client]) -> bool,
) -> bool {
    let start = Instant::now();
    while start.elapsed() <= limit {
        if done(clients) {
            return true;
        }
        for client in clients.iter_mut() {
            client.step().await;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    false
}

/// A record of `len` bytes pushed by a sharing client reaches a second client that joins
/// through `second`, byte-equal.
pub async fn relay_a_record(first: &Entry, second: &Entry, room: RoomId, len: usize) {
    let mut a = Client::new(1, first, room, SessionStart::Share);
    assert!(settle(&mut [&mut a], Duration::from_secs(20), |c| c[0].online()).await);
    let payload: Vec<u8> = (0..len)
        .map(|i| u8::try_from(i.wrapping_mul(31) % 251).unwrap())
        .collect();
    a.session
        .push(curvyo_sync_core::RecordKind::Asset, payload.clone())
        .unwrap();
    let secret = a.session.invite(now().unix_seconds() + 3_600).unwrap();
    let mut b = Client::new(2, second, room, SessionStart::Join(secret));
    let arrived = settle(&mut [&mut a, &mut b], Duration::from_secs(120), |c| {
        c[1].events.iter().any(|e| {
            matches!(e, SessionEvent::Remote { bytes, .. } if bytes.as_slice() == payload.as_slice())
        })
    })
    .await;
    assert!(
        arrived,
        "the record of {len} bytes did not arrive byte-equal"
    );
}

/// Two clients stay online for `period` with no traffic but the session's `Ping`: no socket of
/// either is lost (the proxy's idle timeout is longer than the ping interval).
pub async fn stay_online(first: &Entry, second: &Entry, room: RoomId, period: Duration) {
    let mut a = Client::new(3, first, room, SessionStart::Share);
    assert!(settle(&mut [&mut a], Duration::from_secs(20), |c| c[0].online()).await);
    let secret = a.session.invite(now().unix_seconds() + 3_600).unwrap();
    let mut b = Client::new(4, second, room, SessionStart::Join(secret));
    assert!(
        settle(&mut [&mut a, &mut b], Duration::from_secs(20), |c| c[1]
            .online())
        .await
    );
    let start = Instant::now();
    while start.elapsed() < period {
        a.step().await;
        b.step().await;
        assert!(
            a.online() && b.online(),
            "offline after {:?}",
            start.elapsed()
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!((a.drops, b.drops), (0, 0), "a socket was lost");
}

/// The server counts each client by the address the proxy forwards (criterion 109): `held` idle
/// sockets through `crowded` fill that source's budget, so a session through it is refused,
/// while a session through `other` is admitted. Returns whether `other` was admitted; the idle
/// sockets are open for less than the 10 s admission time.
pub async fn sources_are_told_apart(crowded: &Entry, other: &Entry, held: usize) -> bool {
    let mut idle = Vec::new();
    for _ in 0..held {
        idle.push(crowded.socket().await.unwrap());
    }
    let mut refused = Client::new(5, crowded, RoomId([0xe5; 16]), SessionStart::Share);
    let crowded_admitted = settle(&mut [&mut refused], Duration::from_secs(2), |c| {
        c[0].online()
    })
    .await;
    assert!(
        !crowded_admitted,
        "a session over the source's budget was admitted"
    );
    let mut admitted = Client::new(6, other, RoomId([0xe6; 16]), SessionStart::Share);
    let other_admitted = settle(&mut [&mut admitted], Duration::from_secs(4), |c| {
        c[0].online()
    })
    .await;
    drop(idle);
    other_admitted
}

/// A stand-in for a proxy on the server's host: it accepts on `127.0.0.1:0`, adds
/// `X-Forwarded-For: <peer>` to the request head as nginx's `$proxy_add_x_forwarded_for` does,
/// and copies bytes both ways to `upstream` (from `127.0.0.1`, the address the server trusts).
pub async fn stand_in(upstream: SocketAddr) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((client, peer)) = listener.accept().await {
            tokio::spawn(forward(client, peer.ip(), upstream));
        }
    });
    addr
}

async fn forward(mut client: TcpStream, peer: IpAddr, upstream: SocketAddr) {
    let mut head = Vec::new();
    let mut buf = [0; 4096];
    while !head.windows(4).any(|w| w == b"\r\n\r\n") {
        match client.read(&mut buf).await {
            Ok(0) | Err(_) => return,
            Ok(n) => head.extend_from_slice(&buf[..n]),
        }
    }
    let Some(first_line) = head.windows(2).position(|w| w == b"\r\n") else {
        return;
    };
    let mut rewritten = head[..first_line + 2].to_vec();
    rewritten.extend_from_slice(format!("X-Forwarded-For: {peer}\r\n").as_bytes());
    rewritten.extend_from_slice(&head[first_line + 2..]);
    let Ok(mut server) = TcpStream::connect(upstream).await else {
        return;
    };
    if server.write_all(&rewritten).await.is_err() {
        return;
    }
    let _ = tokio::io::copy_bidirectional(&mut client, &mut server).await;
}
