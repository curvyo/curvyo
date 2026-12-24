//! Protocol 6 (yccg-cloud adrs.md §d.2.1): the channel frames, `Serving`, `Owner` and the link
//! kind `machine` byte for byte (goldens `frames_v6_channels.bin`, `frames_v6_owner.bin`), and
//! every truncated, bad or oversized form refused as malformed without a panic.

#![allow(clippy::unwrap_used)]

use std::path::PathBuf;

use curvyo_crypto_core::MemberId;
use curvyo_sync_core::{
    CHANNEL_BODY_MAX, ChannelReason, ClientFrame, FrameError, LinkKind, OWNER_NAME_MAX,
    PROTOCOL_MACHINE, PROTOCOL_TAGS, PROTOCOL_VERSION, RelayFrame,
};

const TARGET: MemberId = MemberId([0x5c; 32]);

fn client_frames() -> Vec<ClientFrame> {
    vec![
        ClientFrame::ChannelOpen {
            channel: 7,
            target: TARGET,
            handshake: vec![0xa1; 49],
        },
        ClientFrame::ChannelMsg {
            channel: 7,
            bytes: vec![0xb2; 20],
        },
        ClientFrame::ChannelClose {
            channel: 7,
            reason: ChannelReason::Closed,
        },
        ClientFrame::Serving,
        ClientFrame::Link {
            kind: LinkKind::Machine,
            signature: [0x33; 64],
        },
    ]
}

fn relay_frames() -> Vec<RelayFrame> {
    vec![
        RelayFrame::ChannelIncoming {
            channel: 1,
            from: TARGET,
            handshake: vec![0xa1; 49],
        },
        RelayFrame::ChannelData {
            channel: 1,
            bytes: vec![0xc3; 3],
        },
        RelayFrame::ChannelEnded {
            channel: 1,
            reason: ChannelReason::Gone,
        },
    ]
}

fn golden(name: &str, bytes: &[u8]) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, bytes).unwrap();
    }
    assert_eq!(std::fs::read(&path).unwrap(), bytes, "{name} differs");
}

fn framed(messages: impl IntoIterator<Item = Vec<u8>>) -> Vec<u8> {
    let mut bytes = Vec::new();
    for message in messages {
        bytes.extend_from_slice(&u32::try_from(message.len()).unwrap().to_le_bytes());
        bytes.extend_from_slice(&message);
    }
    bytes
}

#[test]
fn the_protocol_numbers_and_limits() {
    assert_eq!(PROTOCOL_VERSION, 6);
    assert_eq!(PROTOCOL_MACHINE, 6);
    assert_eq!(PROTOCOL_TAGS, 5);
    assert_eq!(CHANNEL_BODY_MAX, 65_535);
    assert_eq!(OWNER_NAME_MAX, 255);
    for (byte, reason) in [
        (0, ChannelReason::Closed),
        (1, ChannelReason::Offline),
        (2, ChannelReason::Gone),
        (3, ChannelReason::Rate),
        (4, ChannelReason::Limit),
        (5, ChannelReason::TooLarge),
        (6, ChannelReason::Protocol),
    ] {
        assert_eq!(reason.to_byte(), byte);
        assert_eq!(ChannelReason::from_byte(byte), Some(reason));
    }
    assert_eq!(ChannelReason::from_byte(7), None);
}

/// Each message's length `u32`, then the message; regenerate with `CURVYO_UPDATE_GOLDEN=1`.
#[test]
fn channel_frames_match_their_golden_bytes() {
    let mut messages = Vec::new();
    for frame in client_frames() {
        let message = frame.encode();
        assert_eq!(ClientFrame::decode(&message).unwrap(), frame);
        messages.push(message);
    }
    for frame in relay_frames() {
        let message = frame.encode();
        assert_eq!(RelayFrame::decode(&message).unwrap(), frame);
        messages.push(message);
    }
    let mut open = vec![0x1b, 7, 0, 0, 0];
    open.extend_from_slice(&TARGET.0);
    open.extend_from_slice(&[0xa1; 49]);
    assert_eq!(messages[0], open);
    assert_eq!(&messages[1][..5], [0x1c, 7, 0, 0, 0]);
    assert_eq!(messages[2], [0x1d, 7, 0, 0, 0, 0]);
    assert_eq!(messages[3], [0x1e]);
    assert_eq!(messages[4][..2], [0x13, 3], "link kind 3 is machine");
    assert_eq!(&messages[5][..5], [0x97, 1, 0, 0, 0]);
    assert_eq!(messages[6], [0x98, 1, 0, 0, 0, 0xc3, 0xc3, 0xc3]);
    assert_eq!(messages[7], [0x99, 1, 0, 0, 0, 2]);
    golden("frames_v6_channels.bin", &framed(messages));
}

#[test]
fn owner_frames_match_their_golden_bytes() {
    let frames = [
        RelayFrame::Owner {
            name: "Ada Lovelace".to_owned(),
        },
        RelayFrame::Owner {
            name: String::new(),
        },
        RelayFrame::Owner {
            name: "ü".repeat(127),
        },
    ];
    let mut messages = Vec::new();
    for frame in frames {
        let message = frame.encode();
        assert_eq!(RelayFrame::decode(&message).unwrap(), frame);
        messages.push(message);
    }
    assert_eq!(messages[1], [0x9a]);
    assert_eq!(messages[0][0], 0x9a);
    assert_eq!(&messages[0][1..], b"Ada Lovelace");
    golden("frames_v6_owner.bin", &framed(messages));
}

#[test]
fn every_truncated_channel_frame_is_malformed() {
    let messages: Vec<(Vec<u8>, bool)> = client_frames()
        .iter()
        .map(|f| (f.encode(), true))
        .chain(relay_frames().iter().map(|f| (f.encode(), false)))
        .collect();
    for (message, client) in messages {
        // Every cut below the header (tag, number and, for an open, the member id) and the
        // body cut to nothing.
        let header = match message[0] {
            0x1b | 0x97 => 37,
            0x1c | 0x98 | 0x1d | 0x99 => 5,
            0x13 => 66,
            _ => 1,
        };
        for len in 0..header.min(message.len()) {
            let cut = &message[..len];
            let result = if client {
                ClientFrame::decode(cut).map(|_| ())
            } else {
                RelayFrame::decode(cut).map(|_| ())
            };
            assert_eq!(
                result,
                Err(FrameError::Malformed),
                "{:02x} cut at {len}",
                message[0]
            );
        }
    }
}

#[test]
fn bad_channel_frames_are_malformed() {
    let bad_client: Vec<Vec<u8>> = vec![
        vec![0x1d, 1, 0, 0, 0, 7],    // an unknown reason
        vec![0x1d, 1, 0, 0, 0, 0, 0], // a trailing byte
        vec![0x1e, 0],                // `Serving` has no body
        vec![0x1c, 1, 0, 0, 0],       // an empty message
        vec![0x13, 4],                // an unknown link kind
        vec![0x1f],                   // an unknown tag
    ];
    for message in bad_client {
        assert_eq!(
            ClientFrame::decode(&message),
            Err(FrameError::Malformed),
            "{message:02x?}"
        );
    }
    let mut long_owner = vec![0x9a];
    long_owner.extend_from_slice(&[b'a'; OWNER_NAME_MAX + 1]);
    for message in [
        vec![0x99, 1, 0, 0, 0, 9],
        vec![0x9a, 0xc3],
        long_owner,
        vec![0x98, 1, 0, 0, 0],
        vec![0x9b],
    ] {
        assert_eq!(
            RelayFrame::decode(&message),
            Err(FrameError::Malformed),
            "{:02x?}",
            &message[..message.len().min(8)]
        );
    }
}

/// A body over 65,535 bytes reads, so the relay ends that one channel `too-large` and not the
/// connection; a message over 64 MiB is `TooLarge` as every frame.
#[test]
fn an_oversized_body_reads_and_a_message_over_64_mib_is_too_large() {
    let frame = ClientFrame::ChannelMsg {
        channel: 2,
        bytes: vec![0; CHANNEL_BODY_MAX + 1],
    };
    assert_eq!(ClientFrame::decode(&frame.encode()).unwrap(), frame);
    let mut huge = vec![0x1c, 2, 0, 0, 0];
    huge.resize(64 * 1024 * 1024 + 1, 0);
    assert_eq!(ClientFrame::decode(&huge), Err(FrameError::TooLarge));
}
