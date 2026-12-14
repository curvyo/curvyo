//! `specs/3q0n` slice 4 against the virtual GRBL with its recording: the bytes of a typed jog
//! (`$J=` lines, `0x85`), the zero bytes of a refused one, the clamp and its backstop, and the
//! ends of a hold (S4-C4 to S4-C9, S4-C11). Time is stepped, never the wall clock.
#![allow(clippy::unwrap_used, clippy::float_cmp)]

mod common;

use std::time::Duration;

use common::grbl_bench::Bench;
use common::grbl_sim::SimConfig;
use curvyo_connector_core::{
    ErrorCode, Event, Feed, JogAxis, JogDirection, Message, Millimetres, Peer, State,
};
use curvyo_connector_io::controller::Controller;

const JOB: &str = "G21\nG90\nG0 X0 Y0\nM4 S0\nG1 X-5 Y-5 F1000 S500\nM5\n";
const CANCEL: u8 = 0x85;

fn config() -> SimConfig {
    SimConfig {
        mpos_reports: true,
        ..SimConfig::default()
    }
}

fn homed_config() -> SimConfig {
    SimConfig {
        homing_lock: true,
        homing_steps: 20,
        ..config()
    }
}

fn by(axis: JogAxis, direction: JogDirection, distance: f64, feed: f64, hold: bool) -> Message {
    Message::JogBy {
        axis,
        direction,
        distance: Millimetres(distance),
        feed: Feed(feed),
        hold,
    }
}

fn x_by(distance: f64, feed: f64) -> Message {
    by(JogAxis::X, JogDirection::Plus, distance, feed, false)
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

fn until(bench: &mut Bench, done: impl Fn(&Bench) -> bool, max: usize) -> bool {
    for _ in 0..max {
        if done(bench) {
            return true;
        }
        tick(bench);
    }
    done(bench)
}

/// What the connector answered to `message` from an owner, apart from commands run.
fn say(bench: &mut Bench, message: Message) -> Vec<Message> {
    bench.apply(Event::Clock(bench.at));
    let out = bench.machine.handle(Event::Message(message, Peer::host()));
    let errors = out
        .messages
        .iter()
        .filter(|m| matches!(m, Message::Error { .. }))
        .cloned()
        .collect();
    for command in out.commands {
        let events = bench
            .ctrl
            .command(&command, bench.machine.held_job(), bench.at);
        for event in events {
            bench.apply(event);
        }
    }
    errors
}

fn jog_lines(bench: &Bench, from: usize) -> Vec<String> {
    bench.sim.lines[from..]
        .iter()
        .filter(|l| l.starts_with("$J="))
        .cloned()
        .collect()
}

fn cancels(bench: &Bench, from: usize) -> usize {
    let mut count = 0;
    for byte in &bench.sim.log[from..] {
        if *byte == CANCEL {
            count += 1;
        }
    }
    count
}

#[test]
fn s4_c05_a_typed_jog_writes_its_own_distance_and_feed_after_the_laser_off_words() {
    let mut bench = Bench::connected(config());
    let mark = bench.sim.lines.len();
    bench.app(by(JogAxis::Y, JogDirection::Minus, 2.5, 600.0, false));
    assert_eq!(bench.state(), State::Jogging);
    assert!(until(&mut bench, |b| b.state() == State::Idle, 400));
    assert_eq!(
        bench.sim.lines[mark..],
        ["M5", "M9", "$J=G91 G21 Y-2.500 F600"],
        "S4-C9: the laser is off before the first move"
    );
    assert_eq!(bench.sim.faults, Vec::<String>::new());
    assert_eq!(bench.detail(), None);
}

#[test]
fn s4_c05_the_connector_caps_a_typed_feed_at_the_controllers_rate_and_a_typed_step_at_the_travel() {
    let mut bench = Bench::new(config());
    bench.sim.set_setting(110, "600.000");
    bench.sim.set_setting(130, "30.000");
    assert!(bench.run_until(|b| b.state() != State::NoController, 1_000));
    bench.app(x_by(500.0, 9_000.0));
    assert!(until(&mut bench, |b| b.state() == State::Idle, 2_000));
    assert_eq!(
        jog_lines(&bench, 0),
        ["$J=G91 G21 X30.000 F600"],
        "$110 caps the feed, $130 the size of an unhomed move"
    );
}

#[test]
fn s4_c04_a_running_job_refuses_a_typed_jog_and_not_one_byte_reaches_the_controller() {
    let mut bench = Bench::connected(config());
    bench.start(&JOB.repeat(40));
    run(&mut bench, Duration::from_millis(200));
    assert_eq!(bench.state(), State::Running);
    for hold in [false, true] {
        let mark = bench.sim.log.len();
        let refused = say(
            &mut bench,
            by(JogAxis::X, JogDirection::Plus, 1.0, 1_000.0, hold),
        );
        assert!(
            matches!(
                refused.as_slice(),
                [Message::Error { code: ErrorCode::WrongState, message }] if message == "A job is running."
            ),
            "{refused:?}"
        );
        // The job's own lines may still stream; no jog byte follows the refusal.
        assert!(
            jog_lines(&bench, 0).is_empty(),
            "{:?}",
            jog_lines(&bench, 0)
        );
        assert_eq!(cancels(&bench, mark), 0);
    }
    assert_eq!(bench.state(), State::Running);
}

#[test]
fn s4_c04_a_locked_controller_gets_no_byte_for_a_typed_jog() {
    let mut locked = Bench::connected(homed_config());
    assert_eq!(locked.state(), State::Alarm);
    let mark = locked.sim.log.len();
    let refused = say(&mut locked, x_by(1.0, 1_000.0));
    assert!(matches!(
        refused.as_slice(),
        [Message::Error { code: ErrorCode::WrongState, message }] if message == "Alarm."
    ));
    assert_eq!(locked.sim.log.len(), mark, "zero bytes");
}

#[test]
fn s4_c06_homed_a_z_jog_is_clamped_to_the_z_travel_and_no_target_leaves_it() {
    let mut config = homed_config();
    config.soft_limits = true;
    let mut bench = Bench::new(config);
    bench.sim.set_setting(132, "20.000");
    assert!(bench.run_until(|b| b.state() != State::NoController, 1_000));
    bench.app(Message::Home);
    assert!(bench.run_until(|b| b.state() == State::Idle, 500));
    bench.run_for(Duration::from_millis(300));
    let mark = bench.sim.lines.len();
    // Up from the top writes nothing.
    bench.app(by(JogAxis::Z, JogDirection::Plus, 5.0, 500.0, false));
    assert_eq!(bench.state(), State::Idle);
    assert_eq!(jog_lines(&bench, mark), Vec::<String>::new());
    // 15 mm down, then a 15 mm step is cut to the 5 mm that are left.
    for expected in ["Z-15.000", "Z-5.000"] {
        bench.app(by(JogAxis::Z, JogDirection::Minus, 15.0, 500.0, false));
        assert!(until(&mut bench, |b| b.state() == State::Idle, 2_000));
        bench.run_for(Duration::from_millis(300));
        let last = jog_lines(&bench, mark).pop().unwrap();
        assert!(last.contains(expected), "{last}");
    }
    assert!(
        (bench.sim.pos[2] + 20.0).abs() < 0.01,
        "{:?}",
        bench.sim.pos
    );
    assert_eq!(bench.detail(), None, "error:15 stayed unused");
}

#[test]
fn s4_c06_error_15_is_the_backstop_the_status_says_it_and_no_further_byte_follows() {
    let mut config = config();
    config.travel = [30.0, 20.0];
    config.soft_limits = true;
    let mut bench = Bench::connected(config);
    let mark = bench.sim.log.len();
    bench.app(x_by(10.0, 3_000.0));
    assert!(until(&mut bench, |b| b.state() == State::Idle, 600));
    // The head was not homed, so the connector wrote the move; GRBL refused it.
    assert_eq!(jog_lines(&bench, 0), ["$J=G91 G21 X10.000 F3000"]);
    assert_eq!(
        bench.detail().as_deref(),
        Some("Jog beyond the travel (error 15)")
    );
    let after = bench.sim.log.len();
    run(&mut bench, Duration::from_millis(500));
    assert!(
        bench.sim.log[after..].iter().all(|b| *b == b'?'),
        "only status requests follow: {:?}",
        &bench.sim.log[after..]
    );
    assert!(cancels(&bench, mark) <= 1);
    assert_eq!(bench.state(), State::Idle);
}

#[test]
fn s4_c07_a_held_typed_jog_ends_with_exactly_one_cancel_on_release() {
    let mut bench = Bench::connected(config());
    say(
        &mut bench,
        by(JogAxis::X, JogDirection::Minus, 10.0, 3_000.0, true),
    );
    assert_eq!(bench.state(), State::Jogging);
    for _ in 0..5 {
        run(&mut bench, Duration::from_millis(100));
        say(&mut bench, Message::JogKeep);
    }
    assert!(
        jog_lines(&bench, 0).iter().all(|l| l.ends_with("F3000")),
        "the typed feed is the hold's feed: {:?}",
        jog_lines(&bench, 0)
    );
    let mark = bench.sim.log.len();
    say(&mut bench, Message::JogStop);
    assert!(until(&mut bench, |b| b.state() == State::Idle, 200));
    assert_eq!(cancels(&bench, mark), 1);
    assert!(!bench.sim.log[mark..].contains(&b'!'), "no feed hold");
    let there = bench.sim.rx_pos_for_tests();
    run(&mut bench, Duration::from_secs(1));
    assert_eq!(bench.sim.rx_pos_for_tests(), there, "the head stands");
}

#[test]
fn s4_c07_without_keep_alives_the_connector_cancels_a_held_typed_jog_within_350_ms() {
    let mut bench = Bench::connected(config());
    say(
        &mut bench,
        by(JogAxis::Y, JogDirection::Minus, 10.0, 3_000.0, true),
    );
    let started = bench.at;
    assert!(until(&mut bench, |b| b.sim.log.contains(&CANCEL), 100));
    let waited = bench.at.saturating_sub(started);
    assert!(waited >= Duration::from_millis(300), "{waited:?}");
    assert!(waited <= Duration::from_millis(350), "{waited:?}");
    assert!(until(&mut bench, |b| b.state() == State::Idle, 100));
}

#[test]
fn s4_c07_the_clock_alone_ends_a_typed_hold_after_its_last_keep_alive() {
    let mut bench = Bench::connected(config());
    say(
        &mut bench,
        by(JogAxis::X, JogDirection::Minus, 10.0, 3_000.0, true),
    );
    run(&mut bench, Duration::from_millis(100));
    let mark = bench.sim.log.len();
    // The app's connection is gone: no keep-alive, no release; the clock alone ends it.
    run(&mut bench, Duration::from_millis(400));
    assert!(until(&mut bench, |b| b.state() == State::Idle, 100));
    assert_eq!(cancels(&bench, mark), 1);
}

#[test]
fn s4_c08_stop_ends_a_held_typed_jog_with_the_cancel_and_nothing_stays_queued() {
    let mut bench = Bench::connected(config());
    say(
        &mut bench,
        by(JogAxis::X, JogDirection::Minus, 10.0, 3_000.0, true),
    );
    run(&mut bench, Duration::from_millis(100));
    let mark = bench.sim.log.len();
    bench.app(Message::Stop);
    assert!(until(&mut bench, |b| b.state() == State::Idle, 300));
    assert!(cancels(&bench, mark) >= 1);
    assert!(!bench.sim.log[mark..].contains(&0x18), "a cancel, no reset");
    let there = bench.sim.rx_pos_for_tests();
    let lines = jog_lines(&bench, 0).len();
    run(&mut bench, Duration::from_secs(1));
    assert_eq!(bench.sim.rx_pos_for_tests(), there);
    assert_eq!(
        jog_lines(&bench, 0).len(),
        lines,
        "no line follows the stop"
    );
}

#[test]
fn s4_c09_a_z_jog_of_a_laser_is_sent_with_the_laser_off_first() {
    let mut bench = Bench::connected(config());
    let mark = bench.sim.lines.len();
    bench.app(by(JogAxis::Z, JogDirection::Minus, 1.0, 300.0, false));
    assert!(until(&mut bench, |b| b.state() == State::Idle, 400));
    assert_eq!(
        bench.sim.lines[mark..],
        ["M5", "M9", "$J=G91 G21 Z-1.000 F300"]
    );
    assert!(!bench.sim.laser_lit());
}

#[test]
fn s4_c11_reading_the_status_sends_no_motion_and_no_write() {
    let mut bench = Bench::connected(config());
    let (mark, lines) = (bench.sim.log.len(), bench.sim.lines.len());
    for _ in 0..5 {
        bench.app(Message::GetStatus);
        run(&mut bench, Duration::from_millis(200));
    }
    assert!(
        bench.sim.log[mark..].iter().all(|b| *b == b'?'),
        "only status requests"
    );
    assert_eq!(bench.sim.lines.len(), lines, "no line was written");
}
