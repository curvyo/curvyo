//! The wire frames of ADR 0031 decision 5: golden bytes, round trips, refusal of malformed
//! messages and of messages over 64 MiB (`specs/0092` criterion 25, `too-large`).

#![allow(clippy::unwrap_used)]

use std::path::PathBuf;

use curvyo_crypto_core::{BackupId, MemberId};
use curvyo_sync_core::{
    ClientFrame, ConnectionId, FrameError, LinkKind, LinkOutcome, MAX_MESSAGE_LEN, NackReason,
    OLDEST_PROTOCOL_VERSION, PROTOCOL_VERSION, PairCloseReason, RecordKind, RefusalReason,
    RelayFrame, RoomId, TicketBytes,
};

fn client_frames() -> Vec<ClientFrame> {
    vec![
        // `frames_v1.bin` pins the protocol 1 bytes; protocol 2 adds `SnapshotPart` only.
        ClientFrame::Hello {
            protocol: 1,
            room: RoomId([0xd0; 16]),
            since_seq: 42,
            identity: MemberId([0x11; 32]),
        },
        ClientFrame::Proof {
            signature: [0x22; 64],
        },
        ClientFrame::Keyring {
            entry: vec![1, 2, 3],
        },
        ClientFrame::Push {
            client_id: 7,
            kind: RecordKind::Update,
            envelope: vec![0xe0; 5],
        },
        ClientFrame::Push {
            client_id: 8,
            kind: RecordKind::Asset,
            envelope: vec![0xe1; 3],
        },
        ClientFrame::Snapshot {
            covers_seq: 500,
            envelope: vec![0xe2; 4],
        },
        ClientFrame::Awareness {
            envelope: vec![0xe3; 2],
        },
        ClientFrame::Ping,
    ]
}

fn relay_frames() -> Vec<RelayFrame> {
    vec![
        RelayFrame::Challenge { nonce: [0x33; 32] },
        RelayFrame::Welcome {
            head_seq: 9,
            snapshot_seq: 4,
            connection: ConnectionId(3),
        },
        RelayFrame::Keyring {
            entry: vec![4, 5, 6],
        },
        RelayFrame::Record {
            seq: 9,
            kind: RecordKind::Update,
            envelope: vec![0xe4; 5],
        },
        RelayFrame::Record {
            seq: 4,
            kind: RecordKind::Snapshot,
            envelope: vec![0xe5; 5],
        },
        RelayFrame::Ack {
            client_id: 7,
            seq: 10,
        },
        RelayFrame::Peer {
            connection: ConnectionId(5),
            identity: Some(MemberId([0x44; 32])),
        },
        RelayFrame::Peer {
            connection: ConnectionId(5),
            identity: None,
        },
        RelayFrame::Awareness {
            connection: ConnectionId(5),
            envelope: vec![0xe6; 2],
        },
        RelayFrame::Refused {
            reason: RefusalReason::Used,
        },
        RelayFrame::Refused {
            reason: RefusalReason::Expired,
        },
        RelayFrame::Refused {
            reason: RefusalReason::NotAMember,
        },
        RelayFrame::Refused {
            reason: RefusalReason::TooLarge,
        },
        RelayFrame::Refused {
            reason: RefusalReason::Protocol,
        },
        RelayFrame::Refused {
            reason: RefusalReason::Removed,
        },
        RelayFrame::Pong,
    ]
}

/// Every frame, each as `length u32 LE ‖ bytes`.
fn all_encoded() -> Vec<u8> {
    let mut out = Vec::new();
    let messages = client_frames()
        .iter()
        .map(ClientFrame::encode)
        .chain(relay_frames().iter().map(RelayFrame::encode))
        .collect::<Vec<_>>();
    for message in messages {
        out.extend_from_slice(&u32::try_from(message.len()).unwrap().to_le_bytes());
        out.extend_from_slice(&message);
    }
    out
}

#[test]
fn every_frame_matches_its_golden_bytes() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/frames_v1.bin");
    let bytes = all_encoded();
    if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, &bytes).unwrap();
    }
    assert_eq!(
        std::fs::read(&path).unwrap(),
        bytes,
        "frames_v1.bin differs"
    );
}

/// Relay protocol 2 (ADR 0037 decision 7): `Hello` naming 2 and `SnapshotPart`, golden in
/// `frames_v2.bin`; regenerate with `CURVYO_UPDATE_GOLDEN=1`.
#[test]
fn protocol_2_frames_match_their_golden_bytes() {
    let frames = [
        ClientFrame::Hello {
            protocol: 2,
            room: RoomId([0xd0; 16]),
            since_seq: 42,
            identity: MemberId([0x11; 32]),
        },
        ClientFrame::SnapshotPart {
            covers_seq: 500,
            index: 0,
            last: false,
            envelope: vec![0xe7; 4],
        },
        ClientFrame::SnapshotPart {
            covers_seq: 500,
            index: 1,
            last: true,
            envelope: vec![0xe8; 3],
        },
    ];
    let mut bytes = Vec::new();
    for frame in &frames {
        let message = frame.encode();
        assert_eq!(ClientFrame::decode(&message).unwrap(), *frame);
        bytes.extend_from_slice(&u32::try_from(message.len()).unwrap().to_le_bytes());
        bytes.extend_from_slice(&message);
    }
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/frames_v2.bin");
    if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, &bytes).unwrap();
    }
    assert_eq!(
        std::fs::read(&path).unwrap(),
        bytes,
        "frames_v2.bin differs"
    );
    // A `last` flag other than 0 or 1 is malformed.
    let mut odd = frames[1].encode();
    odd[13] = 2;
    assert_eq!(ClientFrame::decode(&odd), Err(FrameError::Malformed));
}

#[test]
fn the_layout_is_tag_then_little_endian_fields() {
    assert_eq!(
        ClientFrame::Push {
            client_id: 0x0102,
            kind: RecordKind::Asset,
            envelope: vec![0xaa],
        }
        .encode(),
        [0x04, 0x02, 0x01, 0, 0, 0, 0, 0, 0, 0x02, 0xaa]
    );
    assert_eq!(
        RelayFrame::Ack {
            client_id: 1,
            seq: 2
        }
        .encode(),
        [0x85, 1, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0]
    );
    assert_eq!(RelayFrame::Pong.encode(), [0x89]);
    assert_eq!(ClientFrame::Ping.encode(), [0x07]);
}

#[test]
fn every_frame_round_trips() {
    for frame in client_frames() {
        assert_eq!(ClientFrame::decode(&frame.encode()).unwrap(), frame);
    }
    for frame in relay_frames() {
        assert_eq!(RelayFrame::decode(&frame.encode()).unwrap(), frame);
    }
}

#[test]
fn truncated_extended_and_unknown_messages_are_malformed() {
    for frame in client_frames() {
        let bytes = frame.encode();
        if bytes.len() > 1 && !matches!(frame, ClientFrame::Keyring { .. }) {
            let cut = &bytes[..bytes.len() - 1];
            // A trailing bytes field may lose a byte and stay a frame; a fixed one may not.
            if matches!(frame, ClientFrame::Hello { .. } | ClientFrame::Proof { .. }) {
                assert_eq!(ClientFrame::decode(cut), Err(FrameError::Malformed));
            }
        }
    }
    let mut ping = ClientFrame::Ping.encode();
    ping.push(0);
    assert_eq!(ClientFrame::decode(&ping), Err(FrameError::Malformed));
    assert_eq!(ClientFrame::decode(&[]), Err(FrameError::Malformed));
    assert_eq!(ClientFrame::decode(&[0x55]), Err(FrameError::Malformed));
    assert_eq!(RelayFrame::decode(&[0x07]), Err(FrameError::Malformed));
    // Empty trailing bytes, an unknown kind, a pushed snapshot, an unknown refusal.
    assert_eq!(ClientFrame::decode(&[0x06]), Err(FrameError::Malformed));
    let mut push = vec![0x04];
    push.extend_from_slice(&[0; 8]);
    assert_eq!(
        ClientFrame::decode(&[push.clone(), vec![9, 1]].concat()),
        Err(FrameError::Malformed)
    );
    assert_eq!(
        ClientFrame::decode(&[push, vec![3, 1]].concat()),
        Err(FrameError::Malformed)
    );
    assert_eq!(RelayFrame::decode(&[0x88, 15]), Err(FrameError::Malformed));
    assert_eq!(
        RelayFrame::decode(&[0x86, 0, 0, 0, 0, 0, 0, 0, 0, 2]),
        Err(FrameError::Malformed)
    );
}

/// Criterion 25 (`too-large`): a message over 64 MiB is refused before it is read; one of
/// exactly 64 MiB is read.
#[test]
fn messages_over_64_mib_are_too_large() {
    assert_eq!(MAX_MESSAGE_LEN, 64 * 1024 * 1024);
    let mut bytes = vec![0xe7; MAX_MESSAGE_LEN + 1];
    bytes[0] = 0x06;
    assert_eq!(ClientFrame::decode(&bytes), Err(FrameError::TooLarge));
    bytes.pop();
    assert!(matches!(
        ClientFrame::decode(&bytes),
        Ok(ClientFrame::Awareness { .. })
    ));
    let mut relay = vec![0xe7; MAX_MESSAGE_LEN + 1];
    relay[0] = 0x89;
    assert_eq!(RelayFrame::decode(&relay), Err(FrameError::TooLarge));
}

/// Relay protocol 3 (ADR 0040 decisions 3 and 13, `specs/0096-own-devices-sync` criteria 1, 4,
/// 5, Frage 145 A): the pairing frames, the refusals of a pairing code and the backup frames,
/// golden in `frames_v3.bin`; regenerate with
/// `CURVYO_UPDATE_GOLDEN=1`. Protocols 1 and 2 are still admitted.
#[test]
fn protocol_3_pairing_frames_match_their_golden_bytes() {
    let client = [
        ClientFrame::PairOpen,
        ClientFrame::PairJoin { slot: 0x7fff },
        ClientFrame::PairMsg {
            bytes: vec![1, 1, 0xa5],
        },
        ClientFrame::PairClose {
            reason: PairCloseReason::Wrong,
        },
        ClientFrame::PairClose {
            reason: PairCloseReason::Cancelled,
        },
        ClientFrame::PairClose {
            reason: PairCloseReason::Locked,
        },
        ClientFrame::PairClose {
            reason: PairCloseReason::Done,
        },
        ClientFrame::BackupGet {
            id: BackupId([0x1d; 16]),
        },
        ClientFrame::BackupBegin {
            id: BackupId([0x1e; 16]),
        },
        ClientFrame::BackupPut {
            write_key: MemberId([0x2f; 32]),
            signature: [0x3f; 64],
            record: vec![1, 0x4f],
        },
        ClientFrame::BackupDelete {
            signature: [0x30; 64],
        },
    ];
    let relay = [
        RelayFrame::PairSlot {
            slot: 0x1234,
            expires_in_s: 300,
        },
        RelayFrame::PairJoined { sid: [0x51; 16] },
        RelayFrame::PairMsg {
            bytes: vec![1, 2, 0xb6],
        },
        RelayFrame::PairClose {
            reason: PairCloseReason::Gone,
        },
        RelayFrame::Refused {
            reason: RefusalReason::Unknown,
        },
        RelayFrame::Refused {
            reason: RefusalReason::Locked,
        },
        RelayFrame::Refused {
            reason: RefusalReason::Busy,
        },
        RelayFrame::BackupRecord {
            record: vec![1, 0x8e],
        },
        RelayFrame::BackupDone,
        RelayFrame::Refused {
            reason: RefusalReason::Forbidden,
        },
    ];
    let mut bytes = Vec::new();
    let mut push = |message: Vec<u8>| {
        bytes.extend_from_slice(&u32::try_from(message.len()).unwrap().to_le_bytes());
        bytes.extend_from_slice(&message);
    };
    for frame in &client {
        let message = frame.encode();
        assert_eq!(ClientFrame::decode(&message).unwrap(), *frame);
        push(message);
    }
    for frame in &relay {
        let message = frame.encode();
        assert_eq!(RelayFrame::decode(&message).unwrap(), *frame);
        push(message);
    }
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/frames_v3.bin");
    if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, &bytes).unwrap();
    }
    assert_eq!(
        std::fs::read(&path).unwrap(),
        bytes,
        "frames_v3.bin differs"
    );
}

/// A slot at or above 2^15, an unknown close reason, an empty pairing message and trailing bytes
/// are malformed.
#[test]
fn malformed_pairing_frames_are_refused() {
    let mut high = ClientFrame::PairJoin { slot: 0 }.encode();
    high[2] = 0x80;
    assert_eq!(ClientFrame::decode(&high), Err(FrameError::Malformed));
    let mut reason = ClientFrame::PairClose {
        reason: PairCloseReason::Wrong,
    }
    .encode();
    reason[1] = 9;
    assert_eq!(ClientFrame::decode(&reason), Err(FrameError::Malformed));
    let empty = ClientFrame::PairMsg { bytes: vec![1] }.encode();
    assert_eq!(ClientFrame::decode(&empty[..1]), Err(FrameError::Malformed));
    let mut long = ClientFrame::PairOpen.encode();
    long.push(0);
    assert_eq!(ClientFrame::decode(&long), Err(FrameError::Malformed));
    let empty_put = ClientFrame::BackupPut {
        write_key: MemberId([1; 32]),
        signature: [2; 64],
        record: vec![3],
    }
    .encode();
    assert_eq!(
        ClientFrame::decode(&empty_put[..empty_put.len() - 1]),
        Err(FrameError::Malformed)
    );
    let short_get = ClientFrame::BackupGet {
        id: BackupId([1; 16]),
    }
    .encode();
    assert_eq!(
        ClientFrame::decode(&short_get[..16]),
        Err(FrameError::Malformed)
    );
    let mut slot = RelayFrame::PairSlot {
        slot: 1,
        expires_in_s: 300,
    }
    .encode();
    slot[2] = 0x80;
    assert_eq!(RelayFrame::decode(&slot), Err(FrameError::Malformed));
}

/// Relay protocol 4, first frames (plan task A6, ADR 17n3 decision 6): `Nack` with its two
/// reasons and the refusal `Rate`, golden in `frames_v4.bin`; regenerate with
/// `CURVYO_UPDATE_GOLDEN=1`. Protocols 1 to 3 are still admitted.
#[test]
fn protocol_4_frames_match_their_golden_bytes() {
    assert_eq!(PROTOCOL_VERSION, 5);
    assert_eq!(OLDEST_PROTOCOL_VERSION, 1);
    let relay = [
        RelayFrame::Nack {
            client_id: 0x0102_0304_0506_0708,
            reason: NackReason::Rate,
        },
        RelayFrame::Nack {
            client_id: 9,
            reason: NackReason::Store,
        },
        RelayFrame::Refused {
            reason: RefusalReason::Rate,
        },
    ];
    let mut bytes = Vec::new();
    for frame in &relay {
        let message = frame.encode();
        assert_eq!(RelayFrame::decode(&message).unwrap(), *frame);
        bytes.extend_from_slice(&u32::try_from(message.len()).unwrap().to_le_bytes());
        bytes.extend_from_slice(&message);
    }
    assert_eq!(
        relay[0].encode(),
        [0x90, 8, 7, 6, 5, 4, 3, 2, 1, 1],
        "tag 0x90, client_id u64, reason u8"
    );
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/frames_v4.bin");
    if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, &bytes).unwrap();
    }
    assert_eq!(
        std::fs::read(&path).unwrap(),
        bytes,
        "frames_v4.bin differs"
    );
    for bad in [
        vec![0x90, 1, 0, 0, 0, 0, 0, 0, 0, 5],
        vec![0x90, 1, 0, 0],
        vec![0x88, 15],
    ] {
        assert_eq!(RelayFrame::decode(&bad), Err(FrameError::Malformed));
    }
}

/// Room quotas (plan task Q1, ADR 17n3 decision 2): `Nack` reason 3 `full` and `Usage` (relay tag
/// `0x91`, `used u64 || quota u64`, little-endian), golden in `frames_v4_quota.bin`; regenerate
/// with `CURVYO_UPDATE_GOLDEN=1`. A frame of protocol 4, kept by 5.
#[test]
fn quota_frames_match_their_golden_bytes() {
    assert_eq!(PROTOCOL_VERSION, 5);
    let relay = [
        RelayFrame::Nack {
            client_id: 7,
            reason: NackReason::Full,
        },
        RelayFrame::Nack {
            client_id: 0,
            reason: NackReason::Full,
        },
        RelayFrame::Usage {
            used: 0x0102_0304_0506_0708,
            quota: 2_000_000_000,
        },
    ];
    let mut bytes = Vec::new();
    for frame in &relay {
        let message = frame.encode();
        assert_eq!(RelayFrame::decode(&message).unwrap(), *frame);
        bytes.extend_from_slice(&u32::try_from(message.len()).unwrap().to_le_bytes());
        bytes.extend_from_slice(&message);
    }
    assert_eq!(relay[0].encode(), [0x90, 7, 0, 0, 0, 0, 0, 0, 0, 3]);
    assert_eq!(
        relay[2].encode(),
        [
            0x91, 8, 7, 6, 5, 4, 3, 2, 1, 0x00, 0x94, 0x35, 0x77, 0, 0, 0, 0
        ],
        "tag 0x91, used u64, quota u64"
    );
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/frames_v4_quota.bin");
    if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, &bytes).unwrap();
    }
    assert_eq!(
        std::fs::read(&path).unwrap(),
        bytes,
        "frames_v4_quota.bin differs"
    );
    for bad in [vec![0x91, 1, 0, 0, 0, 0, 0, 0, 0], vec![0x91; 18], {
        let mut long = relay[2].encode();
        long.push(0);
        long
    }] {
        assert_eq!(RelayFrame::decode(&bad), Err(FrameError::Malformed));
    }
}

/// Deleting a room (plan task Q3, ADR 17n3 decision 7): the client frame `DeleteRoom` (tag
/// `0x11`, `signature [64]`) and the refusal reason 12 `deleted`, golden in
/// `frames_v4_delete.bin`; regenerate with `CURVYO_UPDATE_GOLDEN=1`. A frame of protocol 4, kept by 5.
#[test]
fn delete_room_frames_match_their_golden_bytes() {
    assert_eq!(PROTOCOL_VERSION, 5);
    let client = ClientFrame::DeleteRoom {
        signature: [0x5a; 64],
    };
    let relay = RelayFrame::Refused {
        reason: RefusalReason::Deleted,
    };
    let mut expected = vec![0x11];
    expected.extend_from_slice(&[0x5a; 64]);
    assert_eq!(client.encode(), expected, "tag 0x11, signature [64]");
    assert_eq!(ClientFrame::decode(&expected).unwrap(), client);
    assert_eq!(relay.encode(), [0x88, 12], "tag 0x88, reason 12");
    assert_eq!(RelayFrame::decode(&[0x88, 12]).unwrap(), relay);
    let mut bytes = Vec::new();
    for message in [client.encode(), relay.encode()] {
        bytes.extend_from_slice(&u32::try_from(message.len()).unwrap().to_le_bytes());
        bytes.extend_from_slice(&message);
    }
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/frames_v4_delete.bin");
    if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, &bytes).unwrap();
    }
    assert_eq!(
        std::fs::read(&path).unwrap(),
        bytes,
        "frames_v4_delete.bin differs"
    );
    for bad in [vec![0x11], vec![0x11; 64], vec![0x11; 66]] {
        assert_eq!(ClientFrame::decode(&bad), Err(FrameError::Malformed));
    }
}

/// Accounts (plan task B2.1, ADR zway and k68q notes 2026-12-14): the client frames `Ticket`
/// (tag `0x12`, `ticket [32]`) and `Link` (tag `0x13`, `kind u8` 1 group 2 room, `signature
/// [64]`), the relay frames `LinkDone` (tag `0x92`, `outcome u8` 1 to 4) and `Grace` (tag `0x93`,
/// `end u64` little-endian Unix seconds), and the refusal reasons 13 `login-required` and 14
/// `account-disabled`; golden in `frames_v4_accounts.bin`, in this order, each message after its
/// length as `u32`; regenerate with `CURVYO_UPDATE_GOLDEN=1`. A frame of protocol 4, kept by 5.
#[test]
#[allow(clippy::too_many_lines)] // one golden file for six frame kinds
fn account_frames_match_their_golden_bytes() {
    assert_eq!(PROTOCOL_VERSION, 5);
    let ticket_bytes: [u8; 32] = std::array::from_fn(|i| u8::try_from(i).unwrap());
    let signature: [u8; 64] = std::array::from_fn(|i| 0x40 + u8::try_from(i).unwrap());
    let ticket = ClientFrame::Ticket {
        ticket: TicketBytes(ticket_bytes),
    };
    let group = ClientFrame::Link {
        kind: LinkKind::Group,
        signature,
    };
    let room = ClientFrame::Link {
        kind: LinkKind::Room,
        signature,
    };
    let done: Vec<RelayFrame> = [
        LinkOutcome::Done,
        LinkOutcome::LinkedRoom,
        LinkOutcome::LinkedAccount,
        LinkOutcome::Store,
    ]
    .into_iter()
    .map(|outcome| RelayFrame::LinkDone { outcome })
    .collect();
    let grace = RelayFrame::Grace { end: 1_768_262_400 };
    let refusals = [RefusalReason::LoginRequired, RefusalReason::AccountDisabled]
        .map(|reason| RelayFrame::Refused { reason });

    let mut expected_ticket = vec![0x12];
    expected_ticket.extend_from_slice(&ticket_bytes);
    assert_eq!(ticket.encode(), expected_ticket, "tag 0x12, ticket [32]");
    let mut expected_group = vec![0x13, 1];
    expected_group.extend_from_slice(&signature);
    assert_eq!(
        group.encode(),
        expected_group,
        "tag 0x13, kind 1, signature"
    );
    assert_eq!(room.encode()[..2], [0x13, 2]);
    assert_eq!(done[3].encode(), [0x92, 4], "tag 0x92, outcome");
    assert_eq!(
        grace.encode(),
        [0x93, 0x00, 0x8b, 0x65, 0x69, 0, 0, 0, 0],
        "tag 0x93, end u64 little-endian"
    );
    assert_eq!(refusals[0].encode(), [0x88, 13]);
    assert_eq!(refusals[1].encode(), [0x88, 14]);

    let named = ClientFrame::DeviceGroup {
        room: RoomId(std::array::from_fn(|i| 0x80 + u8::try_from(i).unwrap())),
    };
    let mut expected_named = vec![0x14];
    expected_named.extend((0x80..0x90).collect::<Vec<u8>>());
    assert_eq!(named.encode(), expected_named, "tag 0x14, room [16]");
    assert_eq!(ClientFrame::decode(&expected_named).unwrap(), named);
    for bad in [vec![0x14], vec![0x14; 16], vec![0x14; 18]] {
        assert_eq!(ClientFrame::decode(&bad), Err(FrameError::Malformed));
    }
    let mut bytes = Vec::new();
    let mut messages: Vec<Vec<u8>> = vec![ticket.encode(), group.encode(), room.encode()];
    messages.extend(done.iter().map(RelayFrame::encode));
    messages.push(grace.encode());
    messages.extend(refusals.iter().map(RelayFrame::encode));
    messages.push(named.encode());
    for message in &messages {
        bytes.extend_from_slice(&u32::try_from(message.len()).unwrap().to_le_bytes());
        bytes.extend_from_slice(message);
    }
    for frame in [&ticket, &group, &room] {
        assert_eq!(ClientFrame::decode(&frame.encode()).unwrap(), *frame);
    }
    for frame in done.iter().chain([&grace]).chain(refusals.iter()) {
        assert_eq!(RelayFrame::decode(&frame.encode()).unwrap(), *frame);
    }
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/frames_v4_accounts.bin");
    if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, &bytes).unwrap();
    }
    assert_eq!(
        std::fs::read(&path).unwrap(),
        bytes,
        "frames_v4_accounts.bin differs"
    );

    for bad in [
        vec![0x12; 32],
        vec![0x12; 34],
        vec![0x13, 0],
        vec![0x13, 3],
        {
            let mut wrong_kind = expected_group.clone();
            wrong_kind[1] = 9;
            wrong_kind
        },
        {
            let mut short = expected_group.clone();
            short.pop();
            short
        },
        {
            let mut long = expected_group;
            long.push(0);
            long
        },
    ] {
        assert_eq!(ClientFrame::decode(&bad), Err(FrameError::Malformed));
    }
    for bad in [
        vec![0x92],
        vec![0x92, 0],
        vec![0x92, 5],
        vec![0x92, 1, 1],
        vec![0x93, 1, 2, 3],
        vec![0x93; 10],
        vec![0x88, 15],
    ] {
        assert_eq!(RelayFrame::decode(&bad), Err(FrameError::Malformed));
    }
}

/// Architect review S8: a debug print of a `Ticket` frame shows no byte of the ticket.
#[test]
fn a_ticket_frame_debug_print_hides_the_ticket() {
    let frame = ClientFrame::Ticket {
        ticket: TicketBytes([0xab; 32]),
    };
    let text = format!("{frame:?}");
    assert!(!text.contains("171") && !text.contains("ab"), "{text}");
    assert!(text.contains("redacted"));
}
