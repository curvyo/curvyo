//! Protocol 5 (ADR 17n3 and ADR 0031 notes 2026-12-22): the eight frames of stream tags and
//! blobs byte for byte, their refusals as malformed, and the stream tag's derivation against
//! vectors computed apart from this crate (Python `hashlib`).

#![allow(clippy::unwrap_used)]

use std::path::PathBuf;

use curvyo_sync_core::{
    BLOB_GET_MAX, ClientFrame, FETCH_TAGS_MAX, FrameError, PROTOCOL_CLOUD, PROTOCOL_VERSION,
    RecordKind, RelayFrame, RoomId, stream_tag, thumbnail_tag,
};

const TAG: [u8; 16] = [0x7a; 16];
const OTHER: [u8; 16] = [0x3c; 16];

fn hex(text: &str) -> [u8; 16] {
    let mut out = [0; 16];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[2 * i..2 * i + 2], 16).unwrap();
    }
    out
}

/// SHA-256("curvyo-stream-tag-v1" ‖ room ‖ stream), first 16 bytes; room 00 01 .. 0f.
#[test]
fn stream_tags_match_their_vectors() {
    let room = RoomId(std::array::from_fn(|i| u8::try_from(i).unwrap()));
    assert_eq!(
        stream_tag(room, [0xd0; 16]),
        hex("650462d0c81ebc6fc3b67f9318f922c3"),
        "a document's stream"
    );
    assert_eq!(
        stream_tag(room, [0x57; 16]),
        hex("c379499e106e770fea0dfd9092ec1ded"),
        "a workspace list's stream"
    );
    assert_eq!(
        thumbnail_tag(room, [0xd0; 16]),
        hex("33028d6acdaf924f10e2da17d957775d"),
        "\"thumb\" ‖ document id"
    );
    assert_ne!(
        stream_tag(RoomId([1; 16]), [0xd0; 16]),
        stream_tag(room, [0xd0; 16])
    );
}

fn client_frames() -> Vec<ClientFrame> {
    vec![
        ClientFrame::TaggedPush {
            client_id: 9,
            kind: RecordKind::Update,
            tag: TAG,
            envelope: vec![1, 2, 3],
        },
        ClientFrame::TaggedPush {
            client_id: 10,
            kind: RecordKind::Asset,
            tag: TAG,
            envelope: vec![8],
        },
        ClientFrame::TaggedSnapshotPart {
            tag: TAG,
            covers_seq: 0x0102,
            index: 3,
            last: true,
            envelope: vec![4, 5],
        },
        ClientFrame::Fetch {
            streams: vec![(TAG, 0), (OTHER, u64::MAX)],
        },
        ClientFrame::BlobPut {
            client_id: 11,
            tag: OTHER,
            envelope: vec![6; 4],
        },
        ClientFrame::BlobGet {
            tags: vec![TAG, OTHER],
        },
    ]
}

fn relay_frames() -> Vec<RelayFrame> {
    vec![
        RelayFrame::TaggedRecord {
            tag: TAG,
            seq: 7,
            kind: RecordKind::Update,
            envelope: vec![1],
        },
        RelayFrame::TaggedRecord {
            tag: TAG,
            seq: 8,
            kind: RecordKind::Asset,
            envelope: vec![2],
        },
        RelayFrame::TaggedRecord {
            tag: TAG,
            seq: 6,
            kind: RecordKind::Snapshot,
            envelope: vec![3, 3],
        },
        RelayFrame::Blob {
            tag: OTHER,
            envelope: Some(vec![6; 4]),
        },
        RelayFrame::Blob {
            tag: TAG,
            envelope: None,
        },
        RelayFrame::BlobStored { client_id: 11 },
    ]
}

/// The eight frames, golden in `frames_v5_tags.bin` (each message's length `u32`, then the
/// message); regenerate with `CURVYO_UPDATE_GOLDEN=1`.
#[test]
fn tag_frames_match_their_golden_bytes() {
    assert_eq!(PROTOCOL_VERSION, 5);
    assert_eq!(PROTOCOL_CLOUD, 4);
    let mut bytes = Vec::new();
    let mut add = |message: Vec<u8>| {
        bytes.extend_from_slice(&u32::try_from(message.len()).unwrap().to_le_bytes());
        bytes.extend_from_slice(&message);
    };
    for frame in client_frames() {
        let message = frame.encode();
        assert_eq!(ClientFrame::decode(&message).unwrap(), frame);
        add(message);
    }
    for frame in relay_frames() {
        let message = frame.encode();
        assert_eq!(RelayFrame::decode(&message).unwrap(), frame);
        add(message);
    }
    let mut push = vec![0x16, 9, 0, 0, 0, 0, 0, 0, 0, 0];
    push.extend_from_slice(&TAG);
    push.extend_from_slice(&[1, 2, 3]);
    assert_eq!(
        client_frames()[0].encode(),
        push,
        "tag, client_id, kind 0, tag, envelope"
    );
    let mut fetch = vec![0x18, 2, 0];
    fetch.extend_from_slice(&TAG);
    fetch.extend_from_slice(&0_u64.to_le_bytes());
    fetch.extend_from_slice(&OTHER);
    fetch.extend_from_slice(&u64::MAX.to_le_bytes());
    assert_eq!(client_frames()[3].encode(), fetch);
    let mut snapshot = vec![0x94];
    snapshot.extend_from_slice(&TAG);
    snapshot.extend_from_slice(&6_u64.to_le_bytes());
    snapshot.extend_from_slice(&[2, 3, 3]);
    assert_eq!(
        relay_frames()[2].encode(),
        snapshot,
        "kind 2 is a snapshot part"
    );
    let mut absent = vec![0x95];
    absent.extend_from_slice(&TAG);
    absent.push(0);
    assert_eq!(relay_frames()[4].encode(), absent);
    assert_eq!(relay_frames()[5].encode(), [0x96, 11, 0, 0, 0, 0, 0, 0, 0]);
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/frames_v5_tags.bin");
    if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, &bytes).unwrap();
    }
    assert_eq!(
        std::fs::read(&path).unwrap(),
        bytes,
        "frames_v5_tags.bin differs"
    );
}

fn with_tag(head: &[u8], tag: [u8; 16], tail: &[u8]) -> Vec<u8> {
    let mut out = head.to_vec();
    out.extend_from_slice(&tag);
    out.extend_from_slice(tail);
    out
}

/// A zero tag in a push, a snapshot kind in a push, counts of 0 or over the limits, a bad flag
/// and trailing bytes after an absent blob are all malformed.
#[test]
fn malformed_tag_frames_are_refused() {
    let id = [0x16, 1, 0, 0, 0, 0, 0, 0, 0];
    let bad_client = [
        with_tag(&[id.as_slice(), &[0]].concat(), [0; 16], &[1]),
        with_tag(&[id.as_slice(), &[2]].concat(), TAG, &[1]),
        with_tag(&[id.as_slice(), &[9]].concat(), TAG, &[1]),
        vec![0x18, 0, 0],
        {
            let count = u16::try_from(FETCH_TAGS_MAX + 1).unwrap();
            let mut f = vec![0x18];
            f.extend_from_slice(&count.to_le_bytes());
            for _ in 0..=FETCH_TAGS_MAX {
                f.extend_from_slice(&TAG);
                f.extend_from_slice(&[0; 8]);
            }
            f
        },
        vec![0x1a, 0, 0],
        {
            let count = u16::try_from(BLOB_GET_MAX + 1).unwrap();
            let mut f = vec![0x1a];
            f.extend_from_slice(&count.to_le_bytes());
            for _ in 0..=BLOB_GET_MAX {
                f.extend_from_slice(&TAG);
            }
            f
        },
        with_tag(&[0x1a, 2, 0], TAG, &[]),
        with_tag(&[0x17], TAG, &[1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2]),
    ];
    for bad in bad_client {
        assert_eq!(
            ClientFrame::decode(&bad),
            Err(FrameError::Malformed),
            "{bad:?}"
        );
    }
    let bad_relay = [
        with_tag(&[0x95], TAG, &[0, 1]),
        with_tag(&[0x95], TAG, &[2]),
        with_tag(&[0x94], TAG, &[1, 0, 0, 0, 0, 0, 0, 0, 7]),
        vec![0x96, 1, 0, 0],
    ];
    for bad in bad_relay {
        assert_eq!(
            RelayFrame::decode(&bad),
            Err(FrameError::Malformed),
            "{bad:?}"
        );
    }
}

/// Protocol 5 adds `Nack` reason 4 `tagged` (plan C2.2 stage 3): an untagged push into a tagged
/// room, sent again tagged. Reason 5 stays malformed.
#[test]
fn nack_reason_4_is_tagged() {
    use curvyo_sync_core::NackReason;
    let frame = RelayFrame::Nack {
        client_id: 1,
        reason: NackReason::Tagged,
    };
    assert_eq!(frame.encode(), [0x90, 1, 0, 0, 0, 0, 0, 0, 0, 4]);
    assert_eq!(
        RelayFrame::decode(&[0x90, 1, 0, 0, 0, 0, 0, 0, 0, 4]),
        Ok(frame)
    );
    assert!(RelayFrame::decode(&[0x90, 1, 0, 0, 0, 0, 0, 0, 0, 5]).is_err());
}
