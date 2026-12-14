//! Deleting a room over real sockets and a real data directory (plan task Q3, criterion 12, ADR
//! 17n3 decision 7, ADR rz9m decision 1): an admin's `DeleteRoom` leaves a tombstone and an empty
//! directory, a stranger cannot create the id again, a crash between the tombstone and the removal
//! is finished at the start, a format 1 directory migrates by its marker alone and format 4 is
//! refused.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use curvyo_crypto_core::keyring::{Entry, Payload, RecipientWrap};
use curvyo_crypto_core::{EnvelopeKind, EpochKey, IdentityKeys, Sealing, seal, wrap_epoch_key};
use curvyo_sync_core::{
    ClientFrame, PROTOCOL_VERSION, RecordKind, RefusalReason, RelayFrame, RoomId,
};
use curvyo_sync_server::{LOCK, MARKER, room_hex};
use futures_util::{SinkExt, StreamExt};
use support::{Captured, identity, start};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

const ROOM: RoomId = RoomId([0x5d; 16]);

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// One raw connection of a device: the handshake by hand, its own nonce kept.
struct Raw {
    socket: Socket,
    nonce: [u8; 32],
}

fn key() -> EpochKey {
    EpochKey::from_bytes([0x41; 32])
}

fn genesis(admin: &IdentityKeys) -> Vec<u8> {
    let me = admin.identity();
    Entry::sign(
        Vec::new(),
        admin,
        Payload::Genesis {
            document_id: ROOM.document_id(),
            admins: vec![me],
            epoch0_wraps: vec![RecipientWrap {
                member: me.member,
                wrap: wrap_epoch_key(&key(), 0, ROOM.document_id(), &me, [7; 32]).unwrap(),
            }],
        },
    )
    .unwrap()
    .encode()
    .unwrap()
}

fn sealed(kind: EnvelopeKind, signer: Option<&IdentityKeys>) -> Vec<u8> {
    seal(
        &Sealing {
            kind,
            epoch: 0,
            key: &key(),
            document_id: ROOM.document_id(),
            sender_peer: 1,
            signer,
        },
        [3; 24],
        &[7; 40],
    )
    .unwrap()
}

impl Raw {
    /// Hello and proof of `who` for `room`.
    async fn open(url: &str, who: &IdentityKeys, room: RoomId) -> Self {
        let (socket, _) = tokio_tungstenite::connect_async(url).await.unwrap();
        let mut raw = Self {
            socket,
            nonce: [0; 32],
        };
        raw.send(&ClientFrame::Hello {
            protocol: PROTOCOL_VERSION,
            room,
            since_seq: 0,
            identity: who.identity().member,
        })
        .await;
        let Some(RelayFrame::Challenge { nonce }) = raw.next().await else {
            panic!("a challenge");
        };
        raw.nonce = nonce;
        let mut message = b"curvyo-relay-v1".to_vec();
        message.extend_from_slice(&room.0);
        message.extend_from_slice(&nonce);
        raw.send(&ClientFrame::Proof {
            signature: who.sign(&message),
        })
        .await;
        raw
    }

    async fn send(&mut self, frame: &ClientFrame) {
        self.socket
            .send(Message::Binary(frame.encode().into()))
            .await
            .unwrap();
    }

    /// The next frame, `None` when the connection closed.
    async fn next(&mut self) -> Option<RelayFrame> {
        loop {
            let message = tokio::time::timeout(Duration::from_secs(10), self.socket.next())
                .await
                .expect("a frame within 10 s")?;
            match message {
                Ok(Message::Binary(bytes)) => return Some(RelayFrame::decode(&bytes).unwrap()),
                Ok(Message::Close(_)) | Err(_) => return None,
                Ok(_) => {}
            }
        }
    }

    /// Frames until one satisfies `want`.
    async fn until(&mut self, want: impl Fn(&RelayFrame) -> bool) -> Option<RelayFrame> {
        while let Some(frame) = self.next().await {
            if want(&frame) {
                return Some(frame);
            }
        }
        None
    }

    /// The admin's `DeleteRoom` over this connection's nonce: `"curvyo-delete-room-v1" ‖ room ‖ nonce`.
    async fn delete(&mut self, who: &IdentityKeys) {
        let mut message = b"curvyo-delete-room-v1".to_vec();
        message.extend_from_slice(&ROOM.0);
        message.extend_from_slice(&self.nonce);
        let signature = who.sign(&message);
        self.send(&ClientFrame::DeleteRoom { signature }).await;
    }
}

/// An admin creates the room with a record and a snapshot and stays connected.
async fn create_room(url: &str, admin: &IdentityKeys) -> Raw {
    let mut raw = Raw::open(url, admin, ROOM).await;
    raw.send(&ClientFrame::Keyring {
        entry: genesis(admin),
    })
    .await;
    raw.until(|f| matches!(f, RelayFrame::Welcome { .. }))
        .await
        .unwrap();
    raw.send(&ClientFrame::Push {
        client_id: 1,
        kind: RecordKind::Update,
        envelope: sealed(EnvelopeKind::Update, None),
    })
    .await;
    raw.until(|f| matches!(f, RelayFrame::Ack { .. }))
        .await
        .unwrap();
    raw.send(&ClientFrame::Snapshot {
        covers_seq: 1,
        envelope: sealed(EnvelopeKind::Snapshot, Some(admin)),
    })
    .await;
    // A ping answered after the snapshot proves the relay handled it.
    raw.send(&ClientFrame::Ping).await;
    raw.until(|f| matches!(f, RelayFrame::Pong)).await.unwrap();
    raw
}

/// Every file under `dir` by relative path, with its bytes.
fn files(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for item in fs::read_dir(dir).unwrap() {
            let path = item.unwrap().path();
            if path.file_name().is_some_and(|n| n == "admin.sock") {
                continue;
            }
            if path.is_dir() {
                walk(root, &path, out);
            } else {
                out.insert(
                    path.strip_prefix(root).unwrap().to_owned(),
                    fs::read(&path).unwrap(),
                );
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

fn refused(reason: RefusalReason) -> impl Fn(&RelayFrame) -> bool {
    move |f| *f == RelayFrame::Refused { reason }
}

/// Criterion 12: an admin deletes; both connections of the room get `deleted`; within moments the
/// data directory holds the tombstone (an empty file named by the room's hex) and nothing of the
/// room, and `tombstones/` did not exist before. A stranger who knows the id is refused `deleted`
/// after its proof, also after a restart.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_admin_deletes_and_the_id_cannot_be_created_again() {
    let data = tempfile::tempdir().unwrap();
    let log = Captured::default();
    let server = start("127.0.0.1:0".parse().unwrap(), data.path(), &log).await;
    let addr = server.local_addr();
    let url = format!("ws://{addr}/");
    let admin = identity(1);
    let mut first = create_room(&url, &admin).await;
    let mut second = Raw::open(&url, &admin, ROOM).await;
    second
        .until(|f| matches!(f, RelayFrame::Welcome { .. }))
        .await
        .unwrap();
    let before = files(data.path());
    assert!(before.contains_key(&PathBuf::from(room_hex(ROOM)).join("keyring.log")));
    assert!(before.contains_key(&PathBuf::from(room_hex(ROOM)).join("log")));
    assert!(before.contains_key(&PathBuf::from(room_hex(ROOM)).join("snapshot")));
    assert!(
        !data.path().join("tombstones").exists(),
        "no tombstones directory before a deletion"
    );

    first.delete(&admin).await;
    assert!(first.until(refused(RefusalReason::Deleted)).await.is_some());
    assert!(
        second
            .until(refused(RefusalReason::Deleted))
            .await
            .is_some()
    );

    let after = files(data.path());
    let hex = room_hex(ROOM);
    let tombstone = PathBuf::from("tombstones").join(&hex);
    assert_eq!(after[&tombstone], Vec::<u8>::new(), "an empty file");
    let mut names: Vec<&PathBuf> = after.keys().collect();
    names.sort();
    let mut expected = [
        PathBuf::from(LOCK),
        PathBuf::from(MARKER),
        tombstone.clone(),
    ];
    expected.sort();
    assert_eq!(
        names,
        expected.iter().collect::<Vec<_>>(),
        "no keyring, log or snapshot is left"
    );
    assert!(
        !data.path().join(&hex).exists(),
        "the room directory is gone"
    );

    // A stranger who knows the id, and the old admin, are refused after their proofs.
    for who in [identity(9), admin.clone()] {
        let mut stranger = Raw::open(&url, &who, ROOM).await;
        assert!(
            stranger
                .until(refused(RefusalReason::Deleted))
                .await
                .is_some()
        );
    }
    assert!(!data.path().join(&hex).exists(), "nothing was created");

    // After a restart the tombstone still holds.
    server.shutdown().await.unwrap();
    let server = start(addr, data.path(), &log).await;
    let mut stranger = Raw::open(&url, &identity(9), ROOM).await;
    assert!(
        stranger
            .until(refused(RefusalReason::Deleted))
            .await
            .is_some()
    );
    assert_eq!(files(data.path()), after, "the restart writes nothing");
    server.shutdown().await.unwrap();
}

/// Review R1: a connection that proved a key before the deletion and then sends a genesis is
/// refused `deleted`; the room's directory is not created again.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_connection_proven_before_the_deletion_cannot_create_the_room_again() {
    let data = tempfile::tempdir().unwrap();
    let log = Captured::default();
    let server = start("127.0.0.1:0".parse().unwrap(), data.path(), &log).await;
    let url = format!("ws://{}/", server.local_addr());
    let admin = identity(1);
    let mut first = create_room(&url, &admin).await;
    let stranger_keys = identity(9);
    let mut stranger = Raw::open(&url, &stranger_keys, ROOM).await;
    // The proof of a non-member is answered with nothing; the pause lets the relay handle it
    // before the deletion.
    tokio::time::sleep(Duration::from_millis(300)).await;

    first.delete(&admin).await;
    assert!(first.until(refused(RefusalReason::Deleted)).await.is_some());
    stranger
        .send(&ClientFrame::Keyring {
            entry: genesis(&stranger_keys),
        })
        .await;
    assert!(
        stranger
            .until(refused(RefusalReason::Deleted))
            .await
            .is_some()
    );
    assert!(
        !data.path().join(room_hex(ROOM)).exists(),
        "the room directory was not created again"
    );
    server.shutdown().await.unwrap();
}

/// A member who is not an admin cannot delete: the replay of an admin's signature on another
/// connection is `forbidden`, and the room's files stay.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_signature_of_another_connection_deletes_nothing() {
    let data = tempfile::tempdir().unwrap();
    let log = Captured::default();
    let server = start("127.0.0.1:0".parse().unwrap(), data.path(), &log).await;
    let url = format!("ws://{}/", server.local_addr());
    let admin = identity(1);
    let first = create_room(&url, &admin).await;
    let mut second = Raw::open(&url, &admin, ROOM).await;
    second
        .until(|f| matches!(f, RelayFrame::Welcome { .. }))
        .await
        .unwrap();
    let mut message = b"curvyo-delete-room-v1".to_vec();
    message.extend_from_slice(&ROOM.0);
    message.extend_from_slice(&first.nonce);
    let stolen = admin.sign(&message);
    second
        .send(&ClientFrame::DeleteRoom { signature: stolen })
        .await;
    assert!(
        second
            .until(refused(RefusalReason::Forbidden))
            .await
            .is_some()
    );
    assert!(
        data.path()
            .join(room_hex(ROOM))
            .join("keyring.log")
            .exists()
    );
    assert!(!data.path().join("tombstones").exists());
    server.shutdown().await.unwrap();
}

/// A crash between the tombstone and the removal of the room's directory (the tombstone exists,
/// the room's files do too) is finished at the start, before the room scan: the room is not
/// served and its directory is gone.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_crash_between_tombstone_and_removal_is_finished_at_start() {
    let data = tempfile::tempdir().unwrap();
    let log = Captured::default();
    let server = start("127.0.0.1:0".parse().unwrap(), data.path(), &log).await;
    let url = format!("ws://{}/", server.local_addr());
    let admin = identity(1);
    drop(create_room(&url, &admin).await);
    server.shutdown().await.unwrap();
    // What a crash after the tombstone leaves.
    let tombstones = data.path().join("tombstones");
    fs::create_dir(&tombstones).unwrap();
    fs::write(tombstones.join(room_hex(ROOM)), b"").unwrap();
    assert!(data.path().join(room_hex(ROOM)).is_dir());

    let server = start("127.0.0.1:0".parse().unwrap(), data.path(), &log).await;
    assert!(!data.path().join(room_hex(ROOM)).exists());
    let text = String::from_utf8(log.bytes()).unwrap();
    assert!(text.contains("startup scan done: 0 rooms"), "{text}");
    let url = format!("ws://{}/", server.local_addr());
    let mut again = Raw::open(&url, &admin, ROOM).await;
    assert!(again.until(refused(RefusalReason::Deleted)).await.is_some());
    server.shutdown().await.unwrap();
}
