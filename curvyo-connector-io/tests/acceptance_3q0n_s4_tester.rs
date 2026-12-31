//! Acceptance tests of `specs/3q0n-machine-setup-and-jog` slice 4 (Jog tab) written by the tester
//! from the criteria alone (S4-C3 to S4-C9): the connector against the byte-recording virtual
//! GRBL. Part one is the stepped in-memory bench (time is a counter, nothing sleeps); part two is
//! the real service against a recording virtual GRBL over TCP (waits are condition polls with a
//! deadline). The safety property: a held jog always ends with the jog cancel `0x85`, and no
//! `$J=` line follows it.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::float_cmp)]

mod common;

use std::io::{ErrorKind, Read as _, Write as _};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::grbl_bench::Bench;
use common::grbl_sim::SimConfig;
use common::{WAIT, service as svc_mod};
use curvyo_connector_core::virtual_grbl::{GrblSettings, VirtualGrbl};
use curvyo_connector_core::{
    ConnectorConfig, ControllerConfig, ErrorCode, Event, Feed, JogAxis, JogDirection, Message,
    Millimetres, Peer, Role, State,
};
use curvyo_connector_io::client::Connection;
use curvyo_connector_io::controller::Controller;
use curvyo_connector_io::token::Token;

const CANCEL: u8 = 0x85;
const JOB: &str = "G21\nG90\nG0 X0 Y0\nM4 S0\nG1 X-5 Y-5 F1000 S500\nM5\n";

// ---------------------------------------------------------------------------------------------
// Part one: the stepped bench.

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
        travel: [30.0, 20.0],
        soft_limits: true,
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

/// The message as `peer`, with the clock set first (as the hub does); the refusals it got.
fn say_as(bench: &mut Bench, message: Message, peer: Peer) -> Vec<Message> {
    bench.apply(Event::Clock(bench.at));
    let out = bench.machine.handle(Event::Message(message, peer));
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

fn say(bench: &mut Bench, message: Message) -> Vec<Message> {
    say_as(bench, message, Peer::host())
}

fn homed(config: SimConfig) -> Bench {
    let mut bench = Bench::connected(config);
    assert_eq!(bench.state(), State::Alarm);
    bench.app(Message::Home);
    assert!(bench.run_until(|b| b.state() == State::Idle, 500));
    bench.run_for(Duration::from_millis(300));
    bench
}

fn jog_lines(bench: &Bench, from: usize) -> Vec<String> {
    bench.sim.lines[from..]
        .iter()
        .filter(|l| l.starts_with("$J="))
        .cloned()
        .collect()
}

/// The bytes after the first cancel contain no jog line; and one cancel is there.
fn assert_cancel_is_final(log: &[u8], from: usize) {
    let bytes = &log[from..];
    let first = bytes
        .iter()
        .position(|b| *b == CANCEL)
        .unwrap_or_else(|| panic!("no jog cancel 0x85 was sent"));
    let after = String::from_utf8_lossy(&bytes[first..]);
    assert!(
        !after.contains("$J="),
        "a jog line follows the cancel: {after:?}"
    );
}

fn well_formed(line: &str) {
    assert!(line.len() <= 79, "{line} is {} characters", line.len());
    let body = line
        .strip_prefix("$J=G91 G21 ")
        .unwrap_or_else(|| panic!("{line}"));
    let (word, feed) = body.split_once(" F").unwrap_or_else(|| panic!("{line}"));
    let (axis, number) = word.split_at(1);
    assert!("XYZ".contains(axis), "{line}");
    let (whole, dec) = number
        .trim_start_matches('-')
        .split_once('.')
        .unwrap_or_else(|| panic!("{line}"));
    assert!(
        !whole.is_empty() && whole.bytes().all(|b| b.is_ascii_digit()),
        "{line}"
    );
    assert!(
        dec.len() == 3 && dec.bytes().all(|b| b.is_ascii_digit()),
        "{line}"
    );
    let feed: f64 = feed.parse().unwrap_or_else(|_| panic!("{line}"));
    assert!(feed > 0.0 && feed.is_finite(), "{line}");
    let distance: f64 = number.parse().unwrap();
    assert!(distance != 0.0, "a zero move was sent: {line}");
}

fn hold_x(distance: f64, feed: f64) -> Message {
    by(JogAxis::X, JogDirection::Minus, distance, feed, true)
}

/// S4-C7 (a): the release ends a held jog with one cancel and then nothing.
#[test]
fn s4_c7_release_ends_a_held_jog_with_the_cancel_and_no_jog_line_after() {
    let mut bench = Bench::connected(config());
    let mark = bench.sim.log.len();
    say(&mut bench, hold_x(10.0, 3_000.0));
    assert_eq!(bench.state(), State::Jogging);
    for _ in 0..8 {
        run(&mut bench, Duration::from_millis(100));
        say(&mut bench, Message::JogKeep);
    }
    assert_ne!(jog_lines(&bench, 0), Vec::<String>::new());
    assert_eq!(bench.state(), State::Jogging);
    say(&mut bench, Message::JogStop);
    assert!(until(&mut bench, |b| b.state() == State::Idle, 200));
    assert_cancel_is_final(&bench.sim.log, mark);
    let there = bench.sim.rx_pos_for_tests();
    run(&mut bench, Duration::from_secs(1));
    assert_eq!(bench.sim.rx_pos_for_tests(), there, "the head stands");
    assert_eq!(bench.sim.faults, Vec::<String>::new());
}

/// S4-C7 (a): without keep-alives the cancel comes within 350 ms and not before 300 ms.
#[test]
fn s4_c7_keep_alive_loss_cancels_within_the_dead_man_time() {
    let mut bench = Bench::connected(config());
    let mark = bench.sim.log.len();
    say(
        &mut bench,
        by(JogAxis::Y, JogDirection::Minus, 10.0, 3_000.0, true),
    );
    let started = bench.at;
    assert!(until(
        &mut bench,
        |b| b.sim.log[mark..].contains(&CANCEL),
        100
    ));
    let waited = bench.at.saturating_sub(started);
    assert!(
        waited >= Duration::from_millis(300) && waited <= Duration::from_millis(350),
        "{waited:?}"
    );
    assert!(until(&mut bench, |b| b.state() == State::Idle, 100));
    run(&mut bench, Duration::from_secs(1));
    assert_cancel_is_final(&bench.sim.log, mark);
}

/// S4-C8: Stop is the cancel, nothing is queued, no reset or hold byte.
#[test]
fn s4_c8_stop_cancels_a_held_and_a_queued_typed_jog() {
    let mut bench = Bench::connected(config());
    let mark = bench.sim.log.len();
    // A step with one press queued behind it, then Stop.
    say(
        &mut bench,
        by(JogAxis::X, JogDirection::Plus, 50.0, 3_000.0, false),
    );
    say(
        &mut bench,
        by(JogAxis::X, JogDirection::Plus, 50.0, 3_000.0, false),
    );
    run(&mut bench, Duration::from_millis(50));
    say(&mut bench, Message::Stop);
    assert!(until(&mut bench, |b| b.state() == State::Idle, 400));
    assert_cancel_is_final(&bench.sim.log, mark);
    assert!(!bench.sim.log[mark..].contains(&b'!') && !bench.sim.log[mark..].contains(&0x18));
    let there = bench.sim.rx_pos_for_tests();
    run(&mut bench, Duration::from_secs(2));
    assert_eq!(bench.sim.rx_pos_for_tests(), there, "nothing stayed queued");
    // A hold, then Stop.
    let mark = bench.sim.log.len();
    say(&mut bench, hold_x(10.0, 3_000.0));
    run(&mut bench, Duration::from_millis(100));
    say(&mut bench, Message::Stop);
    assert!(until(&mut bench, |b| b.state() == State::Idle, 400));
    assert_cancel_is_final(&bench.sim.log, mark);
}

/// S4-C7 (a): the controller going to Alarm ends the jog and no jog line follows.
#[test]
fn s4_c7_an_alarm_during_a_hold_ends_it_without_further_jog_lines() {
    let mut bench = Bench::connected(config());
    say(&mut bench, hold_x(10.0, 3_000.0));
    for _ in 0..3 {
        run(&mut bench, Duration::from_millis(100));
        say(&mut bench, Message::JogKeep);
    }
    bench.sim.inject_alarm(1);
    let mark_lines = bench.sim.lines.len();
    let mark = bench.sim.log.len();
    for _ in 0..30 {
        run(&mut bench, Duration::from_millis(100));
        say(&mut bench, Message::JogKeep);
    }
    assert_ne!(bench.state(), State::Jogging, "still jogging in an alarm");
    assert_eq!(jog_lines(&bench, mark_lines), Vec::<String>::new());
    assert!(bench.sim.log[mark..].contains(&CANCEL) || bench.state() == State::Alarm);
}

/// S4-C7 (a): the controller going to Hold (a console `!`) ends the jog, no jog line follows.
#[test]
fn s4_c7_a_feed_hold_during_a_hold_jog_ends_it_without_further_jog_lines() {
    let mut bench = Bench::connected(config());
    say(&mut bench, hold_x(10.0, 3_000.0));
    for _ in 0..3 {
        run(&mut bench, Duration::from_millis(100));
        say(&mut bench, Message::JogKeep);
    }
    bench.sim.receive(b"!");
    let mark_lines = bench.sim.lines.len();
    let mark = bench.sim.log.len();
    for _ in 0..20 {
        run(&mut bench, Duration::from_millis(100));
        say(&mut bench, Message::JogKeep);
    }
    let later = jog_lines(&bench, mark_lines);
    let cancel = bench.sim.log[mark..].contains(&CANCEL);
    assert_ne!(
        bench.state(),
        State::Jogging,
        "still jogging 2 s after the hold; {} jog lines after it, cancel sent: {cancel}, detail {:?}",
        later.len(),
        bench.detail()
    );
    // A line the connector wrote on a report printed just before the `!` may still reach GRBL;
    // GRBL 1.1 plans it during the jog cancel's deceleration and flushes it, so it moves nothing.
    // What the connector controls: the cancel goes out, no `$J=` follows it, the head stands.
    assert!(cancel, "no cancel after the hold");
    assert_cancel_is_final(&bench.sim.log, mark);
    let there = bench.sim.rx_pos_for_tests();
    run(&mut bench, Duration::from_secs(1));
    assert_eq!(bench.sim.rx_pos_for_tests(), there, "the head stands");
}

/// S4-C4 (b): nothing moves while a job runs or is paused, or during homing.
#[test]
fn s4_c4_no_jog_byte_while_a_job_runs_is_paused_or_the_machine_homes() {
    let mut bench = Bench::connected(config());
    bench.start(&JOB.repeat(60));
    run(&mut bench, Duration::from_millis(200));
    assert_eq!(bench.state(), State::Running);
    let attempts = [
        by(JogAxis::X, JogDirection::Plus, 1.0, 100.0, false),
        by(JogAxis::X, JogDirection::Plus, 1.0, 100.0, true),
        by(JogAxis::Z, JogDirection::Minus, 1.0, 100.0, false),
    ];
    let mark = bench.sim.log.len();
    for m in &attempts {
        let refused = say(&mut bench, m.clone());
        assert!(
            matches!(refused.as_slice(), [Message::Error { .. }]),
            "{refused:?}"
        );
    }
    say(&mut bench, Message::JogKeep);
    assert!(!String::from_utf8_lossy(&bench.sim.log[mark..]).contains('$'));
    assert!(
        !bench.sim.log[mark..].contains(&CANCEL),
        "a job must not get a jog cancel"
    );
    // Paused.
    bench.app(Message::Pause);
    assert!(until(&mut bench, |b| b.state() == State::Paused, 300));
    let mark = bench.sim.log.len();
    for m in &attempts {
        let refused = say(&mut bench, m.clone());
        assert!(
            matches!(refused.as_slice(), [Message::Error { .. }]),
            "{refused:?}"
        );
    }
    assert!(!String::from_utf8_lossy(&bench.sim.log[mark..]).contains('$'));
    assert!(!bench.sim.log[mark..].contains(&CANCEL));
    assert_eq!(bench.state(), State::Paused);

    // Homing.
    let mut h = Bench::connected(homed_config());
    h.app(Message::Home);
    assert_eq!(h.state(), State::Homing);
    let mark = h.sim.log.len();
    for m in &attempts {
        let refused = say(&mut h, m.clone());
        assert!(
            matches!(refused.as_slice(), [Message::Error { .. }]),
            "{refused:?}"
        );
    }
    assert!(!String::from_utf8_lossy(&h.sim.log[mark..]).contains('$'));
    assert!(h.run_until(|b| b.state() == State::Idle, 500));
}

/// S4-C5: the typed distance and feed are sent exactly; the `$J=` line is well formed.
#[test]
fn s4_c5_c6_typed_jog_line_is_well_formed_and_rounded_to_the_controller() {
    for (distance, feed, expect) in [
        (0.123, 777.0, "$J=G91 G21 X-0.123 F777"),
        (0.123_456_7, 500.0, "$J=G91 G21 X-0.123 F500"),
        (2.5, 200.0, "$J=G91 G21 X-2.500 F200"),
    ] {
        let mut bench = Bench::connected(config());
        say(
            &mut bench,
            by(JogAxis::X, JogDirection::Minus, distance, feed, false),
        );
        assert!(until(&mut bench, |b| b.state() == State::Idle, 1_000));
        let lines = jog_lines(&bench, 0);
        assert_eq!(lines, [expect], "{distance} {feed}");
        for l in &lines {
            well_formed(l);
        }
    }
    // The largest request is still under 79 characters, the feed capped, and G91/G21 present.
    let mut bench = Bench::connected(config());
    say(
        &mut bench,
        by(JogAxis::Y, JogDirection::Minus, 10_000.0, 100_000.0, false),
    );
    bench.run_for(Duration::from_millis(200));
    let lines = jog_lines(&bench, 0);
    assert_eq!(lines.len(), 1, "{lines:?}");
    well_formed(&lines[0]);
}

/// S4-C5: a speed above `$110` to `$112` is clamped by the connector as well.
#[test]
fn s4_c5_speed_above_the_axis_max_rate_is_clamped_by_the_connector() {
    let mut bench = Bench::new(config());
    bench.sim.set_setting(110, "600.000");
    bench.sim.set_setting(111, "400.000");
    assert!(bench.run_until(|b| b.state() != State::NoController, 1_000));
    say(
        &mut bench,
        by(JogAxis::X, JogDirection::Plus, 5.0, 99_999.0, false),
    );
    assert!(until(&mut bench, |b| b.state() == State::Idle, 2_000));
    say(
        &mut bench,
        by(JogAxis::Y, JogDirection::Plus, 5.0, 99_999.0, false),
    );
    assert!(until(&mut bench, |b| b.state() == State::Idle, 2_000));
    assert_eq!(
        jog_lines(&bench, 0),
        ["$J=G91 G21 X5.000 F600", "$J=G91 G21 Y5.000 F400"]
    );
    // A hold's increments are capped as well.
    let mark = bench.sim.lines.len();
    say(
        &mut bench,
        by(JogAxis::X, JogDirection::Plus, 50.0, 99_999.0, true),
    );
    for _ in 0..5 {
        run(&mut bench, Duration::from_millis(100));
        say(&mut bench, Message::JogKeep);
    }
    say(&mut bench, Message::JogStop);
    for l in jog_lines(&bench, mark) {
        let feed: f64 = l.rsplit_once(" F").unwrap().1.parse().unwrap();
        assert!(feed <= 600.0, "{l}");
    }
}

/// S4-C6: homed, a typed step beyond the travel is cut at the edge; at the edge nothing is sent.
#[test]
fn s4_c6_homed_a_typed_step_beyond_the_travel_is_clamped_and_at_the_edge_sends_nothing() {
    let mut bench = homed(homed_config());
    let mark = bench.sim.lines.len();
    say(
        &mut bench,
        by(JogAxis::X, JogDirection::Minus, 100.0, 3_000.0, false),
    );
    assert!(until(&mut bench, |b| b.state() == State::Idle, 3_000));
    bench.run_for(Duration::from_millis(300));
    let lines = jog_lines(&bench, mark);
    assert_eq!(lines, ["$J=G91 G21 X-30.000 F3000"]);
    assert_eq!(
        bench.detail(),
        None,
        "the soft limit must not be what stopped it"
    );
    let mark = bench.sim.log.len();
    say(
        &mut bench,
        by(JogAxis::X, JogDirection::Minus, 1.0, 3_000.0, false),
    );
    assert_eq!(bench.state(), State::Idle);
    assert!(!String::from_utf8_lossy(&bench.sim.log[mark..]).contains("$J"));
    // The other direction from the edge: at most back to 0.
    say(
        &mut bench,
        by(JogAxis::X, JogDirection::Plus, 500.0, 3_000.0, false),
    );
    assert!(until(&mut bench, |b| b.state() == State::Idle, 3_000));
    assert!(jog_lines(&bench, 0).last().unwrap().contains("X30.000"));
    // A held jog is clamped in its increments, too: it never writes a target beyond the edge.
    let mark = bench.sim.lines.len();
    say(
        &mut bench,
        by(JogAxis::Y, JogDirection::Minus, 50.0, 3_000.0, true),
    );
    for _ in 0..20 {
        run(&mut bench, Duration::from_millis(100));
        say(&mut bench, Message::JogKeep);
    }
    say(&mut bench, Message::JogStop);
    assert!(until(&mut bench, |b| b.state() == State::Idle, 300));
    let total: f64 = jog_lines(&bench, mark)
        .iter()
        .map(|l| {
            l.split(" Y")
                .nth(1)
                .unwrap()
                .split(' ')
                .next()
                .unwrap()
                .parse::<f64>()
                .unwrap()
        })
        .sum();
    assert!(total >= -20.01, "moved {total} mm against a travel of 20");
    assert_eq!(bench.detail(), None);
}

/// S4-C6: not homed, a step beyond the travel's size is cut to the size; the controller's
/// error:15 ends the jog in words with no further byte.
#[test]
fn s4_c6_not_homed_the_step_is_cut_to_the_travel_size_and_error_15_ends_it_silently() {
    let mut bench = Bench::connected(SimConfig {
        travel: [30.0, 20.0],
        soft_limits: true,
        ..config()
    });
    assert!(matches!(
        bench.status(),
        Message::Status { homed: false, .. }
    ));
    let mark = bench.sim.lines.len();
    say(
        &mut bench,
        by(JogAxis::X, JogDirection::Plus, 500.0, 3_000.0, false),
    );
    assert!(until(&mut bench, |b| b.state() == State::Idle, 3_000));
    let lines = jog_lines(&bench, mark);
    assert_eq!(lines.len(), 1, "{lines:?}");
    let distance: f64 = lines[0]
        .split(" X")
        .nth(1)
        .unwrap()
        .split(' ')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    assert!(distance <= 30.0 + 1e-9, "{}", lines[0]);
    assert_eq!(
        bench.detail().as_deref(),
        Some("Jog beyond the travel (error 15)")
    );
    // From here nothing more goes out, however long we wait.
    let log = bench.sim.log.len();
    run(&mut bench, Duration::from_secs(2));
    let rest: Vec<u8> = bench.sim.log[log..]
        .iter()
        .copied()
        .filter(|b| *b != b'?')
        .collect();
    assert!(rest.is_empty(), "bytes after error:15: {rest:?}");
    assert_eq!(bench.state(), State::Idle);
}

/// S4-C9 (e): every jog on a laser leads with M5/M9 and carries no spindle or power word.
#[test]
fn s4_c9_a_typed_jog_after_a_laser_job_is_sent_with_the_laser_off_first() {
    let mut bench = Bench::connected(config());
    bench.send(JOB);
    let id = bench.machine.held_job().unwrap().job_id;
    bench.app(Message::Start { job_id: id });
    assert!(until(
        &mut bench,
        |b| matches!(b.state(), State::Done { .. }),
        2_000
    ));
    let mark = bench.sim.lines.len();
    say(
        &mut bench,
        by(JogAxis::X, JogDirection::Plus, 3.0, 500.0, false),
    );
    assert!(until(&mut bench, |b| b.state() != State::Jogging, 600));
    let lines = &bench.sim.lines[mark..];
    assert_eq!(lines[..2], ["M5", "M9"]);
    for l in lines {
        let up = l.to_ascii_uppercase();
        assert!(!up.contains("M3") && !up.contains("M4"), "{l}");
    }
    assert!(!bench.sim.laser_lit());
    // A held jog too.
    let mut b2 = Bench::connected(config());
    b2.send(JOB);
    let id = b2.machine.held_job().unwrap().job_id;
    b2.app(Message::Start { job_id: id });
    assert!(until(
        &mut b2,
        |b| matches!(b.state(), State::Done { .. }),
        2_000
    ));
    let mark = b2.sim.lines.len();
    say(&mut b2, hold_x(10.0, 3_000.0));
    run(&mut b2, Duration::from_millis(200));
    say(&mut b2, Message::JogStop);
    assert!(until(&mut b2, |b| b.state() != State::Jogging, 600));
    assert_eq!(b2.sim.lines[mark..][..2], ["M5", "M9"]);
    assert!(!b2.sim.laser_lit());
}

// ---------------------------------------------------------------------------------------------
// Part two: the service with a recording virtual GRBL over TCP.

struct VirtualTcp {
    port: u16,
    received: Arc<Mutex<Vec<u8>>>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl VirtualTcp {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let grbl = Arc::new(Mutex::new(VirtualGrbl::new(GrblSettings::default())));
        let received = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let (rec, s) = (Arc::clone(&received), Arc::clone(&stop));
        let thread = std::thread::spawn(move || {
            while !s.load(Ordering::Relaxed) {
                let Ok((mut stream, _)) = listener.accept() else {
                    std::thread::yield_now();
                    continue;
                };
                stream
                    .set_read_timeout(Some(Duration::from_millis(5)))
                    .unwrap();
                let mut buf = [0_u8; 512];
                while !s.load(Ordering::Relaxed) {
                    let n = match stream.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => n,
                        Err(e)
                            if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
                        {
                            0
                        }
                        Err(_) => break,
                    };
                    rec.lock().unwrap().extend_from_slice(&buf[..n]);
                    let out = {
                        let mut g = grbl.lock().unwrap();
                        g.receive(&buf[..n]);
                        // Slow motion: a jog of 50 mm at 3000 mm/min takes a second.
                        g.advance(0.005)
                    };
                    if !out.is_empty() && stream.write_all(&out).is_err() {
                        break;
                    }
                }
            }
        });
        Self {
            port,
            received,
            stop,
            thread: Some(thread),
        }
    }

    fn bytes(&self) -> Vec<u8> {
        self.received.lock().unwrap().clone()
    }
}

impl Drop for VirtualTcp {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            t.join().unwrap();
        }
    }
}

fn config_for(port: u16) -> ConnectorConfig {
    let mut config = svc_mod::fake_config(20);
    config.format = 3;
    config.machines[0].controller = ControllerConfig::GrblTcp {
        host: "127.0.0.1".into(),
        port: u32::from(port),
        spindle: false,
        homing_timeout_s: curvyo_connector_core::DEFAULT_HOMING_TIMEOUT_S,
    };
    config
}

fn idle(c: &mut Connection) {
    let deadline = Instant::now() + WAIT;
    loop {
        c.send(&Message::GetStatus).unwrap();
        if let Message::Status { state, .. } = c.recv_message(deadline).unwrap()
            && state == State::Idle
        {
            return;
        }
    }
}

struct Rig {
    svc: svc_mod::Service,
    tcp: VirtualTcp,
    token: Token,
    app: Connection,
    member: Connection,
}

fn rig() -> Rig {
    let tcp = VirtualTcp::start();
    let svc = svc_mod::service();
    let mut first = svc.insecure();
    let Message::ConfigApplied { token: Some(t), .. } = svc.apply(&mut first, config_for(tcp.port))
    else {
        panic!("not applied")
    };
    let token = Token::from_hex(t.expose()).unwrap();
    let mut app = svc.login(&token);
    idle(&mut app);
    let (_t, mut member) = svc.pair(&mut app, "Phone", Role::Member);
    idle(&mut member);
    Rig {
        svc,
        tcp,
        token,
        app,
        member,
    }
}

fn until_real(mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + WAIT;
    while !condition() {
        assert!(Instant::now() < deadline, "condition never held");
        std::thread::yield_now();
    }
}

fn status_state(c: &mut Connection) -> State {
    c.send(&Message::GetStatus).unwrap();
    loop {
        if let Message::Status { state, .. } = c.recv_message(Instant::now() + WAIT).unwrap() {
            return state;
        }
    }
}

fn typed_hold() -> Message {
    by(JogAxis::X, JogDirection::Minus, 50.0, 3_000.0, true)
}

/// S4-C3 (c): a member's jog requests are refused with `OwnerRequired` and zero bytes.
#[test]
fn s4_c3_a_members_jog_is_refused_with_owner_required_and_nothing_reaches_the_controller() {
    let mut r = rig();
    let mark = r.tcp.bytes().len();
    let requests = [
        by(JogAxis::X, JogDirection::Plus, 1.0, 100.0, false),
        typed_hold(),
        Message::Jog {
            axis: JogAxis::Y,
            direction: JogDirection::Plus,
            step: curvyo_connector_core::JogStep::One,
            hold: false,
        },
        Message::JogKeep,
        Message::Home,
        Message::SetZero {
            axes: curvyo_connector_core::ZeroAxes::Xy,
        },
    ];
    for m in &requests {
        r.member.send(m).unwrap();
        let answer = r.member.recv_message(Instant::now() + WAIT).unwrap();
        // Home of a member waits for an owner (0118 criterion 37); the others are refused.
        if matches!(m, Message::Home) {
            continue;
        }
        let Message::Error { code, .. } = answer else {
            panic!("{m:?} -> {answer:?}")
        };
        assert_eq!(code, ErrorCode::OwnerRequired, "{m:?}");
    }
    let new = &r.tcp.bytes()[mark..];
    let text = String::from_utf8_lossy(new);
    assert!(
        !text.contains("$J") && !new.contains(&CANCEL) && !text.contains("G10"),
        "{text:?}"
    );
}

/// S4-C7 (a): the client's connection closing mid-jog ends the hold with the cancel.
#[test]
fn s4_c7_a_closed_connection_mid_jog_ends_the_hold_with_the_cancel() {
    let mut r = rig();
    let mark = r.tcp.bytes().len();
    r.app.send(&typed_hold()).unwrap();
    until_real(|| String::from_utf8_lossy(&r.tcp.bytes()[mark..]).contains("$J="));
    r.app.send(&Message::JogKeep).unwrap();
    drop(r.app);
    until_real(|| r.tcp.bytes()[mark..].contains(&CANCEL));
    let mut other = r.svc.login(&r.token);
    until_real(|| status_state(&mut other) == State::Idle);
    assert_cancel_is_final(&r.tcp.bytes(), mark);
}

/// S4-C7 (a): a second client cannot extend or take over the hold; the first one's silence ends
/// it, and a second client's own held jog while one is held adds nothing.
#[test]
fn s4_c7_a_second_clients_keep_alives_do_not_keep_the_first_clients_hold_alive() {
    let mut r = rig();
    let mut second = r.svc.login(&r.token);
    idle(&mut second);
    let mark = r.tcp.bytes().len();
    r.app.send(&typed_hold()).unwrap();
    until_real(|| String::from_utf8_lossy(&r.tcp.bytes()[mark..]).contains("$J="));
    // The second client's held press is dropped, and it then sends keep-alives for the first's
    // hold while the first one is silent (its app hung).
    second.send(&typed_hold()).unwrap();
    let t = Instant::now();
    until_real(|| {
        second.send(&Message::JogKeep).unwrap();
        // Each keep-alive is answered with a refusal. A client that reads none fills the socket
        // until the connector's session thread blocks in its write, and then this send does too.
        let _ = second.recv_message(Instant::now() + Duration::from_millis(20));
        r.tcp.bytes()[mark..].contains(&CANCEL) || t.elapsed() > Duration::from_secs(3)
    });
    assert!(
        r.tcp.bytes()[mark..].contains(&CANCEL),
        "a different client's keep-alives kept a silent client's jog alive for 3 s"
    );
    assert_cancel_is_final(&r.tcp.bytes(), mark);
}

/// S4-C7 (a): a held typed jog whose client simply stops keep-alives is cancelled by the
/// connector alone.
#[test]
fn s4_c7_a_silent_client_gets_the_cancel_from_the_connector() {
    let mut r = rig();
    let mark = r.tcp.bytes().len();
    r.app.send(&typed_hold()).unwrap();
    until_real(|| r.tcp.bytes()[mark..].contains(&CANCEL));
    until_real(|| status_state(&mut r.app) == State::Idle);
    assert_cancel_is_final(&r.tcp.bytes(), mark);
}
