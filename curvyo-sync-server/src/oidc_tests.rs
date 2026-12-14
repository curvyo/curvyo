//! The key rule of the provider's key set, tested (ADR k68q note 2026-12-14 decision 8).

use openidconnect::core::CoreJsonWebKeySet;
use serde_json::{Value, json};

use super::{filtered, printable};

fn key(file: &str) -> Value {
    let text = match file {
        "rsa1024" => include_str!("../tests/fixtures/oidc/rsa1024.jwk.json"),
        "p384" => include_str!("../tests/fixtures/oidc/p384.jwk.json"),
        _ => include_str!("../tests/fixtures/oidc/p256.jwk.json"),
    };
    serde_json::from_str(text).unwrap()
}

fn kids(set: &CoreJsonWebKeySet) -> Vec<String> {
    set.keys()
        .iter()
        .map(|k| {
            serde_json::to_value(k).unwrap()["kid"]
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect()
}

/// An RSA key of 1,024 bits and an EC key on P-384 are dropped; a P-256 key stays.
#[test]
fn weak_and_foreign_keys_are_dropped() {
    let set: CoreJsonWebKeySet =
        serde_json::from_value(json!({"keys": [key("rsa1024"), key("p384"), key("p256")]}))
            .unwrap();
    assert_eq!(
        kids(&set),
        ["weak", "p-384", "p-256"],
        "all three were read"
    );
    assert_eq!(kids(&filtered(&set)), ["p-256"]);
}

/// A foreign discovery document's issuer reaches the log without a control character, and short.
#[test]
fn a_text_from_the_provider_is_printable_and_short_in_the_log() {
    assert_eq!(
        printable("https://id.example\u{1b}[31m\r\nfake"),
        "https://id.example?[31m??fake"
    );
    assert_eq!(printable(&"x".repeat(1_000)).chars().count(), 200);
}
