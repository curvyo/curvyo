//! `specs/3q0n` slice 7 (S7-C6, S7-C23): a plan stays with its job: a job sent behind a running
//! one keeps it, and a restart of an interrupted job either carries it or is refused with words.
#![allow(clippy::unwrap_used)]

mod common;

use std::fmt::Write as _;
use std::sync::Arc;

use common::{chunk, sha256_hex};
use curvyo_connector_core::change_guide::{
    ChangePlan, MeasureKind, MeasurePlan, PlannedChange, PlannedHold, Row,
};
use curvyo_connector_core::{
    ControllerCommand, Dialect, Entry, ErrorCode, Event, Item, JobKind, JobMode, Machine, Message,
    Millimetres, Options, Output, Peer, Role, State, StopPoint,
};
use uuid::Uuid;

/// Lines 1 to 3 set the state, 4 to 28 cut, 29 to 32 are the change (the `M0` is line 32), the
/// rest cuts again.
fn text() -> String {
    let mut text = "G21\nG90\nM3 S12000\n".to_owned();
    for i in 0..25 {
        let _ = writeln!(text, "G1 X{i} Y5 F600");
    }
    text.push_str("M5\nG53 G0 Z-5\n(Tool change: T2)\nM0\n");
    for i in 0..8 {
        let _ = writeln!(text, "G1 X{i} Y6 F600");
    }
    text
}

fn plan(kind: Option<MeasureKind>) -> ChangePlan {
    ChangePlan {
        safe_z: Millimetres(-5.0),
        changes: vec![PlannedChange {
            tool: 2,
            reference: false,
            change_at: None,
            holds: vec![PlannedHold {
                line: 32,
                rows: vec![Row::Stopped, Row::ToolIn, Row::Release],
            }],
            measure: kind.map(|kind| MeasurePlan {
                first: 30,
                last: 31,
                kind,
            }),
        }],
    }
}

fn id() -> Uuid {
    Uuid::from_u128(7)
}

fn mm(v: [f64; 3]) -> [Millimetres; 3] {
    v.map(Millimetres)
}

fn owner() -> Peer {
    Peer::new("Laptop", Role::Owner)
}

fn send(m: &mut Machine, message: Message) -> Output {
    m.handle(Event::Message(message, owner()))
}

fn error_of(out: &Output) -> Option<ErrorCode> {
    out.messages.iter().find_map(|m| match m {
        Message::Error { code, .. } => Some(*code),
        _ => None,
    })
}

/// A machine with the interrupted job restored and its plan submitted.
fn interrupted(plan: &ChangePlan, homed: bool) -> Machine {
    let text = text();
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    m.restore(vec![Item {
        entry: Entry {
            job_id: id(),
            name: "parts.nc".into(),
            lines: u32::try_from(text.lines().count()).unwrap(),
            bytes: text.len() as u64,
            sha256: sha256_hex(&text),
            dialect: Dialect::Gcode,
            mode: Some(JobMode::Spindle),
            sent_by: "Laptop".into(),
            run_next_by: None,
            map: None,
            change_plan: None,
            run_offset: None,
            turn: None,
            references: Default::default(),
            interrupted_at: Some(25),
            stop: Some(StopPoint {
                machine_position: Some(mm([-100.0, -100.0, -5.0])),
                work_offset: Some(mm([0.0; 3])),
                run_from: 1,
                exact: true,
                length: None,
            }),
            interrupt_cause: None,
        },
        text: Arc::from(text.as_str()),
    }]);
    let out = send(
        &mut m,
        Message::SubmitChangePlan {
            job_id: id(),
            plan: plan.clone(),
        },
    );
    assert_eq!(error_of(&out), None);
    m.handle(Event::MachinePosition {
        machine: Some(mm([-100.0, -100.0, -5.0])),
        offset: Some(mm([0.0; 3])),
    });
    if homed {
        m.handle(Event::Homed);
    }
    m
}

fn cause(m: &Machine) -> Option<String> {
    match m.job_list() {
        Message::JobList { waiting, .. } => waiting.into_iter().find_map(|e| e.restart_cause),
        _ => None,
    }
}

fn restart(m: &mut Machine) -> Output {
    let Message::JobList { waiting, .. } = m.job_list() else {
        unreachable!()
    };
    let line = waiting[0].restart_line.unwrap();
    send(m, Message::RestartFromLine { job_id: id(), line })
}

#[test]
fn s7_c06_a_restart_before_the_change_carries_the_plan() {
    let mut m = interrupted(
        &plan(Some(MeasureKind::Plate {
            thickness_mm: Millimetres(10.0),
        })),
        true,
    );
    assert_eq!(cause(&m), None);
    let out = restart(&mut m);
    assert_eq!(error_of(&out), None);
    assert_eq!(m.state(), State::Running);
    // The guide begins before the restart's own start: it knows the measuring lines.
    let at = |f: fn(&ControllerCommand) -> bool| out.commands.iter().position(f);
    let ranges = at(|c| matches!(c, ControllerCommand::ChangeRanges(r) if r == &[(30, 31)]));
    let start = at(|c| matches!(c, ControllerCommand::StartAt { .. }));
    assert!(ranges.unwrap() < start.unwrap(), "{:?}", out.commands);
}

#[test]
fn s7_c06_a_restart_of_a_sensor_job_without_a_stored_length_is_refused_with_the_words() {
    // Superseded by `specs/x0k2-continue-job` criterion 16/17: "start the job over" is gone; an
    // entry stored before slice 3 has no length, so the continue waits for a measurement.
    let mut m = interrupted(&plan(Some(MeasureKind::Sensor)), true);
    let words = "Tool not measured";
    assert_eq!(cause(&m).as_deref(), Some(words));
    let out = restart(&mut m);
    assert_eq!(error_of(&out), Some(ErrorCode::WrongState));
    assert_eq!(m.state(), State::Idle);
    assert_eq!(out.commands, []);
}

#[test]
fn s7_c06_a_restart_inside_a_change_is_refused_and_a_planned_one_needs_a_home() {
    let plan = plan(Some(MeasureKind::Plate {
        thickness_mm: Millimetres(10.0),
    }));
    assert_eq!(
        plan.restart_refusal(31),
        Some("The restart line lies inside a tool change")
    );
    assert_eq!(plan.restart_refusal(10), None);
    assert_eq!(plan.restart_refusal(34), None);
    let mut m = interrupted(&plan, false);
    let out = restart(&mut m);
    assert_eq!(error_of(&out), Some(ErrorCode::HomeRequired));
}

#[test]
fn s7_c06_a_job_waiting_behind_another_keeps_its_plan() {
    let text = "G21\nM5\nM0\nG0 X1\n";
    let mut m =
        Machine::confirming(Options::default()).speaking(Dialect::Gcode, Some(JobMode::Spindle));
    m.handle(Event::ControllerConnected);
    let submit = |m: &mut Machine, job: Uuid, name: &str| {
        send(
            m,
            Message::SubmitJob {
                job_id: job,
                name: name.to_owned(),
                kind: JobKind::Job,
                dialect: Dialect::Gcode,
                mode: Some(JobMode::Spindle),
                bytes: text.len() as u64,
                sha256: sha256_hex(text),
                step_um: None,
                tools: Vec::new(),
                looped: false,
                replaces: None,
            },
        );
        send(m, chunk_of(job, text));
    };
    let (first, second) = (Uuid::from_u128(1), Uuid::from_u128(2));
    submit(&mut m, first, "a.nc");
    submit(&mut m, second, "b.nc");
    assert_eq!(m.state(), State::Ready);
    let plan = ChangePlan {
        safe_z: Millimetres(-5.0),
        changes: vec![PlannedChange {
            tool: 2,
            reference: false,
            change_at: None,
            holds: vec![PlannedHold {
                line: 3,
                rows: vec![Row::Stopped, Row::Release],
            }],
            measure: None,
        }],
    };
    let out = send(
        &mut m,
        Message::SubmitChangePlan {
            job_id: second,
            plan,
        },
    );
    assert_eq!(error_of(&out), None, "{:?}", out.messages);
    // A plan for no job at all is still refused.
    let none = send(
        &mut m,
        Message::SubmitChangePlan {
            job_id: Uuid::from_u128(9),
            plan: ChangePlan {
                safe_z: Millimetres(0.0),
                changes: Vec::new(),
            },
        },
    );
    assert_eq!(error_of(&none), Some(ErrorCode::UnknownJob));
    // The first job runs and ends; the second becomes current with its plan: unhomed, the
    // planned job's start is refused as one with a plan is.
    send(&mut m, Message::Start { job_id: first });
    m.handle(Event::Homed);
    m.handle(Event::JobFinished { elapsed_ms: 5 });
    m.handle(Event::ControllerLost);
    m.handle(Event::ControllerConnected);
    let out = send(&mut m, Message::Start { job_id: second });
    assert_eq!(
        error_of(&out),
        Some(ErrorCode::HomeRequired),
        "{:?}",
        out.messages
    );
}

fn chunk_of(job: Uuid, text: &str) -> Message {
    match chunk(0, text) {
        Message::JobChunk { index, text, .. } => Message::JobChunk {
            job_id: job,
            index,
            text,
        },
        other => other,
    }
}
