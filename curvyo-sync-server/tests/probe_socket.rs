//! The room probe of "Change address..." over a real socket (ADR 7xv5 decision 4): a server that
//! holds nothing answers a member's probe with a refusal at once and stays empty. The probe is
//! the handshake of a member and no more, so it cannot create a room.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::time::Duration;

use curvyo_crypto_core::IdentityKeys;
use curvyo_crypto_core::keyring::{Entry, encode_log};
use curvyo_sync_core::{
    ClientFrame, ClientOutput, ClientSession, Millis, ProbeVerdict, RoomId, RoomProbe,
    SessionConfig, SessionStart,
};
use futures_util::{SinkExt, StreamExt};
use support::{Captured, start};
use tokio_tungstenite::tungstenite::Message;

const ROOM: RoomId = RoomId([0x6a; 16]);

/// The keyring log a device stores for `ROOM`: its genesis, the first `Keyring` frame of a share.
fn stored_keyring_log(keys: &IdentityKeys) -> Vec<u8> {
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
    session.received(
        &curvyo_sync_core::RelayFrame::Challenge { nonce: [5; 32] }.encode(),
        now,
    );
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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_empty_server_refuses_the_probe_within_a_second_and_stays_empty() {
    let keys = IdentityKeys::from_entropy(&[11; 64]);
    let log = stored_keyring_log(&keys);
    let data = tempfile::tempdir().unwrap();
    let captured = Captured::default();
    let server = start("127.0.0.1:0".parse().unwrap(), data.path(), &captured).await;
    let url = format!("ws://{}/", server.local_addr());
    let before = entries(data.path());

    let mut probe = RoomProbe::new(ROOM, keys, &log).unwrap();
    let started = std::time::Instant::now();
    let (mut socket, _) = tokio_tungstenite::connect_async(url).await.unwrap();
    socket
        .send(Message::Binary(probe.first_frame().into()))
        .await
        .unwrap();
    while probe.verdict().is_none() {
        let message = tokio::time::timeout(Duration::from_secs(1), socket.next())
            .await
            .expect("an answer within a second")
            .expect("the socket stays open until the refusal")
            .unwrap();
        if let Message::Binary(bytes) = message {
            for frame in probe.receive(&bytes) {
                socket.send(Message::Binary(frame.into())).await.unwrap();
            }
        }
    }
    assert_eq!(probe.verdict(), Some(ProbeVerdict::NotHeld));
    assert!(started.elapsed() < Duration::from_secs(1));
    server.shutdown().await.unwrap();
    // No room was created: the data directory holds what it held before.
    assert_eq!(entries(data.path()), before);
    let rooms = data.path().join("rooms");
    if rooms.exists() {
        assert_eq!(std::fs::read_dir(rooms).unwrap().count(), 0);
    }
}

/// How many entries the data directory holds, not counting the admin socket (which the running
/// server owns and removes at its shutdown).
fn entries(dir: &std::path::Path) -> usize {
    std::fs::read_dir(dir)
        .unwrap()
        .filter(|e| e.as_ref().unwrap().file_name() != "admin.sock")
        .count()
}
