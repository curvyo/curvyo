//! `specs/yccg-cloud` c3 (plan C3.4, criterion 59 b): the relay socket checks no `Origin`, so a
//! page on another site (the Pages demo) speaks to a cloud that requires no login as the cloud's
//! own origin does. Its sign-in cannot: the session cookie is strict same-site and the account
//! routes refuse a foreign `Origin` (tested in `acceptance_yccg_b1_tester`).

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::process::{Command, Stdio};

use curvyo_crypto_core::IdentityKeys;
use curvyo_crypto_core::keyring::{Entry, encode_log};
use curvyo_sync_core::{
    ClientFrame, ClientOutput, ClientSession, Millis, ProbeVerdict, RelayFrame, RoomId, RoomProbe,
    SessionConfig, SessionStart,
};
use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

const ROOM: RoomId = RoomId([0x5c; 16]);

fn keyring_log(keys: &IdentityKeys) -> Vec<u8> {
    let now = Millis(1_000);
    let mut session = ClientSession::new(
        SessionConfig {
            room: ROOM,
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

/// A socket opened with the Pages demo's `Origin` is answered to the end of a room probe.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_relay_socket_answers_a_page_of_another_site() {
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let listen = format!("127.0.0.1:{port}");
    let data = tempfile::tempdir().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_curvyo-sync-server"))
        .args(["--listen", &listen, "--data", data.path().to_str().unwrap()])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    assert!(line.contains("listening on"), "{line:?}");

    let mut request = format!("ws://{listen}/").into_client_request().unwrap();
    request
        .headers_mut()
        .insert("Origin", "https://curvyo.github.io".parse().unwrap());
    let (mut socket, _) = tokio_tungstenite::connect_async(request).await.unwrap();
    let keys = IdentityKeys::from_entropy(&[31; 64]);
    let mut probe = RoomProbe::new(ROOM, keys.clone(), &keyring_log(&keys)).unwrap();
    socket
        .send(Message::Binary(probe.first_frame().into()))
        .await
        .unwrap();
    while probe.verdict().is_none() {
        let message = tokio::time::timeout(std::time::Duration::from_secs(5), socket.next())
            .await
            .expect("an answer within 5 s")
            .expect("the socket stays open")
            .unwrap();
        if let Message::Binary(bytes) = message {
            for frame in probe.receive(&bytes) {
                socket.send(Message::Binary(frame.into())).await.unwrap();
            }
        }
    }
    assert_eq!(probe.verdict(), Some(ProbeVerdict::NotHeld));
    let _ = socket.close(None).await;
    let _ = child.kill();
    let _ = child.wait();
}
