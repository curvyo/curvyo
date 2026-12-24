//! Independent acceptance tests for `specs/x0k2-continue-job` slice 2 (criteria 11 to 15, 25 and
//! 26; the tester brief's edges), written from `specification.md`, `ux-notes.md` and `adrs.md`
//! X4, X6, X11, X12 before reading the slice's implementation. Black box: an interrupted job is
//! restored as a stored entry, then the list row and the owner's `ContinueJob` are read.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_lines
)]

use std::fmt::Write as _;
use std::sync::Arc;

use curvyo_connector_core::{
    ControllerCommand, Dialect, Entry, ErrorCode, Event, Item, JobMode, ListEntry, ListLog,
    Machine, Message, Millimetres, Options, Output, Peer, Role, State, StopPoint,
};
use curvyo_connector_core::{JobMap, MapOperation};
use sha2::{Digest, Sha256};
use uuid::Uuid;

type Start = (u32, Vec<String>, [Millimetres; 2], bool);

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

fn mm2(v: [f64; 2]) -> [Millimetres; 2] {
    v.map(Millimetres)
}

fn sha_hex(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .fold(String::new(), |mut hex, b| {
            let _ = std::fmt::Write::write_fmt(&mut hex, format_args!("{b:02x}"));
            hex
        })
}

/// Lines 1 to 7 set the spindle, the cut starts at line 8; line n is `G1 Xn Y5`. Mill, 67 lines.
fn mill_text() -> String {
    let mut text = "G21\nG90\nG17\nM3 S12000\nG4 P2\nG0 X10 Y5 Z5\nG1 Z-2 F300\n".to_owned();
    for n in 8..=67 {
        let _ = writeln!(text, "G1 X{n} Y5 F800");
    }
    text
}

/// Line 1 to 3 set the state; line 4 is the first burning move `G1 X0 Y5` (M4 on, S500); lines 4
/// to 43 burn forty moves `G1 X{i} Y5`, line 44 ends.
fn laser_text() -> String {
    let mut text = "G21\nG90\nM4 S0\n".to_owned();
    for i in 0..40 {
        let _ = writeln!(text, "G1 X{i} Y5 F600 S500");
    }
    text.push_str("M5\n");
    text
}

fn pocket_map() -> JobMap {
    JobMap {
        references: None,
        marks: None,
        operations: vec![MapOperation {
            name: "Pocket 2".into(),
            tool: 1,
            passes: vec![8, 18, 24, 38],
        }],
    }
}

fn entry(name: &str, text: &str, mode: Option<JobMode>, map: Option<JobMap>) -> Entry {
    Entry {
        job_id: id(),
        name: name.into(),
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
        interrupted_at: Some(43),
        interrupt_cause: None,
        stop: Some(StopPoint {
            machine_position: mm([-100.0, -100.0, 0.0]),
            work_offset: mm([0.0; 3]),
            run_from: 1,
            exact: true,
            length: None,
        }),
    }
}

/// A connected, homed machine with the interrupted job restored. The live position and work
/// offset are `machine` and `offset`.
fn machine_at(entry: Entry, text: &str, machine: [f64; 3], offset: [f64; 3]) -> Machine {
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    m.restore(vec![Item {
        entry,
        text: Arc::from(text),
    }]);
    m.handle(Event::MachinePosition {
        machine: mm(machine),
        offset: mm(offset),
    });
    m.handle(Event::Homed);
    m
}

fn mill(offset: [f64; 3]) -> Machine {
    machine_at(
        entry(
            "pocket.gcode",
            &mill_text(),
            Some(JobMode::Spindle),
            Some(pocket_map()),
        ),
        &mill_text(),
        [-50.0, -50.0, 0.0],
        offset,
    )
}

fn laser(machine: [f64; 3], offset: [f64; 3]) -> Machine {
    machine_at(
        entry("sign.gcode", &laser_text(), None, None),
        &laser_text(),
        machine,
        offset,
    )
}

fn set_position(m: &mut Machine, machine: [f64; 3], offset: [f64; 3]) {
    m.handle(Event::MachinePosition {
        machine: mm(machine),
        offset: mm(offset),
    });
}

fn cont(
    m: &mut Machine,
    line: u32,
    workpiece: Option<[Millimetres; 3]>,
    references: Vec<[Millimetres; 2]>,
) -> Output {
    m.handle(Event::Message(
        Message::ContinueJob {
            job_id: id(),
            line,
            workpiece,
            references,
            tool: None,
        },
        owner(),
    ))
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

/// The row as JSON, so the optional wire fields are read as the app reads them.
fn row_json(m: &Machine) -> serde_json::Value {
    serde_json::to_value(row(m)).unwrap()
}

/// The `offset_change` entries of the row as (axis, old, new); empty when the field is absent.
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

fn errors(out: &Output) -> Vec<(ErrorCode, String)> {
    out.messages
        .iter()
        .filter_map(|m| match m {
            Message::Error { code, message } => Some((*code, message.clone())),
            _ => None,
        })
        .collect()
}

fn start_at(out: &Output) -> Start {
    let [
        ControllerCommand::StartAt {
            from_line,
            entry,
            target,
            homed,
            ..
        },
    ] = out.commands.as_slice()
    else {
        panic!("expected one StartAt, got {:?}", out.commands)
    };
    (*from_line, entry.clone(), *target, *homed)
}

/// No controller write of any kind: the connector writes nothing to the controller's offsets
/// (Frage 312 A, criteria 25 and 26).
fn writes_no_offset(out: &Output, entry: &[String]) {
    for line in entry {
        for word in ["G10", "G92", "G54"] {
            assert!(!line.contains(word), "{word} in {line:?}");
        }
    }
    assert!(
        out.commands
            .iter()
            .all(|c| matches!(c, ControllerCommand::StartAt { .. })),
        "only the start is sent: {:?}",
        out.commands
    );
}

fn logged_confirm(out: &Output) -> Option<String> {
    out.list_log.iter().find_map(|l| match l {
        ListLog::Continued { confirmed, .. } => Some(format!("{confirmed:?}")),
        _ => None,
    })
}

// ---------------------------------------------------------------------------------------------
// Criterion 11: a mill whose work offset differs from the stored one shows the changed axes in
// the row, no longer refuses with "Work offset changed", and a Start without the confirm is
// refused by the connector.
// ---------------------------------------------------------------------------------------------

#[test]
fn x0k2_s2_c11_a_changed_mill_offset_is_listed_per_axis_and_not_a_restart_cause() {
    let m = mill([5.0, 0.0, 0.0]);
    let changes = offset_change(&m);
    assert_eq!(changes.len(), 1, "only the changed axis: {changes:?}");
    assert_eq!(changes[0].0, "X");
    assert!((changes[0].1 - 0.0).abs() < 1e-9, "old value {changes:?}");
    assert!((changes[0].2 - 5.0).abs() < 1e-9, "new value {changes:?}");
    assert_eq!(
        row(&m).restart_cause,
        None,
        "Work offset changed is a step now, not a cause"
    );
}

#[test]
fn x0k2_s2_c11_a_changed_mill_offset_without_the_confirm_is_refused_and_sends_nothing() {
    let mut m = mill([5.0, 0.0, 0.0]);
    let out = cont(&mut m, 24, None, Vec::new());
    assert_ne!(errors(&out), Vec::new(), "refused: {:?}", out.messages);
    assert_eq!(out.commands, Vec::new(), "nothing sent to the controller");
    assert_eq!(m.state(), State::Idle);
}

#[test]
fn x0k2_s2_c11_a_changed_machine_position_alone_is_not_a_workpiece_step() {
    // Position differs from the stored one, offset unchanged, homed: the Machine step is not
    // needed and no workpiece change is listed.
    let m = mill([0.0, 0.0, 0.0]);
    assert_eq!(
        offset_change(&m),
        Vec::new(),
        "unchanged offset lists nothing"
    );
}

// ---------------------------------------------------------------------------------------------
// Criterion 12: the confirmed offset goes with Start and is logged with old and new values.
// ---------------------------------------------------------------------------------------------

#[test]
fn x0k2_s2_c12_the_confirmed_offset_starts_the_job_and_is_logged_with_old_and_new() {
    let mut m = mill([5.0, 0.0, 0.0]);
    let out = cont(&mut m, 24, mm([5.0, 0.0, 0.0]), Vec::new());
    assert_eq!(errors(&out), Vec::new(), "{:?}", out.messages);
    let (from, _, _, homed) = start_at(&out);
    assert_eq!((from, homed), (24, true));
    let logged = logged_confirm(&out).expect("the continue is logged");
    assert!(
        logged.contains("5.0"),
        "old and new offset in the log: {logged}"
    );
}

#[test]
fn x0k2_s2_c12_a_confirm_that_is_not_the_live_offset_is_refused() {
    let mut m = mill([5.0, 0.0, 0.0]);
    let out = cont(&mut m, 24, mm([3.0, 0.0, 0.0]), Vec::new());
    assert_ne!(errors(&out), Vec::new(), "stale confirm refused");
    assert_eq!(out.commands, Vec::new());
}

// ---------------------------------------------------------------------------------------------
// Criterion 13: unchanged offset and a proven machine ask nothing.
// ---------------------------------------------------------------------------------------------

#[test]
fn x0k2_s2_c13_an_unchanged_offset_on_a_homed_mill_asks_nothing() {
    let mut m = mill([0.0, 0.0, 0.0]);
    assert_eq!(offset_change(&m), Vec::new());
    assert_eq!(row(&m).restart_cause, None);
    let out = cont(&mut m, 24, None, Vec::new());
    assert_eq!(errors(&out), Vec::new(), "{:?}", out.messages);
    assert_eq!(start_at(&out).0, 24);
}

// ---------------------------------------------------------------------------------------------
// Criterion 14: a laser shows its reference point at the first burning move, asks nothing while
// the offset is unchanged, and a moved workpiece needs the reference confirm.
// ---------------------------------------------------------------------------------------------

#[test]
fn x0k2_s2_c14_the_laser_reference_is_the_first_burning_move() {
    let m = laser([-50.0, -50.0, 0.0], [0.0; 3]);
    let reference = row_json(&m).get("reference").cloned();
    let got: Vec<f64> = reference
        .expect("the reference is listed")
        .as_array()
        .expect("an XY pair")
        .iter()
        .map(|v| v.as_f64().unwrap())
        .collect();
    // Line 4 is the first burning move (X0 Y5); its start has no earlier move in this text, so the
    // test asks only that the marker lies on that burn (y 5, x 0 or 1), not on the entry (23, 5).
    assert_eq!(got.len(), 2);
    assert!((got[1] - 5.0).abs() < 1e-9, "on the burn row: {got:?}");
    assert!((0.0..=1.0).contains(&got[0]), "at the first burn: {got:?}");
}

#[test]
fn x0k2_s2_c14_an_unchanged_laser_asks_nothing_and_starts_as_today() {
    let mut m = laser([-50.0, -50.0, 0.0], [0.0; 3]);
    assert_eq!(row(&m).restart_cause, None);
    let out = cont(&mut m, 28, None, Vec::new());
    assert_eq!(errors(&out), Vec::new(), "{:?}", out.messages);
    assert_eq!(start_at(&out).0, 28);
}

#[test]
fn x0k2_s2_c14_a_changed_laser_offset_is_refused_without_the_reference_confirm() {
    let mut m = laser([-50.0, -50.0, 0.0], [2.0, 0.0, 0.0]);
    let out = cont(&mut m, 28, None, Vec::new());
    assert_ne!(errors(&out), Vec::new(), "refused without the reference");
    assert_eq!(out.commands, Vec::new());
}

// ---------------------------------------------------------------------------------------------
// Criterion 15: a confirm whose offset changed again, or a head that left the reference, is
// refused and the step opens again.
// ---------------------------------------------------------------------------------------------

#[test]
fn x0k2_s2_c15_a_head_that_left_the_confirmed_reference_is_refused() {
    let mut m = laser([12.0, 20.0, 0.0], [0.0; 3]);
    let out = cont(&mut m, 28, None, vec![mm2([10.0, 20.0])]);
    assert!(
        errors(&out)
            .iter()
            .any(|(_, text)| text.contains("Head moved from the reference point")),
        "{:?}",
        out.messages
    );
    assert_eq!(out.commands, Vec::new());
}

#[test]
fn x0k2_s2_c15_a_confirm_within_0_01_mm_of_the_head_is_accepted() {
    let mut m = laser([10.004, 20.0, 0.0], [0.0; 3]);
    let out = cont(&mut m, 28, None, vec![mm2([10.0, 20.0])]);
    assert_eq!(errors(&out), Vec::new(), "{:?}", out.messages);
    assert_eq!(start_at(&out).0, 28);
}

#[test]
fn x0k2_s2_c15_a_mill_confirm_with_the_old_offset_after_a_change_is_refused() {
    // The live offset moved on after the confirm was made: the connector refuses the old one.
    let mut m = mill([5.0, 0.0, 0.0]);
    set_position(&mut m, [-50.0, -50.0, 0.0], [7.0, 0.0, 0.0]);
    let out = cont(&mut m, 24, mm([5.0, 0.0, 0.0]), Vec::new());
    assert_ne!(errors(&out), Vec::new(), "stale offset refused");
    assert_eq!(out.commands, Vec::new());
}

// ---------------------------------------------------------------------------------------------
// Criterion 25: the laser's lines from the entry are shifted by the confirmed head position minus
// where the reference point stood; nothing is written to the controller; within 0.01 mm nothing
// is shifted.
// ---------------------------------------------------------------------------------------------

#[test]
fn x0k2_s2_c25_the_entry_travel_is_shifted_by_the_confirmed_head_position() {
    // Reference point (0, 5) in work XY; the head was confirmed at machine (10, 20): shift (10, 15).
    // Line 28 travels to (23, 5), so the travel goes to (33, 20).
    let mut m = laser([10.0, 20.0, 0.0], [0.0; 3]);
    let out = cont(&mut m, 28, None, vec![mm2([10.0, 20.0])]);
    assert_eq!(errors(&out), Vec::new(), "{:?}", out.messages);
    let (_, entry, target, _) = start_at(&out);
    assert_eq!(target, [Millimetres(33.0), Millimetres(20.0)]);
    writes_no_offset(&out, &entry);
}

#[test]
fn x0k2_s2_c25_the_shifted_entry_has_the_same_structure_as_the_unshifted_one() {
    let mut plain = laser([-50.0, -50.0, 0.0], [0.0; 3]);
    let base = start_at(&cont(&mut plain, 28, None, Vec::new()));
    let mut shifted = laser([10.0, 20.0, 0.0], [0.0; 3]);
    let out = cont(&mut shifted, 28, None, vec![mm2([10.0, 20.0])]);
    let (from, entry, _, _) = start_at(&out);
    assert_eq!(from, base.0, "same start line");
    assert_eq!(entry.len(), base.1.len(), "same count of lines");
}

#[test]
fn x0k2_s2_c25_within_0_01_mm_nothing_is_shifted() {
    let mut plain = laser([-50.0, -50.0, 0.0], [0.0; 3]);
    let base = start_at(&cont(&mut plain, 28, None, Vec::new()));
    // Head on the reference point itself (0, 5): the shift is zero.
    let mut at_point = laser([0.0, 5.0, 0.0], [0.0; 3]);
    let out = cont(&mut at_point, 28, None, vec![mm2([0.0, 5.0])]);
    assert_eq!(errors(&out), Vec::new(), "{:?}", out.messages);
    assert_eq!(start_at(&out), base, "bytes as today when nothing moved");
}

// ---------------------------------------------------------------------------------------------
// Criterion 26: no controller offset is restored or left behind; a second interruption keeps
// the shift; a new confirm replaces it.
// ---------------------------------------------------------------------------------------------

#[test]
fn x0k2_s2_c26_a_shifted_continue_leaves_the_controller_offset_alone() {
    let mut m = laser([10.0, 20.0, 0.0], [0.0; 3]);
    let out = cont(&mut m, 28, None, vec![mm2([10.0, 20.0])]);
    let (_, entry, _, _) = start_at(&out);
    writes_no_offset(&out, &entry);
    assert_eq!(m.state(), State::Running);
}

// ---------------------------------------------------------------------------------------------
// Edges a maker would hit.
// ---------------------------------------------------------------------------------------------

#[test]
fn x0k2_s2_e01_a_moved_mill_with_no_confirm_shows_a_cause_only_through_the_connector_refusal() {
    // The row carries the changed axes; the connector gate is the only refusal.
    let mut m = mill([0.0, 0.0, -2.5]);
    let changes = offset_change(&m);
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].0, "Z");
    let out = cont(&mut m, 24, None, Vec::new());
    assert_ne!(errors(&out), Vec::new());
}

#[test]
fn x0k2_s2_e02_a_laser_reference_in_the_row_does_not_change_the_unshifted_start() {
    let mut m = laser([-50.0, -50.0, 0.0], [0.0; 3]);
    let before = row_json(&m).get("reference").cloned();
    let out = cont(&mut m, 28, None, Vec::new());
    assert_eq!(errors(&out), Vec::new());
    assert!(before.is_some(), "the row carries the reference marker");
}

#[test]
fn x0k2_s2_e03_a_laser_confirm_with_no_entry_shift_writes_no_offset_either() {
    let mut m = laser([10.0, 20.0, 0.0], [0.0; 3]);
    let out = cont(&mut m, 28, None, vec![mm2([10.0, 20.0])]);
    let (_, entry, _, _) = start_at(&out);
    writes_no_offset(&out, &entry);
}
