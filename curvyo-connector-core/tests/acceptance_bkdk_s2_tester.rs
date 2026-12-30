//! Tester's acceptance tests of `specs/bkdk-canonical-machine-interface` slice 2 in the connector
//! core: S2-C5, S2-C6, S2-C7 (intake of a job's outputs), S2-C12 (access and refusals of the hand
//! switch) and S2-C13 (the wire). Written from specification.md before the implementation was
//! read; the wire texts are written here, not taken from the implementation's goldens.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

mod common;

use common::sha256_hex;
use curvyo_connector_core::canonical::{CanonicalFacts, Family, StoredConfig};
use curvyo_connector_core::{
    Dialect, ErrorCode, Event, JobKind, JobMode, Machine, Message, Mode, Options, Peer,
    RejectReason, Role, admit, decode, encode,
};
use machine_formats_core::gcode::MachineConfig;
use serde_json::{Value, json};

fn owner() -> Peer {
    Peer::new("Laptop", Role::Owner)
}

fn cfg() -> MachineConfig {
    serde_json::from_str(
        r#"{"format":2,"outputs":[
          {"output":1,"kind":"digital","target":{"pin":{"number":3}}},
          {"output":2,"kind":"digital","target":{"hook":{"id":"relay"}}}]}"#,
    )
    .unwrap()
}

fn machine(family: Family, config: Option<MachineConfig>) -> Machine {
    let mut m = Machine::new(Options::default())
        .speaking(Dialect::Gcode, Some(JobMode::Spindle))
        .of_family(family);
    m.handle(Event::ControllerConnected);
    m.handle(Event::ControllerFacts(CanonicalFacts {
        family,
        s_max: Some(1000),
    }));
    m.set_machine_config(config.map(|config| StoredConfig {
        config,
        base: "b1".to_owned(),
    }));
    m
}

const JOB: &str = "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nM3 S12000\nG0 Z5\nG0 X10 Y10\n\
                   M64 P2\nG0 X20 Y10\nM65 P2\nG0 Z5\nM5\nM2\n";

fn upload(m: &mut Machine, text: &str) -> Vec<Message> {
    let mut out = m.handle(Event::Message(
        Message::SubmitJob {
            job_id: common::job_id(),
            name: "job.ngc".to_owned(),
            kind: JobKind::Job,
            dialect: Dialect::Rs274ngc,
            mode: None,
            bytes: text.len() as u64,
            sha256: sha256_hex(text),
            step_um: None,
            tools: Vec::new(),
            looped: false,
            replaces: None,
        },
        owner(),
    ));
    out.messages.extend(
        m.handle(Event::Message(common::chunk(0, text), owner()))
            .messages,
    );
    out.messages
}

fn rejected(messages: &[Message]) -> Option<(RejectReason, u32, String)> {
    messages.iter().find_map(|m| match m {
        Message::JobRejected {
            reason,
            detail: Some(d),
            ..
        } => Some((*reason, d.line, d.text.clone())),
        _ => None,
    })
}

fn accepted(messages: &[Message]) -> bool {
    messages
        .iter()
        .any(|m| matches!(m, Message::JobAccepted { .. }))
}

// S2-C5
#[test]
fn s2_c5_an_unmapped_output_is_refused_with_line_and_words_with_no_config_and_with_no_outputs() {
    for config in [None, Some(MachineConfig::default())] {
        let mut m = machine(Family::Grbl, config);
        let r = rejected(&upload(&mut m, JOB)).expect("refused");
        assert_eq!(
            r,
            (
                RejectReason::NotCanonical,
                6,
                "Line 6: output 2 is not mapped on this machine".to_owned()
            )
        );
    }
}

// S2-C6
#[test]
fn s2_c6_a_hook_that_was_not_announced_refuses_the_send_with_output_add_on_and_cause() {
    let mut m = machine(Family::Grbl, Some(cfg()));
    let r = rejected(&upload(&mut m, JOB)).expect("refused");
    assert_eq!(r.0, RejectReason::NotCanonical);
    assert_eq!(r.1, 6);
    assert!(
        r.2.starts_with("Line 6: output 2: add-on relay is not available ("),
        "{}",
        r.2
    );
    // announced but unusable: the cause the Addons list gives
    m.set_addons(vec![("relay".to_owned(), false)]);
    m.set_unavailable(vec![("relay".to_owned(), "missing".to_owned())]);
    let r = rejected(&upload(&mut m, JOB)).expect("refused");
    assert_eq!(
        r.2,
        "Line 6: output 2: add-on relay is not available (Hook missing)"
    );
    // announced and usable: accepted
    m.set_unavailable(Vec::new());
    assert!(accepted(&upload(&mut m, JOB)));
}

#[test]
fn s2_c6_a_job_that_does_not_touch_the_output_is_not_affected() {
    let mut m = machine(Family::Grbl, Some(cfg()));
    let plain =
        "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nM3 S12000\nG0 Z5\nG0 X10 Y10\nM5\nM2\n";
    assert!(accepted(&upload(&mut m, plain)));
}

#[test]
fn s2_c6_the_pin_output_needs_no_add_on() {
    let mut m = machine(Family::Grbl, Some(cfg()));
    let pin = JOB.replace("P2", "P1");
    // translation may refuse a pin on the generic dialect, but never for a missing add-on
    let r = rejected(&upload(&mut m, &pin));
    if let Some((_, _, text)) = r {
        assert!(!text.contains("add-on"), "{text}");
    }
}

// S2-C7
#[test]
fn s2_c7_a_linuxcnc_connector_refuses_every_output_block_with_its_line() {
    let mut m = machine(Family::LinuxCnc, Some(cfg()));
    m.set_addons(vec![("relay".to_owned(), false)]);
    let r = rejected(&upload(&mut m, JOB)).expect("refused");
    assert_eq!(
        r,
        (
            RejectReason::NotCanonical,
            6,
            "Line 6: LinuxCNC takes no outputs yet".to_owned()
        )
    );
}

// S2-C12: access
#[test]
fn s2_c12_a_member_gets_owner_required_an_owner_and_nobody_else_is_admitted() {
    let m = Message::SetOutput {
        output: 2,
        value: 100,
    };
    assert_eq!(
        admit(Mode::Configured, Some(Role::Member), &m),
        Err(ErrorCode::OwnerRequired)
    );
    assert_eq!(admit(Mode::Configured, Some(Role::Owner), &m), Ok(()));
    assert!(admit(Mode::Configured, None, &m).is_err());
    assert!(admit(Mode::Maintenance { window_open: true }, None, &m).is_err());
}

// S2-C13: the wire, texts written by hand
fn parse(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

#[test]
fn s2_c13_set_output_is_a_message_with_type_output_and_value() {
    let message = Message::SetOutput {
        output: 2,
        value: 100,
    };
    assert_eq!(
        parse(&encode(&message).unwrap()),
        json!({"type":"SetOutput","output":2,"value":100})
    );
    assert_eq!(
        decode(r#"{"type":"SetOutput","output":2,"value":0}"#).unwrap(),
        Message::SetOutput {
            output: 2,
            value: 0
        }
    );
    // out-of-range numbers are not a message
    assert!(decode(r#"{"type":"SetOutput","output":2,"value":300}"#).is_err());
    assert!(decode(r#"{"type":"SetOutput","output":2}"#).is_err());
}

#[test]
fn s2_c13_addons_carry_the_switch_kind_and_an_optional_value_left_out_when_unknown() {
    let wire = r#"{"type":"Addons","addons":[
        {"id":"relay","kind":"switch","flow":false,"usable":true,"value":100},
        {"id":"air","kind":"air-pump","flow":true,"usable":true}]}"#;
    let m = decode(wire).unwrap();
    let Message::Addons { addons, .. } = &m else {
        panic!("not Addons")
    };
    assert_eq!(addons[0].kind, "switch");
    assert_eq!(addons[0].value, Some(100));
    assert_eq!(addons[1].value, None);
    let back = parse(&encode(&m).unwrap());
    assert_eq!(back["addons"][0]["value"], 100);
    assert!(
        back["addons"][1].get("value").is_none(),
        "a value that is unknown is left out: {back}"
    );
}

#[test]
fn s2_c13_no_error_code_is_added_and_an_older_message_type_is_unknown() {
    // an older connector answers UnknownType: this one reads the same text as an unknown type
    assert!(
        decode(r#"{"type":"SetOutputX","output":2,"value":1}"#)
            .unwrap_err()
            .to_string()
            .contains("unknown message type")
    );
    // the codes the slice uses exist already
    for c in [
        ErrorCode::OwnerRequired,
        ErrorCode::Busy,
        ErrorCode::NotForController,
        ErrorCode::InvalidConfig,
        ErrorCode::UnknownType,
    ] {
        let _ = c;
    }
}
