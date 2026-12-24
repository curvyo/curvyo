//! Continue job, slice 4 (`specs/x0k2-continue-job` criteria 20 to 22; adrs X8): a machine that
//! cannot home (`$22=0`). The position after a reset, an alarm or a crash during a run is the
//! operator's word (the Workpiece confirm, a laser's reference point); a plain Stop and a crash
//! at rest ask nothing; the retract goes in work coordinates and never with `G53`; a machine that
//! homes keeps every old path.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::unnecessary_wraps)]

mod common;

use std::fmt::Write as _;
use std::sync::Arc;

use common::sha256_hex;
use curvyo_connector_core::change_guide::ChangePlan;
use curvyo_connector_core::{
    ControllerCommand, Dialect, Entry, ErrorCode, Event, Item, JobMode, ListEntry, Machine,
    Message, Millimetres, Options, Output, Peer, Role, StopPoint,
};
use uuid::Uuid;

fn id() -> Uuid {
    Uuid::from_u128(21)
}

fn mm3(v: [f64; 3]) -> Option<[Millimetres; 3]> {
    Some(v.map(Millimetres))
}

fn owner() -> Peer {
    Peer::new("Laptop", Role::Owner)
}

fn send(m: &mut Machine, message: Message) -> Output {
    m.handle(Event::Message(message, owner()))
}

fn error_of(out: &Output) -> Option<(ErrorCode, String)> {
    out.messages.iter().find_map(|m| match m {
        Message::Error { code, message } => Some((*code, message.clone())),
        _ => None,
    })
}

/// A mill job: a rapid to Z 5 at line 6 is its clearance height, the cuts follow at Z -1.
fn mill_text() -> String {
    let mut text = String::from("G21\nG90\nG17\nM3 S9000\nG4 P2\nG0 Z5\nG0 X10 Y10\nG1 Z-1 F300\n");
    for i in 1..=40 {
        let _ = writeln!(text, "G1 X{} Y10 F800", 10 + i);
    }
    text.push_str("M5\n");
    text
}

/// The same cuts with no rapid that names a Z.
fn mill_text_without_rapid_z() -> String {
    mill_text().replace("G0 Z5\n", "G1 Z5 F300\n")
}

/// A laser job whose first burn starts at X10 Y20.
fn laser_text() -> String {
    let mut text = String::from("G21\nG90\nM4 S0\nG0 X10.000 Y20.000\n");
    for i in 1..=40 {
        let _ = writeln!(text, "G1 X{}.000 Y{}.000 F600 S500", 10 + i, 20 + i);
    }
    text.push_str("M5\n");
    text
}

/// Where the job stopped: the machine position the entry stores.
const STOPPED: [f64; 3] = [-100.0, -100.0, -5.0];

fn entry(text: &str, mode: JobMode) -> Entry {
    Entry {
        job_id: id(),
        name: "part.nc".into(),
        lines: u32::try_from(text.lines().count()).unwrap(),
        bytes: text.len() as u64,
        sha256: sha256_hex(text),
        dialect: Dialect::Gcode,
        mode: Some(mode),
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
            machine_position: mm3(STOPPED),
            work_offset: mm3([0.0; 3]),
            run_from: 1,
            exact: true,
            length: None,
        }),
    }
}

/// What a connector that was restarted sees: it connects, reads `$22` (`homing`), restores the
/// interrupted entry, then the first machine position arrives (the order of the real start: the
/// bench test `grbl_no_home_x0k2` checks it against the simulator).
fn restarted(entry: Entry, text: &str, homing: Option<bool>, head: [f64; 3]) -> Machine {
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    m.handle(Event::HomingEnabled(homing));
    m.restore(vec![Item {
        entry,
        text: Arc::from(text),
    }]);
    m.handle(Event::MachinePosition {
        machine: mm3(head),
        offset: mm3([0.0; 3]),
    });
    m
}

fn mill(head: [f64; 3]) -> Machine {
    let text = mill_text();
    restarted(entry(&text, JobMode::Spindle), &text, Some(false), head)
}

fn shown(m: &Machine) -> ListEntry {
    match m.job_list() {
        Message::JobList { waiting, .. } => waiting.into_iter().next().unwrap(),
        other => panic!("{other:?}"),
    }
}

fn continue_at(m: &mut Machine, workpiece: Option<[f64; 3]>, references: &[[f64; 2]]) -> Output {
    let line = shown(m).restart_line.unwrap();
    send(
        m,
        Message::ContinueJob {
            job_id: id(),
            line,
            workpiece: workpiece.map(|v| v.map(Millimetres)),
            references: references
                .iter()
                .map(|r| [Millimetres(r[0]), Millimetres(r[1])])
                .collect(),
            tool: None,
        },
    )
}

fn entry_lines(out: &Output) -> Vec<String> {
    out.commands
        .iter()
        .find_map(|c| match c {
            ControllerCommand::StartAt { entry, .. } => Some(entry.clone()),
            _ => None,
        })
        .expect("a StartAt")
}

fn homed(m: &Machine) -> bool {
    match m.status() {
        Message::Status { homed, .. } => homed,
        other => panic!("{other:?}"),
    }
}

const UNKNOWN: (ErrorCode, &str) = (ErrorCode::WrongState, "Position unknown");

fn refused(out: &Output, expected: (ErrorCode, &str)) {
    assert_eq!(
        error_of(out),
        Some((expected.0, expected.1.to_owned())),
        "{out:?}"
    );
}

// ---- criterion 20: when the position is asked ----

#[test]
fn c20_a_crash_at_rest_with_the_head_where_it_was_stored_asks_nothing() {
    let mut m = mill(STOPPED);
    let row = shown(&m);
    assert_eq!(row.restart_cause, None, "{row:?}");
    let out = continue_at(&mut m, None, &[]);
    assert_eq!(error_of(&out), None, "{out:?}");
    assert_ne!(entry_lines(&out).len(), 0);
    assert!(!homed(&m), "nothing claims a measured position");
}

#[test]
fn c20_a_crash_during_a_run_with_the_head_moved_on_asks_for_the_workpiece_confirm() {
    // Frage vqt3 A: the head stands past the place stored a second early.
    let mut m = mill([-92.5, -100.0, -5.0]);
    assert_eq!(shown(&m).restart_cause.as_deref(), Some("Position unknown"));
    refused(&continue_at(&mut m, None, &[]), UNKNOWN);
    // A confirm of another offset is not the controller's: refused as well.
    refused(&continue_at(&mut m, Some([1.0, 0.0, 0.0]), &[]), UNKNOWN);
    // The offset the owner saw is the proof, also when it did not change.
    let out = continue_at(&mut m, Some([0.0; 3]), &[]);
    assert_eq!(error_of(&out), None, "{out:?}");
    assert!(
        !homed(&m),
        "Position is your word: the homed flag stays false"
    );
}

#[test]
fn c20_a_head_at_machine_zero_is_what_a_switched_on_board_reads_and_asks() {
    let text = mill_text();
    let mut stored = entry(&text, JobMode::Spindle);
    stored.stop.as_mut().unwrap().machine_position = mm3([0.0; 3]);
    let m = restarted(stored, &text, Some(false), [0.0; 3]);
    assert_eq!(shown(&m).restart_cause.as_deref(), Some("Position unknown"));
}

#[test]
fn c20_a_reset_or_an_alarm_after_the_proof_asks_and_unlock_comes_first() {
    let mut m = mill(STOPPED);
    assert_eq!(shown(&m).restart_cause, None);
    m.handle(Event::ControllerReset);
    assert_eq!(shown(&m).restart_cause.as_deref(), Some("Position unknown"));

    let mut m = mill(STOPPED);
    m.handle(Event::Alarm {
        text: "Hard limit".into(),
    });
    // The machine's own word comes first: the Machine group offers Unlock.
    assert_eq!(shown(&m).restart_cause.as_deref(), Some("Alarm"));
    m.handle(Event::AlarmCleared);
    assert_eq!(shown(&m).restart_cause.as_deref(), Some("Position unknown"));
}

#[test]
fn c20_a_connector_that_never_read_the_controller_asks_as_today() {
    // `$22` unknown behaves as today: the unproven position is the Machine step (Home).
    let text = mill_text();
    let m = restarted(
        entry(&text, JobMode::Spindle),
        &text,
        None,
        [-92.5, -100.0, -5.0],
    );
    assert_eq!(shown(&m).restart_cause.as_deref(), Some("Not homed"));
}

/// A laser job: the position is proven by jogging onto the reference point (criterion 21).
#[test]
fn c20_a_laser_without_homing_continues_by_its_reference_point_after_a_reset() {
    let text = laser_text();
    let mut m = restarted(
        entry(&text, JobMode::Laser),
        &text,
        Some(false),
        [-60.0, -10.0, 0.0],
    );
    let row = shown(&m);
    assert_eq!(row.restart_cause.as_deref(), Some("Position unknown"));
    assert_eq!(row.reference.map(|r| [r[0].0, r[1].0]), Some([10.0, 20.0]));
    refused(&continue_at(&mut m, None, &[]), UNKNOWN);
    // The head is on the point: machine X -60 Y -10, so the job moves by (-70, -30).
    let out = continue_at(&mut m, None, &[[-60.0, -10.0]]);
    assert_eq!(error_of(&out), None, "{out:?}");
    let sent = m.held_job().unwrap().text.to_string();
    let line = sent.lines().nth(27).unwrap();
    assert_eq!(
        line, "G1 X-36.000 Y14.000 F600 S500",
        "line 28 is G1 X34 Y44"
    );
    assert!(
        sent.lines()
            .all(|l| !l.contains("G10") && !l.contains("G54"))
    );
    assert!(!homed(&m));
}

// ---- a plain Stop asks nothing, a reset after it asks ----

#[test]
fn c20_a_plain_stop_asks_nothing_and_a_reset_after_it_asks() {
    let text = mill_text();
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    m.handle(Event::HomingEnabled(Some(false)));
    m.handle(Event::MachinePosition {
        machine: mm3(STOPPED),
        offset: mm3([0.0; 3]),
    });
    send(
        &mut m,
        common::submit(&text, curvyo_connector_core::JobKind::Job),
    );
    send(&mut m, common::chunk(0, &text));
    send(
        &mut m,
        Message::Start {
            job_id: common::job_id(),
        },
    );
    m.handle(Event::Progress {
        line: 43,
        elapsed_ms: 100,
    });
    send(&mut m, Message::Stop);
    let row = shown(&m);
    assert_eq!(row.interrupted_at, Some(43), "{row:?}");
    assert_eq!(row.restart_cause, None, "{row:?}");
    m.handle(Event::ControllerReset);
    assert_eq!(shown(&m).restart_cause.as_deref(), Some("Position unknown"));
}

// ---- criterion 21: Start retracts in work coordinates ----

#[test]
fn c21_the_retract_is_a_work_move_to_the_highest_rapid_z_and_never_g53() {
    let mut m = mill([-92.5, -100.0, -5.0]);
    let out = continue_at(&mut m, Some([0.0; 3]), &[]);
    let lines = entry_lines(&out);
    assert_eq!(lines[..4], ["M5", "M9", "G21 G90 G17 G94", "G0 Z5.000"]);
    assert!(lines.iter().all(|l| !l.contains("G53")), "{lines:?}");
    // The travel in X and Y comes after the lift and the descent at feed after the spin-up.
    let travel = lines.iter().position(|l| l.starts_with("G1 X")).unwrap();
    let descent = lines.iter().position(|l| l == "G1 Z-1.000 F800").unwrap();
    assert!(3 < travel && travel < descent, "{lines:?}");
}

#[test]
fn c21_no_rapid_before_the_entry_releases_no_point() {
    let text = mill_text_without_rapid_z();
    let mut m = restarted(entry(&text, JobMode::Spindle), &text, Some(false), STOPPED);
    let row = shown(&m);
    assert_eq!(row.restart_cause.as_deref(), Some("Retract height unknown"));
    assert!(row.entry_points.is_empty(), "{row:?}");
    let out = send(
        &mut m,
        Message::ContinueJob {
            job_id: id(),
            line: row.restart_line.unwrap(),
            workpiece: None,
            references: Vec::new(),
            tool: None,
        },
    );
    assert_eq!(
        error_of(&out),
        Some((ErrorCode::WrongState, "Retract height unknown".into()))
    );
    // The capability can arrive after the entries are restored: a machine that homes (or one
    // not read yet) still offers the point, with its machine retract.
    let mut m = restarted(entry(&text, JobMode::Spindle), &text, Some(true), STOPPED);
    assert_ne!(shown(&m).entry_points.len(), 0);
    m.handle(Event::HomingEnabled(Some(false)));
    assert_eq!(
        shown(&m).restart_cause.as_deref(),
        Some("Retract height unknown")
    );
}

#[test]
fn c21_an_entry_with_a_stored_change_plan_stays_refused_without_homing() {
    let text = mill_text();
    let mut stored = entry(&text, JobMode::Spindle);
    stored.change_plan = Some(ChangePlan {
        safe_z: Millimetres(-5.0),
        changes: Vec::new(),
    });
    let mut m = restarted(stored, &text, Some(false), STOPPED);
    let row = shown(&m);
    assert_eq!(
        row.restart_cause.as_deref(),
        Some("Tool change needs a homed machine")
    );
    let out = send(
        &mut m,
        Message::ContinueJob {
            job_id: id(),
            line: row.restart_line.unwrap(),
            workpiece: Some([0.0; 3].map(Millimetres)),
            references: Vec::new(),
            tool: None,
        },
    );
    assert_eq!(
        error_of(&out),
        Some((ErrorCode::HomeRequired, "Home the machine first".into()))
    );
}

// ---- criterion 22: a machine that homes keeps its flow ----

#[test]
fn c22_a_machine_that_homes_keeps_not_homed_home_required_and_the_machine_retract() {
    let text = mill_text();
    for homing in [Some(true), None] {
        let mut m = restarted(
            entry(&text, JobMode::Spindle),
            &text,
            homing,
            [-92.5, -100.0, -5.0],
        );
        assert_eq!(
            shown(&m).restart_cause.as_deref(),
            Some("Not homed"),
            "{homing:?}"
        );
        let out = continue_at(&mut m, Some([0.0; 3]), &[]);
        assert_eq!(
            error_of(&out),
            Some((ErrorCode::HomeRequired, "Home the machine first".into())),
            "{homing:?}"
        );
        m.handle(Event::Homed);
        assert_eq!(shown(&m).restart_cause, None, "{homing:?}");
        let out = continue_at(&mut m, None, &[]);
        assert_eq!(error_of(&out), None, "{homing:?}: {out:?}");
        let lines = entry_lines(&out);
        assert!(lines[3].starts_with("G53 G0 Z"), "{homing:?}: {lines:?}");
    }
}
