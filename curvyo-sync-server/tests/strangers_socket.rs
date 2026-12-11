//! Strangers against the real server (plan task A9, criteria 8, 9 and 109): idle sockets of one
//! address are held to its share while a paired device of another address syncs; a socket that
//! never proves membership learns nothing and is closed in the admission time; a forged
//! `X-Forwarded-For` counts only from a listed proxy.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::net::SocketAddr;
use std::path::Path;
use std::time::{Duration, Instant};

use curvyo_document_core::{Document, Length, Point, RectBounds};
use curvyo_sync_core::{ClientFrame, PROTOCOL_VERSION, RefusalReason, RelayFrame, RoomId};
use curvyo_sync_server::{Config, Log, Server};
use futures_util::{SinkExt, StreamExt};
use support::{Captured, Device, converged, identity, run_until};
use tokio::net::{TcpSocket, TcpStream};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::{WebSocketStream, client_async};

type Socket = WebSocketStream<TcpStream>;

const ROOM: RoomId = RoomId([0x5a; 16]);

/// A server on `127.0.0.1:0` over `data` with the settings `env` (`CURVYO_SYNC_<KEY>`).
async fn start_with(data: &Path, env: &[(&str, &str)]) -> Server {
    let env: Vec<(String, String)> = env
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    let args = [
        "--listen".to_owned(),
        "127.0.0.1:0".to_owned(),
        "--data".to_owned(),
        data.to_str().unwrap().to_owned(),
    ];
    let config = Config::from_args_and_env(args, |key| {
        env.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone())
    })
    .unwrap();
    Server::start(&config, Log::new(Captured::default()))
        .await
        .unwrap()
}

/// A WebSocket to `server` from the local address `from`, with `X-Forwarded-For: forwarded`.
async fn socket_from(server: SocketAddr, from: &str, forwarded: Option<&str>) -> Socket {
    let tcp = TcpSocket::new_v4().unwrap();
    tcp.bind(format!("{from}:0").parse().unwrap()).unwrap();
    let stream = tcp.connect(server).await.unwrap();
    let mut request = format!("ws://{server}/").into_client_request().unwrap();
    if let Some(value) = forwarded {
        request
            .headers_mut()
            .insert("x-forwarded-for", value.parse().unwrap());
    }
    client_async(request, stream).await.unwrap().0
}

/// A socket like `socket_from` that sends a protocol 4 `Hello` at once, as every app does: a
/// connection over a limit is refused at its first frame (fix round 2 of PR a1).
async fn hello_from(server: SocketAddr, from: &str, forwarded: Option<&str>) -> Socket {
    let mut socket = socket_from(server, from, forwarded).await;
    let hello = ClientFrame::Hello {
        protocol: PROTOCOL_VERSION,
        room: RoomId([0x10; 16]),
        since_seq: 0,
        identity: identity(8).identity().member,
    };
    socket
        .send(Message::Binary(hello.encode().into()))
        .await
        .unwrap();
    socket
}

/// What the server does with the socket within `wait`: the frames it sent, and whether it closed.
async fn heard(socket: &mut Socket, wait: Duration) -> (Vec<RelayFrame>, bool) {
    let mut frames = Vec::new();
    let until = tokio::time::Instant::now() + wait;
    loop {
        match tokio::time::timeout_at(until, socket.next()).await {
            Err(_) => return (frames, false),
            Ok(Some(Ok(Message::Binary(bytes)))) => {
                frames.push(RelayFrame::decode(&bytes).unwrap());
            }
            Ok(Some(Ok(Message::Close(_)) | Err(_)) | None) => return (frames, true),
            Ok(Some(Ok(_))) => {}
        }
    }
}

fn rect(doc: &Document, x: f64) {
    let _ = doc.create_rect(RectBounds {
        origin: Point::new(x, 5.0),
        width: Length::from_mm(3.0),
        height: Length::from_mm(3.0),
    });
}

/// Criterion 9: 200 idle sockets from `127.0.0.2`: 16 are held, 184 refused `rate`; meanwhile two
/// devices of `127.0.0.1` share a room, the second is admitted and a change reaches the other.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn idle_strangers_of_one_address_leave_a_paired_device_alone() {
    let data = tempfile::tempdir().unwrap();
    let server = start_with(data.path(), &[]).await;
    let addr = server.local_addr();
    let mut idle = Vec::new();
    for _ in 0..200 {
        idle.push(hello_from(addr, "127.0.0.2", None).await);
    }
    let mut refused = 0;
    let mut held = 0;
    for socket in &mut idle {
        match heard(socket, Duration::from_millis(30)).await {
            (frames, true)
                if frames
                    == [RelayFrame::Refused {
                        reason: RefusalReason::Rate,
                    }] =>
            {
                refused += 1;
            }
            (frames, false) if matches!(frames.as_slice(), [RelayFrame::Challenge { .. }]) => {
                held += 1;
            }
            other => panic!("unexpected {other:?}"),
        }
    }
    assert_eq!((held, refused), (16, 184));

    let url = format!("ws://{addr}/");
    let doc = Document::new(1);
    let mut a = Device::share(1, &url, ROOM, doc);
    assert!(
        run_until(&mut [&mut a], Duration::from_secs(5), |d| d[0].is_online())
            .await
            .is_some()
    );
    let secret = a
        .session
        .invite(support::now().unix_seconds() + 600)
        .unwrap();
    let mut b = Device::join(2, &url, secret);
    let joined = run_until(&mut [&mut a, &mut b], Duration::from_secs(5), |d| {
        d[1].is_online() && converged(d)
    })
    .await;
    assert!(
        joined.is_some(),
        "the device of another address is admitted"
    );
    a.edit(|doc| rect(doc, 1.0));
    let synced = run_until(&mut [&mut a, &mut b], Duration::from_secs(5), converged).await;
    assert!(synced.is_some(), "the change reaches the other device");
    drop(idle);
    server.shutdown().await.unwrap();
}

/// Criterion 8: a socket that sends anything but the answer to the challenge gets no room data
/// and the same answers for a room that exists and one that does not; one that stays silent
/// after its `Hello` is closed within the admission time (here 2 s).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stranger_learns_nothing_and_is_closed_in_time() {
    let data = tempfile::tempdir().unwrap();
    let server = start_with(data.path(), &[("CURVYO_SYNC_LIMITS_ADMISSION_MS", "2000")]).await;
    let addr = server.local_addr();
    let url = format!("ws://{addr}/");
    let mut a = Device::share(1, &url, ROOM, Document::new(1));
    assert!(
        run_until(&mut [&mut a], Duration::from_secs(5), |d| d[0].is_online())
            .await
            .is_some()
    );

    let stranger = identity(9).identity().member;
    let mut answers = Vec::new();
    for room in [ROOM, RoomId([0x77; 16])] {
        for second in [ClientFrame::Ping, ClientFrame::Keyring { entry: vec![1] }] {
            let mut x = socket_from(addr, "127.0.0.3", None).await;
            let hello = ClientFrame::Hello {
                protocol: PROTOCOL_VERSION,
                room,
                since_seq: 0,
                identity: stranger,
            };
            x.send(Message::Binary(hello.encode().into()))
                .await
                .unwrap();
            x.send(Message::Binary(second.encode().into()))
                .await
                .unwrap();
            let (frames, closed) = heard(&mut x, Duration::from_secs(3)).await;
            assert!(closed);
            let kinds: Vec<String> = frames
                .iter()
                .map(|f| match f {
                    RelayFrame::Challenge { .. } => "challenge".to_owned(),
                    other => format!("{other:?}"),
                })
                .collect();
            answers.push(kinds);
        }
    }
    assert_eq!(
        answers[0],
        vec!["challenge", "Refused { reason: Protocol }"]
    );
    assert_eq!(
        answers[0..2],
        answers[2..4],
        "no difference between a room and none"
    );

    let mut silent = socket_from(addr, "127.0.0.3", None).await;
    let hello = ClientFrame::Hello {
        protocol: PROTOCOL_VERSION,
        room: ROOM,
        since_seq: 0,
        identity: stranger,
    };
    silent
        .send(Message::Binary(hello.encode().into()))
        .await
        .unwrap();
    let opened = Instant::now();
    let (frames, closed) = heard(&mut silent, Duration::from_secs(4)).await;
    assert!(closed, "closed in the admission time");
    assert!(opened.elapsed() <= Duration::from_secs(3));
    assert!(matches!(frames.as_slice(), [RelayFrame::Challenge { .. }]));
    server.shutdown().await.unwrap();
}

/// Criterion 109: with `trusted_proxies = 127.0.0.3` and two unauthenticated sockets per source,
/// a forged header from `127.0.0.2` changes nothing (its third socket is refused whatever it
/// names), while the listed proxy's header names the source that is limited.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn forwarded_for_counts_only_from_a_listed_proxy() {
    let data = tempfile::tempdir().unwrap();
    let server = start_with(
        data.path(),
        &[
            ("CURVYO_SYNC_TRUSTED_PROXIES", "127.0.0.3"),
            ("CURVYO_SYNC_LIMITS_UNAUTHENTICATED_PER_SOURCE", "2"),
        ],
    )
    .await;
    let addr = server.local_addr();
    let quiet = Duration::from_millis(150);
    let mut keep = Vec::new();
    for forged in ["198.51.100.1", "198.51.100.2"] {
        let mut s = hello_from(addr, "127.0.0.2", Some(forged)).await;
        assert!(!heard(&mut s, quiet).await.1);
        keep.push(s);
    }
    let mut third = hello_from(addr, "127.0.0.2", Some("198.51.100.3")).await;
    assert!(
        heard(&mut third, quiet).await.1,
        "the forged header is ignored"
    );

    for (client, held) in [
        ("198.51.100.8", true),
        ("198.51.100.8", true),
        ("198.51.100.8", false),
        ("198.51.100.9", true),
    ] {
        let mut s = hello_from(addr, "127.0.0.3", Some(client)).await;
        let (_, closed) = heard(&mut s, quiet).await;
        assert_eq!(!closed, held, "{client}");
        keep.push(s);
    }
    drop(keep);
    server.shutdown().await.unwrap();
}

/// Architect review B2: a socket that becomes a backup connection (`BackupBegin`) and then stays
/// silent is still counted against its address and is closed in the admission time.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_silent_backup_connection_stays_counted_and_is_closed() {
    let data = tempfile::tempdir().unwrap();
    let server = start_with(
        data.path(),
        &[
            ("CURVYO_SYNC_LIMITS_ADMISSION_MS", "2000"),
            ("CURVYO_SYNC_LIMITS_UNAUTHENTICATED_PER_SOURCE", "2"),
        ],
    )
    .await;
    let addr = server.local_addr();
    let begin = ClientFrame::BackupBegin {
        id: curvyo_crypto_core::BackupId([3; 16]),
    };
    let mut held = Vec::new();
    for _ in 0..2 {
        let mut s = socket_from(addr, "127.0.0.4", None).await;
        s.send(Message::Binary(begin.encode().into()))
            .await
            .unwrap();
        held.push(s);
    }
    let mut third = hello_from(addr, "127.0.0.4", None).await;
    let (frames, closed) = heard(&mut third, Duration::from_millis(300)).await;
    assert!(closed, "the third is refused: {frames:?}");
    assert!(frames.contains(&RelayFrame::Refused {
        reason: RefusalReason::Rate
    }));
    let opened = Instant::now();
    for s in &mut held {
        let (_, closed) = heard(s, Duration::from_secs(4)).await;
        assert!(closed, "a silent backup connection is closed");
    }
    assert!(opened.elapsed() <= Duration::from_secs(3));
    server.shutdown().await.unwrap();
}
