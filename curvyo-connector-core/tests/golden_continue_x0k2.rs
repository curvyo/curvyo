//! Golden files of the continue-job messages (`specs/x0k2-continue-job` adrs X1, X2, X4),
//! additive: old goldens keep their bytes. `CURVYO_BLESS=1` rewrites them.
#![allow(clippy::unwrap_used)]

mod common;

use common::job_id;
use curvyo_connector_core::{
    EntryPoint, JobMap, ListEntry, MapOperation, Message, Millimetres, OffsetAxis, OffsetChange,
    Rigid, ToolChoice, ToolNeed, Turn, decode, encode,
};
use uuid::Uuid;

fn interrupted() -> ListEntry {
    let point = |line, pass| EntryPoint {
        block: None,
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
                block: None,
                line: 40,
                at: [Millimetres(0.0), Millimetres(0.0)],
                operation: None,
                pass: None,
                passes: None,
                after_change: false,
            },
        ],
        offset_change: Vec::new(),
        reference: None,
        run_offset: None,
        turn: None,
        references: Default::default(),
        tool_need: None,
        interrupt_cause: None,
    }
}

/// A laser job whose offset was set again and that was continued with a reference before
/// (`specs/x0k2-continue-job` criteria 11, 14, 26).
fn workpiece_step() -> ListEntry {
    ListEntry {
        job_id: Uuid::from_u128(10),
        name: "sign.gcode".into(),
        lines: 4000,
        bytes: 91_000,
        sent_by: "Phone".into(),
        position: 0,
        run_next: false,
        interrupted_at: Some(1249),
        interrupt_cause: None,
        restart_line: Some(1100),
        restart_cause: Some("Work offset changed".into()),
        line_approximate: false,
        entry_points: Vec::new(),
        offset_change: vec![
            OffsetChange {
                axis: OffsetAxis::X,
                old: Millimetres(10.0),
                new: Millimetres(12.5),
            },
            OffsetChange {
                axis: OffsetAxis::Z,
                old: Millimetres(-2.0),
                new: Millimetres(-1.5),
            },
        ],
        reference: Some([Millimetres(40.0), Millimetres(12.25)]),
        run_offset: None,
        turn: Some(Rigid {
            turn: curvyo_connector_core::Turn::IDENTITY,
            shift: [Millimetres(1.5), Millimetres(-0.75)],
        }),
        references: Default::default(),
        tool_need: None,
    }
}

#[allow(clippy::too_many_lines)] // one table of goldens
fn all() -> Vec<(&'static str, Message)> {
    vec![
        (
            "command_continue_job",
            Message::ContinueJob {
                job_id: job_id(),
                line: 1100,
                workpiece: None,
                references: Vec::new(),
                tool: None,
            },
        ),
        (
            "submit_job_map",
            Message::SubmitJobMap {
                job_id: job_id(),
                map: JobMap {
                    references: None,
                    marks: None,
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
            // Slice 7: a laser job's map names its two reference marks (an older connector
            // answers `Malformed` and the job is sent without the points).
            "submit_job_map_laser",
            Message::SubmitJobMap {
                job_id: job_id(),
                map: JobMap {
                    operations: Vec::new(),
                    references: Some([
                        [Millimetres(15.0), Millimetres(15.0)],
                        [Millimetres(125.0), Millimetres(25.0)],
                    ]),
                    marks: Some([9, 16]),
                },
            },
        ),
        (
            "command_continue_job_workpiece",
            Message::ContinueJob {
                job_id: job_id(),
                line: 1100,
                workpiece: Some([Millimetres(12.5), Millimetres(5.0), Millimetres(-1.5)]),
                references: Vec::new(),
                tool: None,
            },
        ),
        (
            "command_continue_job_reference",
            Message::ContinueJob {
                job_id: job_id(),
                line: 1100,
                workpiece: None,
                references: vec![[Millimetres(141.5), Millimetres(62.25)]],
                tool: None,
            },
        ),
        (
            "command_continue_job_two_references",
            Message::ContinueJob {
                job_id: job_id(),
                line: 1100,
                workpiece: None,
                references: vec![
                    [Millimetres(180.0), Millimetres(-30.0)],
                    [Millimetres(180.0), Millimetres(70.0)],
                ],
                tool: None,
            },
        ),
        (
            "command_set_job_reference",
            Message::SetJobReference {
                job_id: job_id(),
                index: 2,
            },
        ),
        (
            "job_list_turned_with_references",
            Message::JobList {
                current: None,
                waiting: vec![ListEntry {
                    references: [
                        Some([Millimetres(20.0), Millimetres(20.0)]),
                        Some([Millimetres(120.0), Millimetres(20.0)]),
                    ],
                    run_offset: Some([Millimetres(0.0), Millimetres(0.0)]),
                    turn: Some(Rigid {
                        turn: Turn::new(0.0, 1.0).unwrap(),
                        shift: [Millimetres(200.0), Millimetres(-50.0)],
                    }),
                    ..workpiece_step()
                }],
                note: None,
            },
        ),
        (
            "command_continue_job_tool",
            Message::ContinueJob {
                job_id: job_id(),
                line: 1100,
                workpiece: None,
                references: Vec::new(),
                tool: Some(ToolChoice::Measured),
            },
        ),
        (
            "job_list_tool_stopped_at_change",
            Message::JobList {
                current: None,
                waiting: vec![ListEntry {
                    tool_need: Some(ToolNeed::StoppedAtChange),
                    restart_cause: Some("Stopped at a tool change".into()),
                    restart_line: Some(1249),
                    entry_points: Vec::new(),
                    ..interrupted()
                }],
                note: None,
            },
        ),
        (
            "job_list_tool_length_missing",
            Message::JobList {
                current: None,
                waiting: vec![ListEntry {
                    tool_need: Some(ToolNeed::LengthMissing),
                    restart_cause: Some("Tool not measured".into()),
                    ..interrupted()
                }],
                note: None,
            },
        ),
        (
            "job_list_workpiece_step",
            Message::JobList {
                current: None,
                waiting: vec![workpiece_step()],
                note: None,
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
        r#"{"type":"SetJobReference"}"#,
        r#"{"type":"SubmitJobMap"}"#,
        r#"{"type":"SubmitChangePlan"}"#,
    ] {
        let err = decode(text).unwrap_err();
        assert!(matches!(err, CodecError::Malformed(_)), "{text}: {err:?}");
    }
}
