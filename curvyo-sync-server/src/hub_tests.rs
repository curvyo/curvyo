//! The hub over a real store and a relay restored from its index: a large multi-part snapshot
//! goes to disk and comes back byte-equal through the bounded queue, the relay holding none of
//! it (plan tasks A1 to A3).

use curvyo_crypto_core::keyring::{Entry, Payload, RecipientWrap};
use curvyo_crypto_core::{EnvelopeKind, EpochKey, IdentityKeys, Sealing, seal, wrap_epoch_key};
use curvyo_sync_core::{PROTOCOL_VERSION, RecordKind, RelayFrame, RoomId};
use tokio::sync::mpsc::UnboundedReceiver;

use super::*;
use crate::outbox::Outgoing;

const ROOM: RoomId = RoomId([0x6d; 16]);

pub(crate) fn identity() -> IdentityKeys {
    IdentityKeys::from_entropy(&[0x21; 64])
}

fn key() -> EpochKey {
    EpochKey::from_bytes([0x41; 32])
}

pub(crate) fn genesis(admin: &IdentityKeys, room: RoomId) -> Vec<u8> {
    let me = admin.identity();
    Entry::sign(
        Vec::new(),
        admin,
        Payload::Genesis {
            document_id: room.document_id(),
            admins: vec![me],
            epoch0_wraps: vec![RecipientWrap {
                member: me.member,
                wrap: wrap_epoch_key(&key(), 0, room.document_id(), &me, [7; 32]).unwrap(),
            }],
        },
    )
    .unwrap()
    .encode()
    .unwrap()
}

pub(crate) fn sealed(
    kind: EnvelopeKind,
    signer: Option<&IdentityKeys>,
    n: u8,
    len: usize,
) -> Vec<u8> {
    seal(
        &Sealing {
            kind,
            epoch: 0,
            key: &key(),
            document_id: ROOM.document_id(),
            sender_peer: 1,
            signer,
        },
        [n; 24],
        &vec![n; len],
    )
    .unwrap()
}

/// A connected socket's two ends as the hub sees them.
pub(crate) struct Socket {
    pub(crate) connection: ConnectionId,
    pub(crate) queue: Queue,
    pub(crate) rx: UnboundedReceiver<Outgoing>,
}

impl Socket {
    pub(crate) fn open(hub: &mut Hub) -> Self {
        let (queue, rx) = Queue::new();
        let (reply, mut number) = oneshot::channel();
        hub.handle(ToHub::Open {
            outgoing: queue.clone(),
            reply,
        })
        .unwrap();
        Self {
            connection: number.try_recv().unwrap(),
            queue,
            rx,
        }
    }

    pub(crate) fn send(&self, hub: &mut Hub, frame: &ClientFrame) {
        hub.handle(ToHub::Message {
            connection: self.connection,
            bytes: frame.encode(),
            budget: None,
        })
        .unwrap();
    }

    /// Every frame the socket task would write, telling the hub each time the queue drains.
    pub(crate) fn drain(&mut self, hub: &mut Hub) -> Vec<RelayFrame> {
        let mut frames = Vec::new();
        while let Ok(Outgoing::Frame(bytes)) = self.rx.try_recv() {
            if self.queue.sent(bytes.len()) {
                hub.handle(ToHub::Drained {
                    connection: self.connection,
                })
                .unwrap();
            }
            frames.push(RelayFrame::decode(&bytes).unwrap());
        }
        frames
    }

    /// Hello and proof for `who` with cursor `since`.
    pub(crate) fn admit(&mut self, hub: &mut Hub, who: &IdentityKeys, room: RoomId, since: u64) {
        self.send(
            hub,
            &ClientFrame::Hello {
                protocol: PROTOCOL_VERSION,
                room,
                since_seq: since,
                identity: who.identity().member,
            },
        );
        let Some(RelayFrame::Challenge { nonce }) = self.drain(hub).pop() else {
            panic!("a challenge");
        };
        let mut message = b"curvyo-relay-v1".to_vec();
        message.extend_from_slice(&room.0);
        message.extend_from_slice(&nonce);
        self.send(
            hub,
            &ClientFrame::Proof {
                signature: who.sign(&message),
            },
        );
    }
}

/// A hub over `dir` as the server starts it.
pub(crate) fn new_hub(dir: &std::path::Path) -> Hub {
    let (store, rooms) = Store::open(dir).unwrap();
    Hub::new(
        Relay::restore_index(rooms).unwrap(),
        Backups::restore(Vec::new()),
        store,
    )
}

/// A2: a 20 MB snapshot in five parts is staged and stored on disk; a newcomer receives every
/// part byte-equal, through a queue never holding much more than its bound, and the relay holds
/// none of the bytes, before and after a restart.
#[test]
fn a_large_snapshot_is_served_from_disk() {
    let dir = tempfile::tempdir().unwrap();
    let admin = identity();
    let mut hub = new_hub(dir.path());
    let mut a = Socket::open(&mut hub);
    a.admit(&mut hub, &admin, ROOM, 0);
    a.send(
        &mut hub,
        &ClientFrame::Keyring {
            entry: genesis(&admin, ROOM),
        },
    );
    a.send(
        &mut hub,
        &ClientFrame::Push {
            client_id: 1,
            kind: RecordKind::Update,
            envelope: sealed(EnvelopeKind::Update, None, 1, 100),
        },
    );
    let parts: Vec<Vec<u8>> = (0..5)
        .map(|n| sealed(EnvelopeKind::Snapshot, Some(&admin), n, 4 * 1024 * 1024))
        .collect();
    for (index, envelope) in (0..).zip(&parts) {
        a.send(
            &mut hub,
            &ClientFrame::SnapshotPart {
                covers_seq: 1,
                index,
                last: index == 4,
                envelope: envelope.clone(),
            },
        );
    }
    a.drain(&mut hub);
    assert_eq!(hub.relay.room(&ROOM).unwrap().resident_bytes(), 0);
    for restart in [false, true] {
        if restart {
            hub = new_hub(dir.path());
        }
        let mut b = Socket::open(&mut hub);
        b.admit(&mut hub, &admin, ROOM, 0);
        let served: Vec<Vec<u8>> = b
            .drain(&mut hub)
            .into_iter()
            .filter_map(|frame| match frame {
                RelayFrame::Record {
                    kind: RecordKind::Snapshot,
                    envelope,
                    ..
                } => Some(envelope),
                _ => None,
            })
            .collect();
        let lens: Vec<usize> = served.iter().map(Vec::len).collect();
        assert!(
            served == parts,
            "the parts come back byte-equal: {lens:?} restart {restart}"
        );
        assert_eq!(hub.relay.room(&ROOM).unwrap().resident_bytes(), 0);
    }
}
