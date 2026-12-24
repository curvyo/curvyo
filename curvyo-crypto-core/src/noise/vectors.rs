//! The published `Noise_KK_25519_ChaChaPoly_SHA256` vectors (cacophony, copied to
//! `tests/fixtures/noise_kk_vectors.json`) run through this module's handshake with the
//! vectors' fixed ephemerals as the caller's entropy, byte for byte.

use zeroize::Zeroizing;

use super::{Handshake, NOISE_PROTOCOL_NAME};

const VECTORS: &str = include_str!("../../tests/fixtures/noise_kk_vectors.json");

fn hex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
        .collect()
}

fn hex32(text: &str) -> [u8; 32] {
    hex(text).try_into().unwrap()
}

/// Every `"key": "value"` string pair of one vector object, in order.
fn pairs(object: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = object;
    while let Some(start) = rest.find('"') {
        let after = &rest[start + 1..];
        let Some(end) = after.find('"') else { break };
        let key = after[..end].to_owned();
        let tail = after[end + 1..].trim_start();
        if let Some(value_part) = tail.strip_prefix(':') {
            let value_part = value_part.trim_start();
            if let Some(value) = value_part.strip_prefix('"') {
                let close = value.find('"').unwrap();
                out.push((key, value[..close].to_owned()));
                rest = &value[close + 1..];
                continue;
            }
        }
        rest = &after[end + 1..];
    }
    out
}

fn value<'a>(pairs: &'a [(String, String)], key: &str) -> &'a str {
    &pairs.iter().find(|(k, _)| k == key).unwrap().1
}

#[test]
fn the_published_kk_vectors_hold_byte_for_byte() {
    let objects: Vec<&str> = VECTORS.split("\"protocol_name\"").skip(1).collect();
    assert!(!objects.is_empty(), "no vector in the fixture");
    for object in objects {
        let all = pairs(&format!("\"protocol_name\"{object}"));
        assert_eq!(value(&all, "protocol_name"), NOISE_PROTOCOL_NAME);
        let mut initiator = Handshake::build(
            &hex32(value(&all, "init_static")),
            &hex32(value(&all, "init_remote_static")),
            &hex(value(&all, "init_prologue")),
            Zeroizing::new(hex32(value(&all, "init_ephemeral"))),
            true,
        )
        .unwrap();
        let mut responder = Handshake::build(
            &hex32(value(&all, "resp_static")),
            &hex32(value(&all, "resp_remote_static")),
            &hex(value(&all, "resp_prologue")),
            Zeroizing::new(hex32(value(&all, "resp_ephemeral"))),
            false,
        )
        .unwrap();
        let messages: Vec<(Vec<u8>, Vec<u8>)> = all
            .iter()
            .filter(|(k, _)| k == "payload")
            .zip(all.iter().filter(|(k, _)| k == "ciphertext"))
            .map(|((_, p), (_, c))| (hex(p), hex(c)))
            .collect();
        assert_eq!(messages.len(), 6);

        let (p, c) = &messages[0];
        assert_eq!(&initiator.write(p).unwrap(), c, "message 1");
        assert_eq!(&responder.read(c).unwrap(), p);
        let (p, c) = &messages[1];
        assert_eq!(&responder.write(p).unwrap(), c, "message 2");
        assert_eq!(&initiator.read(c).unwrap(), p);
        let hash = hex(value(&all, "handshake_hash"));
        assert_eq!(initiator.0.get_handshake_hash(), hash.as_slice());
        assert_eq!(responder.0.get_handshake_hash(), hash.as_slice());

        let mut initiator = initiator.into_transport().unwrap();
        let mut responder = responder.into_transport().unwrap();
        for (i, (p, c)) in messages.iter().enumerate().skip(2) {
            let (from, to) = if i % 2 == 0 {
                (&mut initiator, &mut responder)
            } else {
                (&mut responder, &mut initiator)
            };
            assert_eq!(&from.seal(p).unwrap(), c, "message {}", i + 1);
            assert_eq!(&to.open(c).unwrap(), p);
        }
    }
}
