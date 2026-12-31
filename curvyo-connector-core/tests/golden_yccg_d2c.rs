//! `specs/yccg-cloud` stage d2c: the goldens of the enrolment, cloud and keyring messages and
//! fields (criteria 67, 75, 87, 89; adrs.md §d.2.4, §d.2.6, §d.2.7, §d.2.9), all additive: a
//! message of before reads as it did.
#![allow(clippy::unwrap_used)]

mod common;

use common::fixture;
use curvyo_connector_core::cloud::{CloudState, EnrolFailure, WelcomeCloud};
use curvyo_connector_core::{ErrorCode, Message, Secret, decode, encode};

fn all() -> Vec<(&'static str, Message)> {
    let mut messages = vec![
        (
            "enrol",
            Message::Enrol {
                url: "wss://cloud.example.org".into(),
                replace: true,
            },
        ),
        ("cancel_enrol", Message::CancelEnrol),
        (
            "enrol_code",
            Message::EnrolCode {
                code: Secret::new("K7QM-4XTR"),
                expires_in_s: 300,
            },
        ),
        (
            "enrol_check",
            Message::EnrolCheck {
                words: vec![
                    "maple".into(),
                    "otter".into(),
                    "fjord".into(),
                    "lamp".into(),
                ],
                app_fingerprint: "A7KQ 3MZT 9XWD 4PLR".into(),
                app_name: None,
            },
        ),
        (
            "enrol_check_named",
            Message::EnrolCheck {
                words: vec![
                    "maple".into(),
                    "otter".into(),
                    "fjord".into(),
                    "lamp".into(),
                ],
                app_fingerprint: "A7KQ 3MZT 9XWD 4PLR".into(),
                app_name: Some("Marc's laptop".into()),
            },
        ),
        (
            "enrolled",
            Message::Enrolled {
                room_short: "c0c0c0c0".into(),
                owner: "Marc Luehr".into(),
            },
        ),
        (
            "enrol_failed",
            Message::EnrolFailed {
                reason: EnrolFailure::AlreadyEnrolled,
                busy: Vec::new(),
            },
        ),
        // `specs/0177` criterion 43: a connector with several machines names those with a job.
        (
            "enrol_failed_busy",
            Message::EnrolFailed {
                reason: EnrolFailure::JobRunning,
                busy: vec!["Laser".into(), "Router".into()],
            },
        ),
        ("get_cloud", Message::GetCloud),
        (
            "cloud",
            Message::Cloud {
                url: Some("wss://cloud.example.org".into()),
                room_short: Some("c0c0c0c0".into()),
                owner: Some("Marc Luehr".into()),
                state: CloudState::OwnerDisabled,
                since: Some("2026-12-23T09:14:00Z".into()),
            },
        ),
    ];
    messages.extend(cloud_and_keyring());
    messages
}

/// The `Cloud`, keyring and `Welcome` goldens.
fn cloud_and_keyring() -> Vec<(&'static str, Message)> {
    vec![
        (
            "cloud_none",
            Message::Cloud {
                url: None,
                room_short: None,
                owner: None,
                state: CloudState::None,
                since: None,
            },
        ),
        (
            "keyring_entries",
            Message::KeyringEntries {
                entries: vec!["0a0b".into()],
            },
        ),
        (
            "hello_keyring_heads",
            Message::Hello {
                protocol: 2,
                software: "curvyo-app".into(),
                version: "1".into(),
                client_name: Some("Marc's browser".into()),
                keyring_heads: vec!["9e".repeat(32)],
            },
        ),
        (
            "auth_member",
            Message::Auth {
                token: "c2VjcmV0".into(),
                member: Some("ab".repeat(32)),
            },
        ),
        (
            "welcome_cloud",
            Message::Welcome {
                connector_name: "workshop-laser".into(),
                mode: None,
                log_heads: None,
                cloud: Some(WelcomeCloud {
                    keyring_heads: vec!["9e".repeat(32)],
                    rotation_next: Some("5d".repeat(64)),
                    lan_spki_sha256: Some("cd".repeat(32)),
                }),
            },
        ),
        (
            "error_keyring_behind",
            Message::Error {
                code: ErrorCode::KeyringBehind,
                message: "This machine waits for your latest change.".into(),
            },
        ),
    ]
}

#[test]
fn every_d2c_message_matches_its_golden_file_and_round_trips() {
    for (name, message) in all() {
        let path = format!("messages/{name}.json");
        if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_some() {
            let full = format!("{}/tests/fixtures/{path}", env!("CARGO_MANIFEST_DIR"));
            std::fs::write(full, encode(&message).unwrap()).unwrap();
        }
        let golden = fixture(&path);
        assert_eq!(encode(&message).unwrap(), golden, "encoding of {name}");
        assert_eq!(decode(&golden).unwrap(), message, "decoding of {name}");
    }
    assert_eq!(
        serde_json::to_string(&ErrorCode::ALL[28..29]).unwrap(),
        "[\"KeyringBehind\"]"
    );
}

/// The fields of d2c are left out when empty, so the LAN's `Hello`, `Auth` and `Welcome` keep
/// their bytes.
#[test]
fn the_new_fields_are_left_out_when_empty() {
    let plain = Message::Auth {
        token: "x".into(),
        member: None,
    };
    assert_eq!(encode(&plain).unwrap(), r#"{"type":"Auth","token":"x"}"#);
    assert_eq!(
        decode(r#"{"type":"Enrol","url":"wss://c"}"#).unwrap(),
        Message::Enrol {
            url: "wss://c".into(),
            replace: false
        }
    );
}
