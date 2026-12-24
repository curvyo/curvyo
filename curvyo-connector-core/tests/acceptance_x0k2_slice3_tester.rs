//! Independent acceptance tests for `specs/x0k2-continue-job` slice 3 (criteria 16 to 19), written
//! from `specification.md`, `ux-notes.md` section 11 (Tool on a mill) and `adrs.md` X7 and its
//! 2026-12-22 notes (the tool length inside the reported work offset; `ListEntry.tool_need`)
//! before reading the slice's implementation. Black box: an interrupted job is restored as a stored
//! entry, then the list row and the owner's `ContinueJob` (with `tool` added to the message's wire
//! JSON, not built from a Rust field name) are read.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_lines
)]

use std::fmt::Write as _;
use std::sync::Arc;

use curvyo_connector_core::change_guide::{
    ChangePlan, MeasureKind, MeasurePlan, PlannedChange, PlannedHold, Row,
};
use curvyo_connector_core::{
    ControllerCommand, Dialect, Entry, Event, Item, JobMap, JobMode, ListLog, Machine,
    MapOperation, Message, Millimetres, Options, Output, Peer, Role, State, StopPoint, ToolLength,
    ZeroAxes,
};
use sha2::{Digest, Sha256};
use uuid::Uuid;

fn id() -> Uuid {
    Uuid::from_u128(9)
}

fn owner() -> Peer {
    Peer::new("Laptop", Role::Owner)
}

#[allow(clippy::unnecessary_wraps)]
fn mm(v: [f64; 3]) -> Option<[Millimetres; 3]> {
    Some(v.map(Millimetres))
}

fn sha_hex(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .fold(String::new(), |mut hex, b| {
            let _ = std::fmt::Write::write_fmt(&mut hex, format_args!("{b:02x}"));
            hex
        })
}

/// A mill job with a tool change: lines 1 to 3 set the state, 4 to 28 cut with tool 1, 29 to 32
/// are the change (`M0` on line 32, the hold), 33 is the rapid to the safe height that states Z in work
/// coordinates again (a mill entry point needs a known Z, adrs X3), 34 to 40 cut with tool 2.
fn change_text() -> String {
    let mut text = "G21\nG90\nM3 S12000\n".to_owned();
    for i in 0..25 {
        let _ = writeln!(text, "G1 X{i} Y5 F600");
    }
    text.push_str("M5\nG53 G0 Z-5\n(Tool change: T2)\nM0\nG0 Z5\n");
    for i in 0..7 {
        let _ = writeln!(text, "G1 X{i} Y6 F600");
    }
    text
}

/// A mill job without a change: 40 cutting lines of tool 1.
fn plain_text() -> String {
    let mut text = "G21\nG90\nM3 S12000\n".to_owned();
    for i in 0..40 {
        let _ = writeln!(text, "G1 X{i} Y5 F600");
    }
    text
}

/// A laser job: 40 burning moves.
fn laser_text() -> String {
    let mut text = "G21\nG90\nM4 S0\n".to_owned();
    for i in 0..40 {
        let _ = writeln!(text, "G1 X{i} Y5 F600 S500");
    }
    text.push_str("M5\n");
    text
}

/// The map of `plain_text`: pass starts 8, 18, 24 and 38 of tool 1.
fn plain_map() -> JobMap {
    JobMap {
        references: None,
        marks: None,
        operations: vec![MapOperation {
            name: "Outline".into(),
            tool: 1,
            passes: vec![8, 18, 24, 38],
        }],
    }
}

/// The map of `change_text`: tool 1 starts at 4, tool 2 ("Pocket 2") starts at 34.
fn change_map() -> JobMap {
    JobMap {
        references: None,
        marks: None,
        operations: vec![
            MapOperation {
                name: "Outline".into(),
                tool: 1,
                passes: vec![4],
            },
            MapOperation {
                name: "Pocket 2".into(),
                tool: 2,
                passes: vec![34],
            },
        ],
    }
}

/// Scenario B: a plate of 2 mm on the workpiece, the tool 2 change held on line 32.
fn plate_plan() -> ChangePlan {
    plan(Some(MeasureKind::Plate {
        thickness_mm: Millimetres(2.0),
    }))
}

/// Scenario C: the fixed sensor, the tool 2 change held on line 32.
fn sensor_plan() -> ChangePlan {
    plan(Some(MeasureKind::Sensor))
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

/// The stored entry of `text`, interrupted on `interrupted`. A mill text gets its map.
fn stored(
    text: &str,
    mode: Option<JobMode>,
    interrupted: u32,
    length: Option<ToolLength>,
) -> Entry {
    let map = match mode {
        Some(JobMode::Spindle) if text.contains("Tool change") => Some(change_map()),
        Some(JobMode::Spindle) => Some(plain_map()),
        _ => None,
    };
    Entry {
        job_id: id(),
        name: "parts.nc".into(),
        lines: u32::try_from(text.lines().count()).unwrap(),
        bytes: text.len() as u64,
        sha256: sha_hex(text),
        dialect: Dialect::Gcode,
        mode,
        sent_by: "Phone".into(),
        run_next_by: None,
        map,
        change_plan: None,
        run_offset: None,
        turn: None,
        references: Default::default(),
        interrupted_at: Some(interrupted),
        interrupt_cause: None,
        stop: Some(StopPoint {
            machine_position: mm([-100.0, -100.0, -5.0]),
            work_offset: mm([0.0; 3]),
            run_from: 1,
            exact: true,
            length,
        }),
    }
}

/// A connected, homed machine with the interrupted job restored. A change plan, when given, is
/// submitted as the app does. The controller reports `offset` as its work offset.
fn machine(entry: Entry, text: &str, plan: Option<ChangePlan>, offset: [f64; 3]) -> Machine {
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    m.restore(vec![Item {
        entry,
        text: Arc::from(text),
    }]);
    if let Some(plan) = plan {
        let out = send(&mut m, Message::SubmitChangePlan { job_id: id(), plan });
        assert!(refusal(&out).is_none(), "plan refused: {:?}", out.messages);
    }
    set_position(&mut m, [-100.0, -100.0, -5.0], offset);
    m.handle(Event::Homed);
    m
}

/// A mill, interrupted on line 30 of `plain_text` (the proposal is pass 24).
fn plain_mill(offset: [f64; 3]) -> Machine {
    let text = plain_text();
    machine(
        stored(&text, Some(JobMode::Spindle), 30, None),
        &text,
        None,
        offset,
    )
}

/// A mill with the tool change of `change_text` (line 32), interrupted on `interrupted`.
fn changed_mill(
    plan: ChangePlan,
    interrupted: u32,
    length: Option<ToolLength>,
    offset: [f64; 3],
) -> Machine {
    let text = change_text();
    machine(
        stored(&text, Some(JobMode::Spindle), interrupted, length),
        &text,
        Some(plan),
        offset,
    )
}

fn set_position(m: &mut Machine, live: [f64; 3], offset: [f64; 3]) {
    m.handle(Event::MachinePosition {
        machine: mm(live),
        offset: mm(offset),
    });
}

fn send(m: &mut Machine, message: Message) -> Output {
    m.handle(Event::Message(message, owner()))
}

/// The owner's `ContinueJob` as the wire carries it. `tool: "measured"` is added to the message's
/// JSON (whatever the envelope is), and the JSON is decoded again; without it the tool is "same".
fn cont(m: &mut Machine, line: u32, measured: bool) -> Output {
    let mut wire = serde_json::to_value(Message::ContinueJob {
        job_id: id(),
        line,
        workpiece: None,
        references: Vec::new(),
        tool: None,
    })
    .unwrap();
    if measured {
        let body = match wire.get_mut("ContinueJob") {
            Some(inner) => inner,
            None => &mut wire,
        };
        body.as_object_mut()
            .unwrap()
            .insert("tool".into(), serde_json::Value::String("measured".into()));
    }
    let message: Message = serde_json::from_value(wire).expect("the wire carries tool measured");
    send(m, message)
}

/// The owner presses Zero Z in the Jog tab (or "Z is set"): a Z write after the stop.
fn z_write(m: &mut Machine) {
    let out = send(m, Message::SetZero { axes: ZeroAxes::Z });
    assert!(
        refusal(&out).is_none(),
        "Zero Z refused: {:?}",
        out.messages
    );
}

fn refusal(out: &Output) -> Option<String> {
    out.messages.iter().find_map(|m| match m {
        Message::Error { message, .. } => Some(message.clone()),
        _ => None,
    })
}

/// The entry lines of the start, or `None` when no start was sent to the controller.
fn started(out: &Output) -> Option<Vec<String>> {
    out.commands.iter().find_map(|c| match c {
        ControllerCommand::StartAt { entry, .. } => Some(entry.clone()),
        _ => None,
    })
}

/// The interrupted row as JSON, so the optional wire fields are read as the app reads them.
fn row_json(m: &Machine) -> serde_json::Value {
    match m.job_list() {
        Message::JobList { waiting, .. } => {
            let row = waiting
                .into_iter()
                .find(|e| e.interrupted_at.is_some())
                .expect("the interrupted row is listed");
            serde_json::to_value(row).unwrap()
        }
        other => panic!("{other:?}"),
    }
}

/// The `tool_need` of the row (`None` when the field is absent).
fn tool_need(m: &Machine) -> Option<String> {
    row_json(m)
        .get("tool_need")
        .and_then(|v| v.as_str())
        .map(str::to_owned)
}

/// The proposed entry line of the row (today's rule; a pass start with a map).
fn offered(m: &Machine) -> u32 {
    u32::try_from(
        row_json(m)
            .get("restart_line")
            .and_then(serde_json::Value::as_u64)
            .expect("a restart line is offered"),
    )
    .unwrap()
}

/// The changed axes of the row (axis, old, new) as the app reads them.
fn offset_change(m: &Machine) -> Vec<(String, f64, f64)> {
    row_json(m)
        .get("offset_change")
        .and_then(|v| v.as_array())
        .map(|items| {
            items
                .iter()
                .map(|i| {
                    (
                        i["axis"].as_str().unwrap().to_owned(),
                        i["old"].as_f64().unwrap(),
                        i["new"].as_f64().unwrap(),
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The admin log line of the continue, lower case, or `None` when nothing was logged.
fn logged(out: &Output) -> Option<String> {
    out.list_log.iter().find_map(|l| match l {
        ListLog::Continued { .. } => Some(format!("{l:?}").to_lowercase()),
        _ => None,
    })
}

fn length(offset: f64) -> ToolLength {
    ToolLength {
        reference_z: Millimetres(-10.0),
        offset: Millimetres(offset),
    }
}

fn z_words(out: &Output) -> bool {
    refusal(out).is_some_and(|t| t.contains("Z not set since the stop"))
}

// ---------------------------------------------------------------------------------------------
// Criterion 16: the Tool step asks nothing for the same tool; a stop at a tool change releases no
// entry for "same tool"; a measured new tool releases the first pass of the new tool's run.
// ---------------------------------------------------------------------------------------------

#[test]
fn x0k2_s3_c16_a_plain_mill_has_no_tool_need_and_same_tool_starts_at_once() {
    let mut m = plain_mill([0.0; 3]);
    assert_eq!(tool_need(&m), None, "no Tool step on a plain stop");
    let line = offered(&m);
    let out = cont(&mut m, line, false);
    assert_eq!(refusal(&out), None, "{:?}", out.messages);
    assert!(started(&out).is_some(), "Start is not held for the tool");
}

#[test]
fn x0k2_s3_c16_same_tool_is_logged_as_same_with_the_owner() {
    let mut m = plain_mill([0.0; 3]);
    let line = offered(&m);
    let out = cont(&mut m, line, false);
    let text = logged(&out).expect("the continue is logged");
    assert!(text.contains("same"), "tool same in the log: {text}");
}

#[test]
fn x0k2_s3_c16_a_measured_tool_is_logged_as_measured() {
    let mut m = plain_mill([0.0; 3]);
    z_write(&mut m);
    let line = offered(&m);
    let out = cont(&mut m, line, true);
    assert_eq!(refusal(&out), None, "{:?}", out.messages);
    let text = logged(&out).expect("the continue is logged");
    assert!(
        text.contains("measured"),
        "tool measured in the log: {text}"
    );
}

#[test]
fn x0k2_s3_c16_a_stop_at_a_tool_change_lists_stopped_at_change() {
    let m = changed_mill(plate_plan(), 35, None, [0.0; 3]);
    assert_eq!(tool_need(&m).as_deref(), Some("stopped_at_change"));
}

#[test]
fn x0k2_s3_c16_a_stop_before_a_tool_change_has_no_tool_need() {
    let m = changed_mill(plate_plan(), 25, None, [0.0; 3]);
    assert_eq!(tool_need(&m), None, "the change lies after the stop");
}

#[test]
fn x0k2_s3_c16_same_tool_releases_no_entry_at_the_change() {
    let mut m = changed_mill(plate_plan(), 35, None, [0.0; 3]);
    let out = cont(&mut m, 32, false);
    assert!(
        refusal(&out).is_some(),
        "the change is no entry: {:?}",
        out.messages
    );
    assert_eq!(started(&out), None, "nothing is sent");
}

#[test]
fn x0k2_s3_c16_a_measured_new_tool_releases_the_first_pass_of_its_run() {
    let mut m = changed_mill(plate_plan(), 35, None, [0.0; 3]);
    z_write(&mut m);
    let out = cont(&mut m, 34, true);
    assert_eq!(refusal(&out), None, "{:?}", out.messages);
    assert!(
        started(&out).is_some(),
        "the first cut of the new tool starts"
    );
}

#[test]
fn x0k2_s3_c16_tool_need_stays_after_the_measurement() {
    let mut m = changed_mill(plate_plan(), 35, None, [0.0; 3]);
    z_write(&mut m);
    assert_eq!(
        tool_need(&m).as_deref(),
        Some("stopped_at_change"),
        "the field is the stop's, not the measurement's"
    );
}

#[test]
fn x0k2_s3_c16_a_measured_z_change_is_not_a_workpiece_change() {
    // After the measurement the controller's Z offset moved by the new tool's length: the owner
    // confirms no workpiece, and the continue is accepted with the tool measured.
    let mut m = plain_mill([0.0; 3]);
    z_write(&mut m);
    set_position(&mut m, [-100.0, -100.0, -5.0], [0.0, 0.0, -2.5]);
    let line = offered(&m);
    let out = cont(&mut m, line, true);
    assert_eq!(
        refusal(&out),
        None,
        "no Workpiece confirm asked: {:?}",
        out.messages
    );
}

#[test]
fn x0k2_s3_c16_a_sensor_job_with_a_stored_length_rewrites_it_at_start() {
    let mut m = changed_mill(sensor_plan(), 25, Some(length(-2.5)), [0.0; 3]);
    assert_eq!(
        tool_need(&m),
        None,
        "the stored length needs no measurement"
    );
    let line = offered(&m);
    let out = cont(&mut m, line, false);
    assert_eq!(refusal(&out), None, "{:?}", out.messages);
    let lines = started(&out).expect("started");
    assert!(
        lines
            .iter()
            .any(|l| l.contains("G43.1") && l.contains("-2.5")),
        "G43.1 with the stored offset at the start: {lines:?}"
    );
}

#[test]
fn x0k2_s3_c16_a_stored_length_keeps_z_equal_to_stored_or_stored_minus_length_unlisted() {
    // Stored work Z 0, stored length offset -2.5 (the TLO of the reset-free WCO). The live Z is
    // unchanged at 0 (the length applies) or at 0 - (-2.5) = +2.5 (a reset dropped the length);
    // -2.5 is neither and is a change.
    let zero = changed_mill(sensor_plan(), 25, Some(length(-2.5)), [0.0, 0.0, 0.0]);
    assert_eq!(offset_change(&zero), Vec::new(), "live Z = stored Z");
    let dropped = changed_mill(sensor_plan(), 25, Some(length(-2.5)), [0.0, 0.0, 2.5]);
    assert_eq!(
        offset_change(&dropped),
        Vec::new(),
        "live Z = stored Z - offset"
    );
    let other = changed_mill(sensor_plan(), 25, Some(length(-2.5)), [0.0, 0.0, -2.5]);
    let changes = offset_change(&other);
    assert_eq!(
        changes.len(),
        1,
        "live Z neither: a change is listed: {changes:?}"
    );
    assert_eq!(changes[0].0, "Z");
}

#[test]
fn x0k2_s3_c16_an_entry_without_a_length_keeps_the_plain_z_comparison() {
    let m = changed_mill(plate_plan(), 25, None, [0.0, 0.0, -2.5]);
    let changes = offset_change(&m);
    assert_eq!(changes.len(), 1, "the Z difference shows: {changes:?}");
    assert_eq!(changes[0].0, "Z");
}

// ---------------------------------------------------------------------------------------------
// Criterion 17: "Tool not measured" for a sensor job without a stored length; "Z not set since the
// stop" when no Z write came after the stop.
// ---------------------------------------------------------------------------------------------

#[test]
fn x0k2_s3_c17_a_sensor_entry_without_a_stored_length_lists_length_missing() {
    let mut m = changed_mill(sensor_plan(), 25, None, [0.0; 3]);
    assert_eq!(tool_need(&m).as_deref(), Some("length_missing"));
    let line = offered(&m);
    let out = cont(&mut m, line, false);
    assert!(
        refusal(&out).is_some(),
        "no Start without a measurement: {:?}",
        out.messages
    );
    assert_eq!(started(&out), None);
}

#[test]
fn x0k2_s3_c17_a_measured_tool_without_a_z_write_is_refused_with_the_words() {
    let mut m = plain_mill([0.0; 3]);
    let line = offered(&m);
    let out = cont(&mut m, line, true);
    let text = refusal(&out).expect("refused");
    assert!(text.contains("Z not set since the stop"), "words: {text}");
    assert_eq!(started(&out), None, "nothing is sent");
    assert_eq!(m.state(), State::Idle);
}

#[test]
fn x0k2_s3_c17_a_set_zero_xy_is_not_a_z_write() {
    let mut m = plain_mill([0.0; 3]);
    let out = send(&mut m, Message::SetZero { axes: ZeroAxes::Xy });
    assert_eq!(refusal(&out), None, "{:?}", out.messages);
    let line = offered(&m);
    let refused = cont(&mut m, line, true);
    assert!(z_words(&refused), "{:?}", refused.messages);
    assert_eq!(started(&refused), None);
}

#[test]
fn x0k2_s3_c18_a_laser_job_has_no_tool_need_and_sends_no_length() {
    let text = laser_text();
    let mut m = machine(stored(&text, None, 28, None), &text, None, [0.0; 3]);
    assert_eq!(tool_need(&m), None, "no Tool step on a laser");
    let line = offered(&m);
    let out = cont(&mut m, line, false);
    assert_eq!(refusal(&out), None, "{:?}", out.messages);
    let lines = started(&out).expect("started");
    assert!(
        lines.iter().all(|l| !l.contains("G43")),
        "no tool length on a laser"
    );
}

#[test]
fn x0k2_s3_c18_a_laser_refuses_a_measured_tool() {
    let text = laser_text();
    let mut m = machine(stored(&text, None, 28, None), &text, None, [0.0; 3]);
    let line = offered(&m);
    let out = cont(&mut m, line, true);
    assert!(
        refusal(&out).is_some(),
        "a laser has no tool: {:?}",
        out.messages
    );
    assert_eq!(started(&out), None);
}

// ---------------------------------------------------------------------------------------------
// Criterion 19: a Stop, an alarm or a loss during the measurement discards the Z write; the
// measurement starts again and a new Z write makes it count.
// ---------------------------------------------------------------------------------------------

#[test]
fn x0k2_s3_c19_a_stop_during_the_measurement_discards_the_z_write() {
    let mut m = plain_mill([0.0; 3]);
    z_write(&mut m);
    let _ = send(&mut m, Message::Stop);
    let line = offered(&m);
    let out = cont(&mut m, line, true);
    assert!(
        z_words(&out),
        "the earlier Z write is gone: {:?}",
        out.messages
    );
}

#[test]
fn x0k2_s3_c19_a_loss_during_the_measurement_discards_the_z_write() {
    let mut m = plain_mill([0.0; 3]);
    z_write(&mut m);
    m.handle(Event::ControllerLost);
    m.handle(Event::ControllerConnected);
    set_position(&mut m, [-100.0, -100.0, -5.0], [0.0; 3]);
    m.handle(Event::Homed);
    let line = offered(&m);
    let out = cont(&mut m, line, true);
    assert!(z_words(&out), "{:?}", out.messages);
}

#[test]
fn x0k2_s3_c19_an_alarm_during_the_measurement_discards_the_z_write() {
    let mut m = plain_mill([0.0; 3]);
    z_write(&mut m);
    m.handle(Event::Alarm {
        text: "ALARM:3".into(),
    });
    m.handle(Event::AlarmCleared);
    set_position(&mut m, [-100.0, -100.0, -5.0], [0.0; 3]);
    m.handle(Event::Homed);
    let line = offered(&m);
    let out = cont(&mut m, line, true);
    assert!(z_words(&out), "{:?}", out.messages);
}

#[test]
fn x0k2_s3_c19_the_step_does_not_fall_back_to_same_tool_after_a_stop_at_a_change() {
    let mut m = changed_mill(plate_plan(), 35, None, [0.0; 3]);
    let _ = send(&mut m, Message::Stop);
    assert_eq!(
        tool_need(&m).as_deref(),
        Some("stopped_at_change"),
        "the spindle may hold the new tool; no Same tool opening"
    );
    let out = cont(&mut m, 32, false);
    assert!(
        refusal(&out).is_some(),
        "Same tool at the change is refused"
    );
}

#[test]
fn x0k2_s3_c19_a_measurement_started_again_after_a_stop_counts_with_a_new_z_write() {
    let mut m = plain_mill([0.0; 3]);
    z_write(&mut m);
    let _ = send(&mut m, Message::Stop);
    z_write(&mut m);
    let line = offered(&m);
    let out = cont(&mut m, line, true);
    assert_eq!(
        refusal(&out),
        None,
        "a new Z write counts: {:?}",
        out.messages
    );
    assert!(started(&out).is_some());
}

#[test]
fn x0k2_s3_e01_a_new_tool_pressed_on_an_ordinary_stop_is_accepted_after_a_z_write() {
    let mut m = plain_mill([0.0; 3]);
    z_write(&mut m);
    let line = offered(&m);
    let out = cont(&mut m, line, true);
    assert_eq!(refusal(&out), None, "{:?}", out.messages);
    assert!(started(&out).is_some());
}

// ---------------------------------------------------------------------------------------------
// Criterion 18 (amended 2026-12-23): a mill job always shows the Tool step, also a foreign file
// whose text names no tool. The connector asks nothing for it ("Same tool" starts at once) and
// "New tool" stays available: a measured tool is accepted on the same file.
// ---------------------------------------------------------------------------------------------

#[test]
fn x0k2_s3_c18_a_mill_that_names_no_tool_starts_as_same_and_takes_a_measured_tool() {
    assert!(
        !plain_text().contains("T1") && !plain_text().contains("M6"),
        "the file names no tool"
    );
    let mut same = plain_mill([0.0; 3]);
    let line = offered(&same);
    let out = cont(&mut same, line, false);
    assert_eq!(
        refusal(&out),
        None,
        "Same tool asks nothing: {:?}",
        out.messages
    );
    assert!(started(&out).is_some(), "Same tool starts at once");

    let mut measured = plain_mill([0.0; 3]);
    z_write(&mut measured);
    let line = offered(&measured);
    let out = cont(&mut measured, line, true);
    assert_eq!(
        refusal(&out),
        None,
        "New tool stays available on a file that names no tool: {:?}",
        out.messages
    );
    assert!(started(&out).is_some(), "a measured tool starts the job");
}
