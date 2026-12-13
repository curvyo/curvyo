//! Deleting a room at the frame level (plan task Q3, ADR 17n3 decision 7, criterion 12): only a
//! current admin's signature over this connection's own nonce deletes, every connection of the
//! room is told `deleted`, the id is never created again, and a failed store write brings the
//! room back. The signed bytes are built here by hand, byte by byte.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::collections::BTreeMap;

use curvyo_crypto_core::keyring::{Entry, Payload, RecipientWrap, Role};
use curvyo_crypto_core::{
    EnvelopeKind, EpochKey, IdentityKeys, InviteKey, Sealing, seal, wrap_epoch_key,
};
use curvyo_sync_core::{
    ClientFrame, ConnectionId, MemoryStore, Millis, NackReason, PROTOCOL_VERSION, RecordKind,
    RefusalReason, Relay, RelayFrame, RelayOutput, RoomId, StoreOp,
};
use support::{ROOM, device};

const NOW: Millis = Millis(1_800_000_000_000);

struct Rig {
    relay: Relay,
    store: MemoryStore,
    nonces: BTreeMap<ConnectionId, [u8; 32]>,
    counter: u8,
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

fn update(room: RoomId) -> Vec<u8> {
    let key = key();
    seal(
        &Sealing {
            kind: EnvelopeKind::Update,
            epoch: 0,
            key: &key,
            document_id: room.document_id(),
            sender_peer: 1,
            signer: None,
        },
        [3; 24],
        &[7; 40],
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

fn refused(reason: RefusalReason) -> RelayFrame {
    RelayFrame::Refused { reason }
}

/// `"curvyo-delete-room-v1" ‖ room ‖ nonce`, spelled out.
fn delete_message(room: RoomId, nonce: &[u8; 32]) -> Vec<u8> {
    let mut message = b"curvyo-delete-room-v1".to_vec();
    message.extend_from_slice(&room.0);
    message.extend_from_slice(nonce);
    message
}

impl Rig {
    fn new() -> Self {
        Self {
            relay: Relay::restore_index(Vec::new()).unwrap(),
            store: MemoryStore::new(),
            nonces: BTreeMap::new(),
            counter: 0,
        }
    }

    /// A relay as the server restarts it: from the store's index and tombstones.
    fn restarted(&self) -> Self {
        Self {
            relay: Relay::restore_index(self.store.indexes())
                .unwrap()
                .with_tombstones(self.store.tombstones.iter().copied()),
            store: self.store.clone(),
            nonces: BTreeMap::new(),
            counter: self.counter,
        }
    }

    fn send(&mut self, conn: ConnectionId, frame: &ClientFrame) -> Vec<RelayOutput> {
        self.counter += 1;
        let out = self
            .relay
            .receive(conn, &frame.encode(), NOW, [self.counter; 32]);
        self.store.settle(out)
    }

    /// Hello and proof of `who` under `protocol`; returns the connection and the proof's outputs.
    fn handshake(
        &mut self,
        who: &IdentityKeys,
        room: RoomId,
        protocol: u16,
    ) -> (ConnectionId, Vec<RelayOutput>) {
        let conn = self.relay.connect();
        let out = self.send(
            conn,
            &ClientFrame::Hello {
                protocol,
                room,
                since_seq: 0,
                identity: who.identity().member,
            },
        );
        let Some(RelayFrame::Challenge { nonce }) = sends(&out, conn).first().cloned() else {
            panic!("a challenge");
        };
        self.nonces.insert(conn, nonce);
        let mut message = b"curvyo-relay-v1".to_vec();
        message.extend_from_slice(&room.0);
        message.extend_from_slice(&nonce);
        let out = self.send(
            conn,
            &ClientFrame::Proof {
                signature: who.sign(&message),
            },
        );
        (conn, out)
    }

    /// Device 1 creates `ROOM` and stays connected.
    fn with_room() -> (Self, ConnectionId) {
        let mut rig = Self::new();
        let admin = device(1);
        let (conn, _) = rig.handshake(&admin, ROOM, PROTOCOL_VERSION);
        let entry = genesis(&admin, ROOM).encode().unwrap();
        let out = rig.send(conn, &ClientFrame::Keyring { entry });
        assert!(matches!(sends(&out, conn)[0], RelayFrame::Welcome { .. }));
        let push = ClientFrame::Push {
            client_id: 1,
            kind: RecordKind::Update,
            envelope: update(ROOM),
        };
        rig.send(conn, &push);
        (rig, conn)
    }

    /// Device 2 joins `ROOM` as a member (not an admin) through an invite device 1 adds.
    fn add_member(&mut self, admin_conn: ConnectionId) -> ConnectionId {
        let admin = device(1);
        let g = genesis(&admin, ROOM);
        let invite = InviteKey::from_seed(&[5; 32]).unwrap();
        let open = Entry::sign(
            vec![g.try_hash().unwrap()],
            &admin,
            Payload::AddPendingInvite {
                invite_id: invite.invite_id(),
                role: Role::Member,
                expires: NOW.unix_seconds() + 60,
            },
        )
        .unwrap();
        self.send(
            admin_conn,
            &ClientFrame::Keyring {
                entry: open.encode().unwrap(),
            },
        );
        let joiner = device(2);
        let (conn, _) = self.handshake(&joiner, ROOM, PROTOCOL_VERSION);
        let real = Entry::sign(
            vec![open.try_hash().unwrap()],
            &joiner,
            Payload::ClaimInvite {
                invite_id: invite.invite_id(),
                identity: joiner.identity(),
                proof: invite.claim_proof(ROOM.document_id(), &joiner.identity()),
            },
        )
        .unwrap();
        let out = self.send(
            conn,
            &ClientFrame::Keyring {
                entry: real.encode().unwrap(),
            },
        );
        assert!(matches!(sends(&out, conn)[0], RelayFrame::Welcome { .. }));
        conn
    }

    fn delete_as(&mut self, conn: ConnectionId, who: &IdentityKeys) -> Vec<RelayOutput> {
        let nonce = self.nonces[&conn];
        let signature = who.sign(&delete_message(ROOM, &nonce));
        self.send(conn, &ClientFrame::DeleteRoom { signature })
    }
}

/// Criterion 12: an admin's `DeleteRoom` over its own nonce stores the delete first, then tells
/// every connection of the room `deleted` and closes it; the store holds nothing of the room,
/// only its id as a tombstone; the relay forgets the room.
#[test]
fn an_admin_deletes_the_room_and_everyone_is_told() {
    let (mut rig, admin_conn) = Rig::with_room();
    let member_conn = rig.add_member(admin_conn);
    assert_eq!(
        rig.store.rooms[&ROOM].keyring.len(),
        3,
        "genesis, invite, claim"
    );
    let out = rig.delete_as(admin_conn, &device(1));
    assert_eq!(stores(&out), vec![StoreOp::Delete { room: ROOM }]);
    assert!(
        matches!(out[0], RelayOutput::Store(StoreOp::Delete { .. })),
        "the store write comes before the frames"
    );
    for conn in [admin_conn, member_conn] {
        assert_eq!(sends(&out, conn), vec![refused(RefusalReason::Deleted)]);
        assert!(closed(&out, conn));
    }
    assert!(rig.relay.room(&ROOM).is_none());
    assert!(rig.relay.tombstoned(&ROOM));
    assert_eq!(rig.relay.room_ids(), []);
    assert_eq!(rig.store.rooms.len(), 0, "no keyring, log or snapshot");
    assert!(rig.store.tombstones.contains(&ROOM));
}

/// A member who is not an admin, with a valid signature of its own, is `forbidden`; so is an
/// admin's signature over another nonce (a replay from another connection) and a signature over
/// another room. The room is untouched each time.
#[test]
fn a_non_admin_and_a_replayed_signature_are_forbidden() {
    let (mut rig, admin_conn) = Rig::with_room();
    let member_conn = rig.add_member(admin_conn);
    let out = rig.delete_as(member_conn, &device(2));
    assert_eq!(
        sends(&out, member_conn),
        vec![refused(RefusalReason::Forbidden)]
    );
    assert!(closed(&out, member_conn));
    assert_eq!(stores(&out), []);
    assert!(rig.relay.room(&ROOM).is_some());

    // The admin's signature made for the first connection's nonce, sent on a second one.
    let stolen = device(1).sign(&delete_message(ROOM, &rig.nonces[&admin_conn]));
    let (second, _) = rig.handshake(&device(1), ROOM, PROTOCOL_VERSION);
    let out = rig.send(second, &ClientFrame::DeleteRoom { signature: stolen });
    assert_eq!(sends(&out, second), vec![refused(RefusalReason::Forbidden)]);
    assert!(closed(&out, second));
    assert!(rig.relay.room(&ROOM).is_some());

    // The admin's signature over the connection's nonce but another room.
    let (third, _) = rig.handshake(&device(1), ROOM, PROTOCOL_VERSION);
    let other = device(1).sign(&delete_message(RoomId([0xee; 16]), &rig.nonces[&third]));
    let out = rig.send(third, &ClientFrame::DeleteRoom { signature: other });
    assert_eq!(sends(&out, third), vec![refused(RefusalReason::Forbidden)]);
    assert!(rig.relay.room(&ROOM).is_some());
    assert!(rig.store.tombstones.is_empty());
    assert!(!rig.store.rooms.is_empty());

    // The same signature on the connection it was made for deletes.
    let out = rig.delete_as(admin_conn, &device(1));
    assert_eq!(stores(&out), vec![StoreOp::Delete { room: ROOM }]);
}

/// A frame of an older protocol or before admission is not a deletion: `protocol` refusals.
#[test]
fn only_an_admitted_protocol_4_connection_can_delete() {
    let (mut rig, _) = Rig::with_room();
    let conn = rig.relay.connect();
    let out = rig.send(conn, &ClientFrame::DeleteRoom { signature: [1; 64] });
    assert_eq!(sends(&out, conn), vec![refused(RefusalReason::Protocol)]);
    let (old, _) = rig.handshake(&device(1), ROOM, 3);
    let out = rig.delete_as(old, &device(1));
    assert_eq!(sends(&out, old), vec![refused(RefusalReason::Protocol)]);
    assert!(rig.relay.room(&ROOM).is_some());
}

/// Review R1: a connection that proved a key for the id before the deletion and waits for a
/// genesis or a claim cannot create the room afterwards: its first keyring frame is refused
/// `deleted`, nothing is stored, the id stays a tombstone.
#[test]
fn a_connection_proven_before_the_deletion_cannot_create_the_room_again() {
    let (mut rig, admin_conn) = Rig::with_room();
    let (proven, out) = rig.handshake(&device(9), ROOM, PROTOCOL_VERSION);
    assert_eq!(sends(&out, proven), [], "proven, not admitted, not refused");
    rig.delete_as(admin_conn, &device(1));
    let entry = genesis(&device(9), ROOM).encode().unwrap();
    let out = rig.send(proven, &ClientFrame::Keyring { entry });
    assert_eq!(sends(&out, proven), vec![refused(RefusalReason::Deleted)]);
    assert!(closed(&out, proven));
    assert_eq!(stores(&out), []);
    assert!(rig.relay.room(&ROOM).is_none());
    assert!(rig.relay.tombstoned(&ROOM));
    assert_eq!(rig.store.rooms.len(), 0);
}

/// A stranger who knows the id cannot create the room again: its `Hello` is refused `deleted` as
/// soon as its `Proof` verifies, and its genesis is never read; after a restart from the store the
/// tombstone still holds, and the old admin is refused too.
#[test]
fn a_deleted_id_is_never_created_again_not_after_a_restart() {
    let (mut rig, admin_conn) = Rig::with_room();
    rig.delete_as(admin_conn, &device(1));
    for restart in [false, true] {
        if restart {
            rig = rig.restarted();
        }
        for who in [device(9), device(1)] {
            let (conn, out) = rig.handshake(&who, ROOM, PROTOCOL_VERSION);
            assert_eq!(sends(&out, conn), vec![refused(RefusalReason::Deleted)]);
            assert!(closed(&out, conn));
            assert_eq!(stores(&out), []);
        }
        assert!(rig.relay.room(&ROOM).is_none());
        // Another id is unaffected.
        let other = RoomId([0xd2; 16]);
        let (conn, out) = rig.handshake(&device(9), other, PROTOCOL_VERSION);
        assert!(sends(&out, conn).is_empty(), "waiting for a genesis");
    }
    assert!(rig.store.rooms.is_empty());
}

/// A deleted id's `Hello` gets only the `Challenge`: nothing about the room before a proof.
#[test]
fn nothing_reaches_a_connection_that_has_not_proven_itself() {
    let (mut rig, admin_conn) = Rig::with_room();
    rig.delete_as(admin_conn, &device(1));
    let conn = rig.relay.connect();
    let out = rig.send(
        conn,
        &ClientFrame::Hello {
            protocol: PROTOCOL_VERSION,
            room: ROOM,
            since_seq: 0,
            identity: device(9).identity().member,
        },
    );
    assert!(matches!(
        sends(&out, conn).as_slice(),
        [RelayFrame::Challenge { .. }]
    ));
    let out = rig.send(conn, &ClientFrame::Proof { signature: [0; 64] });
    assert_eq!(sends(&out, conn), vec![refused(RefusalReason::NotAMember)]);
}

/// The operator's deletion (admin socket) is the same: the same outputs without a signature, the
/// bytes the room stored, `None` for an unknown room.
#[test]
fn the_operators_deletion_has_the_same_effect() {
    let (mut rig, admin_conn) = Rig::with_room();
    let stored = rig.relay.room(&ROOM).unwrap().stored_bytes().0;
    assert!(rig.relay.delete_room(RoomId([0xee; 16])).is_none());
    let (bytes, out) = rig.relay.delete_room(ROOM).unwrap();
    assert_eq!(bytes, stored);
    let out = rig.store.settle(out);
    assert_eq!(stores(&out), vec![StoreOp::Delete { room: ROOM }]);
    assert_eq!(
        sends(&out, admin_conn),
        vec![refused(RefusalReason::Deleted)]
    );
    assert!(closed(&out, admin_conn));
    assert!(rig.relay.tombstoned(&ROOM));
    assert!(rig.store.rooms.is_empty());
    assert!(rig.relay.delete_room(ROOM).is_none(), "gone");
}

/// A store write that failed before the tombstone (the shell calls `store_failed` with what the
/// disk holds): the room is back, the id is not tombstoned, the requester is told `Nack{0, store}`
/// and the room works again.
#[test]
fn a_failed_deletion_brings_the_room_back() {
    let (mut rig, admin_conn) = Rig::with_room();
    let on_disk = rig.relay.room(&ROOM).unwrap().index();
    let nonce = rig.nonces[&admin_conn];
    let signature = device(1).sign(&delete_message(ROOM, &nonce));
    // The shell does not carry the write out: it failed.
    let out = rig.relay.receive(
        admin_conn,
        &ClientFrame::DeleteRoom { signature }.encode(),
        NOW,
        [0; 32],
    );
    assert!(matches!(out[0], RelayOutput::Store(StoreOp::Delete { .. })));
    let recovery = rig.relay.store_failed(ROOM, Some(on_disk));
    assert_eq!(
        sends(&recovery, admin_conn),
        vec![RelayFrame::Nack {
            client_id: 0,
            reason: NackReason::Store
        }]
    );
    assert!(rig.relay.room(&ROOM).is_some());
    assert!(!rig.relay.tombstoned(&ROOM));
    let (conn, out) = rig.handshake(&device(1), ROOM, PROTOCOL_VERSION);
    assert!(matches!(sends(&out, conn)[0], RelayFrame::Welcome { .. }));
}
