//! Golden files of the continue-job messages (`specs/x0k2-continue-job` adrs X1, X2, X4),
//! additive: old goldens keep their bytes. `CURVYO_BLESS=1` rewrites them.
#![allow(clippy::unwrap_used)]

mod common;

use common::job_id;
use curvyo_connector_core::{
    EntryPoint, JobMap, ListEntry, MapOperation, Message, Millimetres, decode, encode,
};
use uuid::Uuid;

fn interrupted() -> ListEntry {
    let point = |line, pass| EntryPoint {
        line,
        at: [Millimetres(12.5), Millimetres(30.0)],
        operation: Some("Pocket 2".into()),
        pass: Some(pass),
        passes: Some(5),
        after_change: false,
    };
    ListEntry {
        job_id: Uuid::from_u128(9),
        name: "parts.nc".into(),
        lines: 4000,
        bytes: 91_000,
        sent_by: "Phone".into(),
        position: 0,
        run_next: false,
        interrupted_at: Some(1249),
        restart_line: Some(1100),
        restart_cause: None,
        line_approximate: false,
        entry_points: vec![
            point(1100, 3),
            point(900, 2),
            EntryPoint {
                line: 40,
                at: [Millimetres(0.0), Millimetres(0.0)],
                operation: None,
                pass: None,
                passes: None,
                after_change: false,
            },
        ],
    }
}

fn all() -> Vec<(&'static str, Message)> {
    vec![
        (
            "command_continue_job",
            Message::ContinueJob {
                job_id: job_id(),
                line: 1100,
            },
        ),
        (
            "submit_job_map",
            Message::SubmitJobMap {
                job_id: job_id(),
                map: JobMap {
                    operations: vec![
                        MapOperation {
                            name: "Pocket 2".into(),
                            tool: 1,
                            passes: vec![40, 900, 1100],
                        },
                        MapOperation {
                            name: "Drill".into(),
                            tool: 2,
                            passes: vec![2000],
                        },
                    ],
                },
            },
        ),
        (
            "job_list_continue_points",
            Message::JobList {
                current: None,
                waiting: vec![interrupted()],
                note: None,
            },
        ),
    ]
}

#[test]
fn every_continue_message_matches_its_golden_file_and_round_trips() {
    for (name, message) in all() {
        let path = format!(
            "{}/tests/fixtures/messages/{name}.json",
            env!("CARGO_MANIFEST_DIR")
        );
        if std::env::var_os("CURVYO_BLESS").is_some() {
            std::fs::write(&path, encode(&message).unwrap()).unwrap();
        }
        let golden = std::fs::read_to_string(&path).unwrap();
        assert_eq!(encode(&message).unwrap(), golden, "encoding of {name}");
        assert_eq!(decode(&golden).unwrap(), message, "decoding of {name}");
    }
}

#[test]
fn an_interrupted_entry_of_an_older_connector_decodes_without_entry_points() {
    let golden = std::fs::read_to_string(format!(
        "{}/tests/fixtures/messages/job_list_restart_near.json",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    let Message::JobList { waiting, .. } = decode(&golden).unwrap() else {
        panic!()
    };
    assert_eq!(waiting[0].entry_points, []);
}

/// A known type with a missing field is `Malformed`, never `UnknownType`: the three messages of
/// the plan and map path are in the codec's list of types.
#[test]
fn the_messages_of_continue_job_are_known_types() {
    use curvyo_connector_core::{CodecError, decode};
    for text in [
        r#"{"type":"ContinueJob"}"#,
        r#"{"type":"SubmitJobMap"}"#,
        r#"{"type":"SubmitChangePlan"}"#,
    ] {
        let err = decode(text).unwrap_err();
        assert!(matches!(err, CodecError::Malformed(_)), "{text}: {err:?}");
    }
}
