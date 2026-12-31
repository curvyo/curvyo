//! `specs/0177` criteria 4 to 6: every message kind has a scope; which machine a request means.
#![allow(clippy::unwrap_used)]

use curvyo_connector_core::{
    ErrorCode, MachineId, Message, MessageKind, Scope, Uuid, decode_envelope, resolve_machine,
    scope,
};

/// The kinds of the connector, and `Error`; every other kind is a machine's. The log kinds follow
/// the log, so they stand in neither list.
const CONNECTOR: [&str; 37] = [
    "Hello",
    "Pair",
    "Auth",
    "ListPorts",
    "ApplyConfig",
    "EditConfig",
    "GetConfig",
    "GetMachines",
    "Machines",
    "IssueCode",
    "ListClients",
    "RevokeClient",
    "Rotate",
    "Enrol",
    "CancelEnrol",
    "EnrolCode",
    "EnrolCheck",
    "Enrolled",
    "EnrolFailed",
    "GetCloud",
    "Cloud",
    "KeyringEntries",
    "Reset",
    "Shutdown",
    "Welcome",
    "Authenticated",
    "Ports",
    "ConfigApplied",
    "Config",
    "CodeIssued",
    "Clients",
    "ClientRevoked",
    "Rotated",
    "TokenRenewed",
    "ResetDone",
    "ShuttingDown",
    "Paired",
];

fn fixtures() -> Vec<String> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");
    ["messages", "envelopes"]
        .iter()
        .flat_map(|dir| std::fs::read_dir(format!("{root}/{dir}")).unwrap())
        .map(|e| std::fs::read_to_string(e.unwrap().path()).unwrap())
        .collect()
}

#[test]
fn every_kind_has_a_scope() {
    let mut seen = std::collections::BTreeSet::new();
    for text in fixtures() {
        let message = decode_envelope(text.trim_end()).unwrap().message;
        let name = format!("{:?}", message.kind());
        seen.insert(name.clone());
        let expected = match (name.as_str(), &message) {
            ("Error", _) => Scope::Answer,
            ("GetLog" | "GetLogSince" | "LogLines", _) => continue,
            _ if CONNECTOR.contains(&name.as_str()) => Scope::Connector,
            _ => Scope::Machine,
        };
        assert_eq!(scope(&message), expected, "{name}");
    }
    for name in CONNECTOR {
        assert!(
            MessageKind::ALL.iter().any(|k| format!("{k:?}") == name),
            "{name}"
        );
    }
    assert!(seen.len() > 60, "{}", seen.len());
}

#[test]
fn the_log_messages_follow_their_log() {
    for (log, expected) in [("Jobs", Scope::Machine), ("Admin", Scope::Connector)] {
        for text in [
            format!(r#"{{"type":"GetLog","log":"{log}","last":1}}"#),
            format!(r#"{{"type":"GetLogSince","log":"{log}","n":1}}"#),
            format!(r#"{{"type":"LogLines","log":"{log}","lines":[]}}"#),
        ] {
            let message = decode_envelope(&text).unwrap().message;
            assert_eq!(scope(&message), expected, "{text}");
        }
    }
    assert_eq!(scope(&Message::Stop), Scope::Machine);
}

#[test]
fn the_only_machine_is_the_default() {
    let (a, b) = (
        MachineId::new(Uuid::from_u128(1)),
        MachineId::new(Uuid::from_u128(2)),
    );
    assert_eq!(resolve_machine(None, &[a]), Ok(a));
    assert_eq!(resolve_machine(Some(b), &[a, b]), Ok(b));
    assert_eq!(
        resolve_machine(None, &[a, b]),
        Err(ErrorCode::MachineNotNamed)
    );
    assert_eq!(resolve_machine(None, &[]), Err(ErrorCode::NoMachine));
}

#[test]
fn unknown_machine_is_refused() {
    let (a, b) = (
        MachineId::new(Uuid::from_u128(1)),
        MachineId::new(Uuid::from_u128(2)),
    );
    assert_eq!(
        resolve_machine(Some(b), &[a]),
        Err(ErrorCode::UnknownMachine)
    );
}
