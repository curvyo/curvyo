//! `specs/3q0n` slice 4b against the virtual GRBL with its recording: the test run's pattern as
//! `$J=` lines after `M5`, the cancel on Stop and nothing pending after it (S4b-C3, C13). Time is
//! stepped, never the wall clock. Not covered: S4b-C12 needs the machine simulator, which is not
//! integrated (`docs/technical-debt.md`).
#![allow(clippy::unwrap_used, clippy::float_cmp)]

mod common;

use std::time::Duration;

use common::grbl_bench::Bench;
use common::grbl_sim::SimConfig;
use curvyo_connector_core::{
    Event, Feed, Message, Millimetres, PatternAxes, Peer, State, test_pattern,
};

const CANCEL: u8 = 0x85;
const FEEDS: [Feed; 3] = [Feed(3000.0), Feed(2400.0), Feed(600.0)];

fn config() -> SimConfig {
    SimConfig {
        mpos_reports: true,
        ..SimConfig::default()
    }
}

fn tick(bench: &mut Bench) {
    bench.step();
    bench.apply(Event::Clock(bench.at));
}

fn run(bench: &mut Bench, time: Duration) {
    let end = bench.at + time;
    while bench.at < end {
        tick(bench);
    }
}

fn standing(at: [f64; 3]) -> Bench {
    let mut bench = Bench::new(config());
    bench.sim.set_setting(132, "60.000");
    assert!(bench.run_until(|b| b.state() != State::NoController, 1_000));
    bench.sim.pos = at;
    bench.sim.planned = at;
    // A report at the new place must reach the machine before a path: the jog's end check
    // compares the head's place with where the run began.
    let mut steps = 0;
    let there = |b: &Bench| {
        matches!(b.status(), Message::Status { machine_position: Some(p), .. }
            if p.map(|m| m.0) == at)
    };
    while !there(&bench) && steps < 1_000 {
        tick(&mut bench);
        steps += 1;
    }
    assert!(there(&bench), "the machine has not seen the head at {at:?}");
    bench
}

fn send_path(bench: &mut Bench, legs: Vec<curvyo_connector_core::Leg>) -> Vec<Message> {
    bench.apply(Event::Clock(bench.at));
    let out = bench
        .machine
        .handle(Event::Message(Message::MovePath { legs }, Peer::host()));
    let errors = out
        .messages
        .iter()
        .filter(|m| matches!(m, Message::Error { .. }))
        .cloned()
        .collect();
    for command in out.commands {
        use curvyo_connector_io::controller::Controller;
        let events = bench.ctrl.command(&command, None, bench.at);
        for event in events {
            bench.apply(event);
        }
    }
    errors
}

fn j_lines(bench: &Bench) -> Vec<String> {
    bench
        .sim
        .lines
        .iter()
        .filter(|l| l.starts_with("$J="))
        .cloned()
        .collect()
}

fn pattern(at: [f64; 3]) -> Vec<curvyo_connector_core::Leg> {
    test_pattern(
        at,
        [Millimetres(50.0); 2],
        PatternAxes::Xy,
        None,
        FEEDS,
        None,
    )
}

fn keep_alive_until_idle(bench: &mut Bench) {
    let mut steps = 0;
    while bench.state() == State::Jogging && steps < 6_000 {
        bench.app(Message::JogKeep);
        tick(bench);
        steps += 1;
    }
    assert_eq!(bench.state(), State::Idle);
}

#[test]
fn s4b_c13_nothing_moves_before_the_path_is_sent_and_m5_precedes_every_move() {
    let at = [-100.0, -50.0, 0.0];
    let mut bench = standing(at);
    run(&mut bench, Duration::from_millis(500));
    // Standing at the pane with a read and a level written is not motion: no `$J=` line, no
    // `G0`/`G1`, no cancel byte until the path goes out.
    assert_eq!(j_lines(&bench), Vec::<String>::new());
    assert!(
        bench
            .sim
            .lines
            .iter()
            .all(|l| !l.starts_with("G0") && !l.starts_with("G1"))
    );
    assert!(!bench.sim.log.contains(&CANCEL));
    let mark = bench.sim.lines.len();
    let refused = send_path(&mut bench, pattern(at));
    assert_eq!(refused, []);
    keep_alive_until_idle(&mut bench);
    let sent = &bench.sim.lines[mark..];
    let first_move = sent.iter().position(|l| l.starts_with("$J=")).unwrap();
    let m5 = sent.iter().position(|l| l == "M5").unwrap();
    assert!(m5 < first_move, "M5 first: {sent:?}");
    assert_eq!(
        j_lines(&bench).len(),
        30,
        "the whole pattern ran, the path was not cut short"
    );
    assert_eq!(bench.sim.pos, at);
}

#[test]
fn s4b_c03_the_laser_pattern_goes_out_as_a_golden_set_of_jog_lines_and_ends_at_the_start() {
    let at = [-100.0, -50.0, 0.0];
    let mut bench = standing(at);
    assert_eq!(send_path(&mut bench, pattern(at)), []);
    keep_alive_until_idle(&mut bench);
    let lines = j_lines(&bench).join("\n") + "\n";
    assert_eq!(
        lines,
        include_str!("fixtures/test_run/laser_xy_jog_lines.txt")
    );
    assert_eq!(bench.sim.pos, at, "ends exactly at the start");
    // No spindle or laser word is in any line group of the pattern.
    assert!(
        bench
            .sim
            .lines
            .iter()
            .filter(|l| l.starts_with("$J="))
            .all(|l| !l.contains(" S") && !l.contains("M3") && !l.contains("M4"))
    );
}

#[test]
fn s4b_c13_stop_cancels_the_jog_and_leaves_no_pending_motion() {
    let at = [-100.0, -50.0, 0.0];
    let mut bench = standing(at);
    let mark = bench.sim.log.len();
    assert_eq!(send_path(&mut bench, pattern(at)), []);
    for _ in 0..30 {
        bench.app(Message::JogKeep);
        tick(&mut bench);
    }
    bench.app(Message::Stop);
    let mut steps = 0;
    while bench.state() != State::Idle && steps < 800 {
        tick(&mut bench);
        steps += 1;
    }
    assert_eq!(bench.state(), State::Idle);
    run(&mut bench, Duration::from_millis(500));
    let cancels = bench.sim.log[mark..].contains(&CANCEL);
    // The cancel is repeated until GRBL stands with an empty buffer (ADR 3yy1), never absent.
    assert!(cancels, "a jog cancel went out");
    let stood = bench.sim.pos;
    let sent = j_lines(&bench).len();
    run(&mut bench, Duration::from_millis(800));
    assert_eq!(bench.sim.pos, stood, "nothing is pending");
    assert_eq!(j_lines(&bench).len(), sent, "nothing more is written");
}
