//! Acceptance tests of the yccg c2 points a frame-level tester can observe (`specs/yccg-cloud`
//! criteria 41 a to c, 46 a and d, 48 b, 64), through the public relay, frame and thumbnail API.
//!
//! Written from the specification before the production code was read. Runs against: the
//! in-memory relay and store of this crate, no sockets, no clock, no browser.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use curvyo_crypto_core::keyring::{Entry, Payload, RecipientWrap};
use curvyo_crypto_core::{EnvelopeKind, EpochKey, IdentityKeys, Sealing, seal, wrap_epoch_key};
use curvyo_sync_core::{
    BLOB_GET_MAX, ClientFrame, ConnectionId, MemoryStore, Millis, PROTOCOL_VERSION, RecordKind,
    RefusalReason, Relay, RelayFrame, RelayOutput, RoomId, THUMBNAIL_BLOB_MAX, decode_thumbnail,
    encode_thumbnail, is_thumbnail_png, thumbnail_hash,
};
use support::{ROOM, device};

const NOW: Millis = Millis(1_800_000_000_000);
const TAG: [u8; 16] = [0x33; 16];
const PNG: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

fn png(len: usize) -> Vec<u8> {
    let mut bytes = PNG.to_vec();
    bytes.resize(len.max(8), 0x55);
    bytes
}

/// 46 a: the limit is exactly 16,384 bytes, inclusive; one more byte is no thumbnail (none sent).
#[test]
fn c2_46a_the_16_kib_limit_is_inclusive_and_over_it_nothing_is_sent() {
    assert_eq!(THUMBNAIL_BLOB_MAX, 16_384);
    assert!(is_thumbnail_png(&png(16_384)));
    assert!(!is_thumbnail_png(&png(16_385)));
    assert!(encode_thumbnail([1; 16], &png(16_384)).is_some());
    assert!(encode_thumbnail([1; 16], &png(16_385)).is_none());
    assert!(encode_thumbnail([1; 16], &[]).is_none(), "empty");
    assert!(encode_thumbnail([1; 16], PNG).is_some(), "signature alone");
}

/// 46 a: the picture is kept byte for byte (the 160 x 112 PNG of the container).
#[test]
fn c2_46a_the_picture_comes_back_byte_for_byte() {
    let picture = png(9_000);
    let sealed = encode_thumbnail([4; 16], &picture).unwrap();
    assert_eq!(decode_thumbnail([4; 16], &sealed), Some(picture.as_slice()));
}

/// 46 d: every case that must show the placeholder decodes to nothing, without an error.
#[test]
fn c2_46d_every_bad_blob_decodes_to_the_placeholder() {
    let good = encode_thumbnail([4; 16], &png(100)).unwrap();
    assert_eq!(
        decode_thumbnail([5; 16], &good),
        None,
        "names another document"
    );
    assert_eq!(decode_thumbnail([4; 16], &[]), None, "empty");
    assert_eq!(
        decode_thumbnail([4; 16], &good[..good.len().min(12)]),
        None,
        "truncated"
    );
    let mut no_png = good.clone();
    no_png[24] = b'X';
    assert_eq!(decode_thumbnail([4; 16], &no_png), None, "no PNG signature");
    let mut big = good[..24].to_vec();
    big.extend_from_slice(&png(16_385));
    assert_eq!(decode_thumbnail([4; 16], &big), None, "over 16 KiB");
    let mut other_magic = good.clone();
    other_magic[0] = b'X';
    assert_eq!(decode_thumbnail([4; 16], &other_magic), None, "other magic");
}

/// 46 d and 48 b: the list's hash names the picture; another picture has another hash (a cached
/// thumbnail whose hash equals the list's is not asked for again).
#[test]
fn c2_46d_48b_the_hash_tells_a_changed_picture() {
    let (a, b) = (png(200), png(201));
    assert_eq!(thumbnail_hash(&a), thumbnail_hash(&a));
    assert_ne!(thumbnail_hash(&a), thumbnail_hash(&b));
    assert_eq!(thumbnail_hash(&a).len(), 16);
}

/// 48 b: a `BlobGet` names 1 to 64 tags; 64 pass the codec, 65 and 0 do not.
#[test]
fn c2_48b_a_blob_get_carries_at_most_64_tags() {
    assert_eq!(BLOB_GET_MAX, 64);
    let with = |n: usize| ClientFrame::BlobGet {
        tags: (0..n).map(|i| [u8::try_from(i).unwrap(); 16]).collect(),
    };
    assert_eq!(ClientFrame::decode(&with(64).encode()), Ok(with(64)));
    assert_eq!(ClientFrame::decode(&with(1).encode()), Ok(with(1)));
    assert!(ClientFrame::decode(&with(65).encode()).is_err());
    assert!(ClientFrame::decode(&with(0).encode()).is_err());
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

fn update(fill: u8) -> Vec<u8> {
    let key = key();
    seal(
        &Sealing {
            kind: EnvelopeKind::Update,
            epoch: 0,
            key: &key,
            document_id: ROOM.document_id(),
            sender_peer: 1,
            signer: None,
        },
        [3; 24],
        &[fill; 40],
    )
    .unwrap()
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

    fn send(&mut self, conn: ConnectionId, frame: &ClientFrame) -> Vec<RelayOutput> {
        let out = self.relay.receive(conn, &frame.encode(), NOW, [9; 32]);
        self.store.settle(out)
    }

    fn enter(
        &mut self,
        who: &IdentityKeys,
        room: RoomId,
        protocol: u16,
    ) -> (ConnectionId, Vec<RelayFrame>) {
        let conn = self.relay.connect();
        let hello = ClientFrame::Hello {
            protocol,
            room,
            since_seq: 0,
            identity: who.identity().member,
        };
        let out = self.send(conn, &hello);
        let Some(RelayFrame::Challenge { nonce }) = frames(&out, conn).first().cloned() else {
            panic!("a challenge");
        };
        let mut message = b"curvyo-relay-v1".to_vec();
        message.extend_from_slice(&room.0);
        message.extend_from_slice(&nonce);
        let out = self.send(
            conn,
            &ClientFrame::Proof {
                signature: who.sign(&message),
            },
        );
        (conn, frames(&out, conn))
    }
}

fn frames(out: &[RelayOutput], to: ConnectionId) -> Vec<RelayFrame> {
    out.iter()
        .filter_map(|o| match o {
            RelayOutput::Send { connection, frame } if *connection == to => Some(frame.clone()),
            _ => None,
        })
        .collect()
}

fn refused(frames: &[RelayFrame]) -> Option<RefusalReason> {
    frames.iter().find_map(|f| match f {
        RelayFrame::Refused { reason } => Some(*reason),
        _ => None,
    })
}

/// A room founded by a protocol 5 device that then makes it tagged with its first tagged push.
fn tagged_room() -> (Rig, ConnectionId) {
    let mut rig = Rig::new();
    let (writer, _) = rig.enter(&device(1), ROOM, PROTOCOL_VERSION);
    let entry = genesis(&device(1), ROOM).encode().unwrap();
    rig.send(writer, &ClientFrame::Keyring { entry });
    (rig, writer)
}

/// 41 a and c: a protocol 1 to 4 member is refused `Protocol` before any `Welcome`, once the room
/// is tagged; a protocol 5 member of the same group is admitted. An open protocol 4 connection
/// is refused when the first tagged record arrives.
#[test]
fn c2_41ac_protocols_1_to_4_are_refused_in_a_tagged_room_and_5_is_admitted() {
    let (mut rig, writer) = tagged_room();
    let (open4, frames4) = rig.enter(&device(1), ROOM, 4);
    assert!(
        refused(&frames4).is_none(),
        "untagged: protocol 4 works (41 d)"
    );

    let out = rig.send(
        writer,
        &ClientFrame::TaggedPush {
            client_id: 1,
            kind: RecordKind::Update,
            tag: TAG,
            envelope: update(1),
        },
    );
    assert_eq!(
        refused(&frames(&out, open4)),
        Some(RefusalReason::Protocol),
        "41 c"
    );

    for protocol in 1..=4 {
        let (_, answer) = rig.enter(&device(1), ROOM, protocol);
        assert_eq!(
            refused(&answer),
            Some(RefusalReason::Protocol),
            "protocol {protocol}"
        );
        assert!(
            !answer
                .iter()
                .any(|f| matches!(f, RelayFrame::Welcome { .. })),
            "no Welcome before the refusal"
        );
        assert!(
            !answer.iter().any(|f| matches!(
                f,
                RelayFrame::Record { .. } | RelayFrame::TaggedRecord { .. }
            )),
            "no record of the room reaches an old client"
        );
    }
    let (_, answer) = rig.enter(&device(1), ROOM, PROTOCOL_VERSION);
    assert!(refused(&answer).is_none());
    assert!(
        answer
            .iter()
            .any(|f| matches!(f, RelayFrame::Welcome { .. }))
    );
}

/// 41 b: a client without a valid proof of membership gets, in a tagged room, the answer it
/// gets for a room that does not exist, at every protocol.
#[test]
fn c2_41b_a_stranger_learns_nothing_of_the_rooms_mode() {
    let (mut rig, writer) = tagged_room();
    rig.send(
        writer,
        &ClientFrame::TaggedPush {
            client_id: 1,
            kind: RecordKind::Update,
            tag: TAG,
            envelope: update(1),
        },
    );
    let nowhere = RoomId([0xee; 16]);
    for protocol in [1_u16, 3, 4, PROTOCOL_VERSION] {
        let (_, tagged) = rig.enter(&device(9), ROOM, protocol);
        let (_, absent) = rig.enter(&device(9), nowhere, protocol);
        assert_eq!(
            refused(&tagged),
            refused(&absent),
            "protocol {protocol}: the stranger's answer differs from an absent room's"
        );
        assert_ne!(
            refused(&tagged),
            Some(RefusalReason::Protocol),
            "no protocol refusal"
        );
    }
}
