//! The relay's room rules at the frame level (ADR 0031 decisions 5, 6a, 10; `specs/0092`
//! criteria 4, 25, 27, 33, 38, 40): admission, keyring before records, gapless sequence,
//! envelope checks, snapshot replace and prune, removal, size limit, restore.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use curvyo_crypto_core::keyring::{Entry, Payload, RecipientWrap, Role};
use curvyo_crypto_core::{
    EnvelopeKind, EpochKey, IdentityKeys, InviteKey, Sealing, seal, wrap_epoch_key,
};
use curvyo_sync_core::{
    ClientFrame, ConnectionId, LimitConfig, Limits, MAX_MESSAGE_LEN, MemoryStore, Millis,
    NackReason, PROTOCOL_VERSION, RecordKind, RefusalReason, Relay, RelayFrame, RelayOutput,
    RestoreError, RoomId, RoomIndex, Source, StoreOp,
};
use std::ops::{Deref, DerefMut};
use support::{ROOM, device};

/// A relay with the store it writes to, as the server runs one: every store write is carried out
/// and a read is answered with its `Record` frames, right after the read in the outputs.
struct Rig {
    relay: Relay,
    store: MemoryStore,
}

impl Rig {
    fn new() -> Self {
        Self {
            relay: Relay::new(),
            store: MemoryStore::new(),
        }
    }

    /// The relay restarted on what the store holds (the server's startup scan).
    fn restarted(&self) -> Self {
        Self {
            relay: Relay::restore_index(self.store.indexes()).unwrap(),
            store: self.store.clone(),
        }
    }
}

impl Deref for Rig {
    type Target = Relay;

    fn deref(&self) -> &Relay {
        &self.relay
    }
}

impl DerefMut for Rig {
    fn deref_mut(&mut self) -> &mut Relay {
        &mut self.relay
    }
}

const NOW: Millis = Millis(1_800_000_000_000);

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

fn envelope(kind: EnvelopeKind, room: RoomId, signer: Option<&IdentityKeys>, n: u8) -> Vec<u8> {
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
        [n; 24],
        b"sealed bytes",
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

fn stores(out: &[RelayOutput]) -> usize {
    out.iter()
        .filter(|o| matches!(o, RelayOutput::Store(_)))
        .count()
}

fn refused(out: &[RelayOutput], to: ConnectionId) -> Option<RefusalReason> {
    sends(out, to).iter().find_map(|f| match f {
        RelayFrame::Refused { reason } => Some(*reason),
        _ => None,
    })
}

fn send(relay: &mut Rig, conn: ConnectionId, frame: &ClientFrame) -> Vec<RelayOutput> {
    let out = relay.receive(conn, &frame.encode(), NOW, [9; 32]);
    relay.store.settle(out)
}

/// Hello and proof for `who`; returns the outputs of the proof.
fn handshake(
    relay: &mut Rig,
    who: &IdentityKeys,
    room: RoomId,
    since: u64,
) -> (ConnectionId, Vec<RelayOutput>) {
    let conn = relay.connect();
    let out = send(
        relay,
        conn,
        &ClientFrame::Hello {
            protocol: PROTOCOL_VERSION,
            room,
            since_seq: since,
            identity: who.identity().member,
        },
    );
    let Some(RelayFrame::Challenge { nonce }) = sends(&out, conn).first().cloned() else {
        panic!("a challenge");
    };
    let mut message = b"curvyo-relay-v1".to_vec();
    message.extend_from_slice(&room.0);
    message.extend_from_slice(&nonce);
    let out = send(
        relay,
        conn,
        &ClientFrame::Proof {
            signature: who.sign(&message),
        },
    );
    (conn, out)
}

/// A relay holding `ROOM` created by device 1, connected as `conn`.
fn room_with_admin() -> (Rig, ConnectionId, Entry) {
    let mut relay = Rig::new();
    let admin = device(1);
    let (conn, out) = handshake(&mut relay, &admin, ROOM, 0);
    assert!(
        sends(&out, conn).is_empty(),
        "a stranger waits for its genesis"
    );
    let g = genesis(&admin, ROOM);
    let out = send(
        &mut relay,
        conn,
        &ClientFrame::Keyring {
            entry: g.encode().unwrap(),
        },
    );
    assert!(matches!(
        sends(&out, conn)[0],
        RelayFrame::Welcome { head_seq: 0, .. }
    ));
    assert_eq!(stores(&out), 1);
    (relay, conn, g)
}

#[test]
fn a_genesis_creates_the_room_and_a_member_is_admitted_on_its_proof() {
    let (mut relay, conn, g) = room_with_admin();
    for n in 1..=3 {
        let out = send(
            &mut relay,
            conn,
            &ClientFrame::Push {
                client_id: n,
                kind: RecordKind::Update,
                envelope: envelope(EnvelopeKind::Update, ROOM, None, u8::try_from(n).unwrap()),
            },
        );
        assert_eq!(
            sends(&out, conn),
            vec![RelayFrame::Ack {
                client_id: n,
                seq: n
            }]
        );
    }
    // The same identity again, with cursor 1: welcome, keyring, records 2 and 3, the peer.
    let (again, out) = handshake(&mut relay, &device(1), ROOM, 1);
    let frames = sends(&out, again);
    assert!(matches!(
        frames[0],
        RelayFrame::Welcome {
            head_seq: 3,
            snapshot_seq: 0,
            ..
        }
    ));
    // Protocol 4: the usage follows the welcome (plan task Q1).
    assert!(matches!(frames[1], RelayFrame::Usage { .. }));
    assert_eq!(
        frames[2],
        RelayFrame::Keyring {
            entry: g.encode().unwrap()
        }
    );
    assert!(matches!(frames[3], RelayFrame::Record { seq: 2, .. }));
    assert!(matches!(frames[4], RelayFrame::Record { seq: 3, .. }));
    assert_eq!(
        frames[5],
        RelayFrame::Peer {
            connection: conn,
            identity: Some(device(1).identity().member)
        }
    );
    assert_eq!(
        sends(&out, conn),
        vec![RelayFrame::Peer {
            connection: again,
            identity: Some(device(1).identity().member)
        }]
    );
    let room = relay.room(&ROOM).unwrap();
    assert_eq!(
        room.index()
            .records
            .iter()
            .map(|r| r.seq)
            .collect::<Vec<_>>(),
        vec![1, 2, 3]
    );
    // Leaving is reported to the others.
    let out = relay.disconnect(again);
    assert_eq!(
        sends(&out, conn),
        vec![RelayFrame::Peer {
            connection: again,
            identity: None
        }]
    );
}

#[test]
fn handshake_errors_are_refused() {
    let (mut relay, _, _) = room_with_admin();
    let conn = relay.connect();
    let out = send(&mut relay, conn, &ClientFrame::Ping);
    assert_eq!(refused(&out, conn), Some(RefusalReason::Protocol));
    let conn = relay.connect();
    let out = send(
        &mut relay,
        conn,
        &ClientFrame::Hello {
            protocol: PROTOCOL_VERSION + 1,
            room: ROOM,
            since_seq: 0,
            identity: device(1).identity().member,
        },
    );
    assert_eq!(refused(&out, conn), Some(RefusalReason::Protocol));
    // A proof by another key than the one named.
    let conn = relay.connect();
    send(
        &mut relay,
        conn,
        &ClientFrame::Hello {
            protocol: PROTOCOL_VERSION,
            room: ROOM,
            since_seq: 0,
            identity: device(1).identity().member,
        },
    );
    let out = send(
        &mut relay,
        conn,
        &ClientFrame::Proof {
            signature: device(2).sign(b"x"),
        },
    );
    assert_eq!(refused(&out, conn), Some(RefusalReason::NotAMember));
    assert!(out.contains(&RelayOutput::Close { connection: conn }));
}

/// Criterion 27: an identity that is not a member gets nothing but a refusal, whatever it sends.
#[test]
fn a_stranger_gets_nothing_but_a_refusal() {
    let (mut relay, _, g) = room_with_admin();
    let stranger = device(9);
    let (conn, out) = handshake(&mut relay, &stranger, ROOM, 0);
    assert_eq!(sends(&out, conn), [] as [curvyo_sync_core::RelayFrame; 0]);
    let out = send(
        &mut relay,
        conn,
        &ClientFrame::Push {
            client_id: 1,
            kind: RecordKind::Update,
            envelope: envelope(EnvelopeKind::Update, ROOM, None, 1),
        },
    );
    assert_eq!(
        sends(&out, conn),
        vec![RelayFrame::Refused {
            reason: RefusalReason::NotAMember
        }]
    );
    // A genesis for an existing room, or a claim of an invite that does not exist.
    for entry in [genesis(&stranger, ROOM), claim(&stranger, &[&g], 5)] {
        let (conn, _) = handshake(&mut relay, &stranger, ROOM, 0);
        let out = send(
            &mut relay,
            conn,
            &ClientFrame::Keyring {
                entry: entry.encode().unwrap(),
            },
        );
        assert_eq!(refused(&out, conn), Some(RefusalReason::NotAMember));
        assert_eq!(stores(&out), 0);
    }
}

fn claim(joiner: &IdentityKeys, parents: &[&Entry], n: u8) -> Entry {
    let invite = InviteKey::from_seed(&[n; 32]).unwrap();
    Entry::sign(
        parents.iter().map(|e| e.try_hash().unwrap()).collect(),
        joiner,
        Payload::ClaimInvite {
            invite_id: invite.invite_id(),
            identity: joiner.identity(),
            proof: invite.claim_proof(ROOM.document_id(), &joiner.identity()),
        },
    )
    .unwrap()
}

/// Criteria 3 and 4: a probe with a valid invite proof receives the keyring only; the claim on
/// its heads admits; a second claim is `used`, an expired invite `expired`.
#[test]
fn invites_admit_once_and_until_they_expire() {
    let (mut relay, admin_conn, g) = room_with_admin();
    let admin = device(1);
    let invite = |n: u8, expires: u64| {
        Entry::sign(
            vec![g.try_hash().unwrap()],
            &admin,
            Payload::AddPendingInvite {
                invite_id: InviteKey::from_seed(&[n; 32]).unwrap().invite_id(),
                role: Role::Member,
                expires,
            },
        )
        .unwrap()
    };
    let open = invite(5, NOW.unix_seconds() + 60);
    let stale = invite(6, NOW.unix_seconds());
    for entry in [&open, &stale] {
        send(
            &mut relay,
            admin_conn,
            &ClientFrame::Keyring {
                entry: entry.encode().unwrap(),
            },
        );
    }
    let b = device(2);
    let (conn, _) = handshake(&mut relay, &b, ROOM, 0);
    let probe = claim(&b, &[], 5);
    let out = send(
        &mut relay,
        conn,
        &ClientFrame::Keyring {
            entry: probe.encode().unwrap(),
        },
    );
    let frames = sends(&out, conn);
    assert_eq!(frames.len(), 3, "the keyring only");
    assert!(
        frames
            .iter()
            .all(|f| matches!(f, RelayFrame::Keyring { .. }))
    );
    assert_eq!(stores(&out), 0);
    let real = claim(&b, &[&open, &stale], 5);
    let out = send(
        &mut relay,
        conn,
        &ClientFrame::Keyring {
            entry: real.encode().unwrap(),
        },
    );
    assert!(matches!(sends(&out, conn)[0], RelayFrame::Welcome { .. }));
    assert_eq!(
        sends(&out, admin_conn)[0],
        RelayFrame::Keyring {
            entry: real.encode().unwrap()
        }
    );
    let c = device(3);
    let (conn, _) = handshake(&mut relay, &c, ROOM, 0);
    let out = send(
        &mut relay,
        conn,
        &ClientFrame::Keyring {
            entry: claim(&c, &[], 5).encode().unwrap(),
        },
    );
    assert_eq!(refused(&out, conn), Some(RefusalReason::Used));
    let (conn, _) = handshake(&mut relay, &c, ROOM, 0);
    let out = send(
        &mut relay,
        conn,
        &ClientFrame::Keyring {
            entry: claim(&c, &[], 6).encode().unwrap(),
        },
    );
    assert_eq!(refused(&out, conn), Some(RefusalReason::Expired));
}

/// Pushes and snapshots are checked against the room: kind, document and a known key id.
#[test]
fn envelopes_of_another_kind_room_or_key_are_refused() {
    let other = RoomId([0xee; 16]);
    let bad = [
        envelope(EnvelopeKind::Presence, ROOM, None, 1),
        envelope(EnvelopeKind::Update, other, None, 1),
        {
            let foreign = EpochKey::from_bytes([3; 32]);
            seal(
                &Sealing {
                    kind: EnvelopeKind::Update,
                    epoch: 0,
                    key: &foreign,
                    document_id: ROOM.document_id(),
                    sender_peer: 1,
                    signer: None,
                },
                [1; 24],
                b"x",
            )
            .unwrap()
        },
    ];
    for envelope in bad {
        let (mut relay, conn, _) = room_with_admin();
        let out = send(
            &mut relay,
            conn,
            &ClientFrame::Push {
                client_id: 1,
                kind: RecordKind::Update,
                envelope,
            },
        );
        assert_eq!(refused(&out, conn), Some(RefusalReason::Protocol));
        assert_eq!(relay.room(&ROOM).unwrap().head_seq(), 0);
    }
}

/// Decision 10: a signed snapshot replaces the stored one and prunes the records it covers; a
/// newcomer receives it first; one beyond the head or unsigned is refused.
#[test]
fn snapshots_replace_and_prune() {
    let (mut relay, conn, _) = room_with_admin();
    let admin = device(1);
    for n in 1..=4u8 {
        send(
            &mut relay,
            conn,
            &ClientFrame::Push {
                client_id: u64::from(n),
                kind: RecordKind::Update,
                envelope: envelope(EnvelopeKind::Update, ROOM, None, n),
            },
        );
    }
    let snapshot = envelope(EnvelopeKind::Snapshot, ROOM, Some(&admin), 9);
    let out = send(
        &mut relay,
        conn,
        &ClientFrame::Snapshot {
            covers_seq: 3,
            envelope: snapshot.clone(),
        },
    );
    assert!(out.iter().any(|o| matches!(
        o,
        RelayOutput::Store(StoreOp::Snapshot { covers_seq: 3, .. })
    )));
    let room = relay.room(&ROOM).unwrap();
    assert_eq!(room.snapshot_seq(), 3);
    assert_eq!(
        room.index()
            .records
            .iter()
            .map(|r| r.seq)
            .collect::<Vec<_>>(),
        vec![4]
    );
    let (fresh, out) = handshake(&mut relay, &admin, ROOM, 0);
    let records: Vec<_> = sends(&out, fresh)
        .into_iter()
        .filter_map(|f| match f {
            RelayFrame::Record { seq, kind, .. } => Some((seq, kind)),
            _ => None,
        })
        .collect();
    assert_eq!(
        records,
        vec![(3, RecordKind::Snapshot), (4, RecordKind::Update)]
    );
    let out = send(
        &mut relay,
        conn,
        &ClientFrame::Snapshot {
            covers_seq: 9,
            envelope: snapshot,
        },
    );
    assert_eq!(refused(&out, conn), Some(RefusalReason::Protocol));
    let (conn, _) = handshake(&mut relay, &admin, ROOM, 4);
    let unsigned = envelope(EnvelopeKind::Update, ROOM, None, 3);
    let out = send(
        &mut relay,
        conn,
        &ClientFrame::Snapshot {
            covers_seq: 4,
            envelope: unsigned,
        },
    );
    assert_eq!(refused(&out, conn), Some(RefusalReason::Protocol));
}

/// `specs/0097` criteria 20, 26 and 33, ADR 0041 decision 6: the return check's cursor
/// `u64::MAX` gets `Welcome`, the keyring and the peers, no snapshot and no record, with no
/// relay change.
#[test]
fn a_return_check_cursor_gets_the_keyring_and_no_content() {
    let (mut relay, conn, g) = room_with_admin();
    let admin = device(1);
    for n in 1..=4u8 {
        send(
            &mut relay,
            conn,
            &ClientFrame::Push {
                client_id: u64::from(n),
                kind: RecordKind::Update,
                envelope: envelope(EnvelopeKind::Update, ROOM, None, n),
            },
        );
    }
    send(
        &mut relay,
        conn,
        &ClientFrame::Snapshot {
            covers_seq: 3,
            envelope: envelope(EnvelopeKind::Snapshot, ROOM, Some(&admin), 9),
        },
    );
    let (check, out) = handshake(&mut relay, &admin, ROOM, u64::MAX);
    let frames = sends(&out, check);
    assert!(matches!(frames[0], RelayFrame::Welcome { head_seq: 4, .. }));
    assert!(matches!(frames[1], RelayFrame::Usage { .. }));
    assert_eq!(
        frames[2..],
        [
            RelayFrame::Keyring {
                entry: g.encode().unwrap()
            },
            RelayFrame::Peer {
                connection: conn,
                identity: Some(admin.identity().member)
            }
        ]
    );
    assert_eq!(stores(&out), 0);
}

/// Presence is relayed to the others and never stored.
#[test]
fn awareness_is_relayed_and_never_stored() {
    let (mut relay, conn, _) = room_with_admin();
    let (other, _) = handshake(&mut relay, &device(1), ROOM, 0);
    let presence = envelope(EnvelopeKind::Presence, ROOM, None, 4);
    let out = send(
        &mut relay,
        conn,
        &ClientFrame::Awareness {
            envelope: presence.clone(),
        },
    );
    assert_eq!(stores(&out), 0);
    assert_eq!(
        sends(&out, other),
        vec![RelayFrame::Awareness {
            connection: conn,
            envelope: presence
        }]
    );
    assert_eq!(sends(&out, conn), [] as [curvyo_sync_core::RelayFrame; 0]);
}

/// Criterion 25 (`too-large`): a message over 64 MiB is refused and the connection closed.
#[test]
fn a_message_over_64_mib_is_refused() {
    let (mut relay, conn, _) = room_with_admin();
    let mut bytes = vec![0; MAX_MESSAGE_LEN + 1];
    bytes[0] = 0x04;
    let out = relay.receive(conn, &bytes, NOW, [0; 32]);
    assert_eq!(refused(&out, conn), Some(RefusalReason::TooLarge));
    assert!(out.contains(&RelayOutput::Close { connection: conn }));
}

/// Criteria 20 and 38: a relay restored from its store holds the same room, head and keyring;
/// a damaged store is refused.
#[test]
fn a_restored_relay_continues_the_sequence() {
    let (mut relay, conn, _) = room_with_admin();
    for n in 1..=2u8 {
        send(
            &mut relay,
            conn,
            &ClientFrame::Push {
                client_id: u64::from(n),
                kind: RecordKind::Asset,
                envelope: envelope(EnvelopeKind::Asset, ROOM, None, n),
            },
        );
    }
    let stored = relay.store.indexes();
    let mut restored = relay.restarted();
    assert_eq!(restored.room(&ROOM).unwrap().head_seq(), 2);
    assert_eq!(restored.store.indexes(), stored);
    assert_eq!(vec![restored.room(&ROOM).unwrap().index()], stored);
    let (conn, _) = handshake(&mut restored, &device(1), ROOM, 2);
    let out = send(
        &mut restored,
        conn,
        &ClientFrame::Push {
            client_id: 1,
            kind: RecordKind::Update,
            envelope: envelope(EnvelopeKind::Update, ROOM, None, 3),
        },
    );
    assert_eq!(
        sends(&out, conn),
        vec![RelayFrame::Ack {
            client_id: 1,
            seq: 3
        }]
    );
    let mut damaged = stored.clone();
    damaged[0].keyring[0][5] ^= 1;
    assert_eq!(
        Relay::restore_index(damaged).err(),
        Some(RestoreError::DamagedKeyring)
    );
    let mut unordered = stored;
    unordered[0].records.reverse();
    assert_eq!(
        Relay::restore_index(unordered).err(),
        Some(RestoreError::DamagedLog)
    );
    let empty = RoomIndex {
        room: ROOM,
        keyring: Vec::new(),
        snapshot: None,
        records: Vec::new(),
        streams: Vec::new(),
        blobs: Vec::new(),
    };
    assert_eq!(
        Relay::restore_index(vec![empty]).err(),
        Some(RestoreError::DamagedKeyring)
    );
}

// ------------------------------------------------- snapshot parts (ADR 0037 decision 7, protocol 2)

fn part(covers_seq: u64, index: u32, last: bool, n: u8) -> ClientFrame {
    ClientFrame::SnapshotPart {
        covers_seq,
        index,
        last,
        envelope: envelope(EnvelopeKind::Snapshot, ROOM, Some(&device(1)), n),
    }
}

fn snapshot_records(out: &[RelayOutput], to: ConnectionId) -> Vec<(u64, RecordKind, Vec<u8>)> {
    sends(out, to)
        .into_iter()
        .filter_map(|f| match f {
            RelayFrame::Record {
                seq,
                kind,
                envelope,
            } => Some((seq, kind, envelope)),
            _ => None,
        })
        .collect()
}

fn pushed(relay: &mut Rig, conn: ConnectionId, count: u8) {
    for n in 1..=count {
        send(
            relay,
            conn,
            &ClientFrame::Push {
                client_id: u64::from(n),
                kind: RecordKind::Update,
                envelope: envelope(EnvelopeKind::Update, ROOM, None, n),
            },
        );
    }
}

/// Parts are staged until the last; then they replace the snapshot, the covered records are
/// pruned, and a newcomer receives the parts as consecutive snapshot records.
#[test]
fn snapshot_parts_are_staged_and_swapped_in_on_the_last() {
    let (mut relay, conn, _) = room_with_admin();
    pushed(&mut relay, conn, 4);
    let out = send(&mut relay, conn, &part(3, 0, false, 20));
    assert!(out.iter().any(|o| matches!(
        o,
        RelayOutput::Store(StoreOp::SnapshotPart {
            covers_seq: 3,
            index: 0,
            ..
        })
    )));
    assert_eq!(relay.room(&ROOM).unwrap().snapshot_seq(), 0);
    assert_eq!(relay.room(&ROOM).unwrap().index().records.len(), 4);
    let out = send(&mut relay, conn, &part(3, 1, true, 21));
    assert!(out.iter().any(|o| matches!(
        o,
        RelayOutput::Store(StoreOp::SnapshotParts {
            covers_seq: 3,
            count: 2,
            ..
        })
    )));
    let room = relay.room(&ROOM).unwrap();
    assert_eq!(room.snapshot_seq(), 3);
    assert_eq!(
        room.index()
            .records
            .iter()
            .map(|r| r.seq)
            .collect::<Vec<_>>(),
        vec![4]
    );
    let (fresh, out) = handshake(&mut relay, &device(1), ROOM, 0);
    let records = snapshot_records(&out, fresh);
    let ClientFrame::SnapshotPart {
        envelope: first, ..
    } = part(3, 0, false, 20)
    else {
        unreachable!()
    };
    let ClientFrame::SnapshotPart {
        envelope: second, ..
    } = part(3, 1, true, 21)
    else {
        unreachable!()
    };
    assert_eq!(
        records,
        vec![
            (3, RecordKind::Snapshot, first),
            (3, RecordKind::Snapshot, second),
            (
                4,
                RecordKind::Update,
                envelope(EnvelopeKind::Update, ROOM, None, 4)
            ),
        ]
    );
}

/// A part out of order, unsigned, of another kind or beyond the head is refused.
#[test]
fn snapshot_parts_out_of_order_or_unsigned_are_refused() {
    let (mut relay, conn, _) = room_with_admin();
    pushed(&mut relay, conn, 2);
    let out = send(&mut relay, conn, &part(2, 1, true, 20));
    assert_eq!(refused(&out, conn), Some(RefusalReason::Protocol));
    let (conn, _) = handshake(&mut relay, &device(1), ROOM, 2);
    let out = send(&mut relay, conn, &part(9, 0, true, 20));
    assert_eq!(refused(&out, conn), Some(RefusalReason::Protocol));
    let (conn, _) = handshake(&mut relay, &device(1), ROOM, 2);
    let unsigned = ClientFrame::SnapshotPart {
        covers_seq: 2,
        index: 0,
        last: true,
        // A snapshot envelope cannot be sealed unsigned; an update in its place is refused alike.
        envelope: envelope(EnvelopeKind::Update, ROOM, None, 20),
    };
    assert_eq!(
        refused(&send(&mut relay, conn, &unsigned), conn),
        Some(RefusalReason::Protocol)
    );
    let (conn, _) = handshake(&mut relay, &device(1), ROOM, 2);
    send(&mut relay, conn, &part(2, 0, false, 20));
    let out = send(&mut relay, conn, &part(1, 1, true, 21));
    assert_eq!(refused(&out, conn), Some(RefusalReason::Protocol));
    assert_eq!(relay.room(&ROOM).unwrap().snapshot_seq(), 0);
}

/// A new part 0 starts the staging over; a complete snapshot older than the stored one is
/// dropped and the stored one stays (only the highest complete `covers_seq` is kept).
#[test]
fn only_the_newest_complete_snapshot_is_kept() {
    let (mut relay, conn, _) = room_with_admin();
    pushed(&mut relay, conn, 4);
    send(&mut relay, conn, &part(2, 0, false, 20));
    send(&mut relay, conn, &part(4, 0, false, 30));
    send(&mut relay, conn, &part(4, 1, true, 31));
    assert_eq!(relay.room(&ROOM).unwrap().snapshot_seq(), 4);
    send(&mut relay, conn, &part(3, 0, false, 40));
    let out = send(&mut relay, conn, &part(3, 1, true, 41));
    assert!(
        out.iter()
            .any(|o| matches!(o, RelayOutput::Store(StoreOp::DropStagedParts { .. })))
    );
    assert_eq!(relay.room(&ROOM).unwrap().snapshot_seq(), 4);
    let (fresh, out) = handshake(&mut relay, &device(1), ROOM, 0);
    assert_eq!(snapshot_records(&out, fresh).len(), 2);
}

/// Two members upload multi-part snapshots at once: the parts of the one that started second are
/// dropped without a refusal, neither connection is closed, and exactly one complete snapshot
/// is kept. Once the first upload is done, the other member can upload again.
#[test]
fn concurrent_part_uploads_keep_one_snapshot_and_refuse_nobody() {
    let (mut relay, first, _) = room_with_admin();
    pushed(&mut relay, first, 4);
    let (second, _) = handshake(&mut relay, &device(1), ROOM, 4);
    let outs = vec![
        send(&mut relay, first, &part(3, 0, false, 20)),
        send(&mut relay, second, &part(4, 0, false, 30)),
        send(&mut relay, first, &part(3, 1, false, 21)),
        send(&mut relay, second, &part(4, 1, false, 31)),
        send(&mut relay, first, &part(3, 2, true, 22)),
        send(&mut relay, second, &part(4, 2, true, 32)),
    ];
    for out in &outs {
        assert_eq!(refused(out, first), None);
        assert_eq!(refused(out, second), None);
        assert!(!out.iter().any(|o| matches!(o, RelayOutput::Close { .. })));
    }
    let swaps = outs
        .iter()
        .flatten()
        .filter(|o| matches!(o, RelayOutput::Store(StoreOp::SnapshotParts { .. })))
        .count();
    assert_eq!(swaps, 1);
    assert_eq!(relay.room(&ROOM).unwrap().snapshot_seq(), 3);
    let (fresh, out) = handshake(&mut relay, &device(1), ROOM, 0);
    let parts = snapshot_records(&out, fresh)
        .into_iter()
        .filter(|(_, kind, _)| *kind == RecordKind::Snapshot)
        .count();
    assert_eq!(parts, 3, "the first upload's parts");
    // The second member's next upload is staged normally.
    send(&mut relay, second, &part(4, 0, false, 40));
    let out = send(&mut relay, second, &part(4, 1, true, 41));
    assert_eq!(refused(&out, second), None);
    assert_eq!(relay.room(&ROOM).unwrap().snapshot_seq(), 4);
}

/// An unfinished upload is dropped when its connection leaves, so another member can stage.
#[test]
fn an_upload_ends_with_its_connection() {
    let (mut relay, first, _) = room_with_admin();
    pushed(&mut relay, first, 2);
    let (second, _) = handshake(&mut relay, &device(1), ROOM, 2);
    send(&mut relay, first, &part(2, 0, false, 20));
    let out = relay.disconnect(first);
    assert!(
        out.iter()
            .any(|o| matches!(o, RelayOutput::Store(StoreOp::DropStagedParts { .. })))
    );
    send(&mut relay, second, &part(2, 0, false, 30));
    let out = send(&mut relay, second, &part(2, 1, true, 31));
    assert_eq!(refused(&out, second), None);
    assert_eq!(relay.room(&ROOM).unwrap().snapshot_seq(), 2);
}

/// A restored relay serves a stored multi-part snapshot; a client of protocol 1 is still
/// admitted (protocol 2 only adds `SnapshotPart`).
#[test]
fn a_restored_relay_serves_its_parts_and_protocol_1_still_connects() {
    let (mut relay, conn, _) = room_with_admin();
    pushed(&mut relay, conn, 2);
    send(&mut relay, conn, &part(2, 0, false, 20));
    send(&mut relay, conn, &part(2, 1, true, 21));
    let stored = relay.store.rooms[&ROOM].clone();
    assert_eq!(stored.snapshot.as_ref().map(|(seq, _)| *seq), Some(2));
    assert_eq!(stored.snapshot_rest.len(), 1);
    let mut restored = relay.restarted();
    let conn = restored.connect();
    let out = send(
        &mut restored,
        conn,
        &ClientFrame::Hello {
            protocol: 1,
            room: ROOM,
            since_seq: 0,
            identity: device(1).identity().member,
        },
    );
    let Some(RelayFrame::Challenge { nonce }) = sends(&out, conn).first().cloned() else {
        panic!("a challenge for protocol 1");
    };
    let mut message = b"curvyo-relay-v1".to_vec();
    message.extend_from_slice(&ROOM.0);
    message.extend_from_slice(&nonce);
    let out = send(
        &mut restored,
        conn,
        &ClientFrame::Proof {
            signature: device(1).sign(&message),
        },
    );
    assert_eq!(snapshot_records(&out, conn).len(), 2);
}

/// A room where device 2 claimed invite 5 and was then removed; invite 6 is still open.
/// Returns the relay, the admin's connection and the entries in order.
fn room_with_removed_device() -> (Rig, ConnectionId, Vec<Entry>) {
    let (mut relay, admin_conn, g) = room_with_admin();
    let admin = device(1);
    let keyring = |relay: &mut Rig, entry: &Entry| {
        send(
            relay,
            admin_conn,
            &ClientFrame::Keyring {
                entry: entry.encode().unwrap(),
            },
        )
    };
    let invite = |n: u8| {
        Entry::sign(
            vec![g.try_hash().unwrap()],
            &admin,
            Payload::AddPendingInvite {
                invite_id: InviteKey::from_seed(&[n; 32]).unwrap().invite_id(),
                role: Role::Member,
                expires: NOW.unix_seconds() + 24 * 3600,
            },
        )
        .unwrap()
    };
    let own = invite(5);
    let open = invite(6);
    keyring(&mut relay, &own);
    keyring(&mut relay, &open);
    let b = device(2);
    let (conn, _) = handshake(&mut relay, &b, ROOM, 0);
    let first = claim(&b, &[&own, &open], 5);
    let out = send(
        &mut relay,
        conn,
        &ClientFrame::Keyring {
            entry: first.encode().unwrap(),
        },
    );
    assert!(matches!(sends(&out, conn)[0], RelayFrame::Welcome { .. }));
    let removal = Entry::sign(
        vec![first.try_hash().unwrap()],
        &admin,
        Payload::RemoveMember {
            member: b.identity().member,
        },
    )
    .unwrap();
    let out = keyring(&mut relay, &removal);
    assert_eq!(refused(&out, conn), Some(RefusalReason::Removed));
    relay.disconnect(conn);
    (relay, admin_conn, vec![g, own, open, first, removal])
}

/// Join rule review finding 1 (`specs/0105` adrs): a removed device that probes its own old,
/// already claimed invite within 24 hours is refused as removed and gets no keyring frame.
#[test]
fn a_removed_device_probing_its_claimed_invite_is_refused_as_removed() {
    let (mut relay, _, _) = room_with_removed_device();
    let (conn, out) = handshake(&mut relay, &device(2), ROOM, 0);
    assert_eq!(sends(&out, conn), []);
    let out = send(
        &mut relay,
        conn,
        &ClientFrame::Keyring {
            entry: claim(&device(2), &[], 5).encode().unwrap(),
        },
    );
    assert_eq!(refused(&out, conn), Some(RefusalReason::Removed));
    assert!(
        !sends(&out, conn)
            .iter()
            .any(|f| matches!(f, RelayFrame::Keyring { .. }))
    );
}

/// Finding 2: a backdated claim (built on heads from before its removal) is not admitted and
/// not stored, whether it claims its own used invite or a still open one.
#[test]
fn a_backdated_claim_of_a_removed_device_is_not_admitted_or_stored() {
    let (mut relay, admin_conn, entries) = room_with_removed_device();
    let [_, own, open, _, _] = &entries[..] else {
        panic!("five entries");
    };
    for (n, parents) in [(5, vec![own]), (6, vec![own, open])] {
        let (conn, _) = handshake(&mut relay, &device(2), ROOM, 0);
        let out = send(
            &mut relay,
            conn,
            &ClientFrame::Keyring {
                entry: claim(&device(2), &parents, n).encode().unwrap(),
            },
        );
        assert_eq!(
            refused(&out, conn),
            Some(RefusalReason::Removed),
            "invite {n}"
        );
        assert!(
            !sends(&out, conn)
                .iter()
                .any(|f| matches!(f, RelayFrame::Welcome { .. } | RelayFrame::Keyring { .. })),
            "invite {n}"
        );
        assert!(sends(&out, admin_conn).is_empty(), "invite {n}");
        assert_eq!(stores(&out), 0, "invite {n}");
    }
    assert_eq!(
        relay.room(&ROOM).unwrap().index().keyring.len(),
        entries.len()
    );
}

/// Finding 3 (c): the removed device still joins again by a fresh invite on the current heads.
#[test]
fn a_removed_device_is_admitted_by_a_fresh_invite_on_current_heads() {
    let (mut relay, admin_conn, entries) = room_with_removed_device();
    let fresh = Entry::sign(
        vec![entries[4].try_hash().unwrap()],
        &device(1),
        Payload::AddPendingInvite {
            invite_id: InviteKey::from_seed(&[7; 32]).unwrap().invite_id(),
            role: Role::Member,
            expires: NOW.unix_seconds() + 24 * 3600,
        },
    )
    .unwrap();
    send(
        &mut relay,
        admin_conn,
        &ClientFrame::Keyring {
            entry: fresh.encode().unwrap(),
        },
    );
    let (conn, _) = handshake(&mut relay, &device(2), ROOM, 0);
    let out = send(
        &mut relay,
        conn,
        &ClientFrame::Keyring {
            entry: claim(&device(2), &[], 7).encode().unwrap(),
        },
    );
    assert!(
        sends(&out, conn)
            .iter()
            .all(|f| matches!(f, RelayFrame::Keyring { .. }))
    );
    let out = send(
        &mut relay,
        conn,
        &ClientFrame::Keyring {
            entry: claim(&device(2), &[&fresh], 7).encode().unwrap(),
        },
    );
    assert!(matches!(sends(&out, conn)[0], RelayFrame::Welcome { .. }));
    assert!(
        relay
            .room(&ROOM)
            .unwrap()
            .keyring()
            .role(&device(2).identity().member)
            .is_some()
    );
}

// ------------------------------------------- the index (ADR 1zr0 decision 6, plan task A1, A2)

/// What a newcomer from `since` is served: each record as (seq, kind, length), from the frames
/// of the relay and the answers of its store to the relay's reads.
fn served(relay: &mut Rig, since: u64) -> Vec<(u64, RecordKind, u32)> {
    let (conn, out) = handshake(relay, &device(1), ROOM, since);
    let served = out
        .iter()
        .filter_map(|output| match output {
            RelayOutput::Send {
                connection,
                frame:
                    RelayFrame::Record {
                        seq,
                        kind,
                        envelope,
                    },
            } if *connection == conn => Some((*seq, *kind, u32::try_from(envelope.len()).unwrap())),
            _ => None,
        })
        .collect();
    relay.disconnect(conn);
    served
}

/// A1: a room restored from its index serves the same records, in the same order, as the room
/// that built it, for every cursor, and it keeps serving and storing after more pushes.
#[test]
fn a_room_restored_from_its_index_serves_what_the_original_served() {
    let (mut relay, conn, _) = room_with_admin();
    pushed(&mut relay, conn, 3);
    send(&mut relay, conn, &part(2, 0, false, 20));
    send(&mut relay, conn, &part(2, 1, true, 21));
    send(
        &mut relay,
        conn,
        &ClientFrame::Push {
            client_id: 9,
            kind: RecordKind::Asset,
            envelope: envelope(EnvelopeKind::Asset, ROOM, None, 9),
        },
    );
    let index = relay.room(&ROOM).unwrap().index();
    let mut restored = relay.restarted();
    assert_eq!(restored.room(&ROOM).unwrap().index(), index);
    for since in 0..=5 {
        assert_eq!(
            served(&mut restored, since),
            served(&mut relay, since),
            "since {since}"
        );
    }
    let (conn, _) = handshake(&mut restored, &device(1), ROOM, 4);
    let out = send(
        &mut restored,
        conn,
        &ClientFrame::Push {
            client_id: 10,
            kind: RecordKind::Update,
            envelope: envelope(EnvelopeKind::Update, ROOM, None, 10),
        },
    );
    assert!(out.iter().any(|o| matches!(
        o,
        RelayOutput::Store(StoreOp::Record { record, .. }) if record.seq == 5
    )));
    assert_eq!(restored.room(&ROOM).unwrap().index().records.len(), 3);
}

// ------------------------------------- limits and protocol 4 (ADR 17n3 decision 6, tasks A5, A6)

fn hello(protocol: u16, who: &IdentityKeys) -> ClientFrame {
    ClientFrame::Hello {
        protocol,
        room: ROOM,
        since_seq: 0,
        identity: who.identity().member,
    }
}

fn push(client_id: u64) -> ClientFrame {
    ClientFrame::Push {
        client_id,
        kind: RecordKind::Update,
        envelope: envelope(EnvelopeKind::Update, ROOM, None, 5),
    }
}

/// The room of `room_with_admin` in a relay with limits, the admin admitted under `protocol`.
fn limited_room(config: LimitConfig, protocol: u16) -> (Rig, ConnectionId) {
    let (relay, _, _) = room_with_admin();
    let mut relay = relay.restarted();
    relay.relay = relay.relay.with_limits(Limits::new(config));
    let admin = device(1);
    let conn = relay.connect_from(Source([1; 16]), NOW);
    assert!(!relay.is_refusing(conn));
    let out = send(&mut relay, conn, &hello(protocol, &admin));
    let Some(RelayFrame::Challenge { nonce }) = sends(&out, conn).first().cloned() else {
        panic!("a challenge");
    };
    let mut message = b"curvyo-relay-v1".to_vec();
    message.extend_from_slice(&ROOM.0);
    message.extend_from_slice(&nonce);
    let out = send(
        &mut relay,
        conn,
        &ClientFrame::Proof {
            signature: admin.sign(&message),
        },
    );
    assert!(matches!(
        sends(&out, conn).first(),
        Some(RelayFrame::Welcome { .. })
    ));
    (relay, conn)
}

/// Criterion 10: past the room's burst a protocol 4 push gets `Nack{rate}`, nothing is stored
/// and the connection stays; a protocol 3 client cannot read a `Nack` and is refused instead.
#[test]
fn a_push_over_the_rate_is_nacked_and_not_stored() {
    let config = LimitConfig {
        record_burst: 2,
        ..LimitConfig::default()
    };
    let (mut relay, conn) = limited_room(config, PROTOCOL_VERSION);
    for id in 1..=2 {
        assert_eq!(stores(&send(&mut relay, conn, &push(id))), 1);
    }
    let out = send(&mut relay, conn, &push(3));
    assert_eq!(stores(&out), 0);
    assert_eq!(
        sends(&out, conn),
        vec![RelayFrame::Nack {
            client_id: 3,
            reason: NackReason::Rate
        }]
    );
    assert_eq!(relay.room(&ROOM).unwrap().head_seq(), 2);
    let out = relay.receive(conn, &push(4).encode(), NOW.plus(10), [9; 32]);
    assert_eq!(stores(&out), 1, "the bucket refills: 100 per second");

    let (mut old, conn) = limited_room(config, 3);
    send(&mut old, conn, &push(1));
    send(&mut old, conn, &push(2));
    let out = send(&mut old, conn, &push(3));
    // Architect review B1: closed without a frame, so it reconnects and sends the push again.
    assert_eq!(sends(&out, conn), []);
    assert!(out.contains(&RelayOutput::Close { connection: conn }));
    assert_eq!(stores(&out), 0);
}

/// Criterion 9: the 17th unauthenticated connection of one source is refused with `Rate`
/// while another source is let in; criterion 8: one not admitted within 10 s is closed.
#[test]
fn strangers_are_counted_per_source_and_closed_after_10_s() {
    let mut relay = Rig::new();
    relay.relay = Relay::new().with_limits(Limits::new(LimitConfig::default()));
    let a = Source([0xa; 16]);
    let mut idle = Vec::new();
    for _ in 0..16 {
        let conn = relay.connect_from(a, NOW);
        assert!(!relay.is_refusing(conn));
        idle.push(conn);
    }
    // Over the limit: a protocol 4 `Hello` learns the reason, a protocol 3 one (which cannot
    // read it) and a silent connection are closed without a frame (fix round 2 of PR a1).
    let conn = relay.connect_from(a, NOW);
    let out = send(&mut relay, conn, &hello(PROTOCOL_VERSION, &device(6)));
    assert_eq!(refused(&out, conn), Some(RefusalReason::Rate));
    assert!(out.contains(&RelayOutput::Close { connection: conn }));
    let old = relay.connect_from(a, NOW);
    let out = send(&mut relay, old, &hello(3, &device(6)));
    assert_eq!(sends(&out, old), []);
    assert!(out.contains(&RelayOutput::Close { connection: old }));
    let silent = relay.connect_from(a, NOW);
    assert_eq!(relay.tick(NOW.plus(999), 0), []);
    assert_eq!(
        relay.tick(NOW.plus(1_000), 0),
        [RelayOutput::Close { connection: silent }]
    );
    let other = relay.connect_from(Source([0xb; 16]), NOW.plus(5_000));
    assert!(!relay.is_refusing(other));
    send(&mut relay, idle[0], &hello(PROTOCOL_VERSION, &device(5)));
    assert_eq!(relay.tick(NOW.plus(9_999), 0), []);
    let closed: Vec<ConnectionId> = relay
        .tick(NOW.plus(9_000), 1_000)
        .iter()
        .filter_map(|o| match o {
            RelayOutput::Close { connection } => Some(*connection),
            _ => None,
        })
        .collect();
    assert_eq!(
        closed, idle,
        "every idle one, the challenged one too, nothing else"
    );
    assert!(
        relay
            .tick(NOW.plus(15_000), 0)
            .contains(&RelayOutput::Close { connection: other })
    );
    let again = relay.connect_from(a, NOW.plus(15_000));
    assert!(
        !relay.is_refusing(again),
        "closing freed the source's places"
    );
}

/// Criterion 9: 30 bad proofs from one source refuse it for 60 s; another source is unaffected.
#[test]
fn thirty_bad_proofs_refuse_the_source() {
    let (relay, _, _) = room_with_admin();
    let mut relay = relay.restarted();
    relay.relay = relay.relay.with_limits(Limits::new(LimitConfig::default()));
    let x = Source([0x5; 16]);
    for _ in 0..30 {
        let conn = relay.connect_from(x, NOW);
        send(&mut relay, conn, &hello(PROTOCOL_VERSION, &device(1)));
        let out = send(&mut relay, conn, &ClientFrame::Proof { signature: [7; 64] });
        assert_eq!(refused(&out, conn), Some(RefusalReason::NotAMember));
    }
    let conn = relay.connect_from(x, NOW.plus(1));
    let out = send(&mut relay, conn, &hello(PROTOCOL_VERSION, &device(1)));
    assert_eq!(refused(&out, conn), Some(RefusalReason::Rate));
    let other = relay.connect_from(Source([0x6; 16]), NOW.plus(1));
    assert!(!relay.is_refusing(other));
    let later = relay.connect_from(x, NOW.plus(60_001));
    assert!(!relay.is_refusing(later));
}

/// Criterion 16: a failed store write of a push is rolled back to what the store holds; the
/// writer gets `Nack{store}`, the room serves reads and the next push stores under the same
/// sequence.
#[test]
fn a_failed_store_write_nacks_the_push_and_keeps_the_room() {
    let (relay, _, _) = room_with_admin();
    let mut relay = relay.restarted();
    let (conn, _) = handshake(&mut relay, &device(1), ROOM, 0);
    pushed(&mut relay, conn, 2);
    let on_disk = relay.room(&ROOM).unwrap().index();
    let out = send(&mut relay, conn, &push(3));
    assert!(
        out.iter()
            .any(|o| matches!(o, RelayOutput::Store(StoreOp::Record { .. })))
    );
    let out = relay.store_failed(ROOM, Some(on_disk.clone()));
    assert_eq!(
        sends(&out, conn),
        vec![RelayFrame::Nack {
            client_id: 3,
            reason: NackReason::Store
        }]
    );
    assert_eq!(relay.room(&ROOM).unwrap().index(), on_disk);
    assert_eq!(relay.room(&ROOM).unwrap().online().len(), 1);
    let (reader, out) = handshake(&mut relay, &device(1), ROOM, 0);
    assert!(out.iter().any(|o| matches!(
        o,
        RelayOutput::Store(StoreOp::Read { connection, reads, .. })
            if *connection == reader && reads.len() == 2
    )));
    let out = send(&mut relay, conn, &push(3));
    assert!(out.iter().any(|o| matches!(
        o,
        RelayOutput::Store(StoreOp::Record { record, .. }) if record.seq == 3
    )));
    // A genesis whose write failed leaves no room behind.
    let out = relay.store_failed(ROOM, None);
    assert!(relay.room(&ROOM).is_none());
    assert!(out.contains(&RelayOutput::Close { connection: conn }));
}
