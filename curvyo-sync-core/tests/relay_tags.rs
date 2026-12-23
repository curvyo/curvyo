//! The relay's tagged streams of protocol 5 at the frame level (ADR 17n3 and ADR 0031 notes
//! 2026-12-22, criteria 41 and 54): catch-up in all mode, subset delivery after `Fetch`, per-tag
//! snapshots pruning only their own stream, blobs, and clients of protocol 1 to 4 refused in a
//! tagged room. Untagged rooms keep the rules of `relay_rules`. Each check of a restart starts a
//! relay from the store's index, as the server does.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use curvyo_crypto_core::keyring::{Entry, Payload, RecipientWrap};
use curvyo_crypto_core::{EnvelopeKind, EpochKey, IdentityKeys, Sealing, seal, wrap_epoch_key};
use curvyo_sync_core::{
    BLOB_ENVELOPE_MAX, Bytes, ClientFrame, ConnectionId, MemoryStore, Millis, NackReason,
    PROTOCOL_VERSION, Quotas, RecordKind, RefusalReason, Relay, RelayFrame, RelayOutput, RoomId,
};
use support::{ROOM, device};

const NOW: Millis = Millis(1_800_000_000_000);
const T1: [u8; 16] = [0x11; 16];
const T2: [u8; 16] = [0x22; 16];

fn key() -> EpochKey {
    EpochKey::from_bytes([0x41; 32])
}

fn genesis(admin: &IdentityKeys, room: RoomId) -> Entry {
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
}

fn envelope(kind: EnvelopeKind, signer: Option<&IdentityKeys>, fill: u8, len: usize) -> Vec<u8> {
    let key = key();
    seal(
        &Sealing {
            kind,
            epoch: 0,
            key: &key,
            document_id: ROOM.document_id(),
            sender_peer: 1,
            signer,
        },
        [3; 24],
        &vec![fill; len],
    )
    .unwrap()
}

fn update(fill: u8) -> Vec<u8> {
    envelope(EnvelopeKind::Update, None, fill, 8)
}

fn snapshot(fill: u8) -> Vec<u8> {
    envelope(EnvelopeKind::Snapshot, Some(&device(1)), fill, 8)
}

fn sends(out: &[RelayOutput], to: ConnectionId) -> Vec<RelayFrame> {
    out.iter()
        .filter_map(|o| match o {
            RelayOutput::Send { connection, frame } if *connection == to => Some(frame.clone()),
            _ => None,
        })
        .collect()
}

/// The records and snapshot parts a connection got, as (tag, seq, kind); untagged ones with the
/// zero tag.
fn records(frames: &[RelayFrame]) -> Vec<([u8; 16], u64, RecordKind)> {
    frames
        .iter()
        .filter_map(|f| match f {
            RelayFrame::Record { seq, kind, .. } => Some(([0; 16], *seq, *kind)),
            RelayFrame::TaggedRecord { tag, seq, kind, .. } => Some((*tag, *seq, *kind)),
            _ => None,
        })
        .collect()
}

fn refused(out: &[RelayOutput], conn: ConnectionId) -> Option<RefusalReason> {
    sends(out, conn).iter().find_map(|f| match f {
        RelayFrame::Refused { reason } => Some(*reason),
        _ => None,
    })
}

fn closed(out: &[RelayOutput], conn: ConnectionId) -> bool {
    out.contains(&RelayOutput::Close { connection: conn })
}

struct Rig {
    relay: Relay,
    store: MemoryStore,
}

impl Rig {
    fn new() -> Self {
        Self {
            relay: Relay::restore_index(Vec::new()).unwrap(),
            store: MemoryStore::new(),
        }
    }

    /// The relay started again from the store's index.
    fn restart(&mut self) {
        self.relay = Relay::restore_index(self.store.indexes()).unwrap();
    }

    fn send(&mut self, conn: ConnectionId, frame: &ClientFrame) -> Vec<RelayOutput> {
        let out = self.relay.receive(conn, &frame.encode(), NOW, [9; 32]);
        self.store.settle(out)
    }

    /// `who` says `Hello` and proves itself; returns the connection and what the `Proof` got.
    fn enter(
        &mut self,
        who: &IdentityKeys,
        protocol: u16,
        since_seq: u64,
    ) -> (ConnectionId, Vec<RelayOutput>) {
        let conn = self.relay.connect();
        let hello = ClientFrame::Hello {
            protocol,
            room: ROOM,
            since_seq,
            identity: who.identity().member,
        };
        let out = self.send(conn, &hello);
        let Some(RelayFrame::Challenge { nonce }) = sends(&out, conn).first().cloned() else {
            panic!("a challenge");
        };
        let mut message = b"curvyo-relay-v1".to_vec();
        message.extend_from_slice(&ROOM.0);
        message.extend_from_slice(&nonce);
        let proof = ClientFrame::Proof {
            signature: who.sign(&message),
        };
        let out = self.send(conn, &proof);
        (conn, out)
    }

    /// Device 1 founds the room in protocol 5 and pushes: untagged, T1, T2, T1 (seq 1 to 4). The
    /// untagged one comes first: once the room is tagged, a protocol 5 untagged push is not
    /// stored (`Nack{tagged}`, plan C2.2 stage 3).
    fn founded() -> (Self, ConnectionId) {
        let mut rig = Self::new();
        let (conn, _) = rig.enter(&device(1), PROTOCOL_VERSION, 0);
        let entry = genesis(&device(1), ROOM).encode().unwrap();
        rig.send(conn, &ClientFrame::Keyring { entry });
        for (id, tag) in [(1, [0; 16]), (2, T1), (3, T2), (4, T1)] {
            let frame = if tag == [0; 16] {
                ClientFrame::Push {
                    client_id: id,
                    kind: RecordKind::Update,
                    envelope: update(u8::try_from(id).unwrap()),
                }
            } else {
                ClientFrame::TaggedPush {
                    client_id: id,
                    kind: RecordKind::Update,
                    tag,
                    envelope: update(u8::try_from(id).unwrap()),
                }
            };
            let out = rig.send(conn, &frame);
            assert!(
                sends(&out, conn).contains(&RelayFrame::Ack {
                    client_id: id,
                    seq: id
                }),
                "{out:?}"
            );
        }
        (rig, conn)
    }
}

/// All mode: a fresh cursor gets every record of every stream in sequence order, the untagged
/// ones as `Record`, the tagged ones as `TaggedRecord`.
#[test]
fn all_mode_catches_up_every_stream_in_order() {
    let (mut rig, _) = Rig::founded();
    let (conn, out) = rig.enter(&device(1), PROTOCOL_VERSION, 0);
    assert_eq!(
        records(&sends(&out, conn)),
        [
            ([0; 16], 1, RecordKind::Update),
            (T1, 2, RecordKind::Update),
            (T2, 3, RecordKind::Update),
            (T1, 4, RecordKind::Update),
        ]
    );
    let (conn, out) = rig.enter(&device(1), PROTOCOL_VERSION, 2);
    assert_eq!(
        records(&sends(&out, conn)),
        [(T2, 3, RecordKind::Update), (T1, 4, RecordKind::Update)]
    );
    assert!(rig.relay.room(&ROOM).unwrap().is_tagged());
    rig.restart();
    assert!(
        rig.relay.room(&ROOM).unwrap().is_tagged(),
        "after a restart too"
    );
}

/// Subset mode: the keyring and `Welcome` only; `Fetch` brings the asked streams in the order
/// asked, then the untagged part and the fetched streams come live, nothing else.
#[test]
fn subset_mode_receives_only_what_it_fetched() {
    let (mut rig, writer) = Rig::founded();
    let (sub, out) = rig.enter(&device(1), PROTOCOL_VERSION, u64::MAX);
    let got = sends(&out, sub);
    assert!(
        matches!(got[0], RelayFrame::Welcome { head_seq: 4, .. }),
        "{got:?}"
    );
    assert!(records(&got).is_empty(), "{got:?}");
    assert!(got.iter().any(|f| matches!(f, RelayFrame::Keyring { .. })));

    let out = rig.send(
        sub,
        &ClientFrame::Fetch {
            streams: vec![(T1, 2), (T2, 0)],
        },
    );
    assert_eq!(
        records(&sends(&out, sub)),
        [(T1, 4, RecordKind::Update), (T2, 3, RecordKind::Update)],
        "per stream, in the frame's order, after each cursor"
    );
    let (all, _) = rig.enter(&device(1), PROTOCOL_VERSION, 4);
    let (sub2, _) = rig.enter(&device(1), PROTOCOL_VERSION, u64::MAX);
    rig.send(
        sub2,
        &ClientFrame::Fetch {
            streams: vec![(T2, 4)],
        },
    );
    let out = rig.send(
        writer,
        &ClientFrame::TaggedPush {
            client_id: 5,
            kind: RecordKind::Asset,
            tag: T1,
            envelope: envelope(EnvelopeKind::Asset, None, 5, 8),
        },
    );
    assert_eq!(records(&sends(&out, sub)), [(T1, 5, RecordKind::Asset)]);
    assert_eq!(records(&sends(&out, all)), [(T1, 5, RecordKind::Asset)]);
    assert!(records(&sends(&out, sub2)).is_empty(), "T1 was not fetched");
    // An untagged push of protocol 5 into a tagged room is not stored and goes to nobody: the
    // writer sends it again tagged (plan C2.2 stage 3).
    let head = rig.relay.room(&ROOM).unwrap().head_seq();
    let out = rig.send(
        writer,
        &ClientFrame::Push {
            client_id: 6,
            kind: RecordKind::Update,
            envelope: update(6),
        },
    );
    assert_eq!(
        sends(&out, writer),
        [RelayFrame::Nack {
            client_id: 6,
            reason: curvyo_sync_core::NackReason::Tagged
        }]
    );
    for conn in [sub, sub2, all] {
        assert_eq!(records(&sends(&out, conn)), []);
    }
    assert_eq!(rig.relay.room(&ROOM).unwrap().head_seq(), head);
    // An all-mode connection may not fetch.
    let out = rig.send(
        all,
        &ClientFrame::Fetch {
            streams: vec![(T1, 0)],
        },
    );
    assert_eq!(refused(&out, all), Some(RefusalReason::Protocol));
}

/// A tagged stream's snapshot prunes only its own records; the untagged snapshot only the
/// untagged ones. A new cursor gets each snapshot, then the records after them.
#[test]
fn snapshots_prune_only_their_own_stream() {
    let (mut rig, writer) = Rig::founded();
    let before = rig.relay.room(&ROOM).unwrap().stored_bytes().0;
    let out = rig.send(
        writer,
        &ClientFrame::TaggedSnapshotPart {
            tag: T1,
            covers_seq: 4,
            index: 0,
            last: true,
            envelope: snapshot(0x51),
        },
    );
    assert!(refused(&out, writer).is_none(), "{out:?}");
    let pruned = 2 * update(1).len() as u64;
    assert_eq!(
        rig.relay.room(&ROOM).unwrap().stored_bytes().0,
        before - pruned + snapshot(0x51).len() as u64
    );
    let out = rig.send(
        writer,
        &ClientFrame::Snapshot {
            covers_seq: 2,
            envelope: snapshot(0x52),
        },
    );
    assert!(refused(&out, writer).is_none(), "{out:?}");
    rig.restart();
    let (conn, out) = rig.enter(&device(1), PROTOCOL_VERSION, 0);
    assert_eq!(
        records(&sends(&out, conn)),
        [
            ([0; 16], 2, RecordKind::Snapshot),
            (T1, 4, RecordKind::Snapshot),
            (T2, 3, RecordKind::Update),
        ],
        "the untagged snapshot, T1's snapshot, then T2's record it did not prune"
    );
    // A cursor after T1's snapshot gets neither snapshot.
    let (conn, out) = rig.enter(&device(1), PROTOCOL_VERSION, 4);
    assert_eq!(records(&sends(&out, conn)), []);
    // A zero tag is the untagged part: refused as a tagged snapshot.
    let out = rig.send(
        writer,
        &ClientFrame::TaggedSnapshotPart {
            tag: [0; 16],
            covers_seq: 4,
            index: 0,
            last: true,
            envelope: snapshot(0x53),
        },
    );
    assert_eq!(refused(&out, writer), Some(RefusalReason::Protocol));
}

/// Blobs: stored and answered `BlobStored`; `BlobGet` answers each tag in order, absent ones
/// empty; a replaced blob counts once; one over the limit is refused `too-large`.
#[test]
fn blobs_are_stored_replaced_and_read_in_order() {
    let (mut rig, writer) = Rig::founded();
    let blob = |fill: u8, len: usize| envelope(EnvelopeKind::Asset, None, fill, len);
    let before = rig.relay.room(&ROOM).unwrap().stored_bytes().0;
    let out = rig.send(
        writer,
        &ClientFrame::BlobPut {
            client_id: 7,
            tag: T2,
            envelope: blob(1, 100),
        },
    );
    assert_eq!(
        sends(&out, writer),
        [RelayFrame::BlobStored { client_id: 7 }]
    );
    let out = rig.send(
        writer,
        &ClientFrame::BlobPut {
            client_id: 8,
            tag: T2,
            envelope: blob(2, 50),
        },
    );
    assert_eq!(
        sends(&out, writer),
        [RelayFrame::BlobStored { client_id: 8 }]
    );
    assert_eq!(
        rig.relay.room(&ROOM).unwrap().stored_bytes().0,
        before + blob(2, 50).len() as u64,
        "the replaced blob's bytes went"
    );
    rig.restart();
    let (conn, _) = rig.enter(&device(1), PROTOCOL_VERSION, u64::MAX);
    let out = rig.send(
        conn,
        &ClientFrame::BlobGet {
            tags: vec![T1, T2, T1],
        },
    );
    assert_eq!(
        sends(&out, conn),
        [
            RelayFrame::Blob {
                tag: T1,
                envelope: None
            },
            RelayFrame::Blob {
                tag: T2,
                envelope: Some(blob(2, 50))
            },
            RelayFrame::Blob {
                tag: T1,
                envelope: None
            },
        ]
    );
    let big = vec![0; BLOB_ENVELOPE_MAX + 1];
    let out = rig.send(
        conn,
        &ClientFrame::BlobPut {
            client_id: 9,
            tag: T1,
            envelope: big,
        },
    );
    assert_eq!(refused(&out, conn), Some(RefusalReason::TooLarge));
    assert!(closed(&out, conn));
}

/// Quotas count tagged records, tagged snapshots and blobs: a blob over the room's quota is
/// `Nack{full}`, its growth only when it replaces one.
#[test]
fn a_blob_over_the_quota_is_nacked_full() {
    let (mut rig, writer) = Rig::founded();
    let used = rig.relay.room(&ROOM).unwrap().stored_bytes().0;
    let blob = envelope(EnvelopeKind::Asset, None, 1, 200);
    rig.relay.set_quotas(Quotas {
        room: Bytes(used + blob.len() as u64),
        total: None,
    });
    let out = rig.send(
        writer,
        &ClientFrame::BlobPut {
            client_id: 7,
            tag: T2,
            envelope: blob,
        },
    );
    assert_eq!(
        sends(&out, writer),
        [RelayFrame::BlobStored { client_id: 7 }]
    );
    let same = envelope(EnvelopeKind::Asset, None, 2, 200);
    let out = rig.send(
        writer,
        &ClientFrame::BlobPut {
            client_id: 8,
            tag: T2,
            envelope: same,
        },
    );
    assert!(
        sends(&out, writer).contains(&RelayFrame::BlobStored { client_id: 8 }),
        "{out:?}"
    );
    let other = envelope(EnvelopeKind::Asset, None, 3, 8);
    let out = rig.send(
        writer,
        &ClientFrame::BlobPut {
            client_id: 9,
            tag: T1,
            envelope: other,
        },
    );
    assert!(
        sends(&out, writer).contains(&RelayFrame::Nack {
            client_id: 9,
            reason: NackReason::Full
        }),
        "{out:?}"
    );
}

/// Criterion 41: in a tagged room a member of protocol 3 or 4 is refused `protocol` after its
/// `Proof`; a stranger gets what it gets in an untagged room; a protocol 4 connection open when
/// the room becomes tagged is refused and closed in the same step; a frame of 5 from a
/// connection of 4 is refused.
#[test]
fn old_clients_are_refused_in_a_tagged_room() {
    // Untagged: protocol 4 is admitted, and may not send a frame of 5.
    let mut rig = Rig::new();
    let (writer, _) = rig.enter(&device(1), PROTOCOL_VERSION, 0);
    let entry = genesis(&device(1), ROOM).encode().unwrap();
    rig.send(writer, &ClientFrame::Keyring { entry });
    let (old, out) = rig.enter(&device(1), 4, 0);
    assert!(refused(&out, old).is_none(), "{out:?}");
    let (older, out) = rig.enter(&device(1), 3, 0);
    assert!(refused(&out, older).is_none(), "{out:?}");
    let (stranger, untagged) = rig.enter(&device(9), 4, 0);
    let untagged = sends(&untagged, stranger);
    let (probe, _) = rig.enter(&device(1), 4, 0);
    let out = rig.send(probe, &ClientFrame::BlobGet { tags: vec![T1] });
    assert_eq!(refused(&out, probe), Some(RefusalReason::Protocol));

    // The first tagged write closes the open connections of 3 and 4 at once.
    let out = rig.send(
        writer,
        &ClientFrame::TaggedPush {
            client_id: 1,
            kind: RecordKind::Update,
            tag: T1,
            envelope: update(1),
        },
    );
    for conn in [old, older] {
        assert_eq!(
            refused(&out, conn),
            Some(RefusalReason::Protocol),
            "{out:?}"
        );
        assert!(closed(&out, conn));
    }
    assert!(refused(&out, writer).is_none());
    assert!(
        records(&sends(&out, old)).is_empty(),
        "nothing tagged reaches it"
    );

    rig.restart();
    for protocol in [3, 4] {
        let (conn, out) = rig.enter(&device(1), protocol, 0);
        assert_eq!(refused(&out, conn), Some(RefusalReason::Protocol));
        assert!(closed(&out, conn));
        assert!(
            !sends(&out, conn)
                .iter()
                .any(|f| matches!(f, RelayFrame::Welcome { .. })),
            "refused before Welcome"
        );
    }
    let (stranger, tagged) = rig.enter(&device(9), 4, 0);
    assert_eq!(
        sends(&tagged, stranger),
        untagged,
        "a stranger learns nothing of the mode"
    );
    let (conn, out) = rig.enter(&device(1), PROTOCOL_VERSION, 0);
    assert!(refused(&out, conn).is_none());
}

/// "Change address..." against a tagged room (criterion 41): the probe speaks protocol 5 in
/// subset mode, so a member reads the keyring and its genesis decides the same cloud; a device that
/// is not a member hears `NotHeld` as in any room (architect review 1 of c2, must 2).
#[test]
fn the_room_probe_finds_a_tagged_room_of_its_member() {
    use curvyo_crypto_core::keyring::encode_log;
    use curvyo_sync_core::{ProbeVerdict, RoomProbe};
    let (mut rig, _) = Rig::founded();
    let log = encode_log(&[genesis(&device(1), ROOM)]).unwrap();
    for (who, verdict) in [
        (device(1), ProbeVerdict::SameCloud),
        (device(9), ProbeVerdict::NotHeld),
    ] {
        let mut probe = RoomProbe::new(ROOM, who, &log).unwrap();
        let conn = rig.relay.connect();
        let mut outbox = vec![probe.first_frame()];
        let mut entries = 0;
        while !outbox.is_empty() {
            let bytes = outbox.remove(0);
            let out = rig.relay.receive(conn, &bytes, NOW, [9; 32]);
            for frame in sends(&rig.store.settle(out), conn) {
                entries += usize::from(matches!(frame, RelayFrame::Keyring { .. }));
                outbox.extend(probe.receive(&frame.encode()));
            }
        }
        assert_eq!(probe.verdict(), Some(verdict));
        // The probe speaks protocol 5 (architect review 1 of c2, must 2): a member reads the
        // keyring and is judged by its genesis; a stranger reads nothing.
        assert_eq!(entries > 0, verdict == ProbeVerdict::SameCloud);
    }
}
