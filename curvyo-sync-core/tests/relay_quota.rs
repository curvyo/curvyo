//! The relay's byte quotas at the frame level (plan task Q1, ADR 17n3 decision 6 and note
//! 2026-12-13, criterion 11): what counts, `Nack{full}`, snapshots that compact a full room,
//! keyring entries never refused, and the `Usage` frames. Every test starts a relay from the
//! store's index, as the server does.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use curvyo_crypto_core::keyring::{Entry, EpochWrap, Payload, RecipientWrap, Role};
use curvyo_crypto_core::{EnvelopeKind, EpochKey, IdentityKeys, Sealing, seal, wrap_epoch_key};
use curvyo_sync_core::{
    Bytes, ClientFrame, ConnectionId, MemoryStore, Millis, NackReason, PROTOCOL_VERSION, Quotas,
    ROOM_QUOTA_DEFAULT, RecordKind, Relay, RelayFrame, RelayOutput, RoomId, StoreOp,
    USAGE_INTERVAL_MS,
};
use support::{ROOM, device};

const NOW: Millis = Millis(1_800_000_000_000);
const OTHER: RoomId = RoomId([0xd1; 16]);

struct Rig {
    relay: Relay,
    store: MemoryStore,
}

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

/// An envelope of `len` plaintext bytes; its size is fixed by `len` alone.
fn envelope(
    kind: EnvelopeKind,
    room: RoomId,
    signer: Option<&IdentityKeys>,
    len: usize,
) -> Vec<u8> {
    let key = key();
    seal(
        &Sealing {
            kind,
            epoch: 0,
            key: &key,
            document_id: room.document_id(),
            sender_peer: 1,
            signer,
        },
        [3; 24],
        &vec![7; len],
    )
    .unwrap()
}

fn sends(out: &[RelayOutput], to: ConnectionId) -> Vec<RelayFrame> {
    out.iter()
        .filter_map(|o| match o {
            RelayOutput::Send { connection, frame } if *connection == to => Some(frame.clone()),
            _ => None,
        })
        .collect()
}

fn stores(out: &[RelayOutput]) -> Vec<StoreOp> {
    out.iter()
        .filter_map(|o| match o {
            RelayOutput::Store(op) => Some(op.clone()),
            _ => None,
        })
        .collect()
}

fn closed(out: &[RelayOutput], conn: ConnectionId) -> bool {
    out.contains(&RelayOutput::Close { connection: conn })
}

impl Rig {
    fn new() -> Self {
        Self {
            relay: Relay::restore_index(Vec::new()).unwrap(),
            store: MemoryStore::new(),
        }
    }

    fn at(&mut self, conn: ConnectionId, frame: &ClientFrame, now: Millis) -> Vec<RelayOutput> {
        let out = self.relay.receive(conn, &frame.encode(), now, [9; 32]);
        self.store.settle(out)
    }

    fn send(&mut self, conn: ConnectionId, frame: &ClientFrame) -> Vec<RelayOutput> {
        self.at(conn, frame, NOW)
    }

    /// Device 1 enters `room` under `protocol`, creating it with its genesis if it is new.
    fn enter(
        &mut self,
        room: RoomId,
        protocol: u16,
        now: Millis,
    ) -> (ConnectionId, Vec<RelayOutput>) {
        let admin = device(1);
        let conn = self.relay.connect();
        let out = self.at(
            conn,
            &ClientFrame::Hello {
                protocol,
                room,
                since_seq: 0,
                identity: admin.identity().member,
            },
            now,
        );
        let Some(RelayFrame::Challenge { nonce }) = sends(&out, conn).first().cloned() else {
            panic!("a challenge");
        };
        let mut message = b"curvyo-relay-v1".to_vec();
        message.extend_from_slice(&room.0);
        message.extend_from_slice(&nonce);
        let out = self.at(
            conn,
            &ClientFrame::Proof {
                signature: admin.sign(&message),
            },
            now,
        );
        if !sends(&out, conn).is_empty() {
            return (conn, out);
        }
        let entry = genesis(&admin, room).encode().unwrap();
        let out = self.at(conn, &ClientFrame::Keyring { entry }, now);
        (conn, out)
    }

    fn used(&self, room: RoomId) -> u64 {
        self.relay.room(&room).unwrap().stored_bytes().0
    }

    fn set_room_quota(&mut self, room: u64) {
        self.relay.set_quotas(Quotas {
            room: Bytes(room),
            total: None,
        });
    }
}

fn push(client_id: u64, room: RoomId, len: usize) -> ClientFrame {
    ClientFrame::Push {
        client_id,
        kind: RecordKind::Update,
        envelope: envelope(EnvelopeKind::Update, room, None, len),
    }
}

fn envelope_len(len: usize) -> u64 {
    envelope(EnvelopeKind::Update, ROOM, None, len).len() as u64
}

fn nack(client_id: u64) -> RelayFrame {
    RelayFrame::Nack {
        client_id,
        reason: NackReason::Full,
    }
}

/// What counts: the genesis entry, each live record's envelope and nothing else, the same
/// number after a restart from the index.
#[test]
fn a_room_counts_its_keyring_records_and_snapshot_parts() {
    let mut rig = Rig::new();
    let (conn, _) = rig.enter(ROOM, PROTOCOL_VERSION, NOW);
    let genesis_len = genesis(&device(1), ROOM).encode().unwrap().len() as u64;
    assert_eq!(rig.used(ROOM), genesis_len);
    rig.send(conn, &push(1, ROOM, 100));
    rig.send(conn, &push(2, ROOM, 50));
    assert_eq!(
        rig.used(ROOM),
        genesis_len + envelope_len(100) + envelope_len(50)
    );
    let snapshot = envelope(EnvelopeKind::Snapshot, ROOM, Some(&device(1)), 10);
    rig.send(
        conn,
        &ClientFrame::Snapshot {
            covers_seq: 1,
            envelope: snapshot.clone(),
        },
    );
    assert_eq!(
        rig.used(ROOM),
        genesis_len + envelope_len(50) + snapshot.len() as u64,
        "record 1 pruned, the snapshot counted"
    );
    let restarted = Relay::restore_index(rig.store.indexes()).unwrap();
    assert_eq!(
        restarted.room(&ROOM).unwrap().stored_bytes().0,
        rig.used(ROOM)
    );
    assert_eq!(restarted.stored_bytes().0, rig.used(ROOM));
}

/// Criterion 11: a push that does not fit is `Nack{full}`, stored and relayed nowhere; the room
/// stays at its head; one that does fit still lands; the quota is exact to the byte.
#[test]
fn a_push_over_the_quota_is_nacked_full_and_a_smaller_one_still_lands() {
    let mut rig = Rig::new();
    let (conn, _) = rig.enter(ROOM, PROTOCOL_VERSION, NOW);
    let (peer, _) = rig.enter(ROOM, PROTOCOL_VERSION, NOW);
    let big = envelope_len(500);
    let used = rig.used(ROOM);
    rig.set_room_quota(used + big + 10);
    let out = rig.send(conn, &push(1, ROOM, 500));
    assert!(matches!(
        sends(&out, conn)[0],
        RelayFrame::Ack {
            client_id: 1,
            seq: 1
        }
    ));
    let out = rig.send(conn, &push(2, ROOM, 500));
    assert_eq!(sends(&out, conn), vec![nack(2)]);
    assert_eq!(stores(&out), []);
    assert!(sends(&out, peer).is_empty(), "not relayed");
    assert!(!closed(&out, conn), "the connection stays");
    assert_eq!(rig.relay.room(&ROOM).unwrap().head_seq(), 1);
    // 10 bytes are left; an envelope of 11 more does not fit, the smallest envelope may.
    let small = envelope_len(0);
    assert!(
        small > 10,
        "the envelope's framing alone is over the headroom"
    );
    rig.set_room_quota(rig.used(ROOM) + small);
    let out = rig.send(peer, &push(1, ROOM, 0));
    assert!(matches!(
        sends(&out, peer)[0],
        RelayFrame::Ack {
            client_id: 1,
            seq: 2
        }
    ));
    assert_eq!(
        rig.used(ROOM),
        rig.relay.quotas().room.0,
        "exactly at the quota"
    );
    let out = rig.send(peer, &push(2, ROOM, 0));
    assert_eq!(sends(&out, peer), vec![nack(2)]);
}

/// A client of protocol 3 cannot read a `Nack`: a push over the quota closes it without a frame,
/// as `rate` and `store` do, and stores nothing.
#[test]
fn a_protocol_3_push_over_the_quota_closes_without_a_frame() {
    let mut rig = Rig::new();
    let (conn, _) = rig.enter(ROOM, 3, NOW);
    rig.set_room_quota(rig.used(ROOM));
    let out = rig.send(conn, &push(1, ROOM, 10));
    assert_eq!(sends(&out, conn), []);
    assert!(closed(&out, conn));
    assert_eq!(stores(&out), []);
}

/// The instance total counts every room: a room under its own quota is refused when the sum
/// would pass the total; unsetting the total frees it again.
#[test]
fn the_total_quota_counts_every_room() {
    let mut rig = Rig::new();
    let (a, _) = rig.enter(ROOM, PROTOCOL_VERSION, NOW);
    let (b, _) = rig.enter(OTHER, PROTOCOL_VERSION, NOW);
    let len = envelope_len(100);
    rig.relay.set_quotas(Quotas {
        room: Bytes(1_000_000),
        total: Some(Bytes(rig.relay.stored_bytes().0 + len)),
    });
    let out = rig.send(a, &push(1, ROOM, 100));
    assert!(matches!(sends(&out, a)[0], RelayFrame::Ack { .. }));
    let out = rig.send(b, &push(1, OTHER, 100));
    assert_eq!(
        sends(&out, b),
        vec![nack(1)],
        "the other room is under its own quota"
    );
    rig.relay.set_quotas(Quotas {
        room: Bytes(1_000_000),
        total: None,
    });
    let out = rig.send(b, &push(2, OTHER, 100));
    assert!(matches!(
        sends(&out, b)[0],
        RelayFrame::Ack { client_id: 2, .. }
    ));
}

/// A keyring entry is counted but never refused, in a room at its quota (a removal or rotation
/// must always land, ADR 0031 decision 6a).
#[test]
fn a_keyring_entry_is_never_refused_by_a_quota() {
    let mut rig = Rig::new();
    let (conn, _) = rig.enter(ROOM, PROTOCOL_VERSION, NOW);
    rig.set_room_quota(rig.used(ROOM));
    let admin = device(1);
    let me = device(2).identity();
    let wrap = wrap_epoch_key(&key(), 0, ROOM.document_id(), &me, [8; 32]).unwrap();
    let parent = genesis(&admin, ROOM).try_hash().unwrap();
    let add = Entry::sign(
        vec![parent],
        &admin,
        Payload::AddMember {
            identity: me,
            role: Role::Member,
            wraps: vec![EpochWrap { epoch: 0, wrap }],
        },
    )
    .unwrap();
    let before = rig.used(ROOM);
    let out = rig.send(
        conn,
        &ClientFrame::Keyring {
            entry: add.encode().unwrap(),
        },
    );
    assert_eq!(stores(&out).len(), 1, "stored");
    assert_eq!(rig.used(ROOM), before + add.encode().unwrap().len() as u64);
}

/// Lowering a quota below a room's use deletes nothing; the room only stops growing; raising it
/// resumes writing on the same connection, with no new pairing.
#[test]
fn a_lowered_quota_deletes_nothing_and_a_raised_one_resumes() {
    let mut rig = Rig::new();
    let (conn, _) = rig.enter(ROOM, PROTOCOL_VERSION, NOW);
    rig.send(conn, &push(1, ROOM, 100));
    let used = rig.used(ROOM);
    let stored = rig.store.indexes();
    rig.set_room_quota(1_000_000);
    rig.set_room_quota(used / 2);
    let out = rig.send(conn, &push(2, ROOM, 1));
    assert_eq!(sends(&out, conn), vec![nack(2)]);
    assert_eq!(rig.used(ROOM), used);
    assert_eq!(rig.store.indexes(), stored);
    rig.set_room_quota(used + 10_000);
    let out = rig.send(conn, &push(2, ROOM, 1));
    assert!(matches!(
        sends(&out, conn)[0],
        RelayFrame::Ack {
            client_id: 2,
            seq: 2
        }
    ));
}

/// A full room can compact: a snapshot that leaves the room no larger is admitted, one that
/// would make it larger is dropped with `Nack{client_id: 0, full}` and the stored snapshot and
/// records stay; a protocol 3 uploader gets nothing and stays connected.
#[test]
fn a_full_room_admits_a_compaction_and_refuses_growth() {
    let mut rig = Rig::new();
    let (conn, _) = rig.enter(ROOM, PROTOCOL_VERSION, NOW);
    let (old, _) = rig.enter(ROOM, 3, NOW);
    for id in 1..=3 {
        rig.send(conn, &push(id, ROOM, 400));
    }
    rig.set_room_quota(rig.used(ROOM));
    let used = rig.used(ROOM);
    let signer = device(1);
    let grows = envelope(EnvelopeKind::Snapshot, ROOM, Some(&signer), 2_000);
    let frame = |covers_seq, envelope: &Vec<u8>| ClientFrame::Snapshot {
        covers_seq,
        envelope: envelope.clone(),
    };
    let out = rig.send(conn, &frame(3, &grows));
    assert_eq!(sends(&out, conn), vec![nack(0)]);
    assert_eq!(stores(&out), []);
    assert_eq!(rig.used(ROOM), used);
    let out = rig.send(old, &frame(3, &grows));
    assert!(sends(&out, old).is_empty() && !closed(&out, old));
    assert_eq!(stores(&out), []);
    let small = envelope(EnvelopeKind::Snapshot, ROOM, Some(&signer), 100);
    let out = rig.send(conn, &frame(3, &small));
    assert!(matches!(
        stores(&out)[0],
        StoreOp::Snapshot { covers_seq: 3, .. }
    ));
    assert!(rig.used(ROOM) < used, "compacted");
    // Now larger than a snapshot covering nothing new: the same size is no larger, so admitted.
    let again = rig.send(conn, &frame(3, &small));
    assert_eq!(stores(&again).len(), 1);
}

/// The same for a multi-part snapshot: the last part decides; a refused one leaves
/// `SnapshotPart` then `DropStagedParts` in the store ops, and the old parts stay.
#[test]
fn a_multi_part_snapshot_is_admitted_or_dropped_at_its_last_part() {
    let mut rig = Rig::new();
    let (conn, _) = rig.enter(ROOM, PROTOCOL_VERSION, NOW);
    for id in 1..=2 {
        rig.send(conn, &push(id, ROOM, 400));
    }
    rig.set_room_quota(rig.used(ROOM));
    let used = rig.used(ROOM);
    let part = |index, last, len| ClientFrame::SnapshotPart {
        covers_seq: 2,
        index,
        last,
        envelope: envelope(EnvelopeKind::Snapshot, ROOM, Some(&device(1)), len),
    };
    let out = rig.send(conn, &part(0, false, 600));
    assert!(sends(&out, conn).is_empty(), "staged parts are not counted");
    let out = rig.send(conn, &part(1, true, 600));
    assert_eq!(sends(&out, conn), vec![nack(0)]);
    let ops = stores(&out);
    assert!(matches!(ops[0], StoreOp::SnapshotPart { index: 1, .. }));
    assert!(matches!(ops[1], StoreOp::DropStagedParts { .. }));
    assert_eq!(ops.len(), 2);
    assert_eq!(rig.used(ROOM), used);
    rig.send(conn, &part(0, false, 100));
    let out = rig.send(conn, &part(1, true, 100));
    assert!(matches!(
        stores(&out)[1],
        StoreOp::SnapshotParts { count: 2, .. }
    ));
    assert!(rig.used(ROOM) < used);
}

/// `Usage` follows `Welcome` on a protocol 4 connection with the room's bytes and its own quota,
/// never on a protocol 3 one.
#[test]
fn usage_follows_the_welcome_on_protocol_4_only() {
    let mut rig = Rig::new();
    let (conn, out) = rig.enter(ROOM, PROTOCOL_VERSION, NOW);
    let frames = sends(&out, conn);
    assert!(matches!(frames[0], RelayFrame::Welcome { .. }));
    assert_eq!(
        frames[1],
        RelayFrame::Usage {
            used: rig.used(ROOM),
            quota: ROOM_QUOTA_DEFAULT.0
        }
    );
    let (_, out) = rig.enter(ROOM, 3, NOW);
    assert!(
        !out.iter().any(|o| matches!(
            o,
            RelayOutput::Send {
                frame: RelayFrame::Usage { .. },
                ..
            }
        )),
        "protocol 3 never receives it"
    );
}

/// On the tick a changed `Usage` goes out at most once per minute per connection; nothing
/// changed, nothing sent; a raised quota is a change; a total never shows in it.
#[test]
fn usage_follows_a_change_at_most_once_a_minute() {
    let mut rig = Rig::new();
    let (conn, _) = rig.enter(ROOM, PROTOCOL_VERSION, NOW);
    let usage = |rig: &Rig| RelayFrame::Usage {
        used: rig.used(ROOM),
        quota: rig.relay.quotas().room.0,
    };
    let minute = NOW.plus(USAGE_INTERVAL_MS);
    assert!(rig.relay.tick(minute, 0).is_empty(), "nothing changed");
    rig.send(conn, &push(1, ROOM, 100));
    assert!(
        rig.relay
            .tick(NOW.plus(USAGE_INTERVAL_MS - 1), 0)
            .is_empty(),
        "too soon"
    );
    assert_eq!(sends(&rig.relay.tick(minute, 0), conn), vec![usage(&rig)]);
    assert_eq!(rig.relay.tick(minute.plus(USAGE_INTERVAL_MS), 0), []);
    rig.relay.set_quotas(Quotas {
        room: Bytes(5_000_000),
        total: Some(Bytes(9_000_000)),
    });
    let later = minute.plus(2 * USAGE_INTERVAL_MS);
    let out = rig.relay.tick(later, 0);
    assert_eq!(
        sends(&out, conn),
        vec![RelayFrame::Usage {
            used: rig.used(ROOM),
            quota: 5_000_000
        }]
    );
    assert_eq!(sends(&rig.relay.disconnect(conn), conn), []);
    assert!(
        rig.relay.tick(later.plus(USAGE_INTERVAL_MS), 0).is_empty(),
        "forgotten with the connection"
    );
}

/// c1 review item 7 (debt "a refused push goes out up to a minute after the quota was raised"):
/// a quota change is told every protocol 4 connection at the next tick, inside the minute, also
/// when its numbers did not change (an owner's quota is not one of them); then the minute rules
/// again.
#[test]
fn a_quota_change_is_told_every_connection_at_the_next_tick() {
    let mut rig = Rig::new();
    let (conn, _) = rig.enter(ROOM, PROTOCOL_VERSION, NOW);
    let (other, _) = rig.enter(ROOM, PROTOCOL_VERSION, NOW);
    rig.send(conn, &push(1, ROOM, 100));
    let soon = NOW.plus(1_000);
    rig.relay.set_quotas(Quotas {
        room: Bytes(5_000_000),
        total: None,
    });
    let out = rig.relay.tick(soon, 0);
    let usage = RelayFrame::Usage {
        used: rig.used(ROOM),
        quota: 5_000_000,
    };
    assert_eq!(sends(&out, conn), vec![usage.clone()]);
    assert_eq!(sends(&out, other), vec![usage]);
    assert!(rig.relay.tick(soon.plus(1_000), 0).is_empty(), "once");
    rig.relay.set_quotas(rig.relay.quotas());
    assert!(
        rig.relay.tick(soon.plus(2_000), 0).is_empty(),
        "the same quotas are no change"
    );
    rig.relay
        .set_owner_quotas(std::collections::BTreeMap::from([(
            curvyo_sync_core::Owner([3; 16]),
            Bytes(1_000),
        )]));
    let out = rig.relay.tick(soon.plus(3_000), 0);
    assert_eq!(sends(&out, conn).len(), 1, "an owner's quota changed");
    assert_eq!(sends(&out, other).len(), 1);
}
