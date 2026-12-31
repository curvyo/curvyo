//! The wire of canonical jobs (`specs/bkdk-canonical-machine-interface` S1-C38, ADR 3vpj decision
//! 10): golden messages for the additive minors, and the proof that an older client's messages
//! still parse (the goldens of today stay unchanged and are read by `golden_messages.rs`).
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::{fixture, job_id};
use curvyo_connector_core::{
    ControllerInfo, Dialect, DroppedWord, EntryPoint, Formats, JobKind, JobMap, JobMode,
    MapOperation, Message, Millimetres, RejectDetail, RejectReason, decode, encode,
};

fn golden(name: &str, message: &Message) {
    let path = format!(
        "{}/tests/fixtures/messages/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let encoded = encode(message).unwrap();
    if std::env::var_os("CURVYO_WRITE_GOLDEN").is_some() {
        std::fs::write(&path, &encoded).unwrap();
    }
    assert_eq!(encoded, fixture(&format!("messages/{name}.json")), "{name}");
    assert_eq!(&decode(&encoded).unwrap(), message, "{name} round trip");
}

#[test]
fn s1_c38_submit_job_rs274ngc() {
    golden(
        "submit_job_rs274ngc",
        &Message::SubmitJob {
            job_id: job_id(),
            name: "hello_mill.ngc".into(),
            kind: JobKind::Job,
            dialect: Dialect::Rs274ngc,
            mode: None,
            bytes: 330,
            sha256: "afdfb1bfea4a611e31fc3372a8960825bb26d849ab5c4de252388c182ac1b7cd".into(),
            step_um: None,
            tools: Vec::new(),
            looped: false,
            replaces: None,
        },
    );
}

#[test]
fn s1_c38_job_rejected_not_canonical_carries_line_word_and_text() {
    golden(
        "job_rejected_not_canonical",
        &Message::JobRejected {
            job_id: job_id(),
            reason: RejectReason::NotCanonical,
            detail: Some(RejectDetail {
                line: 1234,
                word: "M4".into(),
                text: "Line 1,234: M4 is not in the mill-mach3 dialect".into(),
            }),
        },
    );
}

#[test]
fn s1_c38_job_accepted_warnings() {
    golden(
        "job_accepted_warnings",
        &Message::JobAccepted {
            job_id: job_id(),
            position: None,
            warnings: vec![
                DroppedWord {
                    line: 3,
                    word: "G40".into(),
                },
                DroppedWord {
                    line: 20,
                    word: "G80".into(),
                },
            ],
        },
    );
}

#[test]
fn s1_c38_welcome_formats_and_dialect_keys() {
    golden(
        "machines_formats",
        &one_machine(
            Some(ControllerInfo {
                name: "GRBL".into(),
                firmware: "grblHAL 1.1f".into(),
                dialect: Dialect::Gcode,
                mode: Some(JobMode::Spindle),
                port: None,
                baud: Some(115_200),
                settings: None,
                dialect_keys: Some(
                    [
                        "mill-grbl",
                        "mill-grblm3",
                        "mill-grblstm",
                        "mill-grblhal",
                        "laser-grbl",
                        "laser-grblhal",
                    ]
                    .map(String::from)
                    .to_vec(),
                ),
            }),
            Some(Formats {
                version: "0.1.0".into(),
                canonical: vec![1],
                config: Vec::new(),
            }),
        ),
    );
}

#[test]
fn s1_c38_submit_job_map_names_blocks() {
    golden(
        "submit_job_map_blocks",
        &Message::SubmitJobMap {
            job_id: job_id(),
            map: JobMap {
                operations: vec![MapOperation {
                    name: "Pocket".into(),
                    tool: 1,
                    passes: vec![7, 17],
                }],
                references: None,
                marks: None,
            },
        },
    );
}

#[test]
fn s1_c38_an_entry_point_names_its_block() {
    let point = EntryPoint {
        line: 23,
        at: [Millimetres(15.0), Millimetres(15.0)],
        operation: Some("Holes".into()),
        pass: Some(1),
        passes: Some(1),
        after_change: false,
        block: Some(17),
    };
    let json = serde_json::to_string(&point).unwrap();
    assert_eq!(
        json,
        r#"{"line":23,"at":[15.0,15.0],"operation":"Holes","pass":1,"passes":1,"block":17}"#
    );
    assert_eq!(serde_json::from_str::<EntryPoint>(&json).unwrap(), point);
}

#[test]
fn s1_c38_an_older_clients_messages_still_parse() {
    // A `JobRejected` without `detail`, a `JobAccepted` without `warnings` and a `Welcome` with
    // the name only.
    for old in [
        r#"{"type":"JobRejected","job_id":"67e55044-10b1-426f-9247-bb680e5fe0c8","reason":"HashMismatch"}"#,
        r#"{"type":"JobAccepted","job_id":"67e55044-10b1-426f-9247-bb680e5fe0c8"}"#,
        r#"{"type":"Welcome","connector_name":"x"}"#,
    ] {
        let message = decode(old).unwrap();
        // Written again, the new fields stay out: an older reader sees what it knew.
        assert_eq!(encode(&message).unwrap(), old);
        assert!(!encode(&message).unwrap().contains("detail\":null"));
    }
    // A point without `block` (an older connector) reads as a point of a dialect job.
    let old = r#"{"line":8,"at":[1.0,2.0]}"#;
    assert_eq!(serde_json::from_str::<EntryPoint>(old).unwrap().block, None);
}

#[test]
fn s1_c28_job_rejected_mode_mismatch_names_why_on_linuxcnc() {
    golden(
        "job_rejected_linuxcnc_laser",
        &Message::JobRejected {
            job_id: job_id(),
            reason: RejectReason::ModeMismatch,
            detail: Some(RejectDetail {
                line: 0,
                word: String::new(),
                text: "LinuxCNC takes spindle jobs only for now".into(),
            }),
        },
    );
}

#[test]
fn s1b_c09_submit_job_with_a_tool_table() {
    golden(
        "submit_job_rs274ngc_tools",
        &Message::SubmitJob {
            job_id: job_id(),
            name: "hello_mill.ngc".into(),
            kind: JobKind::Job,
            dialect: Dialect::Rs274ngc,
            mode: None,
            bytes: 330,
            sha256: "afdfb1bfea4a611e31fc3372a8960825bb26d849ab5c4de252388c182ac1b7cd".into(),
            step_um: None,
            tools: vec![curvyo_connector_core::JobTool {
                number: 2,
                name: Some("Flat 3.175 mm".into()),
                description: Some("Flat 3.175 mm, 2 flutes".into()),
                rpm: Some(12_000),
            }],
            looped: false,
            replaces: None,
        },
    );
}

/// A `Machines` of one machine, where the controller and the formats travel since protocol 2.
fn one_machine(
    controller: Option<curvyo_connector_core::ControllerInfo>,
    formats: Option<curvyo_connector_core::Formats>,
) -> Message {
    Message::Machines {
        machines: vec![curvyo_connector_core::MachineSummary {
            id: curvyo_connector_core::MachineId::new(curvyo_connector_core::Uuid::from_u128(
                0x1111_1111_1111_4111_8111_1111_1111_1111,
            )),
            name: "Laser".into(),
            kind: "grbl-serial".into(),
            spindle: false,
            fixed: false,
            controller,
            formats,
            frame: None,
            jobs_head: None,
            state: curvyo_connector_core::State::Idle,
            alarm: None,
            detail: None,
            job: None,
            job_name: None,
            waiting: 0,
        }],
    }
}
