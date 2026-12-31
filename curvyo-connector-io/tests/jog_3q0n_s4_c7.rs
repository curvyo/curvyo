//! `specs/3q0n` slice 4, criterion S4-C7 against the virtual GRBL and the hub: a jog the
//! controller leaves by itself (a feed hold from elsewhere, a literal `Hold` report, a door) ends
//! with the cancel and no `$J=` line after it, for a hold and for a closed step; and a hold
//! belongs to the connection that started it. Time is stepped, never the wall clock.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::float_cmp)]

mod common;

use std::time::{Duration, Instant};

use common::grbl_bench::Bench;
use common::grbl_sim::SimConfig;
use curvyo_connector_core::{
    ErrorCode, Event, Feed, JogAxis, JogDirection, JogStep, Message, Millimetres, Peer, Pulse,
    PulseLength, PulsePower, State,
};
use curvyo_connector_io::hub::{ControllerChoice, FakeSettings, Hub, HubSettings};
use curvyo_connector_io::spki::SpkiHash;

const CANCEL: u8 = 0x85;

fn config() -> SimConfig {
    SimConfig {
        mpos_reports: true,
        ..SimConfig::default()
    }
}

fn hold_x() -> Message {
    Message::JogBy {
        axis: JogAxis::X,
        direction: JogDirection::Minus,
        distance: Millimetres(10.0),
        feed: Feed(3_000.0),
        hold: true,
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

fn until(bench: &mut Bench, done: impl Fn(&Bench) -> bool, max: usize) -> bool {
    for _ in 0..max {
        if done(bench) {
            return true;
        }
        tick(bench);
    }
    done(bench)
}

/// A hold kept alive for 300 ms.
fn holding() -> Bench {
    let mut bench = Bench::connected(config());
    bench.app(hold_x());
    for _ in 0..3 {
        run(&mut bench, Duration::from_millis(100));
        bench.app(Message::JogKeep);
    }
    assert_eq!(bench.state(), State::Jogging);
    bench
}

/// Keep-alives go on for 2 s: the jog has ended, a cancel went out after `mark` and no jog
/// line was written after that cancel; the head stands.
fn assert_ended_with_the_cancel(bench: &mut Bench, mark: usize) {
    for _ in 0..20 {
        run(bench, Duration::from_millis(100));
        bench.app(Message::JogKeep);
    }
    assert_ne!(bench.state(), State::Jogging);
    let bytes = &bench.sim.log[mark..];
    let first = bytes.iter().position(|b| *b == CANCEL).expect("no cancel");
    let after = String::from_utf8_lossy(&bytes[first..]);
    assert!(
        !after.contains("$J="),
        "a jog line follows the cancel: {after:?}"
    );
    let there = bench.sim.rx_pos_for_tests();
    run(bench, Duration::from_secs(1));
    assert_eq!(bench.sim.rx_pos_for_tests(), there, "the head stands");
    assert!(!bench.sim.log[mark..].contains(&0x18), "no reset");
}

fn detail(bench: &Bench) -> String {
    bench.detail().unwrap_or_default()
}

#[test]
fn s4_c7_a_literal_hold_report_during_a_hold_ends_it_with_the_cancel_and_its_words() {
    let mut bench = holding();
    let mark = bench.sim.log.len();
    bench.sim.forced_state = Some("Hold:0");
    assert!(until(&mut bench, |b| b.state() != State::Jogging, 30));
    assert!(detail(&bench).contains("Hold"), "{}", detail(&bench));
    assert_ended_with_the_cancel(&mut bench, mark);
}

#[test]
fn s4_c7_a_door_during_a_hold_ends_it_with_the_cancel_and_its_words() {
    let mut bench = holding();
    let mark = bench.sim.log.len();
    bench.sim.door = true;
    assert!(until(&mut bench, |b| b.state() != State::Jogging, 30));
    assert!(detail(&bench).contains("Door"), "{}", detail(&bench));
    assert_ended_with_the_cancel(&mut bench, mark);
}

#[test]
fn s4_c7_a_feed_hold_from_elsewhere_ends_a_hold_and_names_it() {
    let mut bench = holding();
    let mark = bench.sim.log.len();
    bench.sim.receive(b"!");
    assert!(until(&mut bench, |b| b.state() != State::Jogging, 50));
    assert!(detail(&bench).contains("feed hold"), "{}", detail(&bench));
    assert_ended_with_the_cancel(&mut bench, mark);
}

#[test]
fn s4_c7_a_feed_hold_from_elsewhere_ends_a_closed_step_and_its_queued_press() {
    let mut bench = Bench::connected(config());
    let step = Message::Jog {
        axis: JogAxis::X,
        direction: JogDirection::Minus,
        step: JogStep::Fifty,
        hold: false,
    };
    bench.app(step.clone());
    run(&mut bench, Duration::from_millis(150));
    bench.app(step);
    run(&mut bench, Duration::from_millis(150));
    let mark = bench.sim.log.len();
    bench.sim.receive(b"!");
    assert!(until(&mut bench, |b| b.state() != State::Jogging, 50));
    assert!(detail(&bench).contains("feed hold"), "{}", detail(&bench));
    assert!(bench.sim.log[mark..].contains(&CANCEL));
    let there = bench.sim.rx_pos_for_tests();
    run(&mut bench, Duration::from_secs(2));
    assert_eq!(
        bench.sim.rx_pos_for_tests(),
        there,
        "the queued step did not run"
    );
}

#[test]
fn s4_c7_a_door_while_a_released_hold_is_cancelling_ends_it_without_the_stop_of_g12() {
    let mut bench = holding();
    // A controller that does not stop its jog on the cancel: the release alone would end in the
    // stop of G12 after 2 s; a door meanwhile ends the jog at once instead.
    bench.sim.no_jog_cancel = true;
    let mark = bench.sim.log.len();
    bench.app(Message::JogStop);
    run(&mut bench, Duration::from_millis(100));
    assert_eq!(bench.state(), State::Jogging);
    bench.sim.door = true;
    assert!(until(&mut bench, |b| b.state() != State::Jogging, 30));
    assert!(detail(&bench).contains("Door"), "{}", detail(&bench));
    run(&mut bench, Duration::from_secs(3));
    assert!(!bench.sim.log[mark..].contains(&0x18), "no reset");
    assert!(!bench.sim.log[mark..].contains(&b'!'), "no feed hold");
}

#[test]
fn s4_c7_a_feed_hold_during_a_go_to_point_fires_no_pulse_where_the_head_stopped() {
    let mut bench = Bench::new(SimConfig {
        homing_lock: true,
        homing_steps: 20,
        ..config()
    });
    assert!(bench.run_until(|b| b.state() != State::NoController, 1_000));
    bench.app(Message::Home);
    assert!(bench.run_until(|b| b.state() == State::Idle, 500));
    run(&mut bench, Duration::from_millis(300));
    let mark = bench.sim.lines.len();
    bench.app(Message::GoToPoint {
        x: Millimetres(-300.0),
        y: Millimetres(-200.0),
        pulse: Some(Pulse {
            power_permille: PulsePower::new(10).unwrap(),
            length_ms: PulseLength::new(300).unwrap(),
        }),
    });
    run(&mut bench, Duration::from_millis(300));
    assert_eq!(bench.state(), State::Focusing);
    bench.sim.receive(b"!");
    assert!(until(&mut bench, |b| b.state() == State::Idle, 300));
    run(&mut bench, Duration::from_secs(1));
    assert!(detail(&bench).contains("no pulse"), "{}", detail(&bench));
    assert!(bench.sim.lines[mark..].iter().all(|l| !l.contains("M3")));
    assert_eq!(bench.sim.lit_steps, 0);
}

// ---------------------------------------------------------------------------------------------
// The hub: a hold belongs to its connection, even under the same client name.

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn hub(dir: &tempfile::TempDir, started: Instant) -> Hub {
    let (hub, _notices) = Hub::new(
        HubSettings {
            state_dir: dir.path().to_owned(),
            controller: ControllerChoice::Fake(FakeSettings {
                lines_per_second: 20,
                alarm_at_line: None,
                spindle: false,
            }),
            require_local_start: false,
            connector_name: "Test".into(),
            spki: SpkiHash::of_spki_der(b"test"),
        },
        started,
    );
    hub
}

fn refused(answers: &[Message]) -> bool {
    answers.iter().any(|m| {
        matches!(
            m,
            Message::Error {
                code: ErrorCode::WrongState,
                ..
            }
        )
    })
}

#[test]
fn s4_c7_another_connections_keep_alives_do_not_keep_a_hold_alive() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let hub = hub(&dir, t0);
    let me = Peer::host();
    hub.jog_on(1, hold_x(), &me, t0);
    assert_eq!(hub.state(), State::Jogging);
    assert!(hub.holds_jog(1) && !hub.holds_jog(2));
    // The same client on a second connection: its held press, keep-alives and release are
    // refused and change nothing.
    assert!(refused(&hub.jog_on(2, hold_x(), &me, t0 + ms(10))));
    for n in 1..=4 {
        let now = t0 + ms(n * 60);
        hub.tick(now);
        assert!(refused(&hub.jog_on(2, Message::JogKeep, &me, now)));
    }
    assert!(refused(&hub.jog_on(2, Message::JogStop, &me, t0 + ms(290))));
    // The holder was silent for 300 ms: the dead man ends it.
    hub.tick(t0 + ms(340));
    assert_eq!(hub.state(), State::Idle);
    assert!(!hub.holds_jog(1));
}

#[test]
fn s4_c7_the_holders_release_ends_its_hold_and_stop_from_another_connection_does_too() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let hub = hub(&dir, t0);
    let me = Peer::host();
    hub.jog_on(1, hold_x(), &me, t0);
    hub.jog_on(1, Message::JogKeep, &me, t0 + ms(100));
    hub.jog_on(1, Message::JogStop, &me, t0 + ms(150));
    assert_eq!(hub.state(), State::Idle);
    // A second hold, ended by Stop from another connection.
    hub.jog_on(1, hold_x(), &me, t0 + ms(200));
    assert_eq!(hub.state(), State::Jogging);
    hub.handle_message(
        Message::Stop,
        &Peer::new("Phone", curvyo_connector_core::Role::Owner),
        t0 + ms(250),
    );
    assert_eq!(hub.state(), State::Idle);
    // Once the hold ended, another connection may start its own.
    hub.jog_on(2, hold_x(), &me, t0 + ms(300));
    assert!(hub.holds_jog(2));
}

// ---------------------------------------------------------------------------------------------
// A feed hold whatever the machine takes to stop: GRBL stands short of the motion it answered,
// a check of positions, not of time (`docs/technical-debt.md` keeps the one window left).

fn hold_at(feed: f64) -> Message {
    Message::JogBy {
        axis: JogAxis::X,
        direction: JogDirection::Minus,
        distance: Millimetres(10.0),
        feed: Feed(feed),
        hold: true,
    }
}

/// A hold at `feed` kept alive for 300 ms on a machine whose jog stops `stop` steps after `!`.
fn holding_with(stop: u32, feed: f64, mpos: bool) -> Bench {
    let mut bench = Bench::connected(SimConfig {
        jog_stop_steps: stop,
        mpos_reports: mpos,
        wco: [3.0, 4.0, 0.0],
        ..config()
    });
    bench.app(hold_at(feed));
    for _ in 0..3 {
        run(&mut bench, Duration::from_millis(100));
        bench.app(Message::JogKeep);
    }
    assert_eq!(bench.state(), State::Jogging);
    bench
}

/// Keep-alives go on for 2 s after the `!`: whether the jog ended with a cancel, no jog line
/// after it, and the head standing for the last second.
fn held(bench: &mut Bench, mark: usize) -> bool {
    for _ in 0..20 {
        run(bench, Duration::from_millis(100));
        bench.app(Message::JogKeep);
    }
    let bytes = &bench.sim.log[mark..];
    let cancel_last = bytes
        .iter()
        .position(|b| *b == CANCEL)
        .is_some_and(|first| !String::from_utf8_lossy(&bytes[first..]).contains("$J="));
    let there = bench.sim.rx_pos_for_tests();
    run(bench, Duration::from_secs(1));
    bench.state() != State::Jogging && cancel_last && bench.sim.rx_pos_for_tests() == there
}

#[test]
fn s4_c7_a_feed_hold_ends_a_hold_on_a_machine_that_stops_at_once_or_in_20_ms() {
    for stop in [0, 2] {
        let mut bench = holding_with(stop, 3_000.0, true);
        let mark = bench.sim.log.len();
        let at_hold = bench.sim.rx_pos_for_tests();
        bench.sim.receive(b"!");
        assert!(
            until(&mut bench, |b| b.state() != State::Jogging, 30),
            "stop {stop}"
        );
        assert!(detail(&bench).contains("feed hold"), "{}", detail(&bench));
        assert_ended_with_the_cancel(&mut bench, mark);
        // At most the one increment GRBL took before it stood (5 mm at 3000 mm/min) ran.
        let moved = (bench.sim.rx_pos_for_tests()[0] - at_hold[0]).abs();
        assert!(
            moved <= 5.0 + 1e-9,
            "stop {stop}: moved {moved} mm after the hold"
        );
        assert_eq!(bench.sim.restarts_across_hold, 0);
    }
}

#[test]
fn s4_c7_a_feed_hold_at_any_moment_ends_a_hold_but_for_a_line_in_flight_across_the_stop() {
    let mut window = Vec::new();
    for stop in [0, 2, 10] {
        for feed in [100.0, 3_000.0, 6_000.0] {
            for mpos in [true, false] {
                let mut missed = 0;
                // Every 10 ms of one 100 ms poll period.
                for phase in 0..10 {
                    let mut bench = holding_with(stop, feed, mpos);
                    for _ in 0..phase {
                        tick(&mut bench);
                    }
                    let mark = bench.sim.log.len();
                    bench.sim.receive(b"!");
                    let ok = held(&mut bench, mark);
                    if bench.sim.restarts_across_hold > 0 {
                        // The one window left: the stop stood between GRBL answering the `?`
                        // sent with a line and parsing that line (`docs/technical-debt.md`).
                        missed += 1;
                        window.push((stop, feed, mpos, phase));
                    } else {
                        assert!(ok, "stop {stop} feed {feed} mpos {mpos} phase {phase}");
                    }
                }
                // The simulator parses a line one to three steps after it arrives (G6): at most
                // three of the ten moments fall into that window.
                assert!(
                    missed <= 3,
                    "stop {stop} feed {feed} mpos {mpos}: {window:?}"
                );
            }
        }
    }
}

#[test]
fn s4_c7_a_long_hold_or_steps_are_never_ended_by_the_stand_check() {
    for feed in [100.0, 6_000.0] {
        for mpos in [true, false] {
            let mut bench = Bench::connected(SimConfig {
                mpos_reports: mpos,
                wco: [3.0, 4.0, 0.0],
                ..config()
            });
            let mark = bench.sim.log.len();
            bench.app(hold_at(feed));
            for _ in 0..50 {
                run(&mut bench, Duration::from_millis(100));
                bench.app(Message::JogKeep);
                assert_eq!(bench.state(), State::Jogging, "feed {feed} mpos {mpos}");
            }
            assert!(
                !bench.sim.log[mark..].contains(&CANCEL),
                "a cancel in a hold"
            );
            bench.app(Message::JogStop);
            assert!(until(&mut bench, |b| b.state() == State::Idle, 100));
            assert_eq!(bench.detail(), None, "feed {feed} mpos {mpos}");
        }
    }
    // Closed steps with a direction change: +2 mm, then -5 mm queued behind it.
    let mut bench = Bench::connected(config());
    let start = bench.sim.rx_pos_for_tests()[0];
    for (direction, distance) in [(JogDirection::Plus, 2.0), (JogDirection::Minus, 5.0)] {
        bench.app(Message::JogBy {
            axis: JogAxis::X,
            direction,
            distance: Millimetres(distance),
            feed: Feed(600.0),
            hold: false,
        });
    }
    assert!(until(&mut bench, |b| b.state() == State::Idle, 300));
    assert_eq!(bench.detail(), None);
    assert!((bench.sim.rx_pos_for_tests()[0] - start + 3.0).abs() < 1e-9);
}

/// One step of both sides with every byte from the machine `late` steps late on the wire.
fn tick_late(bench: &mut Bench, wire: &mut std::collections::VecDeque<Vec<u8>>, late: usize) {
    use curvyo_connector_io::controller::Controller as _;
    bench.at += common::grbl_bench::DT;
    wire.push_back(bench.sim.step());
    let arrived = if wire.len() > late {
        wire.pop_front().unwrap_or_default()
    } else {
        Vec::new()
    };
    let advance = bench.ctrl.advance(&arrived, bench.at);
    bench.sim.receive(&advance.write);
    for event in advance.events {
        bench.apply(event);
    }
    bench.apply(Event::Clock(bench.at));
}

#[test]
fn s4_c7_late_status_reports_neither_end_a_hold_nor_hide_a_feed_hold() {
    for stop in [0, 2] {
        let mut bench = Bench::connected(SimConfig {
            jog_stop_steps: stop,
            ..config()
        });
        let mut wire = std::collections::VecDeque::new();
        let mark = bench.sim.log.len();
        bench.app(hold_x());
        // 60 ms on the wire: three increments' worth of reports arrive after their time.
        for _ in 0..30 {
            for _ in 0..10 {
                tick_late(&mut bench, &mut wire, 6);
            }
            bench.app(Message::JogKeep);
            assert_eq!(bench.state(), State::Jogging, "stop {stop}");
        }
        assert!(
            !bench.sim.log[mark..].contains(&CANCEL),
            "a cancel in a hold"
        );
        let mark = bench.sim.log.len();
        bench.sim.receive(b"!");
        for _ in 0..20 {
            for _ in 0..10 {
                tick_late(&mut bench, &mut wire, 6);
            }
            bench.app(Message::JogKeep);
        }
        assert_ne!(bench.state(), State::Jogging, "stop {stop}");
        assert!(detail(&bench).contains("feed hold"), "{}", detail(&bench));
        let bytes = &bench.sim.log[mark..];
        let first = bytes.iter().position(|b| *b == CANCEL).expect("no cancel");
        assert!(!String::from_utf8_lossy(&bytes[first..]).contains("$J="));
        let there = bench.sim.rx_pos_for_tests();
        for _ in 0..100 {
            tick_late(&mut bench, &mut wire, 6);
        }
        assert_eq!(bench.sim.rx_pos_for_tests(), there, "the head stands");
    }
}
