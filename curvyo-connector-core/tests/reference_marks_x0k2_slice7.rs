//! Continue job, slice 7 (`specs/x0k2-continue-job` criterion 38; adrs X14 "slice 7"): the job map
//! of a laser job names its two reference marks, so a job that made its marks has two reference
//! points at its first Start without anything set by hand, and an older connector stays safe.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::many_single_char_names
)]

mod common;

use std::fmt::Write as _;
use std::sync::Arc;

use common::sha256_hex;
use curvyo_connector_core::{
    Dialect, Entry, ErrorCode, Event, Item, JobMap, JobMode, ListEntry, Machine, Message,
    Millimetres, Options, Output, Peer, Role, StopPoint,
};
use uuid::Uuid;

fn id() -> Uuid {
    Uuid::from_u128(70)
}

fn mm2(x: f64, y: f64) -> [Millimetres; 2] {
    [Millimetres(x), Millimetres(y)]
}

#[allow(clippy::unnecessary_wraps)] // the event fields are optional
fn mm3(v: [f64; 3]) -> Option<[Millimetres; 3]> {
    Some(v.map(Millimetres))
}

fn send(m: &mut Machine, message: Message) -> Output {
    m.handle(Event::Message(message, Peer::new("Laptop", Role::Owner)))
}

fn error_of(out: &Output) -> Option<(ErrorCode, String)> {
    out.messages.iter().find_map(|m| match m {
        Message::Error { code, message } => Some((*code, message.clone())),
        _ => None,
    })
}

/// The preamble, the two crosses (lines 5 to 12: a travel and a burn per arm), then 40 burning
/// moves and `M5`.
fn text() -> String {
    let mut text = String::from("G21\nG90\nM4 S0\n");
    text.push_str("G0 X12.000 Y15.000\nG1 X18.000 Y15.000 F600 S500\n");
    text.push_str("G0 X15.000 Y18.000\nG1 X15.000 Y12.000\n");
    text.push_str("G0 X122.000 Y25.000\nG1 X128.000 Y25.000\n");
    text.push_str("G0 X125.000 Y28.000\nG1 X125.000 Y22.000\n");
    text.push_str("G0 X10.000 Y20.000\n");
    for i in 1..=40 {
        let _ = writeln!(text, "G1 X{}.000 Y{}.000 F600 S500", 10 + i, 20 + i);
    }
    text.push_str("M5\n");
    text
}

/// The marks' lines: 4 to 11 here (counted from 1).
fn map() -> JobMap {
    JobMap {
        operations: Vec::new(),
        references: Some([mm2(15.0, 15.0), mm2(125.0, 25.0)]),
        marks: Some([4, 11]),
    }
}

fn entry(acked: u32, map: Option<JobMap>, hand: [Option<[Millimetres; 2]>; 2]) -> Entry {
    let text = text();
    Entry {
        job_id: id(),
        name: "sign.gcode".into(),
        lines: u32::try_from(text.lines().count()).unwrap(),
        bytes: text.len() as u64,
        sha256: sha256_hex(&text),
        dialect: Dialect::Gcode,
        mode: Some(JobMode::Laser),
        sent_by: "Laptop".into(),
        run_next_by: None,
        map,
        change_plan: None,
        run_offset: Some(mm2(0.0, 0.0)),
        turn: None,
        references: hand,
        interrupted_at: Some(acked),
        interrupt_cause: None,
        stop: Some(StopPoint {
            machine_position: mm3([-100.0, -100.0, -5.0]),
            work_offset: mm3([0.0; 3]),
            run_from: 1,
            exact: true,
            length: None,
        }),
    }
}

fn interrupted(acked: u32, map: Option<JobMap>, hand: [Option<[Millimetres; 2]>; 2]) -> Machine {
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    m.restore(vec![Item {
        entry: entry(acked, map, hand),
        text: Arc::from(text().as_str()),
    }]);
    m.handle(Event::MachinePosition {
        machine: mm3([-100.0, -100.0, -5.0]),
        offset: mm3([0.0; 3]),
    });
    m.handle(Event::Homed);
    m
}

fn shown(m: &Machine) -> ListEntry {
    match m.job_list() {
        Message::JobList { waiting, .. } => waiting.into_iter().next().unwrap(),
        other => panic!("{other:?}"),
    }
}

/// C38: the two mark centres become the entry's reference points (machine XY: the work XY plus the
/// offset the job ran with), without anything set by hand.
#[test]
fn c38_a_stop_after_the_marks_gives_the_entry_both_mark_centres() {
    let m = interrupted(43, Some(map()), [None, None]);
    let entry = shown(&m);
    assert!(
        entry.restart_line.unwrap() > 11,
        "the proposal lies after the marks"
    );
    assert_eq!(
        entry.references,
        [Some(mm2(15.0, 15.0)), Some(mm2(125.0, 25.0))]
    );
    // The offset the job ran with is added.
    let mut shifted = entry_with_offset();
    let list = shown(&shifted);
    assert_eq!(
        list.references,
        [Some(mm2(115.0, 45.0)), Some(mm2(225.0, 55.0))]
    );
    shifted.handle(Event::ControllerConnected);
}

fn entry_with_offset() -> Machine {
    let mut e = entry(43, Some(map()), [None, None]);
    e.run_offset = Some(mm2(100.0, 30.0));
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    m.restore(vec![Item {
        entry: e,
        text: Arc::from(text().as_str()),
    }]);
    m
}

/// C38, C34: a stop whose proposed entry is not after the second mark's last line gives none, the
/// one point of criterion 14 applies.
#[test]
fn c38_a_stop_inside_the_marks_gives_no_points() {
    // Acknowledged at line 14: the ceiling (today's rule) lies before the marks end.
    let m = interrupted(14, Some(map()), [None, None]);
    let entry = shown(&m);
    assert!(
        entry.restart_line.unwrap() <= 11,
        "{:?}",
        entry.restart_line
    );
    assert_eq!(entry.references, [None, None]);
    assert!(
        entry.reference.is_some(),
        "the one point of criterion 14 is offered"
    );
}

/// C38, C27: a pair set by hand replaces the job's own marks for that entry.
#[test]
fn c38_a_pair_set_by_hand_replaces_the_marks() {
    let hand = [Some(mm2(20.0, 20.0)), Some(mm2(120.0, 20.0))];
    let m = interrupted(43, Some(map()), hand);
    assert_eq!(shown(&m).references, hand);
}

/// C38: without a map (a foreign file, an older app) there are no points but those set by hand.
#[test]
fn c38_a_job_without_a_map_has_no_points() {
    let m = interrupted(43, None, [None, None]);
    assert_eq!(shown(&m).references, [None, None]);
}

/// C38: a laser map is taken for a held job; a map naming no marks, or a spindle map for a laser
/// job, is `Malformed`, which an older connector answers for every laser map.
#[test]
fn c38_a_laser_map_is_accepted_and_a_wrong_one_is_malformed() {
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    let waiting = {
        let mut e = entry(1, None, [None, None]);
        e.interrupted_at = None;
        e.stop = None;
        e.run_offset = None;
        e
    };
    m.restore(vec![Item {
        entry: waiting,
        text: Arc::from(text().as_str()),
    }]);
    let none = JobMap {
        operations: Vec::new(),
        references: None,
        marks: None,
    };
    let out = send(
        &mut m,
        Message::SubmitJobMap {
            job_id: id(),
            map: none,
        },
    );
    assert_eq!(error_of(&out).map(|e| e.0), Some(ErrorCode::Malformed));
    let mut late = map();
    late.marks = Some([4, 400]);
    let out = send(
        &mut m,
        Message::SubmitJobMap {
            job_id: id(),
            map: late,
        },
    );
    assert_eq!(error_of(&out).map(|e| e.0), Some(ErrorCode::Malformed));
    let out = send(
        &mut m,
        Message::SubmitJobMap {
            job_id: id(),
            map: map(),
        },
    );
    assert_eq!(error_of(&out), None);
}

/// A held job of plain G-code with no announced mode is a laser job: its map is judged as a laser
/// map, as the same job's map is after a restart (architect review of slice 7, should 5).
#[test]
fn a_held_plain_gcode_job_takes_a_laser_map() {
    let text = text();
    let mut m = Machine::new(Options::default()).speaking(Dialect::Gcode, None);
    m.handle(Event::ControllerConnected);
    let out = send(
        &mut m,
        Message::SubmitJob {
            job_id: id(),
            name: "sign.gcode".into(),
            kind: curvyo_connector_core::JobKind::Job,
            dialect: Dialect::Gcode,
            mode: None,
            bytes: text.len() as u64,
            sha256: sha256_hex(&text),
            step_um: None,
            tools: Vec::new(),
            looped: false,
            replaces: None,
        },
    );
    assert_eq!(error_of(&out), None);
    let out = send(
        &mut m,
        Message::JobChunk {
            job_id: id(),
            index: 0,
            text,
        },
    );
    assert_eq!(error_of(&out), None);
    m.handle(Event::MachinePosition {
        machine: mm3([-100.0, -100.0, -5.0]),
        offset: mm3([0.0; 3]),
    });
    m.handle(Event::Homed);
    let out = send(
        &mut m,
        Message::SubmitJobMap {
            job_id: id(),
            map: map(),
        },
    );
    assert_eq!(error_of(&out), None);
}
