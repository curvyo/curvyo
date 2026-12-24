//! Noise `KK` of the connector channel through the public API (yccg-cloud adrs.md §d.2.2,
//! criteria 71 and 72): the frozen golden of the real prologue and payload, per-channel keys,
//! and the failures of a hostile relay (key swap, wrong prologue, replay, reorder, drop, a
//! flipped bit, truncation, oversize).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::missing_panics_doc)]

mod support;

use curvyo_crypto_core::noise::{
    CHANNEL_PROLOGUE_LABEL, Initiator, NOISE_HANDSHAKE_LEN, NOISE_MAX_MESSAGE, NOISE_MAX_PLAINTEXT,
    NOISE_PROTOCOL_NAME, NoiseError, Prologue, Responder, Transport,
};
use curvyo_crypto_core::{DocumentId, IdentityKeys};
use support::{device, golden};

const ROOM: DocumentId = DocumentId([0x6d; 16]);
const RELAY: &str = "wss://cloud.example.org";

fn prologue() -> Prologue {
    Prologue::new(&ROOM, RELAY)
}

/// An app (`device(1)`) opens a channel to a connector (`device(2)`).
fn pair(app_eph: u8, connector_eph: u8) -> (Transport, Transport, Vec<u8>, Vec<u8>) {
    let app = device(1);
    let connector = device(2);
    let (initiator, first) =
        Initiator::start(&app, &connector.identity(), &prologue(), [app_eph; 32]).unwrap();
    let (responder, second) = Responder::accept(
        &connector,
        &app.identity(),
        &prologue(),
        [connector_eph; 32],
        &first,
    )
    .unwrap();
    (initiator.finish(&second).unwrap(), responder, first, second)
}

#[test]
fn the_protocol_name_and_the_prologue_are_the_ones_of_the_security_document() {
    assert_eq!(NOISE_PROTOCOL_NAME, "Noise_KK_25519_ChaChaPoly_SHA256");
    assert_eq!(NOISE_PROTOCOL_NAME.len(), 32);
    assert_eq!(CHANNEL_PROLOGUE_LABEL, b"curvyo-connector-channel-v1");
    let mut expected = b"curvyo-connector-channel-v1".to_vec();
    expected.extend_from_slice(&[0x6d; 16]);
    expected.extend_from_slice(RELAY.as_bytes());
    assert_eq!(prologue().as_bytes(), expected.as_slice());
    assert_eq!(NOISE_HANDSHAKE_LEN, 49);
    assert_eq!(NOISE_MAX_MESSAGE, 65_535);
    assert_eq!(NOISE_MAX_PLAINTEXT, 65_519);
}

/// Frozen once: the two handshake messages and one transport message each way of the real
/// prologue and payload `0x01` with fixed keys and ephemerals.
#[test]
fn the_channel_golden_is_frozen() {
    let (mut app, mut connector, first, second) = pair(0x11, 0x22);
    let to_connector = app.seal(b"{\"type\":\"Status\"}").unwrap();
    let to_app = connector
        .seal(b"{\"type\":\"Status\",\"state\":\"Idle\"}")
        .unwrap();
    assert_eq!(
        connector.open(&to_connector).unwrap(),
        b"{\"type\":\"Status\"}"
    );
    assert_eq!(
        app.open(&to_app).unwrap(),
        b"{\"type\":\"Status\",\"state\":\"Idle\"}"
    );
    let mut bytes = Vec::new();
    for part in [&first, &second, &to_connector, &to_app] {
        bytes.extend_from_slice(&u32::try_from(part.len()).unwrap().to_le_bytes());
        bytes.extend_from_slice(part);
    }
    golden("noise_kk_channel_v1.bin", &bytes);
}

#[test]
fn each_channel_has_its_own_keys() {
    let (mut a1, _, first1, _) = pair(0x11, 0x22);
    let (_, mut c2, first2, _) = pair(0x33, 0x44);
    assert_ne!(first1, first2);
    let message = a1.seal(b"Stop").unwrap();
    assert_eq!(c2.open(&message), Err(NoiseError::Unauthentic));
}

#[test]
fn a_swapped_connector_key_fails_at_the_second_message() {
    let app = device(1);
    let connector = device(2);
    let impostor = device(9);
    // The app was handed the impostor's key in place of the connector's: the real connector
    // cannot read message 1.
    let (_, first) = Initiator::start(&app, &impostor.identity(), &prologue(), [5; 32]).unwrap();
    assert_eq!(
        Responder::accept(&connector, &app.identity(), &prologue(), [6; 32], &first).err(),
        Some(NoiseError::Handshake)
    );
    // An impostor answering for the connector the app expects: message 2 fails.
    let (initiator, first) =
        Initiator::start(&app, &connector.identity(), &prologue(), [5; 32]).unwrap();
    let forged = Responder::accept(&impostor, &app.identity(), &prologue(), [6; 32], &first);
    // The impostor cannot even read message 1 (`ss` and `es` use the connector's key) ...
    assert_eq!(forged.err(), Some(NoiseError::Handshake));
    // ... and a message 2 the impostor makes for itself does not finish the app's handshake.
    let (_, own_first) =
        Initiator::start(&app, &impostor.identity(), &prologue(), [5; 32]).unwrap();
    let (_, impostor_second) =
        Responder::accept(&impostor, &app.identity(), &prologue(), [6; 32], &own_first).unwrap();
    assert_eq!(
        initiator.finish(&impostor_second).err(),
        Some(NoiseError::Handshake)
    );
}

#[test]
fn a_swapped_app_key_fails_at_the_connector() {
    let app = device(1);
    let connector = device(2);
    let (_, first) = Initiator::start(&app, &connector.identity(), &prologue(), [5; 32]).unwrap();
    assert_eq!(
        Responder::accept(
            &connector,
            &device(3).identity(),
            &prologue(),
            [6; 32],
            &first
        )
        .err(),
        Some(NoiseError::Handshake)
    );
}

#[test]
fn another_room_or_relay_url_fails() {
    let app = device(1);
    let connector = device(2);
    let (_, first) = Initiator::start(&app, &connector.identity(), &prologue(), [5; 32]).unwrap();
    for other in [
        Prologue::new(&DocumentId([0x6e; 16]), RELAY),
        Prologue::new(&ROOM, "wss://cloud.example.org/"),
        Prologue::new(&ROOM, "wss://other.example.org"),
    ] {
        assert_eq!(
            Responder::accept(&connector, &app.identity(), &other, [6; 32], &first).err(),
            Some(NoiseError::Handshake)
        );
    }
}

#[test]
fn a_replayed_first_message_gets_an_answer_the_replayer_cannot_use() {
    let app = device(1);
    let connector = device(2);
    let (_, _, first, second) = pair(0x11, 0x22);
    // The relay replays message 1: the connector answers with a fresh ephemeral ...
    let (mut replayed, answer) =
        Responder::accept(&connector, &app.identity(), &prologue(), [0x77; 32], &first).unwrap();
    assert_ne!(answer, second);
    // ... and the replayer, who has no app key, can send nothing the connector opens: a
    // transport message of the original channel does not open on the replayed one.
    let (mut original_app, _, _, _) = pair(0x11, 0x22);
    let message = original_app.seal(b"Start").unwrap();
    assert_eq!(replayed.open(&message), Err(NoiseError::Unauthentic));
}

#[test]
fn replay_reorder_and_drop_of_transport_messages_fail_and_stay_failed() {
    // Replay.
    let (mut app, mut connector, _, _) = pair(1, 2);
    let m1 = app.seal(b"one").unwrap();
    assert_eq!(connector.open(&m1).unwrap(), b"one");
    assert_eq!(connector.open(&m1), Err(NoiseError::Unauthentic));
    assert!(connector.has_failed());
    // A failed transport opens nothing again, not even the right next message.
    let m2 = app.seal(b"two").unwrap();
    assert_eq!(connector.open(&m2), Err(NoiseError::Unauthentic));

    // Reorder.
    let (mut app, mut connector, _, _) = pair(1, 2);
    let m1 = app.seal(b"one").unwrap();
    let m2 = app.seal(b"two").unwrap();
    assert_eq!(connector.open(&m2), Err(NoiseError::Unauthentic));
    assert_eq!(connector.open(&m1), Err(NoiseError::Unauthentic));

    // Drop.
    let (mut app, mut connector, _, _) = pair(1, 2);
    let _dropped = app.seal(b"one").unwrap();
    let m2 = app.seal(b"two").unwrap();
    assert_eq!(connector.open(&m2), Err(NoiseError::Unauthentic));
}

#[test]
fn a_flipped_bit_or_a_cut_message_fails() {
    for cut in [true, false] {
        let (mut app, mut connector, _, _) = pair(1, 2);
        let mut message = app.seal(b"Pause").unwrap();
        if cut {
            message.pop();
        } else {
            message[2] ^= 0x01;
        }
        assert_eq!(connector.open(&message), Err(NoiseError::Unauthentic));
    }
    let (mut app, mut connector, _, _) = pair(1, 2);
    let _ = app.seal(b"x").unwrap();
    assert_eq!(connector.open(&[0; 15]), Err(NoiseError::Unauthentic));
}

#[test]
fn handshake_messages_of_another_length_or_a_flipped_bit_fail() {
    let app = device(1);
    let connector = device(2);
    let (_, first) = Initiator::start(&app, &connector.identity(), &prologue(), [5; 32]).unwrap();
    assert_eq!(first.len(), NOISE_HANDSHAKE_LEN);
    let mut longer = first.clone();
    longer.push(0);
    for bad in [first[..48].to_vec(), longer, Vec::new()] {
        assert_eq!(
            Responder::accept(&connector, &app.identity(), &prologue(), [6; 32], &bad).err(),
            Some(NoiseError::Handshake)
        );
    }
    for i in [0, 31, 32, 48] {
        let mut flipped = first.clone();
        flipped[i] ^= 0x80;
        assert_eq!(
            Responder::accept(&connector, &app.identity(), &prologue(), [6; 32], &flipped).err(),
            Some(NoiseError::Handshake)
        );
    }
    let (initiator, first) =
        Initiator::start(&app, &connector.identity(), &prologue(), [5; 32]).unwrap();
    let (_, mut second) =
        Responder::accept(&connector, &app.identity(), &prologue(), [6; 32], &first).unwrap();
    second[40] ^= 1;
    assert_eq!(initiator.finish(&second).err(), Some(NoiseError::Handshake));
}

#[test]
fn the_largest_plaintext_seals_and_one_byte_more_is_refused() {
    let (mut app, mut connector, _, _) = pair(1, 2);
    let big = vec![0xab; NOISE_MAX_PLAINTEXT];
    let message = app.seal(&big).unwrap();
    assert_eq!(message.len(), NOISE_MAX_MESSAGE);
    assert_eq!(connector.open(&message).unwrap(), big);
    assert_eq!(
        app.seal(&vec![0; NOISE_MAX_PLAINTEXT + 1]),
        Err(NoiseError::TooLarge)
    );
    assert_eq!(
        connector.open(&vec![0; NOISE_MAX_MESSAGE + 1]),
        Err(NoiseError::TooLarge)
    );
    assert!(connector.has_failed());
}

#[test]
fn the_same_keys_and_entropy_give_the_same_messages() {
    let app: IdentityKeys = device(1);
    let connector = device(2);
    let (_, a) = Initiator::start(&app, &connector.identity(), &prologue(), [5; 32]).unwrap();
    let (_, b) = Initiator::start(&app, &connector.identity(), &prologue(), [5; 32]).unwrap();
    assert_eq!(a, b);
}
