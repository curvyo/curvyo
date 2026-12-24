//! `specs/x0k2-continue-job` slice 3 (criteria 16 to 19, adrs X7): the Tool step of a continue at
//! the connector: Same tool is the default, the sensor length is written back at Start, a new
//! tool needs a Z write or a contact since the stop, and a stop inside a change releases its
//! entry only after that. Black box through `Machine::handle`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::fmt::Write as _;
use std::sync::Arc;

use common::sha256_hex;
use curvyo_connector_core::change_guide::{
    ChangePlan, MeasureKind, MeasurePlan, PlannedChange, PlannedHold, Row,
};
use curvyo_connector_core::{
    ConfirmLog, ControllerCommand, Dialect, Entry, ErrorCode, Event, Feed, Item, JobMap, JobMode,
    JogAxis, ListEntry, ListLog, Machine, MapOperation, Message, Millimetres, Options, Output,
    Peer, ProbeResult, ProbeSign, Role, State, StopPoint, ToolChoice, ToolLength, ToolLog,
    ToolNeed, ZeroAxes,
};
use uuid::Uuid;

fn id() -> Uuid {
    Uuid::from_u128(9)
}

fn owner() -> Peer {
    Peer::new("Laptop", Role::Owner)
}

fn mm3(v: [f64; 3]) -> [Millimetres; 3] {
    v.map(Millimetres)
}

/// Lines 8 and 18 are the passes of tool 1; lines 30 to 33 are the change to tool 2 (the `M0` is
/// line 33); lines 40 and 50 are the passes of tool 2.
fn text() -> String {
    let mut text =
        "G21\nG90\nG17\nM3 S12000\nG0 X10 Y5 Z5\nG1 Z-2 F300\nG1 X7 Y5 F800\n".to_owned();
    for n in 8..=29 {
        let _ = writeln!(text, "G1 X{n} Y5 F800");
    }
    text.push_str("M5\nG53 G0 Z-5\n(Tool change: T2)\nM0\nM3 S12000\n");
    text.push_str("G0 X10 Y5 Z5\nG1 Z-2 F300\n");
    for n in 37..=60 {
        let _ = writeln!(text, "G1 X{n} Y6 F800");
    }
    text
}

fn map() -> JobMap {
    JobMap {
        references: None,
        marks: None,
        operations: vec![
            MapOperation {
                name: "Pocket".into(),
                tool: 1,
                passes: vec![8, 18],
            },
            MapOperation {
                name: "Drill".into(),
                tool: 2,
                passes: vec![40, 50],
            },
        ],
    }
}

fn plan(sensor: bool) -> ChangePlan {
    ChangePlan {
        safe_z: Millimetres(-5.0),
        changes: vec![PlannedChange {
            tool: 2,
            reference: false,
            change_at: None,
            holds: vec![PlannedHold {
                line: 33,
                rows: vec![Row::Stopped, Row::ToolIn, Row::Release],
            }],
            measure: sensor.then_some(MeasurePlan {
                first: 31,
                last: 32,
                kind: MeasureKind::Sensor,
            }),
        }],
    }
}

fn length(offset: f64) -> ToolLength {
    ToolLength {
        reference_z: Millimetres(-40.0),
        offset: Millimetres(offset),
    }
}

/// A homed mill with the job interrupted at line `acked`, its map, a plan (a sensor one when
/// `sensor`) and the stored `length`; the live work offset is `live`.
fn mill(acked: u32, sensor: bool, stored: Option<ToolLength>, live: [f64; 3]) -> Machine {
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
            map: Some(map()),
            change_plan: Some(plan(sensor)),
            run_offset: None,
            turn: None,
            references: Default::default(),
            interrupted_at: Some(acked),
            interrupt_cause: None,
            stop: Some(StopPoint {
                machine_position: Some(mm3([-100.0, -100.0, -5.0])),
                work_offset: Some(mm3([0.0, 0.0, -12.0])),
                run_from: 1,
                exact: true,
                length: stored,
            }),
        },
        text: Arc::from(text.as_str()),
    }]);
    m.handle(Event::MachinePosition {
        machine: Some(mm3([-100.0, -100.0, -5.0])),
        offset: Some(mm3(live)),
    });
    m.handle(Event::Homed);
    m
}

fn row(m: &Machine) -> ListEntry {
    match m.job_list() {
        Message::JobList { waiting, .. } => waiting
            .into_iter()
            .find(|e| e.interrupted_at.is_some())
            .expect("the interrupted row is listed"),
        other => panic!("{other:?}"),
    }
}

fn press(m: &mut Machine, line: u32, tool: Option<ToolChoice>) -> Output {
    m.handle(Event::Message(
        Message::ContinueJob {
            job_id: id(),
            line,
            workpiece: None,
            references: Vec::new(),
            tool,
        },
        owner(),
    ))
}

/// The press at the proposed line.
fn proceed(m: &mut Machine, tool: Option<ToolChoice>) -> Output {
    let line = row(m).restart_line.unwrap();
    press(m, line, tool)
}

fn refusal(out: &Output) -> Option<(ErrorCode, String)> {
    out.messages.iter().find_map(|m| match m {
        Message::Error { code, message } => Some((*code, message.clone())),
        _ => None,
    })
}

fn entry_lines(out: &Output) -> Vec<String> {
    out.commands
        .iter()
        .find_map(|c| match c {
            ControllerCommand::StartAt { entry, .. } => Some(entry.clone()),
            _ => None,
        })
        .expect("the continue starts")
}

fn zero_z(m: &mut Machine) {
    let out = m.handle(Event::Message(
        Message::SetZero { axes: ZeroAxes::Z },
        owner(),
    ));
    assert_eq!(refusal(&out), None);
}

/// One probing leg down that ends with `result`.
fn probe(m: &mut Machine, result: ProbeResult) {
    let out = m.handle(Event::Message(
        Message::Probe {
            axis: JogAxis::Z,
            direction: ProbeSign::Minus,
            max_travel: Millimetres(20.0),
            feed: Feed(100.0),
        },
        owner(),
    ));
    assert_eq!(refusal(&out), None, "{out:?}");
    m.handle(Event::ProbeEnded(result));
}

fn contact(z: f64) -> ProbeResult {
    ProbeResult::Contact(mm3([-100.0, -100.0, z]))
}

const LIVE: [f64; 3] = [0.0, 0.0, -12.0];

#[test]
fn c16_same_tool_is_the_default_and_a_sensor_job_gets_its_stored_length_written_first() {
    let mut m = mill(25, true, Some(length(-2.5)), LIVE);
    let shown = row(&m);
    assert_eq!(shown.tool_need, None, "the step opens as Same tool");
    assert_eq!(shown.restart_cause, None);
    let out = press(&mut m, shown.restart_line.unwrap(), None);
    assert_eq!(refusal(&out), None, "{out:?}");
    let lines = entry_lines(&out);
    let g43 = lines
        .iter()
        .position(|l| l == "G43.1 Z-2.5")
        .expect("{lines:?}");
    let retract = lines
        .iter()
        .position(|l| l.starts_with("G53 G0 Z"))
        .unwrap();
    let stop = lines.iter().position(|l| l == "M5").unwrap();
    assert!(
        stop < g43 && g43 < retract,
        "after M5, before the retract: {lines:?}"
    );
    // admin.log records "same tool" with the owner (the accepted risk of Frage d3et B).
    let tool = out.list_log.iter().find_map(|l| match l {
        ListLog::Continued { confirmed, by, .. } => Some((confirmed.tool, by.clone())),
        _ => None,
    });
    assert_eq!(tool, Some((Some(ToolLog::Same), "Laptop".to_owned())));
}

#[test]
fn c16_a_job_without_a_sensor_writes_no_length() {
    let mut m = mill(25, false, None, LIVE);
    assert_eq!(row(&m).tool_need, None);
    let out = proceed(&mut m, None);
    assert_eq!(refusal(&out), None, "{out:?}");
    assert!(!entry_lines(&out).iter().any(|l| l.starts_with("G43")));
}

#[test]
fn c16_a_reset_that_cleared_the_length_is_no_change_of_the_work_offset() {
    // The stored Z holds the -2.5 length; the reset dropped it: live Z = stored - offset.
    let dropped = [0.0, 0.0, -9.5];
    let m = mill(25, true, Some(length(-2.5)), dropped);
    assert_eq!(row(&m).offset_change, []);
    let mut m = m;
    let out = proceed(&mut m, None);
    assert_eq!(refusal(&out), None, "no Workpiece confirm: {out:?}");
    // Without a stored length the same live Z is a change the owner must confirm (X6).
    let old = mill(25, true, None, dropped);
    assert_eq!(row(&old).offset_change.len(), 1);
}

#[test]
fn c16_new_tool_on_a_sensor_job_writes_the_contact_less_the_reference() {
    let mut m = mill(25, true, Some(length(-2.5)), LIVE);
    probe(&mut m, contact(-43.0));
    // The sensor writes no Z of its own: the length goes in with `G43.1`, no Workpiece confirm.
    let out = proceed(&mut m, Some(ToolChoice::Measured));
    assert_eq!(refusal(&out), None, "{out:?}");
    assert!(entry_lines(&out).contains(&"G43.1 Z-3".to_owned()));
    let confirmed = out.list_log.iter().find_map(|l| match l {
        ListLog::Continued { confirmed, .. } => Some(*confirmed),
        _ => None,
    });
    assert_eq!(
        confirmed,
        Some(ConfirmLog {
            tool: Some(ToolLog::Measured),
            ..ConfirmLog::default()
        })
    );
}

#[test]
fn c16_the_length_stays_with_the_entry_over_a_second_stop() {
    let mut m = mill(25, true, Some(length(-2.5)), LIVE);
    probe(&mut m, contact(-43.0));
    let line = row(&m).restart_line.unwrap();
    press(&mut m, line, Some(ToolChoice::Measured));
    m.handle(Event::EntryReached);
    m.handle(Event::Message(Message::Stop, owner()));
    let stored = m.stored();
    let stop = stored.waiting[0].stop.as_ref().expect("stopped again");
    assert_eq!(
        stop.length,
        Some(length(-3.0)),
        "the new length and the old reference"
    );
}

#[test]
fn c16_a_stop_at_a_change_opens_the_tool_step_and_releases_the_new_runs_first_pass() {
    let mut m = mill(33, false, None, LIVE);
    let shown = row(&m);
    assert_eq!(shown.tool_need, Some(ToolNeed::StoppedAtChange));
    assert_eq!(
        shown.restart_cause.as_deref(),
        Some("Stopped at a tool change")
    );
    assert_eq!(shown.entry_points, []);
    // Same tool releases none there.
    let out = press(&mut m, shown.restart_line.unwrap(), None);
    let (code, words) = refusal(&out).expect("refused");
    assert_eq!(
        (code, words.as_str()),
        (ErrorCode::WrongState, "Stopped at a tool change")
    );
    // After a Z write the first pass of the new tool's run is the entry; the need stays.
    zero_z(&mut m);
    let shown = row(&m);
    assert_eq!(shown.tool_need, Some(ToolNeed::StoppedAtChange));
    assert_eq!(shown.restart_cause, None);
    assert_eq!(shown.entry_points.len(), 1);
    assert_eq!(shown.entry_points[0].line, 40);
    assert_eq!(shown.entry_points[0].operation.as_deref(), Some("Drill"));
    // Same tool still releases none; the measured one goes.
    let out = press(&mut m, 40, None);
    assert_eq!(
        refusal(&out).map(|r| r.1).as_deref(),
        Some("Stopped at a tool change")
    );
    let out = press(&mut m, 40, Some(ToolChoice::Measured));
    assert_eq!(refusal(&out), None, "{out:?}");
    assert_eq!(m.state(), State::Running);
}

#[test]
fn c17_a_sensor_job_without_a_stored_length_waits_for_a_measurement() {
    let mut m = mill(25, true, None, [0.0, 0.0, -12.0]);
    let shown = row(&m);
    assert_eq!(shown.tool_need, Some(ToolNeed::LengthMissing));
    assert_eq!(shown.restart_cause.as_deref(), Some("Tool not measured"));
    let out = press(&mut m, shown.restart_line.unwrap(), None);
    assert_eq!(
        refusal(&out).map(|r| r.1).as_deref(),
        Some("Tool not measured"),
        "no more \"start the job over\""
    );
    // A contact alone is not enough: the work Z was zeroed with another tool (adrs X7, M2).
    probe(&mut m, contact(-43.0));
    assert_eq!(
        row(&m).restart_cause.as_deref(),
        Some("Tool not measured"),
        "a contact without a Z write since the stop"
    );
    zero_z(&mut m);
    assert_eq!(
        row(&m).restart_cause.as_deref(),
        Some("Tool not measured"),
        "the Z write came after the contact"
    );
    probe(&mut m, contact(-43.0));
    let shown = row(&m);
    assert_eq!(
        shown.tool_need,
        Some(ToolNeed::LengthMissing),
        "the need stays"
    );
    assert_eq!(shown.restart_cause, None);
    let out = press(
        &mut m,
        shown.restart_line.unwrap(),
        Some(ToolChoice::Measured),
    );
    assert_eq!(refusal(&out), None, "{out:?}");
    // Without a stored reference the contact is the reference (Proposal): offset 0.
    assert!(entry_lines(&out).contains(&"G43.1 Z0".to_owned()));
}

#[test]
fn c17_a_new_tool_needs_a_z_write_since_the_stop() {
    let mut m = mill(25, false, None, LIVE);
    let line = row(&m).restart_line.unwrap();
    let out = press(&mut m, line, Some(ToolChoice::Measured));
    let (code, words) = refusal(&out).expect("refused");
    assert_eq!(
        (code, words.as_str()),
        (ErrorCode::WrongState, "Z not set since the stop")
    );
    assert_eq!(m.state(), State::Idle, "nothing was sent");
    assert_eq!(out.commands, []);
    zero_z(&mut m);
    let out = press(&mut m, line, Some(ToolChoice::Measured));
    assert_eq!(refusal(&out), None, "{out:?}");
}

#[test]
fn c17_a_probe_that_does_not_touch_sets_nothing() {
    let mut m = mill(25, true, Some(length(-2.5)), LIVE);
    probe(
        &mut m,
        ProbeResult::NoContact {
            text: "Probe fail (alarm 5)".to_owned(),
        },
    );
    let out = proceed(&mut m, Some(ToolChoice::Measured));
    assert_eq!(
        refusal(&out).map(|r| r.1).as_deref(),
        Some("Tool not measured")
    );
}

#[test]
fn c18_a_laser_job_has_no_tool_step() {
    let mut text = "G21\nG90\nM4 S0\n".to_owned();
    for i in 0..40 {
        let _ = writeln!(text, "G1 X{i} Y5 F600 S500");
    }
    text.push_str("M5\n");
    let text = text.as_str();
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    m.restore(vec![Item {
        entry: Entry {
            job_id: id(),
            name: "sign.gcode".into(),
            lines: 44,
            bytes: text.len() as u64,
            sha256: sha256_hex(text),
            dialect: Dialect::Gcode,
            mode: None,
            sent_by: "Laptop".into(),
            run_next_by: None,
            map: None,
            change_plan: None,
            run_offset: None,
            turn: None,
            references: Default::default(),
            interrupted_at: Some(43),
            interrupt_cause: None,
            stop: Some(StopPoint {
                machine_position: Some(mm3([-50.0, -50.0, 0.0])),
                work_offset: Some(mm3([0.0; 3])),
                run_from: 1,
                exact: true,
                length: None,
            }),
        },
        text: Arc::from(text),
    }]);
    m.handle(Event::MachinePosition {
        machine: Some(mm3([-50.0, -50.0, 0.0])),
        offset: Some(mm3([0.0; 3])),
    });
    m.handle(Event::Homed);
    let shown = row(&m);
    assert_eq!(shown.tool_need, None);
    let line = shown.restart_line.unwrap();
    let out = press(&mut m, line, Some(ToolChoice::Measured));
    assert_eq!(
        refusal(&out).map(|r| r.1).as_deref(),
        Some("A laser job has no tool")
    );
    let out = press(&mut m, line, None);
    assert_eq!(refusal(&out), None, "{out:?}");
    let tool = out.list_log.iter().find_map(|l| match l {
        ListLog::Continued { confirmed, .. } => Some(confirmed.tool),
        _ => None,
    });
    assert_eq!(tool, Some(None), "nothing about a tool is logged");
}

#[test]
fn c18_a_mill_job_without_a_change_or_a_sensor_opens_as_same_tool() {
    let m = mill(25, false, None, LIVE);
    assert_eq!(row(&m).tool_need, None);
}

#[test]
fn c19_an_alarm_or_a_loss_discards_the_measurement() {
    for end in [
        Event::Alarm {
            text: "Hard limit".to_owned(),
        },
        Event::ControllerLost,
    ] {
        let mut m = mill(25, false, None, LIVE);
        zero_z(&mut m);
        m.handle(end);
        m.handle(Event::ControllerConnected);
        m.handle(Event::AlarmCleared);
        m.handle(Event::MachinePosition {
            machine: Some(mm3([-100.0, -100.0, -5.0])),
            offset: Some(mm3(LIVE)),
        });
        m.handle(Event::Homed);
        let out = proceed(&mut m, Some(ToolChoice::Measured));
        assert_eq!(
            refusal(&out).map(|r| r.1).as_deref(),
            Some("Z not set since the stop"),
            "{out:?}"
        );
    }
}

#[test]
fn c19_a_stop_during_the_probe_discards_what_the_measurement_had() {
    let mut m = mill(25, true, Some(length(-2.5)), LIVE);
    probe(&mut m, contact(-43.0));
    // The measurement starts again: its leg is stopped before it touches.
    m.handle(Event::Message(
        Message::Probe {
            axis: JogAxis::Z,
            direction: ProbeSign::Minus,
            max_travel: Millimetres(20.0),
            feed: Feed(100.0),
        },
        owner(),
    ));
    m.handle(Event::Message(Message::Stop, owner()));
    m.handle(Event::Stopped);
    let out = proceed(&mut m, Some(ToolChoice::Measured));
    assert_eq!(
        refusal(&out).map(|r| r.1).as_deref(),
        Some("Tool not measured"),
        "{out:?}"
    );
}

#[test]
fn c16_a_contact_alone_is_no_proof_without_a_sensor() {
    // A plate job: the probe touches the plate, the Z write after it is the proof (adrs X7, M1).
    let mut m = mill(25, false, None, LIVE);
    probe(&mut m, contact(-43.0));
    let out = proceed(&mut m, Some(ToolChoice::Measured));
    assert_eq!(
        refusal(&out).map(|r| r.1).as_deref(),
        Some("Z not set since the stop")
    );
    zero_z(&mut m);
    assert_eq!(refusal(&proceed(&mut m, Some(ToolChoice::Measured))), None);
}

#[test]
fn c16_a_z_set_by_hand_after_the_contact_needs_a_new_contact() {
    // The cutter in the spindle becomes the reference after a Z set by hand (adrs X7, M3).
    let mut m = mill(25, true, Some(length(-2.5)), LIVE);
    probe(&mut m, contact(-43.0));
    zero_z(&mut m);
    let out = proceed(&mut m, Some(ToolChoice::Measured));
    assert_eq!(
        refusal(&out).map(|r| r.1).as_deref(),
        Some("Tool not measured")
    );
    probe(&mut m, contact(-44.0));
    m.handle(Event::MachinePosition {
        machine: Some(mm3([-100.0, -100.0, -5.0])),
        offset: Some(mm3([0.0, 0.0, -7.0])),
    });
    let line = row(&m).restart_line.unwrap();
    let out = m.handle(Event::Message(
        Message::ContinueJob {
            job_id: id(),
            line,
            workpiece: Some(mm3([0.0, 0.0, -7.0])),
            references: Vec::new(),
            tool: Some(ToolChoice::Measured),
        },
        owner(),
    ));
    assert_eq!(refusal(&out), None, "{out:?}");
    assert!(entry_lines(&out).contains(&"G43.1 Z0".to_owned()));
}

#[test]
fn c19_a_stop_while_idle_discards_the_z_write() {
    let mut m = mill(25, false, None, LIVE);
    zero_z(&mut m);
    m.handle(Event::Message(Message::Stop, owner()));
    let out = proceed(&mut m, Some(ToolChoice::Measured));
    assert_eq!(
        refusal(&out).map(|r| r.1).as_deref(),
        Some("Z not set since the stop")
    );
}

#[test]
fn c17_a_job_start_uses_up_the_z_write() {
    let mut m = mill(25, false, None, LIVE);
    zero_z(&mut m);
    // Another job starts and ends: the Z write belonged to it, not to the older stop.
    let line = row(&m).restart_line.unwrap();
    press(&mut m, line, Some(ToolChoice::Measured));
    m.handle(Event::EntryReached);
    m.handle(Event::Message(Message::Stop, owner()));
    m.handle(Event::Stopped);
    let out = proceed(&mut m, Some(ToolChoice::Measured));
    assert_eq!(
        refusal(&out).map(|r| r.1).as_deref(),
        Some("Z not set since the stop")
    );
}
