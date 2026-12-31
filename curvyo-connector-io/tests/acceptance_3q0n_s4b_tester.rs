//! Acceptance tests of `specs/3q0n-machine-setup-and-jog` slice 4b (Test run) for
//! `curvyo-connector-io`, written by the tester from the criteria and ADR k08s alone: the
//! connector service against the byte recording virtual GRBL over TCP. The level writes go through
//! the settings Write path (owner only, locks, `admin.log`), the pattern is the connector's
//! cancellable `MovePath`; Stop, the holder's connection closing, dead-man loss and a Hold report
//! end it with `0x85` and no further jog line; and nothing is restored by the connector itself.
#![cfg(target_os = "linux")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::float_cmp,
    clippy::too_many_lines,
    clippy::assert_is_empty,
    clippy::unnecessary_wraps,
    clippy::similar_names,
    clippy::manual_contains,
    clippy::redundant_closure_for_method_calls,
    clippy::format_collect,
    clippy::needless_pass_by_value,
    clippy::cast_precision_loss,
    clippy::type_complexity,
    dead_code
)]

mod common;

use std::io::{ErrorKind, Read as _, Write as _};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::{WAIT, service as svc_mod};
use curvyo_connector_core::virtual_grbl::{GrblSettings, VirtualGrbl};
use curvyo_connector_core::{
    ClientKind, ConnectorConfig, ControllerConfig, ErrorCode, Feed, Leg, Message, Millimetres,
    PatternAxes, Role, SettingKey, SettingText, SettingWrite, SettingsTable, State, TravelBox,
    WriteOutcome, WriteValue, test_pattern,
};
use curvyo_connector_io::client::{CONNECT_TIMEOUT, Connection, open_paired_as};
use curvyo_connector_io::frames::Frame;
use curvyo_connector_io::token::Token;

const CANCEL: u8 = 0x85;

// ---------------------------------------------------------------------------------------------
// ---------------------------------------------------------------------------------------------
// The recording virtual GRBL over TCP, with a handle on the machine itself.

struct Machine {
    port: u16,
    received: Arc<Mutex<Vec<u8>>>,
    grbl: Arc<Mutex<VirtualGrbl>>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Machine {
    /// `pre` lines are run on the machine before the connector connects; `step` is the simulated
    /// seconds that pass per 5 ms of real time.
    fn start(settings: GrblSettings, pre: &[&str], step: f64) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut machine = VirtualGrbl::new(settings);
        for line in pre {
            machine.receive(format!("{line}\n").as_bytes());
            machine.advance(300.0);
        }
        machine.take_output();
        let grbl = Arc::new(Mutex::new(machine));
        let received = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let (rec, s, g) = (Arc::clone(&received), Arc::clone(&stop), Arc::clone(&grbl));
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
                        let mut g = g.lock().unwrap();
                        g.receive(&buf[..n]);
                        g.advance(step)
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
            grbl,
            stop,
            thread: Some(thread),
        }
    }

    fn bytes(&self) -> Vec<u8> {
        self.received.lock().unwrap().clone()
    }

    fn pos(&self) -> [f64; 3] {
        self.grbl.lock().unwrap().position()
    }
}

impl Drop for Machine {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            t.join().unwrap();
        }
    }
}

/// The lines (without real-time bytes) the connector sent after byte `from`.
fn lines_after(bytes: &[u8], from: usize) -> Vec<String> {
    let text: Vec<u8> = bytes[from..]
        .iter()
        .copied()
        .filter(|b| *b < 0x80 && !matches!(b, b'?' | b'!' | b'~' | 0x18))
        .collect();
    String::from_utf8_lossy(&text)
        .lines()
        .map(|l| l.trim().to_owned())
        .filter(|l| !l.is_empty())
        .collect()
}

/// The lines minus the re-reads (`$#`, `$G`).
fn writes(lines: &[String]) -> Vec<String> {
    lines
        .iter()
        .filter(|l| *l != "$#" && *l != "$G")
        .cloned()
        .collect()
}

fn jog_lines(lines: &[String]) -> Vec<String> {
    lines
        .iter()
        .filter(|l| l.starts_with("$J="))
        .cloned()
        .collect()
}

fn word(line: &str, letter: char) -> Option<f64> {
    line.split_whitespace()
        .find_map(|w| w.strip_prefix(letter))
        .and_then(|n| n.parse().ok())
}

fn assert_cancel_is_final(bytes: &[u8], from: usize) {
    let tail = &bytes[from..];
    let first = tail
        .iter()
        .position(|b| *b == CANCEL)
        .unwrap_or_else(|| panic!("no jog cancel 0x85 was sent"));
    let after = String::from_utf8_lossy(&tail[first..]);
    assert!(
        !after.contains("$J="),
        "a jog line follows the cancel: {after:?}"
    );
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

struct Status {
    state: State,
    homed: bool,
    at: Option<[f64; 3]>,
}

fn status(c: &mut Connection) -> Status {
    c.send(&Message::GetStatus).unwrap();
    loop {
        if let Message::Status {
            state,
            homed,
            machine_position,
            ..
        } = c.recv_message(Instant::now() + WAIT).unwrap()
        {
            return Status {
                state,
                homed,
                at: machine_position.map(|p| p.map(|m| m.0)),
            };
        }
    }
}

fn idle(c: &mut Connection) {
    let deadline = Instant::now() + WAIT;
    while status(c).state != State::Idle {
        assert!(Instant::now() < deadline, "never idle");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn until_real(mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + WAIT;
    while !condition() {
        assert!(Instant::now() < deadline, "condition never held");
        std::thread::sleep(Duration::from_millis(2));
    }
}

struct Rig {
    svc: svc_mod::Service,
    machine: Machine,
    token: Token,
    app: Connection,
    member: Connection,
}

fn rig_with(settings: GrblSettings, pre: &[&str], step: f64) -> Rig {
    let machine = Machine::start(settings, pre, step);
    let svc = svc_mod::service();
    let mut first = svc.insecure();
    let Message::ConfigApplied { token: Some(t), .. } =
        svc.apply(&mut first, config_for(machine.port))
    else {
        panic!("not applied")
    };
    let token = Token::from_hex(t.expose()).unwrap();
    let mut app = svc.login(&token);
    let (_t, mut member) = svc.pair(&mut app, "Phone", Role::Member);
    if !settings_homing(&machine) {
        idle(&mut app);
        idle(&mut member);
    }
    // Let the connector's own start-up reads finish before anything is counted.
    std::thread::sleep(Duration::from_millis(300));
    Rig {
        svc,
        machine,
        token,
        app,
        member,
    }
}

fn settings_homing(machine: &Machine) -> bool {
    machine.grbl.lock().unwrap().settings().homing()
}

/// G54 active at (-10,-10,-40); G55 at (-100,-60,-80); the head at (-30,-20,-100).
const PRE: [&str; 3] = [
    "G10 L2 P1 X-10 Y-10 Z-40",
    "G10 L2 P2 X-100 Y-60 Z-80",
    "G53 G0 X-30 Y-20 Z-100",
];

fn rig() -> Rig {
    rig_with(GrblSettings::default(), &PRE, 0.05)
}

fn laser_rig() -> Rig {
    let mut s = GrblSettings::default();
    s.set(32, "1").unwrap();
    rig_with(s, &PRE, 0.05)
}

/// The next message the connection holds that `want` accepts.
fn next(c: &mut Connection, want: impl Fn(&Message) -> bool) -> Message {
    let deadline = Instant::now() + WAIT;
    loop {
        let m = c.recv_message(deadline).unwrap();
        if want(&m) {
            return m;
        }
    }
}

/// Sends the path and keeps it alive until it ends; `Err` is the refusal.
fn run_path(app: &mut Connection, legs: Vec<Leg>) -> Result<(), ErrorCode> {
    app.send(&Message::MovePath { legs }).unwrap();
    let mut jogging = false;
    let deadline = Instant::now() + WAIT;
    let started = Instant::now();
    loop {
        assert!(Instant::now() < deadline, "the path never ended");
        let _ = app.send(&Message::JogKeep);
        match app.try_recv(Instant::now() + Duration::from_millis(40)) {
            Ok(Some(Frame::Core(Message::Error { code, .. }))) if !jogging => return Err(code),
            Ok(Some(Frame::Core(Message::Status { state, .. }))) => {
                if state == State::Jogging {
                    jogging = true;
                } else if jogging && state == State::Idle {
                    return Ok(());
                } else if !jogging && state == State::Idle && started.elapsed() > WAIT / 2 {
                    panic!("the path never started and gave no error");
                }
            }
            _ => {}
        }
    }
}

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.02)
}

// ---------------------------------------------------------------------------------------------
// Helpers of this file.

fn key(n: u16) -> SettingKey {
    SettingKey::of(n)
}

fn row(n: u16, value: &str) -> SettingWrite {
    SettingWrite {
        key: key(n),
        value: WriteValue::new(value).unwrap(),
        base: None::<SettingText>,
    }
}

fn ask(c: &mut Connection, message: &Message) -> Message {
    c.request(message, Instant::now() + WAIT).unwrap()
}

fn write(c: &mut Connection, rows: Vec<SettingWrite>) -> Message {
    ask(
        c,
        &Message::WriteSettings {
            rows,
            reason: None,
            file_base: None,
        },
    )
}

fn read(c: &mut Connection) -> SettingsTable {
    match ask(c, &Message::ReadSettings) {
        Message::SettingsRead { table, .. } => table,
        other => panic!("not read: {other:?}"),
    }
}

fn outcomes(m: Message) -> Vec<(String, WriteOutcome)> {
    let Message::SettingsWritten { results, .. } = m else {
        panic!("not written: {m:?}")
    };
    results
        .into_iter()
        .map(|r| (r.key.to_string(), r.outcome))
        .collect()
}

fn code(m: &Message) -> ErrorCode {
    let Message::Error { code, .. } = m else {
        panic!("not an error: {m:?}")
    };
    *code
}

fn ctl(r: &Rig) -> Connection {
    let mut c = open_paired_as(
        ClientKind::Ctl,
        &r.svc.address(),
        r.svc.server.spki(),
        &r.token,
        CONNECT_TIMEOUT,
    )
    .unwrap()
    .0;
    idle(&mut c);
    c
}

fn lock(c: &mut Connection, keys: &[u16]) {
    let m = ask(
        c,
        &Message::LockSettings {
            keys: keys.iter().copied().map(key).collect(),
            all: false,
        },
    );
    assert!(matches!(m, Message::SettingsLocks { .. }), "{m:?}");
}

/// The `$n=value` lines of the settings Write the connector sent after byte `from`.
fn setting_lines(bytes: &[u8], from: usize) -> Vec<String> {
    lines_after(bytes, from)
        .into_iter()
        .filter(|l| l.starts_with('$') && l.contains('=') && !l.starts_with("$J="))
        .collect()
}

fn level_rows(rate: &str, accel: &str) -> Vec<SettingWrite> {
    vec![
        row(110, rate),
        row(111, rate),
        row(120, accel),
        row(121, accel),
    ]
}

fn controller_values(r: &Rig, keys: &[u16]) -> Vec<f64> {
    let g = r.machine.grbl.lock().unwrap();
    keys.iter().map(|k| g.settings().get(*k)).collect()
}

const XY_KEYS: [u16; 4] = [110, 111, 120, 121];

fn restore_rows(before: &[f64]) -> Vec<SettingWrite> {
    XY_KEYS
        .iter()
        .zip(before)
        .map(|(k, v)| row(*k, &format!("{v:.3}")))
        .collect()
}

fn travel() -> TravelBox {
    TravelBox::new([200.0, 200.0], [false, false])
}

const FEEDS: [Feed; 3] = [Feed(3000.0), Feed(2400.0), Feed(600.0)];

fn size(v: f64) -> [Millimetres; 2] {
    [Millimetres(v), Millimetres(v)]
}

fn pattern_from(at: [f64; 3], side: f64) -> Vec<Leg> {
    test_pattern(
        at,
        size(side),
        PatternAxes::Xy,
        Some(&travel()),
        FEEDS,
        None,
    )
}

fn fast_rig() -> Rig {
    rig_with(GrblSettings::default(), &PRE, 0.2)
}

fn fast_laser() -> Rig {
    let mut s = GrblSettings::default();
    s.set(32, "1").unwrap();
    rig_with(s, &PRE, 0.2)
}

fn slow_rig() -> Rig {
    rig_with(GrblSettings::default(), &PRE, 0.004)
}

fn first_jog(r: &Rig, mark: usize) {
    until_real(|| {
        lines_after(&r.machine.bytes(), mark)
            .iter()
            .any(|l| l.starts_with("$J="))
    });
}

fn axis_words(line: &str) -> Vec<(char, f64)> {
    line.split_whitespace()
        .filter_map(|w| {
            let c = w.chars().next()?;
            if matches!(c, 'X' | 'Y' | 'Z') {
                w[1..].parse::<f64>().ok().map(|v| (c, v))
            } else {
                None
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------
// (c) The pattern as the connector's jog lines.

/// On a laser the pattern's lines have no Z word and no spindle word, the spindle is off before the
/// first line (`M5`), every jog line stays inside the travel and the head ends where it began.
#[test]
fn s4b_c03_c13_laser_pattern_is_xy_only_spindle_off_inside_the_travel_and_ends_at_the_start() {
    let mut r = fast_laser();
    let at = status(&mut r.app).at.unwrap();
    assert!(near(at, [-30.0, -20.0, -100.0]), "{at:?}");
    let legs = pattern_from(at, 30.0);
    assert!(legs.iter().all(|l| l.z.is_none()), "a Z leg on a laser");
    let mark = r.machine.bytes().len();
    run_path(&mut r.app, legs.clone()).unwrap();
    idle(&mut r.app);
    let lines = lines_after(&r.machine.bytes(), mark);
    let jogs = jog_lines(&lines);
    assert_eq!(jogs.len(), legs.len(), "one jog line per leg");
    let first = lines.iter().position(|l| l.starts_with("$J=")).unwrap();
    assert!(
        lines[..first].iter().any(|l| l.starts_with("M5")),
        "no M5 before the first jog line: {lines:?}"
    );
    for l in &lines {
        assert!(
            !l.contains("M3") && !l.contains("M4") && !l.contains("S1"),
            "spindle on in {l}"
        );
    }
    for j in &jogs {
        assert!(!j.contains('Z'), "Z in {j}");
        for (c, v) in axis_words(j) {
            assert!(
                matches!(c, 'X' | 'Y') && (-200.0..=0.0).contains(&v),
                "{j}: {c}{v} outside the travel"
            );
        }
    }
    assert!(near(r.machine.pos(), at), "{:?}", r.machine.pos());
}

/// From every corner and the middle, with typed sizes up to far larger than the travel, every leg
/// stays inside the travel box; the pattern ends at the start; Z only moves in the lift.
#[test]
fn s4b_c03_pattern_stays_inside_the_travel_from_every_start_and_size() {
    let w = travel();
    let starts = [
        [0.0, 0.0],
        [-200.0, 0.0],
        [0.0, -200.0],
        [-200.0, -200.0],
        [-100.0, -100.0],
        [-0.5, -199.5],
        [-199.0, -1.0],
    ];
    let sizes = [
        0.0, 0.5, 1.0, 1.5, 10.0, 50.0, 199.0, 200.0, 250.0, 1e6, -50.0,
    ];
    for s in starts {
        for side in sizes {
            for top in [None, Some(Millimetres(-1.0))] {
                let legs = test_pattern(
                    [s[0], s[1], -40.0],
                    size(side),
                    PatternAxes::Xy,
                    Some(&w),
                    FEEDS,
                    top,
                );
                for (i, l) in legs.iter().enumerate() {
                    for v in [l.x, l.y].into_iter().flatten() {
                        assert!((-200.0 - 1e-9..=1e-9).contains(&v.0), "{s:?} {side}: {v:?}");
                    }
                    if let Some(z) = l.z {
                        assert!(i == 0 && top.is_some(), "Z outside the lift");
                        assert!(l.x.is_none() && l.y.is_none());
                        assert_eq!(z.0, -1.0);
                    }
                    assert!(l.feed.0 > 0.0 && l.feed.0.is_finite());
                }
                if !legs.is_empty() {
                    let xs: Vec<f64> = legs.iter().filter_map(|l| l.x).map(|m| m.0).collect();
                    let ys: Vec<f64> = legs.iter().filter_map(|l| l.y).map(|m| m.0).collect();
                    assert!((xs.last().unwrap() - s[0]).abs() < 1e-9, "ends off X");
                    assert!((ys.last().unwrap() - s[1]).abs() < 1e-9, "ends off Y");
                    assert!(legs.iter().any(|l| l.x.is_some() && l.y.is_some()));
                }
            }
        }
    }
}

/// No travel box: still no Z without a top; a Z pattern stays inside Z's travel, never above the
/// start, and ends at the start.
#[test]
fn s4b_c03_no_z_without_a_known_top_and_a_z_run_stays_inside_z_travel() {
    let legs = test_pattern(
        [-10.0, -10.0, -30.0],
        size(50.0),
        PatternAxes::Xy,
        None,
        FEEDS,
        None,
    );
    assert!(!legs.is_empty());
    assert!(legs.iter().all(|l| l.z.is_none()));
    let tb = TravelBox {
        z: Some([-80.0, 0.0]),
        ..travel()
    };
    for (z0, side) in [
        (-1.0, 50.0),
        (-70.0, 50.0),
        (-79.5, 5.0),
        (0.0, 1000.0),
        (-40.0, 0.0),
    ] {
        let legs = test_pattern(
            [-5.0, -5.0, z0],
            [Millimetres(side), Millimetres(side)],
            PatternAxes::Z,
            Some(&tb),
            FEEDS,
            None,
        );
        for l in &legs {
            assert!(l.x.is_none() && l.y.is_none(), "XY in a Z pattern");
            let z = l.z.unwrap().0;
            assert!((-80.0 - 1e-9..=1e-9).contains(&z), "{z0}: {z}");
            assert!(z <= z0 + 1e-9, "above the start: {z} > {z0}");
        }
        if let Some(l) = legs.last() {
            assert!((l.z.unwrap().0 - z0).abs() < 1e-9, "ends off the start");
        }
    }
}

/// On the wire, a mill with a Z lift: the first jog line is Z only to the top and no later line
/// moves Z; XY ends at the start.
#[test]
fn s4b_c03_mill_pattern_lifts_z_first_then_moves_xy_only() {
    let mut r = fast_rig();
    let at = status(&mut r.app).at.unwrap();
    let legs = test_pattern(
        at,
        size(20.0),
        PatternAxes::Xy,
        Some(&travel()),
        FEEDS,
        Some(Millimetres(-1.0)),
    );
    let mark = r.machine.bytes().len();
    run_path(&mut r.app, legs).unwrap();
    idle(&mut r.app);
    let jogs = jog_lines(&lines_after(&r.machine.bytes(), mark));
    assert!(
        jogs[0].contains("Z-1.000") && !jogs[0].contains('X'),
        "{}",
        jogs[0]
    );
    for j in &jogs[1..] {
        assert!(!j.contains('Z'), "{j}");
    }
    let p = r.machine.pos();
    assert!(
        (p[0] - at[0]).abs() < 0.02 && (p[1] - at[1]).abs() < 0.02,
        "{p:?}"
    );
    assert!((p[2] - (-1.0)).abs() < 0.02, "{p:?}");
}

// ---------------------------------------------------------------------------------------------
// (c) Ends of the path: Stop, connection, dead man, Hold; and a member.

fn assert_ended_with_cancel(machine: &Machine, mark: usize) {
    until_real(|| !machine.grbl.lock().unwrap().moving());
    let there = machine.pos();
    std::thread::sleep(Duration::from_millis(300));
    assert!(near(machine.pos(), there), "the head kept moving");
    assert_cancel_is_final(&machine.bytes(), mark);
}

fn running_pattern(r: &mut Rig) -> usize {
    let at = status(&mut r.app).at.unwrap();
    let legs = pattern_from(at, 50.0);
    let mark = r.machine.bytes().len();
    r.app.send(&Message::MovePath { legs }).unwrap();
    first_jog(r, mark);
    let _ = r.app.send(&Message::JogKeep);
    mark
}

#[test]
fn s4b_c09_stop_ends_the_pattern_with_0x85_and_no_further_line() {
    let mut r = slow_rig();
    let mark = running_pattern(&mut r);
    r.app.send(&Message::Stop).unwrap();
    assert_ended_with_cancel(&r.machine, mark);
    until_real(|| status(&mut r.app).state == State::Idle);
    assert!(
        !r.machine.bytes()[mark..].contains(&0x18),
        "a reset for a jog stop"
    );
}

#[test]
fn s4b_c09_the_holders_connection_closing_ends_the_pattern() {
    let mut r = slow_rig();
    let mark = running_pattern(&mut r);
    let Rig { machine, app, .. } = r;
    drop(app);
    until_real(|| machine.bytes()[mark..].contains(&CANCEL));
    assert_ended_with_cancel(&machine, mark);
}

#[test]
fn s4b_c09_dead_man_loss_ends_the_pattern_within_two_seconds() {
    let mut r = slow_rig();
    let at = status(&mut r.app).at.unwrap();
    let mark = r.machine.bytes().len();
    r.app
        .send(&Message::MovePath {
            legs: pattern_from(at, 50.0),
        })
        .unwrap();
    first_jog(&r, mark);
    let t = Instant::now();
    until_real(|| r.machine.bytes()[mark..].contains(&CANCEL));
    assert!(t.elapsed() < Duration::from_secs(2), "{:?}", t.elapsed());
    assert_ended_with_cancel(&r.machine, mark);
}

/// A Hold or an Alarm (reset) report ends it: within 3 s the connector no longer reports Jogging,
/// sends `0x85`, no jog line follows although the keep-alive keeps coming, and a cycle start
/// afterwards moves nothing (no pending motion). Every case is run and every failure collected.
#[test]
fn s4b_c09_a_hold_or_alarm_report_ends_the_pattern_and_no_jog_line_follows() {
    let mut failures = Vec::new();
    for how in ["hold", "reset"] {
        let mut r = slow_rig();
        let start = running_pattern(&mut r);
        {
            let mut g = r.machine.grbl.lock().unwrap();
            match how {
                "hold" => g.receive(b"!"),
                "reset" => g.receive(&[0x18]),
                _ => g.receive(b"\x84"),
            }
        }
        let t0 = Instant::now();
        let mut ended = false;
        while t0.elapsed() < Duration::from_secs(3) {
            let _ = r.app.send(&Message::JogKeep);
            if status(&mut r.app).state != State::Jogging {
                ended = true;
                break;
            }
        }
        if !ended {
            failures.push(format!(
                "{how}: still Jogging 3 s after the report, 0x85 sent: {}, head at {:?}, moving {}",
                r.machine.bytes()[start..].contains(&CANCEL),
                r.machine.pos(),
                r.machine.grbl.lock().unwrap().moving()
            ));
            continue;
        }
        let marked = r.machine.bytes().len();
        let until = Instant::now() + Duration::from_millis(1000);
        while Instant::now() < until {
            let _ = r.app.send(&Message::JogKeep);
            let _ = r.app.try_recv(Instant::now() + Duration::from_millis(40));
        }
        let later = lines_after(&r.machine.bytes(), marked);
        if !jog_lines(&later).is_empty() {
            failures.push(format!("{how}: jog lines after the end: {later:?}"));
        }
        let stands = r.machine.pos();
        r.machine.grbl.lock().unwrap().receive(b"~");
        std::thread::sleep(Duration::from_millis(600));
        let p = r.machine.pos();
        let moved = ((p[0] - stands[0]) * (p[0] - stands[0])
            + (p[1] - stands[1]) * (p[1] - stands[1]))
            .sqrt();
        if moved >= 1.0 {
            failures.push(format!(
                "{how}: pending motion ran on, {moved} mm; 0x85 sent: {}, moving at the end: {}",
                r.machine.bytes()[start..].contains(&CANCEL),
                r.machine.grbl.lock().unwrap().moving()
            ));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A member's `MovePath` and settings Write are `OwnerRequired` with zero bytes; no state change.
#[test]
fn s4b_c05_a_member_gets_owner_required_and_zero_bytes_for_write_and_pattern() {
    let mut r = fast_rig();
    let at = status(&mut r.app).at.unwrap();
    let before = read(&mut r.app);
    let mark = r.machine.bytes().len();
    let m = write(&mut r.member, level_rows("3000", "250"));
    assert_eq!(code(&m), ErrorCode::OwnerRequired);
    r.member
        .send(&Message::MovePath {
            legs: pattern_from(at, 30.0),
        })
        .unwrap();
    let m = next(&mut r.member, |m| matches!(m, Message::Error { .. }));
    assert_eq!(code(&m), ErrorCode::OwnerRequired);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(lines_after(&r.machine.bytes(), mark), Vec::<String>::new());
    assert_eq!(read(&mut r.app), before);
    assert!(near(r.machine.pos(), at));
    assert!(
        !r.svc.file("admin.log").contains("$110"),
        "a refused member write was logged"
    );
}

/// While a job runs neither a level write nor the pattern reaches the controller.
#[test]
fn s4b_c04_nothing_runs_while_a_job_runs() {
    let mut r = fast_laser();
    let job = "G21\nG90\nG0 X0 Y0\nM4 S0\nG1 X-5 Y-5 F100 S500\nM5\n".repeat(40);
    let id = uuid::Uuid::from_u128(9);
    r.app
        .send(&Message::SubmitJob {
            job_id: id,
            name: "j.gcode".into(),
            kind: curvyo_connector_core::JobKind::Job,
            dialect: curvyo_connector_core::Dialect::Gcode,
            mode: Some(curvyo_connector_core::JobMode::Laser),
            bytes: job.len() as u64,
            sha256: sha256_hex(&job),
            step_um: None,
            tools: Vec::new(),
            looped: false,
            replaces: None,
        })
        .unwrap();
    r.app
        .send(&Message::JobChunk {
            job_id: id,
            index: 0,
            text: job.clone(),
        })
        .unwrap();
    until_real(|| status(&mut r.app).state == State::Ready);
    r.app.send(&Message::Start { job_id: id }).unwrap();
    until_real(|| status(&mut r.app).state == State::Running);
    let mark = r.machine.bytes().len();
    let w = write(&mut r.app, level_rows("3000", "250"));
    r.app
        .send(&Message::MovePath {
            legs: pattern_from([-30.0, -20.0, -100.0], 20.0),
        })
        .unwrap();
    let m = next(&mut r.app, |m| matches!(m, Message::Error { .. }));
    assert!(matches!(m, Message::Error { .. }));
    std::thread::sleep(Duration::from_millis(300));
    let new = lines_after(&r.machine.bytes(), mark);
    assert!(
        !new.iter()
            .any(|l| l.starts_with("$J=") || l.starts_with("$11") || l.starts_with("$12")),
        "a test-run byte went out while the job ran: {new:?}"
    );
    let refused = match &w {
        Message::Error { .. } => true,
        Message::SettingsWritten { results, .. } => results
            .iter()
            .all(|x| !matches!(x.outcome, WriteOutcome::Written)),
        _ => false,
    };
    assert!(refused, "the level write was taken while a job runs: {w:?}");
    r.app.send(&Message::Stop).unwrap();
}

fn sha256_hex(text: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

// ---------------------------------------------------------------------------------------------
// (b) The Write path.

/// A level goes out as exactly its rows, one `admin.log` line per written row with the old value;
/// a locked row sends zero bytes and has no write line.
#[test]
fn s4b_c06_a_level_is_its_rows_alone_one_log_line_each_and_a_locked_row_is_skipped() {
    let mut r = fast_rig();
    let before = read(&mut r.app);
    let mut c = ctl(&r);
    lock(&mut c, &[111]);
    let mark = r.machine.bytes().len();
    let res = outcomes(write(&mut r.app, level_rows("3000", "250")));
    let by = |k: &str| res.iter().find(|(n, _)| n == k).unwrap().1.clone();
    assert_eq!(by("$111"), WriteOutcome::Locked);
    for k in ["$110", "$120", "$121"] {
        assert_eq!(by(k), WriteOutcome::Written, "{k}");
    }
    let sent = setting_lines(&r.machine.bytes(), mark);
    assert_eq!(sent.len(), 3, "{sent:?}");
    assert!(!sent.iter().any(|l| l.starts_with("$111")), "{sent:?}");
    assert!(sent.iter().any(|l| l.starts_with("$110=3000")), "{sent:?}");
    assert!(sent.iter().any(|l| l.starts_with("$120=250")), "{sent:?}");
    let old111: f64 = before.get(&key(111)).unwrap().to_string().parse().unwrap();
    assert_eq!(controller_values(&r, &[111]), [old111]);
    until(|| r.svc.file("admin.log").contains("$121"));
    let log = r.svc.file("admin.log");
    for n in [110_u16, 120, 121] {
        let k = format!("${n}");
        let lines: Vec<&str> = log.lines().filter(|l| l.contains(&k)).collect();
        assert_eq!(lines.len(), 1, "{k}: {log}");
        assert!(
            lines[0].contains(&before.get(&key(n)).unwrap().to_string()),
            "old value of {k} missing: {}",
            lines[0]
        );
    }
    assert!(
        log.lines()
            .filter(|l| l.contains("$111"))
            .all(|l| l.to_lowercase().contains("lock") && !l.contains("3000")),
        "a locked row was logged as a write: {log}"
    );
}

/// A level then the restore: the controller holds the level after the first write and the earlier
/// values after the second, which is the same Write path (log lines for the restore too).
#[test]
fn s4b_c09_a_level_then_a_restore_write_puts_the_earlier_values_back_through_the_write_path() {
    let mut r = fast_rig();
    let before = controller_values(&r, &XY_KEYS);
    outcomes(write(&mut r.app, level_rows("3000", "250")));
    assert_eq!(
        controller_values(&r, &XY_KEYS),
        [3000.0, 3000.0, 250.0, 250.0]
    );
    let mark = r.machine.bytes().len();
    let res = outcomes(write(&mut r.app, restore_rows(&before)));
    assert!(
        res.iter().all(|(_, o)| *o == WriteOutcome::Written),
        "{res:?}"
    );
    assert_eq!(controller_values(&r, &XY_KEYS), before);
    assert_eq!(setting_lines(&r.machine.bytes(), mark).len(), 4);
    until(|| {
        r.svc
            .file("admin.log")
            .lines()
            .filter(|l| l.contains("$110"))
            .count()
            == 2
    });
}

/// A restore over a lock set in between skips that row (zero bytes for it) and says Locked.
#[test]
fn s4b_c10_a_restore_respects_a_lock_set_in_between() {
    let mut r = fast_rig();
    let before = controller_values(&r, &XY_KEYS);
    outcomes(write(&mut r.app, level_rows("3000", "250")));
    let mut c = ctl(&r);
    lock(&mut c, &[120]);
    let mark = r.machine.bytes().len();
    let res = outcomes(write(&mut r.app, restore_rows(&before)));
    assert!(
        res.contains(&("$120".to_owned(), WriteOutcome::Locked)),
        "{res:?}"
    );
    assert!(
        !setting_lines(&r.machine.bytes(), mark)
            .iter()
            .any(|l| l.starts_with("$120"))
    );
    assert_eq!(controller_values(&r, &[120]), [250.0]);
}

// ---------------------------------------------------------------------------------------------
// (d), (e) The sequences the app drives, end to end on the virtual GRBL.

/// Level, pattern, Stop: the cancel is final; then the restore Write brings the earlier values
/// back, after the `0x85`, and nothing moves afterwards.
#[test]
fn s4b_c09_stop_at_level_two_then_restore_leaves_the_earlier_values_and_no_pending_motion() {
    let mut r = slow_rig();
    let before = controller_values(&r, &XY_KEYS);
    outcomes(write(&mut r.app, level_rows("3000", "250")));
    outcomes(write(&mut r.app, level_rows("3750", "312")));
    assert_eq!(
        controller_values(&r, &XY_KEYS),
        [3750.0, 3750.0, 312.0, 312.0]
    );
    let mark = running_pattern(&mut r);
    r.app.send(&Message::Stop).unwrap();
    assert_ended_with_cancel(&r.machine, mark);
    until_real(|| status(&mut r.app).state == State::Idle);
    let at = r.machine.bytes().len();
    outcomes(write(&mut r.app, restore_rows(&before)));
    assert_eq!(
        controller_values(&r, &XY_KEYS),
        before,
        "the earlier values"
    );
    let bytes = r.machine.bytes();
    let cancel_at = mark + bytes[mark..].iter().position(|b| *b == CANCEL).unwrap();
    assert!(cancel_at < at, "the restore came before the cancel");
    assert!(
        jog_lines(&lines_after(&bytes, at)).is_empty(),
        "motion after the restore"
    );
    let p = r.machine.pos();
    r.machine.grbl.lock().unwrap().receive(b"~");
    std::thread::sleep(Duration::from_millis(400));
    assert!(near(r.machine.pos(), p));
}

/// Keep: the level's values are what the controller holds; the connector writes nothing more.
#[test]
fn s4b_c07_keep_leaves_the_level_values_and_the_connector_writes_nothing_more() {
    let mut r = fast_rig();
    outcomes(write(&mut r.app, level_rows("3000", "250")));
    let at = status(&mut r.app).at.unwrap();
    run_path(&mut r.app, pattern_from(at, 20.0)).unwrap();
    idle(&mut r.app);
    let mark = r.machine.bytes().len();
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(
        controller_values(&r, &XY_KEYS),
        [3000.0, 3000.0, 250.0, 250.0]
    );
    assert!(setting_lines(&r.machine.bytes(), mark).is_empty());
}

/// Connection loss mid-run: the head is cancelled, nothing is restored by itself, the last level
/// stays, and after the reconnect an owner's Write of the earlier values puts them back.
#[test]
fn s4b_c10_a_lost_connection_restores_nothing_and_a_reconnect_can_restore() {
    let mut r = slow_rig();
    let before = controller_values(&r, &XY_KEYS);
    outcomes(write(&mut r.app, level_rows("3000", "250")));
    let mark = running_pattern(&mut r);
    r.app.close();
    until_real(|| r.machine.bytes()[mark..].contains(&CANCEL));
    assert_ended_with_cancel(&r.machine, mark);
    let mut again = r.svc.login(&r.token);
    until_real(|| status(&mut again).state == State::Idle);
    std::thread::sleep(Duration::from_millis(500));
    assert!(
        setting_lines(&r.machine.bytes(), mark).is_empty(),
        "the connector wrote by itself: {:?}",
        setting_lines(&r.machine.bytes(), mark)
    );
    assert_eq!(
        controller_values(&r, &XY_KEYS),
        [3000.0, 3000.0, 250.0, 250.0]
    );
    let res = outcomes(write(&mut again, restore_rows(&before)));
    assert!(
        res.iter().all(|(_, o)| *o == WriteOutcome::Written),
        "{res:?}"
    );
    assert_eq!(controller_values(&r, &XY_KEYS), before);
}

/// (f) The mill's groups: X Y rows and Z rows go as separate Writes; neither touches the other's
/// controller values; a Z pattern moves Z only and ends at the start.
#[test]
fn s4b_c03_c06_mill_axis_groups_are_written_separately() {
    let mut r = fast_rig();
    let before = controller_values(&r, &[110, 111, 112, 120, 121, 122]);
    let mark = r.machine.bytes().len();
    outcomes(write(&mut r.app, level_rows("750", "30")));
    assert_eq!(controller_values(&r, &[112, 122]), [before[2], before[5]]);
    let z_mark = r.machine.bytes().len();
    outcomes(write(&mut r.app, vec![row(112, "400"), row(122, "20")]));
    let z_lines = setting_lines(&r.machine.bytes(), z_mark);
    assert_eq!(z_lines.len(), 2, "{z_lines:?}");
    assert!(
        z_lines
            .iter()
            .all(|l| l.starts_with("$112") || l.starts_with("$122"))
    );
    assert_eq!(setting_lines(&r.machine.bytes(), mark).len(), 6);
    assert_eq!(
        controller_values(&r, &[110, 111, 120, 121]),
        [750.0, 750.0, 30.0, 30.0]
    );
    let tb = TravelBox {
        z: Some([-200.0, 0.0]),
        ..travel()
    };
    let at = status(&mut r.app).at.unwrap();
    let legs = test_pattern(at, size(20.0), PatternAxes::Z, Some(&tb), FEEDS, None);
    assert!(!legs.is_empty());
    let m = r.machine.bytes().len();
    run_path(&mut r.app, legs).unwrap();
    idle(&mut r.app);
    for j in jog_lines(&lines_after(&r.machine.bytes(), m)) {
        assert!(
            j.contains('Z') && !j.contains('X') && !j.contains('Y'),
            "{j}"
        );
    }
    assert!(near(r.machine.pos(), at), "{:?}", r.machine.pos());
}

fn until(mut condition: impl FnMut() -> bool) {
    until_real(&mut condition);
}
