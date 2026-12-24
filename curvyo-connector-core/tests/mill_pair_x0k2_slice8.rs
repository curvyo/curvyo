//! Continue job, slice 8 (`specs/x0k2-continue-job` criterion 40, adrs X12, X16): a mill entry with
//! two reference points takes a change of the offset's Z only with both confirms, and a second stop
//! applies the stored turn again without any.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::unnecessary_wraps)]

mod common;

use std::fmt::Write as _;
use std::sync::Arc;

use common::sha256_hex;
use curvyo_connector_core::{
    Dialect, Entry, ErrorCode, Event, Item, JobMode, Machine, Message, Millimetres, Options,
    Output, Peer, Rigid, Role, StopPoint,
};
use uuid::Uuid;

const P1: [f64; 2] = [-100.0, -100.0];
const P2: [f64; 2] = [-40.0, -100.0];

fn id() -> Uuid {
    Uuid::from_u128(81)
}

fn mm2(p: [f64; 2]) -> [Millimetres; 2] {
    p.map(Millimetres)
}

fn mm3(v: [f64; 3]) -> Option<[Millimetres; 3]> {
    Some(v.map(Millimetres))
}

fn mill_text() -> String {
    let mut text = String::from("G21\nG90\nG17\nM3 S9000\nG4 P2\nG0 Z5\nG0 X10 Y10\nG1 Z-1 F300\n");
    for i in 1..=40 {
        let _ = writeln!(text, "G1 X{} Y10 F800", 10 + i);
    }
    text.push_str("M5\n");
    text
}

fn machine(turn: Option<Rigid>, offset: [f64; 3]) -> Machine {
    let text = mill_text();
    let entry = Entry {
        job_id: id(),
        name: "part.nc".into(),
        lines: u32::try_from(text.lines().count()).unwrap(),
        bytes: text.len() as u64,
        sha256: sha256_hex(&text),
        dialect: Dialect::Gcode,
        mode: Some(JobMode::Spindle),
        sent_by: "Laptop".into(),
        run_next_by: None,
        map: None,
        change_plan: None,
        run_offset: Some(mm2([0.0, 0.0])),
        turn,
        references: [Some(mm2(P1)), Some(mm2(P2))],
        interrupted_at: Some(43),
        interrupt_cause: None,
        stop: Some(StopPoint {
            machine_position: mm3([-100.0, -100.0, -5.0]),
            work_offset: mm3([0.0; 3]),
            run_from: 1,
            exact: true,
            length: None,
        }),
    };
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    m.restore(vec![Item {
        entry,
        text: Arc::from(text.as_str()),
    }]);
    m.handle(Event::MachinePosition {
        machine: mm3([P2[0], P2[1], -5.0]),
        offset: mm3(offset),
    });
    m.handle(Event::Homed);
    m
}

fn line(m: &Machine) -> u32 {
    match m.job_list() {
        Message::JobList { waiting, .. } => waiting[0].restart_line.unwrap(),
        other => panic!("{other:?}"),
    }
}

fn press(m: &mut Machine, references: &[[f64; 2]]) -> Output {
    let line = line(m);
    m.handle(Event::Message(
        Message::ContinueJob {
            job_id: id(),
            line,
            workpiece: None,
            references: references.iter().map(|r| mm2(*r)).collect(),
            tool: None,
        },
        Peer::new("Laptop", Role::Owner),
    ))
}

fn error_of(out: &Output) -> Option<(ErrorCode, String)> {
    out.messages.iter().find_map(|m| match m {
        Message::Error { code, message } => Some((*code, message.clone())),
        _ => None,
    })
}

#[test]
fn a_z_only_change_is_refused_without_confirms_and_taken_with_both() {
    let mut m = machine(None, [0.0, 0.0, 0.4]);
    let (_, why) = error_of(&press(&mut m, &[])).expect("refused");
    assert_eq!(why, "Work offset changed");
    let mut m = machine(None, [0.0, 0.0, 0.4]);
    assert_eq!(error_of(&press(&mut m, &[P1, P2])), None);
}

#[test]
fn a_second_stop_applies_the_stored_turn_again_without_confirms() {
    let q = [P1, P2].map(|p| [-p[1] - 150.0, p[0] + 20.0].map(Millimetres));
    let stored = Rigid::from_points([P1, P2].map(mm2), q).unwrap();
    let mut m = machine(Some(stored), [0.0; 3]);
    assert_eq!(error_of(&press(&mut m, &[])), None);
    let held = m.held_job().unwrap().text.to_string();
    assert_ne!(
        held,
        mill_text(),
        "the remainder is turned, not sent as it was"
    );
}

#[test]
fn workpiece_is_set_up_on_a_turned_entry_is_refused_and_the_turn_stays() {
    // A set-up zero shifts and turns nothing: on an entry that holds a turn every line but one point
    // would lie off by the angle, so only in place and two confirms are right (architect must 1).
    let q = [P1, P2].map(|p| [-p[1] - 150.0, p[0] + 20.0].map(Millimetres));
    let stored = Rigid::from_points([P1, P2].map(mm2), q).unwrap();
    let mut m = machine(Some(stored), [3.0, 0.0, 0.0]);
    let line = line(&m);
    let out = m.handle(Event::Message(
        Message::ContinueJob {
            job_id: id(),
            line,
            workpiece: Some([3.0, 0.0, 0.0].map(Millimetres)),
            references: Vec::new(),
            tool: None,
        },
        Peer::new("Laptop", Role::Owner),
    ));
    assert_eq!(
        error_of(&out).map(|e| e.1),
        Some("The job is turned: confirm both reference points".into())
    );
    assert_eq!(
        m.stored().waiting.first().and_then(|e| e.turn),
        Some(stored)
    );
}
