//! Independent acceptance tests for `specs/x0k2-continue-job` slice 7 on the connector side
//! (criteria 36 to 38; `adrs.md` X1, X4, X14, "Added 2026-12-22 (slice 7: `SubmitJobMap` for a
//! laser job)"), written from `specification.md` and the architect notes before reading the
//! implementation. Black box: a laser job gets a map with two reference marks, runs, stops, and
//! the entry's reference points are read from the job list row; a continue is sent with them.
//! An older app's map (no `references`, no `marks`) is parsed and accepted for a mill job.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_lines,
    clippy::similar_names,
    clippy::many_single_char_names
)]

use std::fmt::Write as _;
use std::sync::Arc;

use curvyo_connector_core::{
    Dialect, Entry, Event, Item, JobMap, JobMode, Machine, Message, Millimetres, Options, Output,
    Peer, Role, StopPoint,
};
use sha2::{Digest, Sha256};
use uuid::Uuid;

fn id() -> Uuid {
    Uuid::from_u128(0x7_0007)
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
            let _ = write!(hex, "{b:02x}");
            hex
        })
}

/// A laser job of 44 lines: lines 1 to 3 the preamble, lines 4 to 43 burns, line 44 `M5`.
fn laser_text() -> String {
    let mut lines: Vec<String> = vec!["G21".into(), "G90".into(), "M4 S0".into()];
    for n in 4..=43u32 {
        lines.push(format!("G1 X{n} Y-5 F600 S500"));
    }
    lines.push("M5".into());
    lines.join("\n") + "\n"
}

fn entry(text: &str, mode: Option<JobMode>, interrupted: Option<u32>) -> Entry {
    Entry {
        job_id: id(),
        name: "marks.gcode".into(),
        lines: u32::try_from(text.lines().count()).unwrap(),
        bytes: text.len() as u64,
        sha256: sha_hex(text),
        dialect: Dialect::Gcode,
        mode,
        sent_by: "Phone".into(),
        run_next_by: None,
        map: None,
        change_plan: None,
        run_offset: None,
        turn: None,
        references: Default::default(),
        interrupted_at: interrupted,
        interrupt_cause: None,
        stop: interrupted.map(|_| StopPoint {
            machine_position: mm([-100.0, -100.0, 0.0]),
            work_offset: mm([0.0; 3]),
            run_from: 1,
            exact: true,
            length: None,
        }),
    }
}

/// A connected, homed machine with the job waiting (or interrupted) in its list; the head
/// stands at machine (-100, -100) with the work offset `offset`.
fn machine_with(entry: Entry, text: &str, offset: [f64; 3]) -> Machine {
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    m.restore(vec![Item {
        entry,
        text: Arc::from(text),
    }]);
    m.handle(Event::MachinePosition {
        machine: mm([-100.0, -100.0, 0.0]),
        offset: mm(offset),
    });
    m.handle(Event::Homed);
    m
}

fn waiting_laser(text: &str) -> Machine {
    machine_with(entry(text, None, None), text, [0.0; 3])
}

fn send(m: &mut Machine, message: Message) -> Output {
    m.handle(Event::Message(message, owner()))
}

fn submit(m: &mut Machine, map: JobMap) -> Output {
    send(m, Message::SubmitJobMap { job_id: id(), map })
}

fn refusals(out: &Output) -> Vec<String> {
    out.messages
        .iter()
        .filter_map(|m| match m {
            Message::Error { message, .. } => Some(message.clone()),
            _ => None,
        })
        .collect()
}

fn assert_accepted(out: &Output, what: &str) {
    assert!(refusals(out).is_empty(), "{what}: {:?}", out.messages);
}

fn refused(out: &Output) -> bool {
    !refusals(out).is_empty()
}

/// Two reference marks 40 mm apart on work X at Y 0; marks on lines 1 to 3.
fn laser_map() -> JobMap {
    JobMap {
        operations: Vec::new(),
        references: Some([
            [Millimetres(0.0), Millimetres(0.0)],
            [Millimetres(40.0), Millimetres(0.0)],
        ]),
        marks: Some([1, 3]),
    }
}

fn map_with(references: Option<[[f64; 2]; 2]>, marks: Option<[u32; 2]>) -> JobMap {
    JobMap {
        operations: Vec::new(),
        references: references.map(|r| r.map(|p| p.map(Millimetres))),
        marks,
    }
}

fn run_to(m: &mut Machine, line: u32) {
    let out = send(m, Message::Start { job_id: id() });
    assert_accepted(&out, "start");
    m.handle(Event::Progress {
        line,
        elapsed_ms: 1_000,
    });
    send(m, Message::Stop);
    m.handle(Event::Stopped);
}

fn head(m: &mut Machine, at: [f64; 2]) {
    m.handle(Event::MachinePosition {
        machine: mm([at[0], at[1], 0.0]),
        offset: None,
    });
}

/// The job list row of the held job as JSON.
fn row(m: &Machine) -> serde_json::Value {
    match m.job_list() {
        Message::JobList { waiting, .. } => {
            serde_json::to_value(waiting.into_iter().next().expect("a row")).unwrap()
        }
        other => panic!("{other:?}"),
    }
}

fn numbers(v: &serde_json::Value, out: &mut Vec<f64>) {
    match v {
        serde_json::Value::Number(n) => out.push(n.as_f64().unwrap()),
        serde_json::Value::Array(items) => items.iter().for_each(|i| numbers(i, out)),
        serde_json::Value::Object(map) => map.values().for_each(|i| numbers(i, out)),
        _ => {}
    }
}

/// The numbers under the row's `references`, in order; empty when the row lists none.
fn listed_references(m: &Machine) -> Vec<f64> {
    let mut out = Vec::new();
    if let Some(v) = row(m).get("references") {
        numbers(v, &mut out);
    }
    out
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 0.01
}

/// Criterion 36 (connector side): a laser map with two marks and no operations is accepted.
#[test]
fn c36_a_laser_map_with_two_marks_is_accepted() {
    let mut m = waiting_laser(&laser_text());
    let out = submit(&mut m, laser_map());
    assert_accepted(&out, "accepted");
}

/// Criterion 36: a laser map must name its marks; a laser map without them, or with operations,
/// is refused ("a laser map has no operations and has marks").
#[test]
fn c36_a_laser_map_without_marks_or_with_operations_is_refused() {
    let mut m = waiting_laser(&laser_text());
    assert!(refused(&submit(&mut m, map_with(None, None))), "no marks");
    let with_ops = JobMap {
        operations: vec![
            serde_json::from_value(serde_json::json!({
                "name": "Cut",
                "tool": 1,
                "passes": [5]
            }))
            .unwrap(),
        ],
        ..laser_map()
    };
    assert!(refused(&submit(&mut m, with_ops)), "operations on a laser");
}

/// `adrs.md` X1: references and marks come both or neither (`Malformed` otherwise).
#[test]
fn c36_references_and_marks_come_both_or_neither() {
    let mut m = waiting_laser(&laser_text());
    let refs_only = map_with(Some([[0.0, 0.0], [40.0, 0.0]]), None);
    assert!(
        refused(&submit(&mut m, refs_only)),
        "references without marks"
    );
    let marks_only = map_with(None, Some([1, 3]));
    assert!(
        refused(&submit(&mut m, marks_only)),
        "marks without references"
    );
}

/// `adrs.md` X14 / slice 7: `1 <= first <= last <= lines`; out of range is refused.
#[test]
fn c36_mark_lines_must_lie_in_the_job() {
    let mut m = waiting_laser(&laser_text());
    for marks in [[0, 3], [3, 1], [1, 45], [44, 46]] {
        let map = map_with(Some([[0.0, 0.0], [40.0, 0.0]]), Some(marks));
        assert!(
            refused(&submit(&mut m, map)),
            "marks {marks:?} must be refused"
        );
    }
}

/// `adrs.md` slice 7: the two references must be finite and apart; identical points are refused.
#[test]
fn c36_references_must_be_apart() {
    let mut m = waiting_laser(&laser_text());
    let same = map_with(Some([[5.0, 5.0], [5.0, 5.0]]), Some([1, 3]));
    assert!(refused(&submit(&mut m, same)), "identical references");
    let nan = JobMap {
        operations: Vec::new(),
        references: Some([
            [Millimetres(f64::NAN), Millimetres(0.0)],
            [Millimetres(40.0), Millimetres(0.0)],
        ]),
        marks: Some([1, 3]),
    };
    assert!(refused(&submit(&mut m, nan)), "a NaN reference");
}

/// Criterion 36 / X1 (older app): a map without `references` and `marks` parses (the fields
/// default to absent) and a mill job's map is still accepted as before.
#[test]
fn c36_an_older_map_without_marks_parses_and_is_accepted_for_a_mill() {
    let older: JobMap = serde_json::from_value(serde_json::json!({
        "operations": [{ "name": "Pocket 2", "tool": 1, "passes": [2] }]
    }))
    .unwrap();
    assert!(older.references.is_none());
    assert!(older.marks.is_none());
    let mill_text =
        "G21\nG90\nM3 S1000\nG0 X0 Y0 Z5\nG1 Z-1 F200\nG1 X10 Y0 F400\nG1 X10 Y10\nM5\n";
    let mut m = machine_with(
        entry(mill_text, Some(JobMode::Spindle), None),
        mill_text,
        [0.0; 3],
    );
    let out = submit(&mut m, older);
    assert!(
        refusals(&out).is_empty(),
        "older mill map: {:?}",
        out.messages
    );
}

/// Criterion 38 and `adrs.md` slice 7: the first Start fixes the references in machine XY (work XY
/// plus the live offset). The offset here is (5, -3), so the stored points are (5, -3) and
/// (45, -3), and the row lists them.
#[test]
fn c38_the_first_start_fixes_the_marks_as_machine_points() {
    let mut m = machine_with(
        entry(&laser_text(), None, None),
        &laser_text(),
        [5.0, -3.0, 0.0],
    );
    assert_accepted(&submit(&mut m, laser_map()), "accepted");
    run_to(&mut m, 30);
    let refs = listed_references(&m);
    assert_eq!(refs.len(), 4, "two points of two numbers: {refs:?}");
    assert!(
        near(refs[0], 5.0) && near(refs[1], -3.0),
        "point 1 {refs:?}"
    );
    assert!(
        near(refs[2], 45.0) && near(refs[3], -3.0),
        "point 2 {refs:?}"
    );
}

/// Criterion 34 and `adrs.md` X14: a stop before the second mark's last line is done gives no
/// reference points; the entry falls back to one point (or none).
#[test]
fn c38_a_stop_inside_the_marks_gives_no_reference_points() {
    let mut m = waiting_laser(&laser_text());
    assert_accepted(&submit(&mut m, laser_map()), "accepted");
    run_to(&mut m, 2);
    assert!(
        listed_references(&m).is_empty(),
        "a stop inside the marks keeps no points: {:?}",
        listed_references(&m)
    );
}

/// Criterion 38 (connector part): after a stop past the marks, a continue with the two points
/// the owner confirms (here the stored points themselves, with the head standing on the second)
/// is accepted and the job goes on from its entry.
#[test]
fn c38_a_continue_with_the_two_marks_is_accepted() {
    let mut m = waiting_laser(&laser_text());
    assert_accepted(&submit(&mut m, laser_map()), "accepted");
    run_to(&mut m, 30);
    head(&mut m, [45.0, -3.0]);
    let refs = listed_references(&m);
    assert_eq!(refs.len(), 4, "points stored: {refs:?}");
    let line = {
        let json = row(&m);
        u32::try_from(
            json.get("restart_line")
                .and_then(serde_json::Value::as_u64)
                .expect("a restart line"),
        )
        .unwrap()
    };
    let out = send(
        &mut m,
        Message::ContinueJob {
            job_id: id(),
            line,
            workpiece: None,
            references: vec![
                [Millimetres(5.0), Millimetres(-3.0)],
                [Millimetres(45.0), Millimetres(-3.0)],
            ],
            tool: None,
        },
    );
    assert!(
        refusals(&out).is_empty(),
        "continue with the marks' points: {:?}",
        out.messages
    );
}
