//! `specs/0177` criteria 4, 17, 22 and 23: the machine in the envelope, the refusal of protocol 1
//! and the list of machines on the wire.
#![allow(clippy::unwrap_used)]

use curvyo_connector_core::{
    CodecError, Envelope, ErrorCode, Handshake, MachineId, MachineSummary, Message, Outcome,
    PROTOCOL_VERSION, Progress, State, Uuid, decode, decode_envelope, encode_envelope,
};

fn laser() -> MachineId {
    MachineId::new(Uuid::from_u128(0x1111_1111_1111_4111_8111_1111_1111_1111))
}

fn golden(name: &str) -> String {
    // A frame that names its machine is not a bare message: it has a folder of its own.
    let folder = if ["start_machine", "status_machine"].contains(&name) {
        "envelopes"
    } else {
        "messages"
    };
    let path = format!(
        "{}/tests/fixtures/{folder}/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(path).unwrap().trim_end().to_owned()
}

/// The golden file is read, names `machine` and is written back byte for byte.
fn round(name: &str, machine: Option<MachineId>) -> Message {
    let text = golden(name);
    let envelope = decode_envelope(&text).unwrap();
    assert_eq!(envelope.machine, machine, "{name}");
    assert_eq!(encode_envelope(&envelope).unwrap(), text, "{name}");
    envelope.message
}

#[test]
fn the_machine_stands_after_the_type() {
    let text = encode_envelope(&Envelope {
        machine: Some(laser()),
        message: Message::Stop,
    })
    .unwrap();
    assert_eq!(
        text,
        r#"{"type":"Stop","machine":"11111111-1111-4111-8111-111111111111"}"#
    );
    assert_eq!(decode_envelope(&text).unwrap().machine, Some(laser()));
    // Nothing reads such a frame and drops the id.
    assert!(matches!(decode(&text), Err(CodecError::Malformed(_))));
}

#[test]
fn a_flattened_message_takes_the_machine() {
    let task = golden("add_service_task_days");
    let named = task.replacen(
        r#""AddServiceTask","#,
        &format!(r#""AddServiceTask","machine":"{}","#, laser()),
        1,
    );
    assert_eq!(
        decode_envelope(&named).unwrap().message,
        decode(&task).unwrap()
    );
}

#[test]
fn a_message_of_the_connector_names_no_machine() {
    let text = format!(r#"{{"type":"ListClients","machine":"{}"}}"#, laser());
    assert!(matches!(
        decode_envelope(&text),
        Err(CodecError::Malformed(_))
    ));
    let bad = r#"{"type":"Stop","machine":"laser"}"#;
    assert!(matches!(
        decode_envelope(bad),
        Err(CodecError::Malformed(_))
    ));
}

#[test]
fn an_error_may_name_the_machine_of_its_request() {
    for name in [
        "error_no_machine",
        "error_machine_not_named",
        "error_unknown_machine",
    ] {
        let Message::Error { code, .. } = round(name, None) else {
            panic!("{name}");
        };
        assert!(
            matches!(
                code,
                ErrorCode::NoMachine | ErrorCode::MachineNotNamed | ErrorCode::UnknownMachine
            ),
            "{name}"
        );
    }
}

#[test]
fn protocol_one_is_told_to_update() {
    let hello = |protocol| Message::Hello {
        protocol,
        software: "curvyo-app".to_owned(),
        version: "0.1.0".to_owned(),
        client_name: None,
        keyring_heads: Vec::new(),
    };
    for (protocol, words) in [(1, "Update Curvyo."), (3, "Update the connector.")] {
        let mut handshake = Handshake::new();
        let Outcome::Close(Message::Error { code, message }) =
            handshake.on_message(&hello(protocol))
        else {
            panic!("protocol {protocol} passed");
        };
        assert_eq!(code, ErrorCode::UnsupportedProtocol);
        assert!(message.ends_with(words), "{message}");
        assert_eq!(handshake.on_message(&Message::GetStatus), Outcome::Closed);
    }
    assert_eq!(PROTOCOL_VERSION, 2);
    assert_eq!(Handshake::new().on_message(&hello(2)), Outcome::Hello);
}

#[test]
fn machines_lists_every_machine_without_ports() {
    let Message::Machines { machines } = round("machines_two", None) else {
        panic!("not the list");
    };
    assert_eq!(machines.len(), 2);
    assert_eq!(machines[0].id, laser());
    assert_eq!(machines[0].state, State::Running);
    assert_eq!(machines[0].job.as_ref().map(|j| j.lines), Some(200));
    assert_eq!(machines[1].waiting, 1);
    assert_eq!(
        machines
            .iter()
            .map(|m| m.machine_kind().word())
            .collect::<Vec<_>>(),
        ["Laser", "Mill"]
    );
    assert!(!golden("machines_two").contains("\"port\""));
    assert!(matches!(
        round("machines_none", None),
        Message::Machines { machines } if machines.is_empty()
    ));
    assert!(matches!(round("get_machines", None), Message::GetMachines));
}

#[test]
fn a_started_job_names_its_machine() {
    assert!(matches!(
        round("start_machine", Some(laser())),
        Message::Start { .. }
    ));
    assert!(matches!(
        round("status_machine", Some(laser())),
        Message::Status {
            state: State::Running,
            job: Some(Progress { .. }),
            ..
        }
    ));
}

#[test]
fn every_edit_has_a_golden_file() {
    for name in ["connector", "add", "set", "rename", "remove"] {
        let message = round(&format!("edit_config_{name}"), None);
        assert!(
            matches!(&message, Message::EditConfig { edits } if edits.len() == 1),
            "{name}"
        );
    }
    let applied = round("config_applied_added", None);
    assert!(matches!(
        applied,
        Message::ConfigApplied { token: None, added } if added.len() == 1
    ));
}

#[test]
fn a_percent_and_not_a_line_makes_a_new_list() {
    let Message::Machines { machines } = round("machines_two", None) else {
        panic!("not the list");
    };
    let at = |line| {
        let mut m: MachineSummary = machines[0].clone();
        m.job.as_mut().unwrap().line = line;
        m
    };
    assert!(!at(10).changed_from(&at(11)));
    assert!(at(10).changed_from(&at(12)));
    let mut waiting = at(10);
    waiting.waiting += 1;
    assert!(waiting.changed_from(&at(10)));
}
