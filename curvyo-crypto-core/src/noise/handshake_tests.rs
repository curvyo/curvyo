//! The payload rule of the handshake (adrs.md §d.2.2 review point 2): a first or second message
//! that carries another payload than `0x01` fails, and so does one of another length.

use zeroize::Zeroizing;

use super::{
    CHANNEL_VERSION, Handshake, Initiator, NOISE_HANDSHAKE_LEN, NoiseError, Prologue, Responder,
};
use crate::{DocumentId, IdentityKeys};

fn keys(n: u8) -> IdentityKeys {
    IdentityKeys::from_entropy(&[n; 64])
}

fn prologue() -> Prologue {
    Prologue::new(&DocumentId([0x42; 16]), "wss://cloud.example.org")
}

/// A raw initiator of the real channel that writes `payload` as its first message.
fn raw_first(payload: &[u8]) -> Vec<u8> {
    let app = keys(1);
    let connector = keys(2);
    let mut handshake = Handshake::build(
        app.agreement_secret(),
        &connector.identity().agreement,
        prologue().as_bytes(),
        Zeroizing::new([3; 32]),
        true,
    )
    .unwrap();
    handshake.write(payload).unwrap()
}

#[test]
fn a_first_message_of_payload_version_2_fails() {
    let first = raw_first(&[2]);
    assert_eq!(first.len(), NOISE_HANDSHAKE_LEN);
    let result = Responder::accept(&keys(2), &keys(1).identity(), &prologue(), [4; 32], &first);
    assert_eq!(result.err(), Some(NoiseError::Handshake));
}

#[test]
fn a_first_message_with_an_empty_or_longer_payload_fails() {
    for payload in [&[][..], &[CHANNEL_VERSION, 0][..]] {
        let first = raw_first(payload);
        let result = Responder::accept(&keys(2), &keys(1).identity(), &prologue(), [4; 32], &first);
        assert_eq!(result.err(), Some(NoiseError::Handshake));
    }
}

#[test]
fn a_second_message_of_payload_version_2_fails() {
    let app = keys(1);
    let connector = keys(2);
    let (initiator, first) =
        Initiator::start(&app, &connector.identity(), &prologue(), [3; 32]).unwrap();
    let mut responder = Handshake::build(
        connector.agreement_secret(),
        &app.identity().agreement,
        prologue().as_bytes(),
        Zeroizing::new([4; 32]),
        false,
    )
    .unwrap();
    assert_eq!(responder.read(&first).unwrap(), [CHANNEL_VERSION]);
    let second = responder.write(&[2]).unwrap();
    assert_eq!(initiator.finish(&second).err(), Some(NoiseError::Handshake));
}
