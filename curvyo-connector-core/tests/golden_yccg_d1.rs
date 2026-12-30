//! `specs/yccg-cloud` stage d1: the goldens of the new messages, fields and error code (criteria
//! 80, 81, 124), and the log chain's goldens with a changed, a removed and an inserted line.
#![allow(clippy::unwrap_used)]

mod common;

use common::fixture;
use curvyo_connector_core::log_chain::{BreakKind, LogHead, verify};
use curvyo_connector_core::{
    ConnectorMode, ErrorCode, LogHeads, LogName, Message, Role, Secret, Unpaired, decode, encode,
};

fn head(n: u64, c: char) -> LogHead {
    LogHead {
        n,
        hash: c.to_string().repeat(64),
    }
}

fn all() -> Vec<(&'static str, Message)> {
    vec![
        ("rotate", Message::Rotate),
        (
            "rotated",
            Message::Rotated {
                token: Some(Secret::new("ab".repeat(32))),
                spki_sha256: "cd".repeat(32),
                identity_next: None,
                unpaired: vec![Unpaired {
                    name: "Workshop PC".into(),
                    role: Role::Member,
                }],
            },
        ),
        (
            "token_renewed",
            Message::TokenRenewed {
                token: Secret::new("ef".repeat(32)),
            },
        ),
        (
            "get_log_since",
            Message::GetLogSince {
                log: LogName::Admin,
                n: 1204,
            },
        ),
        (
            "welcome_log_heads",
            Message::Welcome {
                connector_name: "workshop-laser".into(),
                controller: None,
                mode: Some(ConnectorMode::Configured { owner: None }),
                formats: None,
                log_heads: Some(LogHeads {
                    admin: Some(head(1204, 'a')),
                    jobs: Some(head(0, 'b')),
                }),
                cloud: None,
                frame: None,
            },
        ),
        (
            "error_token_expired",
            Message::Error {
                code: ErrorCode::TokenExpired,
                message: "This token expired; pair this computer again.".into(),
            },
        ),
    ]
}

#[test]
fn every_new_message_matches_its_golden_file_and_round_trips() {
    for (name, message) in all() {
        let golden = fixture(&format!("messages/{name}.json"));
        assert_eq!(encode(&message).unwrap(), golden, "encoding of {name}");
        assert_eq!(decode(&golden).unwrap(), message, "decoding of {name}");
    }
    assert_eq!(
        serde_json::to_string(&ErrorCode::ALL[26..28]).unwrap(),
        fixture("errors/codes_yccg_d1.json")
    );
}

#[test]
fn a_status_with_the_exit_flag_and_one_without_decode() {
    let golden = fixture("messages/status_exit_after_job.json");
    assert!(matches!(
        decode(&golden).unwrap(),
        Message::Status {
            exit_after_job: true,
            ..
        }
    ));
    assert!(matches!(
        decode(&fixture("messages/status_idle.json")).unwrap(),
        Message::Status {
            exit_after_job: false,
            ..
        }
    ));
}

#[test]
fn the_chained_log_golden_is_intact_and_its_three_breaks_are_found() {
    let intact = verify(&fixture("log_chain/admin_chained.log"));
    assert!(intact.intact());
    assert_eq!((intact.lines, intact.before_chaining), (6, 1));
    for (file, line, kind) in [
        ("log_chain/admin_changed.log", 3, BreakKind::Changed),
        ("log_chain/admin_removed.log", 4, BreakKind::Removed),
        ("log_chain/admin_inserted.log", 5, BreakKind::Inserted),
    ] {
        let found = verify(&fixture(file)).first_break.unwrap();
        assert_eq!((found.line, found.kind), (line, kind), "{file}");
    }
}
