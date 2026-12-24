//! Independent acceptance tests for `specs/x0k2-continue-job` slice 4 (criteria 20 to 22, with the
//! 2026-12-22 amendments of criterion 20 (Frage vqt3 A) and criterion 21 (`adrs.md` X8)), written
//! from `specification.md`, `ux-notes.md` sections 3, 4 and 9 and `adrs.md` X8 before reading the
//! slice's implementation. Black box: the machine is restored from a stored entry, the controller's
//! settings and position arrive as events, and the owner's `ContinueJob` is read from the output.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_lines
)]

use std::fmt::Write as _;
use std::sync::Arc;

use curvyo_connector_core::change_guide::{ChangePlan, PlannedChange, PlannedHold, Row};
use curvyo_connector_core::{
    ControllerCommand, Dialect, Entry, Event, Item, JobMap, JobMode, Machine, MapOperation,
    Message, Millimetres, Options, Output, Peer, Role, StopPoint, ZeroAxes,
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

/// A mill job: `rapids` are Z rapids (`G0 Z<z>`) before the cut; the cut starts at line 6 + n,
/// 40 cutting lines follow. Pass starts (the map) are at 6 + n, 16 + n, 26 + n and 36 + n.
fn mill_text(rapids: &[f64]) -> String {
    let mut text = "G21\nG90\nM3 S12000\n".to_owned();
    for z in rapids {
        let _ = writeln!(text, "G0 Z{z}");
    }
    text.push_str("G0 X0 Y5\nG1 Z-2 F300\n");
    for i in 0..40 {
        let _ = writeln!(text, "G1 X{i} Y5 F600");
    }
    text
}

fn mill_map(rapids: usize) -> JobMap {
    let first = u32::try_from(6 + rapids).unwrap();
    JobMap {
        references: None,
        marks: None,
        operations: vec![MapOperation {
            name: "Outline".into(),
            tool: 1,
            passes: vec![first, first + 10, first + 20, first + 30],
        }],
    }
}

/// A laser job: 40 burning moves at work Y -5 (the first burn is at (0, -5)).
fn laser_text() -> String {
    let mut text = "G21\nG90\nM4 S0\n".to_owned();
    for i in 0..40 {
        let _ = writeln!(text, "G1 X-{i} Y-5 F600 S500");
    }
    text.push_str("M5\n");
    text
}

/// A mill job with a tool change on line 32 (`M0`), the same shape as the slice 3 tests.
fn change_text() -> String {
    // A rapid Z before the entry (line 3) so that the retract height is known and only the change
    // plan's refusal is the cause.
    let mut text = "G21\nG90\nG0 Z5\n".to_owned();
    for i in 0..25 {
        let _ = writeln!(text, "G1 X{i} Y5 F600");
    }
    text.push_str("M5\nG53 G0 Z-5\n(Tool change: T2)\nM0\nG0 Z5\n");
    for i in 0..7 {
        let _ = writeln!(text, "G1 X{i} Y6 F600");
    }
    text
}

fn change_plan() -> ChangePlan {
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
            measure: None,
        }],
    }
}

fn stored(
    text: &str,
    mode: Option<JobMode>,
    map: Option<JobMap>,
    interrupted: u32,
    exact: bool,
    machine_position: [f64; 3],
) -> Entry {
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
            machine_position: mm(machine_position),
            work_offset: mm([0.0; 3]),
            run_from: 1,
            exact,
            length: None,
        }),
    }
}

/// A mill stopped at line 44 + n, in pass 3 of the map (the proposal is a pass start not later than
/// today's restart line, so Earlier has a released pass to go to), restored on a
/// connector that reads `homing` as its `$22`. Stopped with the head at (-100, -100, -5).
fn mill(rapids: &[f64], homing: Option<bool>) -> (Machine, String) {
    let text = mill_text(rapids);
    let n = rapids.len();
    let entry = stored(
        &text,
        Some(JobMode::Spindle),
        Some(mill_map(n)),
        u32::try_from(44 + n).unwrap(),
        true,
        [-100.0, -100.0, -5.0],
    );
    (connect(entry, &text, homing, None), text)
}

/// The connector restarts with the interrupted entry: the first machine position after the
/// connect runs the position proof (`adrs.md` X8). `homing` is the controller's `$22` as read.
fn connect(entry: Entry, text: &str, homing: Option<bool>, plan: Option<ChangePlan>) -> Machine {
    let mut m = Machine::new(Options::default());
    m.restore(vec![Item {
        entry,
        text: Arc::from(text),
    }]);
    m.handle(Event::ControllerConnected);
    m.handle(Event::HomingEnabled(homing));
    if let Some(plan) = plan {
        let out = send(&mut m, Message::SubmitChangePlan { job_id: id(), plan });
        assert!(refusal(&out).is_none(), "plan refused: {:?}", out.messages);
    }
    m
}

fn position(m: &mut Machine, live: [f64; 3], offset: [f64; 3]) {
    m.handle(Event::MachinePosition {
        machine: mm(live),
        offset: mm(offset),
    });
}

fn send(m: &mut Machine, message: Message) -> Output {
    m.handle(Event::Message(message, owner()))
}

fn cont(
    m: &mut Machine,
    line: u32,
    workpiece: Option<[f64; 3]>,
    references: &[[f64; 2]],
) -> Output {
    send(
        m,
        Message::ContinueJob {
            job_id: id(),
            line,
            workpiece: workpiece.map(|v| v.map(Millimetres)),
            references: references.iter().map(|r| r.map(Millimetres)).collect(),
            tool: None,
        },
    )
}

fn refusal(out: &Output) -> Option<String> {
    out.messages.iter().find_map(|m| match m {
        Message::Error { message, .. } => Some(message.clone()),
        _ => None,
    })
}

fn started(out: &Output) -> Option<Vec<String>> {
    out.commands.iter().find_map(|c| match c {
        ControllerCommand::StartAt { entry, .. } => Some(entry.clone()),
        _ => None,
    })
}

/// The interrupted row as JSON, read as the app reads it.
fn row(m: &Machine) -> serde_json::Value {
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

fn cause(m: &Machine) -> Option<String> {
    row(m)
        .get("restart_cause")
        .and_then(|v| v.as_str())
        .map(str::to_owned)
}

fn offered(m: &Machine) -> u32 {
    u32::try_from(
        row(m)
            .get("restart_line")
            .and_then(serde_json::Value::as_u64)
            .expect("a restart line is offered"),
    )
    .unwrap()
}

/// The line of the entry point just before the proposed one (the next released point earlier).
fn earlier_line(m: &Machine) -> u32 {
    let points = row(m)
        .get("entry_points")
        .and_then(|v| v.as_array())
        .cloned()
        .expect("entry points are listed");
    assert!(
        points.len() >= 2,
        "an earlier entry point is released: {points:?}"
    );
    let line = points[1]["line"]
        .as_u64()
        .expect("the entry point has a line");
    u32::try_from(line).unwrap()
}

/// Every X word of the lines, in order, as numbers.
fn x_words(lines: &[String]) -> Vec<f64> {
    let mut out = Vec::new();
    for line in lines {
        let s = line.replace(' ', "").to_uppercase();
        for part in s.split('X').skip(1) {
            let num: String = part
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-' || *c == '+')
                .collect();
            if let Ok(v) = num.parse::<f64>() {
                out.push(v);
            }
        }
    }
    out
}

/// The Z of the first rapid `G0` that carries a Z word (the retract of an entry).
fn first_rapid_z(lines: &[String]) -> Option<f64> {
    for line in lines {
        let s = line.replace(' ', "").to_uppercase();
        let is_g0 = s.starts_with("G0")
            && !s
                .chars()
                .nth(2)
                .is_some_and(|c| c.is_ascii_digit() && c != '0');
        if !is_g0 {
            continue;
        }
        if let Some(rest) = s.split('Z').nth(1) {
            let num: String = rest
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-' || *c == '+')
                .collect();
            if let Ok(v) = num.parse::<f64>() {
                return Some(v);
            }
        }
    }
    None
}

fn no_machine_coordinates(lines: &[String]) {
    for line in lines {
        assert!(!line.to_uppercase().contains("G53"), "G53 in {line:?}");
    }
}

// ---------------------------------------------------------------------------------------------
// Criterion 20: a machine that cannot home (`$22=0`) asks for the workpiece confirm only when the
// position is unproven: a reset, an alarm, a crash during a run, or a head not where it was
// stored (or on machine zero). A plain Stop, or a crash with the head standing where it was
// stored (not at machine zero), asks nothing.
// ---------------------------------------------------------------------------------------------

#[test]
fn x0k2_s4_c20_a_stop_then_crash_with_the_head_where_it_stood_asks_nothing() {
    let (mut m, _) = mill(&[7.0], Some(false));
    position(&mut m, [-100.0, -100.0, -5.0], [0.0; 3]);
    let line = offered(&m);
    let out = cont(&mut m, line, None, &[]);
    assert_eq!(refusal(&out), None, "{:?}", out.messages);
    assert!(
        started(&out).is_some(),
        "no workpiece confirm is asked: {:?}",
        out.messages
    );
}

#[test]
fn x0k2_s4_c20_the_machine_that_cannot_home_shows_no_not_homed_cause() {
    let (mut m, _) = mill(&[7.0], Some(false));
    position(&mut m, [-100.0, -100.0, -5.0], [0.0; 3]);
    assert_ne!(cause(&m).as_deref(), Some("Not homed"), "no Home offered");
    assert_eq!(
        cause(&m),
        None,
        "a Stop with the head in place has no cause"
    );
}

#[test]
fn x0k2_s4_c20_a_crash_with_the_head_at_machine_zero_asks_for_the_workpiece() {
    // The stored point is machine zero too: a board just switched on reads zero, so it is not a
    // proof even though it matches.
    let text = mill_text(&[7.0]);
    let entry = stored(
        &text,
        Some(JobMode::Spindle),
        Some(mill_map(1)),
        30,
        true,
        [0.0, 0.0, 0.0],
    );
    let mut m = connect(entry, &text, Some(false), None);
    position(&mut m, [0.0, 0.0, 0.0], [0.0; 3]);
    let line = offered(&m);
    let out = cont(&mut m, line, None, &[]);
    assert!(
        started(&out).is_none(),
        "machine zero is not a proof: {:?}",
        out.messages
    );
}

#[test]
fn x0k2_s4_c20_a_crash_with_the_head_moved_asks_for_the_workpiece() {
    let (mut m, _) = mill(&[7.0], Some(false));
    position(&mut m, [-60.0, -20.0, -5.0], [0.0; 3]);
    let line = offered(&m);
    let out = cont(&mut m, line, None, &[]);
    assert!(
        started(&out).is_none(),
        "a moved head asks: {:?}",
        out.messages
    );
    let confirmed = cont(&mut m, line, Some([0.0; 3]), &[]);
    assert_eq!(refusal(&confirmed), None, "{:?}", confirmed.messages);
    assert!(started(&confirmed).is_some(), "Start after the confirm");
}

/// A crash during a run (`exact` false): the head moved on past the stored point, so the position
/// is unproven and the owner is asked (Frage vqt3 A).
#[test]
fn x0k2_s4_c20_a_crash_during_a_run_with_the_head_moved_asks_for_the_workpiece() {
    let text = mill_text(&[7.0]);
    let entry = stored(
        &text,
        Some(JobMode::Spindle),
        Some(mill_map(1)),
        30,
        false,
        [-100.0, -100.0, -5.0],
    );
    let mut m = connect(entry, &text, Some(false), None);
    position(&mut m, [-98.0, -100.0, -5.0], [0.0; 3]);
    let line = offered(&m);
    let out = cont(&mut m, line, None, &[]);
    assert!(
        started(&out).is_none(),
        "a crash during a run with the head moved asks (Frage vqt3 A): {:?}",
        out.messages
    );
}

/// The amended criterion 20: a crash with the head standing where it was stored (not at machine
/// zero) asks nothing, also for an entry whose stored point is not exact.
#[test]
fn x0k2_s4_c20_a_crash_during_a_run_with_the_head_where_stored_asks_nothing() {
    let text = mill_text(&[7.0]);
    let entry = stored(
        &text,
        Some(JobMode::Spindle),
        Some(mill_map(1)),
        30,
        false,
        [-100.0, -100.0, -5.0],
    );
    let mut m = connect(entry, &text, Some(false), None);
    position(&mut m, [-100.0, -100.0, -5.0], [0.0; 3]);
    let line = offered(&m);
    let out = cont(&mut m, line, None, &[]);
    assert_eq!(refusal(&out), None, "{:?}", out.messages);
    assert!(
        started(&out).is_some(),
        "nothing is asked: {:?}",
        out.messages
    );
}

/// A reset, then the owner's Zero XY (Jog tab) after the position was proven: Zero XY sets no
/// workpiece confirm, so the owner is still asked.
#[test]
fn x0k2_s4_c20_a_zero_xy_after_a_reset_is_not_the_workpiece_confirm() {
    let (mut m, _) = mill(&[7.0], Some(false));
    position(&mut m, [-100.0, -100.0, -5.0], [0.0; 3]);
    m.handle(Event::ControllerReset);
    position(&mut m, [-100.0, -100.0, -5.0], [0.0; 3]);
    let _ = send(&mut m, Message::SetZero { axes: ZeroAxes::Xy });
    let line = offered(&m);
    let out = cont(&mut m, line, None, &[]);
    assert!(
        started(&out).is_none(),
        "a Zero XY is not the workpiece confirm: {:?}",
        out.messages
    );
}

#[test]
fn x0k2_s4_c21_the_homed_flag_stays_false_after_the_workpiece_confirm() {
    // Criterion 21: nothing claims a measured position; the connector's homed flag stays false.
    let (mut m, _) = mill(&[7.0], Some(false));
    position(&mut m, [-60.0, -20.0, -5.0], [0.0; 3]);
    let line = offered(&m);
    let out = cont(&mut m, line, Some([0.0; 3]), &[]);
    assert!(started(&out).is_some(), "started: {:?}", out.messages);
    let homed = out.messages.iter().find_map(|msg| match msg {
        Message::Status { homed, .. } => Some(*homed),
        _ => None,
    });
    assert_eq!(homed, Some(false), "the homed flag stays false");
}

/// A reset or an alarm after the position was proven is seen: the proof is void and the owner is
/// asked again (criterion 20, the guard of `breaks`).
#[test]
fn x0k2_s4_c20_a_reset_after_the_position_was_proven_asks_again() {
    let (mut m, _) = mill(&[7.0], Some(false));
    position(&mut m, [-100.0, -100.0, -5.0], [0.0; 3]);
    m.handle(Event::ControllerReset);
    position(&mut m, [-100.0, -100.0, -5.0], [0.0; 3]);
    let line = offered(&m);
    let out = cont(&mut m, line, None, &[]);
    assert!(
        started(&out).is_none(),
        "a reset after the proof asks: {:?}",
        out.messages
    );
}

#[test]
fn x0k2_s4_c20_an_alarm_after_the_position_was_proven_asks_again() {
    let (mut m, _) = mill(&[7.0], Some(false));
    position(&mut m, [-100.0, -100.0, -5.0], [0.0; 3]);
    m.handle(Event::Alarm {
        text: "ALARM:3".into(),
    });
    m.handle(Event::AlarmCleared);
    position(&mut m, [-100.0, -100.0, -5.0], [0.0; 3]);
    let line = offered(&m);
    let out = cont(&mut m, line, None, &[]);
    assert!(
        started(&out).is_none(),
        "an alarm after the proof asks: {:?}",
        out.messages
    );
}

#[test]
fn x0k2_s4_c20_a_machine_that_homes_with_a_moved_head_keeps_the_home_gate() {
    // $22=1: Home stays the way out, and a workpiece confirm does not replace it (criterion 22).
    let (mut m, _) = mill(&[7.0], Some(true));
    position(&mut m, [-60.0, -20.0, -5.0], [0.0; 3]);
    assert_eq!(cause(&m).as_deref(), Some("Not homed"), "Home is the step");
    let line = offered(&m);
    let out = cont(&mut m, line, Some([0.0; 3]), &[]);
    assert!(
        started(&out).is_none(),
        "a homing machine is not proven by the workpiece confirm: {:?}",
        out.messages
    );
}

#[test]
fn x0k2_s4_c22_a_machine_that_homes_with_the_head_in_place_starts_as_today() {
    let (mut m, _) = mill(&[7.0], Some(true));
    m.handle(Event::Homed);
    position(&mut m, [-100.0, -100.0, -5.0], [0.0; 3]);
    let line = offered(&m);
    let out = cont(&mut m, line, None, &[]);
    assert_eq!(refusal(&out), None, "{:?}", out.messages);
    assert!(started(&out).is_some(), "a homed machine starts as today");
}

#[test]
fn x0k2_s4_c22_unknown_homing_after_a_moved_reset_shows_not_homed_as_today() {
    // `$22` unknown behaves as today (criterion 22): the reset-and-moved position is Home's step.
    let (mut m, _) = mill(&[7.0], None);
    m.handle(Event::ControllerReset);
    position(&mut m, [-60.0, -20.0, -5.0], [0.0; 3]);
    assert_eq!(cause(&m).as_deref(), Some("Not homed"));
}

// ---------------------------------------------------------------------------------------------
// Criterion 21: after the Workpiece confirm a machine that cannot home starts; the retract is in
// work coordinates to the highest rapid Z before the entry, never G53; without such a rapid no
// point is released ("Retract height unknown"); a stored change plan stays refused
// ("Tool change needs a homed machine"); a laser continues by its reference point(s).
// ---------------------------------------------------------------------------------------------

#[test]
fn x0k2_s4_c21_a_confirmed_mill_without_homing_starts_with_a_work_retract_and_no_g53() {
    let (mut m, _) = mill(&[7.0], Some(false));
    position(&mut m, [-60.0, -20.0, -5.0], [0.0; 3]);
    let line = offered(&m);
    let out = cont(&mut m, line, Some([0.0; 3]), &[]);
    assert_eq!(refusal(&out), None, "{:?}", out.messages);
    let lines = started(&out).expect("started after the confirm");
    no_machine_coordinates(&lines);
    assert_eq!(
        first_rapid_z(&lines),
        Some(7.0),
        "the retract is the highest rapid Z before the entry: {lines:?}"
    );
}

#[test]
fn x0k2_s4_c21_the_retract_height_is_the_highest_rapid_z_before_the_entry() {
    let (mut m, _) = mill(&[3.0, 7.0, 5.0], Some(false));
    position(&mut m, [-60.0, -20.0, -5.0], [0.0; 3]);
    let line = offered(&m);
    let out = cont(&mut m, line, Some([0.0; 3]), &[]);
    let lines = started(&out).expect("started");
    assert_eq!(first_rapid_z(&lines), Some(7.0), "{lines:?}");
    assert_ne!(first_rapid_z(&lines), Some(5.0), "not the last rapid");
    assert_ne!(first_rapid_z(&lines), Some(3.0), "not the first rapid");
}

#[test]
fn x0k2_s4_c21_without_a_rapid_before_the_entry_no_point_is_released() {
    let (mut m, _) = mill(&[], Some(false));
    position(&mut m, [-60.0, -20.0, -5.0], [0.0; 3]);
    let line = offered(&m);
    let out = cont(&mut m, line, Some([0.0; 3]), &[]);
    assert!(
        started(&out).is_none(),
        "no retract, no start: {:?}",
        out.messages
    );
    let said = format!("{:?} {:?}", refusal(&out), cause(&m));
    assert!(
        said.contains("Retract height unknown"),
        "the words name it: {said}"
    );
}

#[test]
fn x0k2_s4_c21_the_retract_is_the_same_for_an_earlier_entry() {
    let (mut m, _) = mill(&[7.0], Some(false));
    position(&mut m, [-60.0, -20.0, -5.0], [0.0; 3]);
    let earlier = earlier_line(&m);
    let out = cont(&mut m, earlier, Some([0.0; 3]), &[]);
    assert_eq!(refusal(&out), None, "{:?}", out.messages);
    let lines = started(&out).expect("started at the earlier entry");
    no_machine_coordinates(&lines);
    assert_eq!(first_rapid_z(&lines), Some(7.0));
}

#[test]
fn x0k2_s4_c21_a_stored_change_plan_stays_refused_on_a_machine_that_cannot_home() {
    let text = change_text();
    let mut entry = stored(
        &text,
        Some(JobMode::Spindle),
        None,
        25,
        true,
        [-100.0, -100.0, -5.0],
    );
    entry.map = Some(JobMap {
        references: None,
        marks: None,
        operations: vec![MapOperation {
            name: "Outline".into(),
            tool: 1,
            passes: vec![4],
        }],
    });
    let mut m = connect(entry, &text, Some(false), Some(change_plan()));
    position(&mut m, [-60.0, -20.0, -5.0], [0.0; 3]);
    assert_eq!(
        cause(&m).as_deref(),
        Some("Tool change needs a homed machine"),
        "the words of a refused change, in place of Not homed"
    );
    let line = offered(&m);
    let out = cont(&mut m, line, Some([0.0; 3]), &[]);
    assert!(started(&out).is_none(), "refused: {:?}", out.messages);
}

#[test]
fn x0k2_s4_c21_a_change_plan_that_came_back_with_the_entry_stays_refused() {
    // The plan is stored in `Entry.change_plan` and restored with it (architect review, slice 4).
    let text = change_text();
    let mut entry = stored(
        &text,
        Some(JobMode::Spindle),
        None,
        25,
        true,
        [-100.0, -100.0, -5.0],
    );
    entry.map = Some(JobMap {
        references: None,
        marks: None,
        operations: vec![MapOperation {
            name: "Outline".into(),
            tool: 1,
            passes: vec![4],
        }],
    });
    entry.change_plan = Some(change_plan());
    let mut m = connect(entry, &text, Some(false), None);
    position(&mut m, [-60.0, -20.0, -5.0], [0.0; 3]);
    assert_eq!(
        cause(&m).as_deref(),
        Some("Tool change needs a homed machine")
    );
    let line = offered(&m);
    let out = cont(&mut m, line, Some([0.0; 3]), &[]);
    assert!(started(&out).is_none(), "refused: {:?}", out.messages);
}

#[test]
fn x0k2_s4_c21_a_change_plan_is_never_reported_as_not_homed() {
    let text = change_text();
    let mut entry = stored(
        &text,
        Some(JobMode::Spindle),
        None,
        25,
        true,
        [-100.0, -100.0, -5.0],
    );
    entry.map = Some(JobMap {
        references: None,
        marks: None,
        operations: vec![MapOperation {
            name: "Outline".into(),
            tool: 1,
            passes: vec![4],
        }],
    });
    let mut m = connect(entry, &text, Some(false), Some(change_plan()));
    position(&mut m, [-100.0, -100.0, -5.0], [0.0; 3]);
    assert_ne!(cause(&m).as_deref(), Some("Not homed"));
}

#[test]
fn x0k2_s4_c21_a_laser_without_homing_continues_by_its_reference_point() {
    let text = laser_text();
    let entry = stored(&text, None, None, 25, true, [-40.0, -20.0, -5.0]);
    let mut m = connect(entry, &text, Some(false), None);
    m.handle(Event::ControllerReset);
    position(&mut m, [0.0, 0.0, -5.0], [0.0; 3]);
    let line = offered(&m);
    let without = cont(&mut m, line, None, &[]);
    assert!(
        started(&without).is_none(),
        "the reference step is open: {:?}",
        without.messages
    );
    let with = cont(&mut m, line, None, &[[0.0, 0.0]]);
    assert_eq!(refusal(&with), None, "{:?}", with.messages);
    assert!(started(&with).is_some(), "started on the reference point");
}

#[test]
fn x0k2_s4_c21_the_laser_shift_is_measured_in_the_new_frame() {
    // Two machines, one reset each: the head stands on the reference point at (0, 0) and at
    // (10, 0). The lines of the same entry move by exactly the difference of the points.
    let text = laser_text();
    let run = |head: [f64; 2]| -> Vec<String> {
        let entry = stored(&text, None, None, 25, true, [-40.0, -20.0, -5.0]);
        let mut m = connect(entry, &text, Some(false), None);
        m.handle(Event::ControllerReset);
        position(&mut m, [head[0], head[1], -5.0], [0.0; 3]);
        let line = offered(&m);
        let out = cont(&mut m, line, None, &[head]);
        assert_eq!(refusal(&out), None, "{:?}", out.messages);
        started(&out).expect("started")
    };
    let a = x_words(&run([0.0, 0.0]));
    let b = x_words(&run([10.0, 0.0]));
    assert_eq!(a.len(), b.len(), "the same lines");
    assert_ne!(a.len(), 0, "some X words are shifted");
    for (p, q) in a.iter().zip(&b) {
        assert!(
            ((q - p) - 10.0).abs() < 1e-6,
            "every X moves by the difference: {p} vs {q}"
        );
    }
}

#[test]
fn x0k2_s4_c21_a_laser_head_off_the_reference_is_refused() {
    let text = laser_text();
    let entry = stored(&text, None, None, 25, true, [-40.0, -20.0, -5.0]);
    let mut m = connect(entry, &text, Some(false), None);
    m.handle(Event::ControllerReset);
    position(&mut m, [0.0, 0.0, -5.0], [0.0; 3]);
    let line = offered(&m);
    // The confirm was taken at (0, 0); the head has since moved away by 10 mm.
    position(&mut m, [10.0, 0.0, -5.0], [0.0; 3]);
    let out = cont(&mut m, line, None, &[[0.0, 0.0]]);
    assert!(
        started(&out).is_none(),
        "a head that left the confirmed reference is refused: {:?}",
        out.messages
    );
}

#[test]
fn x0k2_s4_c21_a_laser_has_no_z_retract() {
    let text = laser_text();
    let entry = stored(&text, None, None, 25, true, [-40.0, -20.0, -5.0]);
    let mut m = connect(entry, &text, Some(false), None);
    m.handle(Event::ControllerReset);
    position(&mut m, [0.0, 0.0, -5.0], [0.0; 3]);
    let line = offered(&m);
    let out = cont(&mut m, line, None, &[[0.0, 0.0]]);
    let lines = started(&out).expect("started");
    assert_eq!(
        first_rapid_z(&lines),
        None,
        "no Z rapid on a laser: {lines:?}"
    );
}

// ---------------------------------------------------------------------------------------------
// Edge cases a maker hits: the confirm is not sticky across a new reset; a Stop does not give
// the workpiece confirm back; the zero-position check does not catch a far-away head.
// ---------------------------------------------------------------------------------------------

#[test]
fn x0k2_s4_e01_a_second_reset_after_the_confirm_asks_again() {
    let (mut m, _) = mill(&[7.0], Some(false));
    position(&mut m, [-60.0, -20.0, -5.0], [0.0; 3]);
    let line = offered(&m);
    let _ = cont(&mut m, line, Some([0.0; 3]), &[]);
    m.handle(Event::ControllerReset);
    position(&mut m, [-60.0, -20.0, -5.0], [0.0; 3]);
    let out = cont(&mut m, line, None, &[]);
    assert!(
        started(&out).is_none(),
        "the earlier confirm is not kept across a reset: {:?}",
        out.messages
    );
}

#[test]
fn x0k2_s4_e02_a_stop_after_a_confirm_does_not_keep_it_for_the_next_start() {
    let (mut m, _) = mill(&[7.0], Some(false));
    position(&mut m, [-60.0, -20.0, -5.0], [0.0; 3]);
    let line = offered(&m);
    let _ = cont(&mut m, line, Some([0.0; 3]), &[]);
    let _ = send(&mut m, Message::Stop);
    position(&mut m, [-60.0, -20.0, -5.0], [0.0; 3]);
    let out = cont(&mut m, line, None, &[]);
    assert!(
        started(&out).is_none(),
        "a confirm is for one Start: {:?}",
        out.messages
    );
}

#[test]
fn x0k2_s4_e03_an_earlier_entry_on_an_unhomed_mill_is_still_offered_after_the_confirm() {
    let (mut m, _) = mill(&[7.0], Some(false));
    position(&mut m, [-60.0, -20.0, -5.0], [0.0; 3]);
    let earlier = earlier_line(&m);
    let out = cont(&mut m, earlier, Some([0.0; 3]), &[]);
    assert!(
        started(&out).is_some(),
        "an earlier entry is released with the confirm: {:?}",
        out.messages
    );
}

/// Criterion 21: the retract is the highest rapid Z before the entry; a higher rapid after the
/// entry (Z 20 here) does not count.
#[test]
fn x0k2_s4_c21_a_higher_rapid_after_the_entry_does_not_raise_the_retract() {
    let text = format!("{}G0 Z20\n", mill_text(&[7.0]));
    let entry = stored(
        &text,
        Some(JobMode::Spindle),
        Some(mill_map(1)),
        44 + 1,
        true,
        [-100.0, -100.0, -5.0],
    );
    let mut m = connect(entry, &text, Some(false), None);
    position(&mut m, [-60.0, -20.0, -5.0], [0.0; 3]);
    let line = offered(&m);
    let out = cont(&mut m, line, Some([0.0; 3]), &[]);
    let lines = started(&out).expect("started after the confirm");
    assert_eq!(first_rapid_z(&lines), Some(7.0), "{lines:?}");
}

// ---------------------------------------------------------------------------------------------
// Criterion 20 (clarified 2026-12-23): after a reset at a tool change on a machine without limit
// switches both open steps are due; the Tool step shows first ("Tool not measured" on Start) and
// "Position unknown" comes only after the measurement.
// ---------------------------------------------------------------------------------------------

#[test]
fn x0k2_s4_c20_a_reset_at_a_tool_change_shows_the_tool_step_before_position_unknown() {
    let text = change_text();
    let mut entry = stored(
        &text,
        Some(JobMode::Spindle),
        None,
        32,
        true,
        [-100.0, -100.0, -5.0],
    );
    entry.map = Some(JobMap {
        references: None,
        marks: None,
        operations: vec![MapOperation {
            name: "Outline".into(),
            tool: 1,
            passes: vec![4],
        }],
    });
    let mut m = connect(entry, &text, Some(false), Some(change_plan()));
    m.handle(Event::ControllerReset);
    position(&mut m, [-100.0, -100.0, -5.0], [0.0; 3]);
    assert_ne!(
        cause(&m).as_deref(),
        Some("Position unknown"),
        "the Tool step comes first, not the position"
    );
    assert_eq!(
        cause(&m).as_deref(),
        Some("Tool not measured"),
        "Start waits for the tool measurement first"
    );
}
