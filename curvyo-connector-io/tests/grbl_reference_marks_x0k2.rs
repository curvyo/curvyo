//! `specs/x0k2-continue-job` criteria 36 and 38 against the GRBL simulator: a laser job that
//! burns its own two reference crosses first, with the job map sent beside it. After a stop past
//! the marks the entry has both mark centres as its reference points without anything set by
//! hand; the workpiece turned and moved, the owner confirms both, and every continued point lies
//! within 0.01 mm of the map. A stop inside the marks gives no points and the one-point path
//! applies.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::fmt::Write as _;

use common::grbl_bench::Bench;
use common::grbl_sim::SimConfig;
use curvyo_connector_core::{JobMap, ListEntry, Message, Millimetres, State};
use uuid::Uuid;

/// The centres of the two crosses, machine XY (the work offset is zero): 100 mm apart.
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

/// The preamble, the two crosses on lines 4 to 11, then the travel to the first burn on line 12 and
/// 40 burning moves on lines 13 to 52.
fn text() -> String {
    let mut text = "G21\nG90\nM4 S0\n".to_owned();
    for c in [P1, P2] {
        let _ = writeln!(text, "G0 X{:.3} Y{:.3}", c[0] - 3.0, c[1]);
        let _ = writeln!(text, "G1 X{:.3} Y{:.3} F1000 S500", c[0] + 3.0, c[1]);
        let _ = writeln!(text, "G0 X{:.3} Y{:.3}", c[0], c[1] - 3.0);
        let _ = writeln!(text, "G1 X{:.3} Y{:.3}", c[0], c[1] + 3.0);
    }
    text.push_str("G0 X-100.000 Y-50.000\n");
    for i in 1..=40 {
        let _ = writeln!(text, "G1 X{}.000 Y{}.000 F1000 S500", -100 + i, -50 + i);
    }
    text + "M5\n"
}

fn map() -> JobMap {
    JobMap {
        operations: Vec::new(),
        references: Some([P1, P2].map(|p| p.map(Millimetres))),
        marks: Some([4, 11]),
    }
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

/// A homed connector; the job sent with its map, started and stopped at its line `at`.
fn stopped(at: u32) -> (Bench, Uuid) {
    let mut bench = Bench::connected(config());
    bench.app(Message::Unlock);
    assert!(bench.run_until(|b| b.state() == State::Idle, 500));
    bench.app(Message::Home);
    assert!(bench.run_until(|b| b.state() == State::Idle, 600));
    bench.run_for(std::time::Duration::from_millis(300));
    let id = bench.send(&text());
    bench.app(Message::SubmitJobMap {
        job_id: id,
        map: map(),
    });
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

#[test]
fn c38_a_stop_after_the_marks_gives_both_points_and_every_continued_point_is_on_the_map() {
    let (mut bench, id) = stopped(45);
    let shown = row(&bench).unwrap();
    assert_eq!(shown.restart_cause, None);
    assert_eq!(
        shown.references.map(|p| p.map(|p| [p[0].0, p[1].0])),
        [Some(P1), Some(P2)],
        "the mark centres are the entry's points without a press"
    );
    let line = shown.restart_line.unwrap();
    assert!(line > 11, "{line}");
    let moved = Move::new(2.5, [6.0, -4.0]);
    let q = [P1, P2]
        .map(|p| moved.at(p))
        .map(|q| [Millimetres(q[0]), Millimetres(q[1])]);
    place(&mut bench, [q[1][0].0, q[1][1].0]);
    let before = (bench.sim.config.wco, bench.sim.systems, bench.sim.g92);
    let mark = bench.sim.lines.len();
    bench.app(Message::ContinueJob {
        job_id: id,
        line,
        workpiece: None,
        references: q.to_vec(),
        tool: None,
    });
    assert_eq!(bench.state(), State::Running);
    assert!(bench.run_until(|b| matches!(b.state(), State::Done { .. }), 12_000));
    assert_eq!(bench.sim.faults, Vec::<String>::new());
    let burned: Vec<&String> = bench.sim.lines[mark..]
        .iter()
        .filter(|l| l.ends_with("F1000S500") && l.starts_with("G1X"))
        .collect();
    assert_eq!(burned.len(), 53 - usize::try_from(line).unwrap());
    for (n, text) in (line - 12..).zip(burned) {
        let want = moved.at([-100.0 + f64::from(n), -50.0 + f64::from(n)]);
        let got = xy(text).unwrap();
        assert!(
            (got[0] - want[0]).abs() < 0.01 && (got[1] - want[1]).abs() < 0.01,
            "{text} {want:?}"
        );
    }
    assert_eq!(
        before,
        (bench.sim.config.wco, bench.sim.systems, bench.sim.g92),
        "nothing is written to the controller"
    );
}

#[test]
fn c38_a_stop_inside_the_marks_gives_no_points_and_one_confirm_shifts_the_rest() {
    let (mut bench, id) = stopped(22);
    let shown = row(&bench).unwrap();
    assert_eq!(shown.references, [None, None]);
    let line = shown.restart_line.unwrap();
    assert!(line <= 11, "{line}");
    assert_eq!(shown.restart_cause, None, "{shown:?}");
    let point = shown.reference.unwrap();
    // The first burning move of the text starts on the first cross.
    assert!((point[0].0 - (P1[0] - 3.0)).abs() < 0.01 && (point[1].0 - P1[1]).abs() < 0.01);
    let shift = [5.0, 3.0];
    let at = [point[0].0 + shift[0], point[1].0 + shift[1]];
    place(&mut bench, at);
    let mark = bench.sim.lines.len();
    bench.app(Message::ContinueJob {
        job_id: id,
        line,
        workpiece: None,
        references: vec![[Millimetres(at[0]), Millimetres(at[1])]],
        tool: None,
    });
    assert_eq!(bench.state(), State::Running);
    assert!(bench.run_until(|b| matches!(b.state(), State::Done { .. }), 12_000));
    assert_eq!(bench.sim.faults, Vec::<String>::new());
    // Every burning line of the rest of the text, in order, lies shifted by the one confirm.
    let text = text();
    let want: Vec<[f64; 2]> = text
        .lines()
        .skip(usize::try_from(line - 1).unwrap())
        .filter(|l| l.starts_with("G1 "))
        .map(|l| {
            let p = xy(&l.replace(' ', "")).unwrap();
            [p[0] + shift[0], p[1] + shift[1]]
        })
        .collect();
    let got: Vec<[f64; 2]> = bench.sim.lines[mark..]
        .iter()
        .filter(|l| l.starts_with("G1X") && !l.ends_with("F3000S0"))
        .map(|l| xy(l).unwrap())
        .collect();
    assert_eq!(got.len(), want.len(), "{got:?}");
    for (g, w) in got.iter().zip(&want) {
        assert!(
            (g[0] - w[0]).abs() < 0.01 && (g[1] - w[1]).abs() < 0.01,
            "{g:?} {w:?}"
        );
    }
}
