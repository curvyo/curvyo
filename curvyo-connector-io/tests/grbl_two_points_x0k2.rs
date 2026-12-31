//! `specs/x0k2-continue-job` criteria 27, 30, 31 and 32 against the GRBL simulator: two reference
//! points set by hand before a laser job's first Start, the job stopped, the workpiece moved and
//! turned, and the continue with both confirms. The connector sends the job's lines from the
//! entry turned and shifted; every point lies within 0.01 mm of the map; nothing is written to the
//! controller.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::fmt::Write as _;

use common::grbl_bench::Bench;
use common::grbl_sim::SimConfig;
use curvyo_connector_core::{ListEntry, Message, Millimetres, State};
use uuid::Uuid;

/// The two marks the owner made, machine XY: 100 mm apart.
const P1: [f64; 2] = [-150.0, -100.0];
const P2: [f64; 2] = [-50.0, -100.0];

fn config() -> SimConfig {
    SimConfig {
        mpos_reports: true,
        homing_lock: true,
        homing_steps: 20,
        travel: [400.0, 300.0],
        ..SimConfig::default()
    }
}

/// The move of the workpiece: a turn of `degrees` about the machine origin, then `t`.
struct Move {
    cos: f64,
    sin: f64,
    t: [f64; 2],
}

impl Move {
    fn new(degrees: f64, t: [f64; 2]) -> Self {
        let a = degrees * (core::f64::consts::PI / 180.0);
        Self {
            cos: libm::cos(a),
            sin: libm::sin(a),
            t,
        }
    }

    fn at(&self, p: [f64; 2]) -> [f64; 2] {
        [
            self.cos * p[0] - self.sin * p[1] + self.t[0],
            self.sin * p[0] + self.cos * p[1] + self.t[1],
        ]
    }
}

/// Line 4 moves to the first burn's start (-100, -50); lines 5 to 44 burn along the diagonal.
fn vector_text() -> String {
    let mut text = "G21\nG90\nM4 S0\nG0 X-100.000 Y-50.000\n".to_owned();
    for i in 1..=40 {
        let _ = writeln!(text, "G1 X{}.000 Y{}.000 F1000 S500", -100 + i, -50 + i);
    }
    text + "M5\n"
}

/// A raster: rows of `G1 Y.. S0` and `G1 X.. S300`, one axis per line.
fn raster_text() -> String {
    let mut text = "G21\nG90\nM4 S0\nG0 X-100.000 Y-50.000\n".to_owned();
    for row in 0..16 {
        let y = -50.0 + 0.5 * f64::from(row);
        let _ = writeln!(text, "G1 Y{y:.3} F1000 S0");
        let _ = writeln!(
            text,
            "G1 X{} F1000 S300",
            if row % 2 == 0 { -60 } else { -100 }
        );
    }
    text + "M5\n"
}

fn place(bench: &mut Bench, at: [f64; 2]) {
    bench.sim.pos = [at[0], at[1], 0.0];
    bench.sim.planned = bench.sim.pos;
    assert!(bench.run_until(
        |b| matches!(
            b.status(),
            Message::Status { machine_position: Some(p), .. }
                if (p[0].0 - at[0]).abs() < 0.01 && (p[1].0 - at[1]).abs() < 0.01
        ),
        1_000
    ));
}

fn row(bench: &Bench) -> Option<ListEntry> {
    match bench.machine.job_list() {
        Message::JobList { waiting, .. } => waiting.into_iter().find(|e| e.position == 0),
        _ => None,
    }
}

/// A homed connector; the job sent, both marks set by hand, started and stopped at its line `at`.
fn stopped(text: &str, at: u32) -> (Bench, Uuid) {
    let mut bench = Bench::connected(config());
    bench.app(Message::Unlock);
    assert!(bench.run_until(|b| b.state() == State::Idle, 500));
    bench.app(Message::Home);
    assert!(bench.run_until(|b| b.state() == State::Idle, 600));
    bench.run_for(std::time::Duration::from_millis(300));
    let id = bench.send(text);
    for (index, p) in [(1, P1), (2, P2)] {
        place(&mut bench, p);
        bench.app(Message::SetJobReference { job_id: id, index });
    }
    let Message::JobList { current, .. } = bench.machine.job_list() else {
        panic!()
    };
    let points = current.unwrap().references;
    assert_eq!(
        points.map(|p| p.map(|p| [p[0].0, p[1].0])),
        [Some(P1), Some(P2)]
    );
    bench.app(Message::Start { job_id: id });
    assert!(bench.run_until(|b| b.line() >= at, 30_000));
    bench.app(Message::Stop);
    assert!(bench.run_until(
        |b| matches!(b.state(), State::Done { .. } | State::Alarm | State::Idle),
        6_000
    ));
    bench.run_for(std::time::Duration::from_millis(300));
    assert!(row(&bench).is_some(), "the interrupted job is in the list");
    (bench, id)
}

fn confirms(m: &Move) -> Vec<[Millimetres; 2]> {
    [P1, P2]
        .map(|p| m.at(p))
        .map(|q| [Millimetres(q[0]), Millimetres(q[1])])
        .to_vec()
}

/// The numbers after `X` and `Y` of a streamed line, when it has them.
fn xy(line: &str) -> Option<[f64; 2]> {
    let word = |c: char| {
        let at = line.find(c)? + 1;
        let end = line[at..]
            .find(|ch: char| ch.is_ascii_alphabetic())
            .map_or(line.len(), |e| at + e);
        line[at..end].parse::<f64>().ok()
    };
    Some([word('X')?, word('Y')?])
}

#[test]
fn every_turned_point_of_a_vector_remainder_lies_within_a_hundredth_of_the_map_and_no_offset_is_written()
 {
    let (mut bench, id) = stopped(&vector_text(), 30);
    let shown = row(&bench).unwrap();
    assert_eq!(shown.restart_cause, None);
    assert_eq!(
        shown.references.map(|p| p.map(|p| [p[0].0, p[1].0])),
        [Some(P1), Some(P2)]
    );
    let line = shown.restart_line.unwrap();
    // The workpiece turned by 2.5 degrees and moved by (6, -4); the owner jogged onto both marks.
    let moved = Move::new(2.5, [6.0, -4.0]);
    let q = confirms(&moved);
    place(&mut bench, [q[1][0].0, q[1][1].0]);
    let before = (bench.sim.config.wco, bench.sim.systems, bench.sim.g92);
    let mark = bench.sim.lines.len();
    bench.app(Message::ContinueJob {
        job_id: id,
        line,
        workpiece: None,
        references: q,
        tool: None,
    });
    assert_eq!(bench.state(), State::Running);
    assert!(bench.run_until(|b| matches!(b.state(), State::Done { .. }), 12_000));
    assert_eq!(bench.sim.faults, Vec::<String>::new());
    let lines = &bench.sim.lines[mark..];
    // The travel to the entry goes to the turned point of the text before the entry line.
    let k = f64::from(line) - 5.0;
    let entry = moved.at([-100.0 + k, -50.0 + k]);
    let travel = lines
        .iter()
        .find(|l| l.ends_with("F3000S0") && l.starts_with("G1X"))
        .unwrap();
    let at = xy(travel).unwrap();
    assert!(
        (at[0] - entry[0]).abs() < 0.01 && (at[1] - entry[1]).abs() < 0.01,
        "{travel} {entry:?}"
    );
    // Every job line from the entry on: the same count, each point on the map.
    let burned: Vec<&String> = lines.iter().filter(|l| l.ends_with("F1000S500")).collect();
    assert_eq!(burned.len(), 41 - usize::try_from(line - 4).unwrap());
    for (n, text) in (u32::from(line > 4) * (line - 4)..).zip(burned) {
        let want = moved.at([-100.0 + f64::from(n), -50.0 + f64::from(n)]);
        let got = xy(text).unwrap();
        assert!(
            (got[0] - want[0]).abs() < 0.01 && (got[1] - want[1]).abs() < 0.01,
            "{text} {want:?}"
        );
    }
    for word in ["G10", "G92", "G54", "G28.1", "G30.1"] {
        assert!(lines.iter().all(|l| !l.contains(word)), "{word}");
    }
    assert_eq!(
        before,
        (bench.sim.config.wco, bench.sim.systems, bench.sim.g92)
    );
}

#[test]
fn a_raster_remainder_turns_at_any_angle_its_rows_become_two_axis_moves() {
    let (mut bench, id) = stopped(&raster_text(), 20);
    let line = row(&bench).unwrap().restart_line.unwrap();
    // A 20 degree turn: no limit on the angle (permit over refuse), the marks 100 mm apart still.
    let moved = Move::new(20.0, [30.0, 10.0]);
    let q = confirms(&moved);
    place(&mut bench, [q[1][0].0, q[1][1].0]);
    let mark = bench.sim.lines.len();
    bench.app(Message::ContinueJob {
        job_id: id,
        line,
        workpiece: None,
        references: q,
        tool: None,
    });
    assert_eq!(bench.state(), State::Running);
    assert!(bench.run_until(|b| matches!(b.state(), State::Done { .. }), 12_000));
    assert_eq!(bench.sim.faults, Vec::<String>::new());
    // Follow the text's own position through the remainder and compare each row's point.
    let text = raster_text();
    let (mut x, mut y) = (-100.0_f64, -50.0_f64);
    let mut want = Vec::new();
    for (i, l) in text.lines().enumerate() {
        let n = u32::try_from(i + 1).unwrap();
        if let Some(v) = l.strip_prefix("G1 Y").and_then(|r| r.split(' ').next()) {
            y = v.parse().unwrap();
        }
        if let Some(v) = l.strip_prefix("G1 X").and_then(|r| r.split(' ').next()) {
            x = v.parse().unwrap();
        }
        if n >= line && l.starts_with("G1") {
            want.push(moved.at([x, y]));
        }
    }
    let got: Vec<[f64; 2]> = bench.sim.lines[mark..]
        .iter()
        .filter(|l| (l.ends_with("F1000S0") || l.ends_with("F1000S300")) && l.starts_with("G1X"))
        .map(|l| xy(l).unwrap())
        .collect();
    assert_eq!(got.len(), want.len());
    for (g, w) in got.iter().zip(&want) {
        assert!(
            (g[0] - w[0]).abs() < 0.01 && (g[1] - w[1]).abs() < 0.01,
            "{g:?} {w:?}"
        );
    }
}

#[test]
fn a_turned_job_that_leaves_the_travel_is_refused_before_a_byte_is_written() {
    let (mut bench, id) = stopped(&vector_text(), 30);
    let line = row(&bench).unwrap().restart_line.unwrap();
    // Moved 150 mm to the right: the text, at X -100 to -60, would be at X +50 and more.
    let moved = Move::new(1.0, [150.0, 0.0]);
    let q = confirms(&moved);
    place(&mut bench, [q[1][0].0, q[1][1].0]);
    let (mark, state) = (bench.sim.lines.len(), bench.state());
    bench.app(Message::ContinueJob {
        job_id: id,
        line,
        workpiece: None,
        references: q,
        tool: None,
    });
    assert_eq!(bench.state(), state, "the refusal changes nothing");
    assert_eq!(bench.sim.lines.len(), mark, "nothing was sent");
    assert!(row(&bench).is_some(), "the entry stays in the list");
}
