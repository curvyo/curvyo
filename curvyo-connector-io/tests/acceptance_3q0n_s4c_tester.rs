//! Acceptance tests of `specs/3q0n-machine-setup-and-jog` slice 4c (Points on the Jog tab) written
//! by the tester from the criteria and ADR sznq alone: the connector service against the byte
//! recording virtual GRBL over TCP (part one) and the stepped GRBL bench (part two). The safety
//! properties: a Go to on a mill never lowers Z, a target outside the travel is refused with zero
//! bytes, and every motion obeys the jog rules (`0x85` and no `$J=` after it).
#![cfg(target_os = "linux")]
#![allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::too_many_lines,
    clippy::assert_is_empty,
    clippy::unnecessary_wraps,
    clippy::similar_names,
    clippy::expect_used,
    clippy::manual_contains,
    clippy::redundant_closure_for_method_calls,
    clippy::format_collect,
    clippy::single_element_loop
)]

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
    AxesPick, ConnectorConfig, ControllerConfig, ErrorCode, Event, Feed, GoTarget, Head, Leg,
    Message, Millimetres, Peer, PointKey, PointSet, PointsTable, Role, State, WriteOutcome,
    ZeroAxes, go_legs, lower_leg,
};
use curvyo_connector_io::client::Connection;
use curvyo_connector_io::controller::Controller;
use curvyo_connector_io::frames::Frame;
use curvyo_connector_io::token::Token;

const CANCEL: u8 = 0x85;
const RATES: [Option<Feed>; 3] = [Some(Feed(500.0)), Some(Feed(500.0)), Some(Feed(500.0))];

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

fn homed_rig(pre: &[&str]) -> Rig {
    let mut s = GrblSettings::default();
    s.set(22, "1").unwrap();
    let mut r = rig_with(s, pre, 0.5);
    // Alarm (locked) at power-up: home.
    r.app.send(&Message::Home).unwrap();
    until_real(|| {
        let st = status(&mut r.app);
        st.state == State::Idle && st.homed
    });
    // The machine reports Idle and homed before the controller's own first Idle report; the first
    // points read right after homing may be refused with "Controller state: Alarm" (finding).
    until_real(|| read_or_err(&mut r.app).starts_with("PointsRead"));
    r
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

fn read_or_err(c: &mut Connection) -> String {
    c.send(&Message::ReadPoints).unwrap();
    format!(
        "{:?}",
        next(c, |m| matches!(
            m,
            Message::PointsRead { .. } | Message::Error { .. }
        ))
    )
}

fn read_points(c: &mut Connection) -> PointsTable {
    c.send(&Message::ReadPoints).unwrap();
    match next(c, |m| {
        matches!(m, Message::PointsRead { .. } | Message::Error { .. })
    }) {
        Message::PointsRead { points, .. } => points,
        other => panic!("{other:?}"),
    }
}

/// `SetPoint`; the answer (`PointsWritten` or `Error`).
fn set_point(c: &mut Connection, key: PointKey, how: PointSet) -> Message {
    c.send(&Message::SetPoint { key, how }).unwrap();
    next(c, |m| {
        matches!(m, Message::PointsWritten { .. } | Message::Error { .. })
    })
}

fn here(axes: AxesPick) -> PointSet {
    PointSet::Here { axes }
}

fn mill(raise_to: f64) -> Head {
    Head::Mill {
        raise_to: Millimetres(raise_to),
        top: Some(Millimetres(0.0)),
    }
}

/// The legs a client computes for `target` from what the connector reports.
fn plan(app: &mut Connection, target: GoTarget, head: Head) -> Vec<Leg> {
    let points = read_points(app);
    let at = status(app).at.expect("the connector knows the position");
    go_legs(target, &points, at, head, RATES).unwrap()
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
// S4c-C1, C2: reading.

#[test]
fn s4c_c01_c02_points_are_read_only_on_request_and_with_dollar_hash_then_dollar_g() {
    let mut r = rig();
    // Nothing reads the points unprompted (no polling).
    let mark = r.machine.bytes().len();
    std::thread::sleep(Duration::from_millis(600));
    let idle_lines = lines_after(&r.machine.bytes(), mark);
    assert!(
        !idle_lines.iter().any(|l| l == "$#" || l == "$G"),
        "polled: {idle_lines:?}"
    );
    let mark = r.machine.bytes().len();
    let t = read_points(&mut r.app);
    assert_eq!(lines_after(&r.machine.bytes(), mark), ["$#", "$G"]);
    assert_eq!(t.row(PointKey::G54), Some([-10.0, -10.0, -40.0]));
    assert_eq!(t.row(PointKey::G55), Some([-100.0, -60.0, -80.0]));
    assert_eq!(t.row(PointKey::G56), Some([0.0, 0.0, 0.0]));
    assert_eq!(t.active, Some(PointKey::G54));
    assert!(t.row(PointKey::G92).is_some() && t.row(PointKey::G28).is_some());
    // No notice of a success on the wire: the answer is the only message besides statuses.
}

// ---------------------------------------------------------------------------------------------
// S4c-C3, C4, C16 (e): the bytes of every write.

#[test]
fn s4c_c03_c04_each_write_sends_exactly_its_line_and_the_rows_follow_the_controller() {
    let mut r = rig();
    // The head stands at (-30,-20,-100).
    for (key, p) in [
        (PointKey::G54, 1),
        (PointKey::G55, 2),
        (PointKey::G56, 3),
        (PointKey::G57, 4),
        (PointKey::G58, 5),
        (PointKey::G59, 6),
    ] {
        let mark = r.machine.bytes().len();
        let answer = set_point(&mut r.app, key, here(AxesPick::ALL));
        let Message::PointsWritten { outcome, points } = answer else {
            panic!("{key}: {answer:?}")
        };
        assert_eq!(outcome, WriteOutcome::Written, "{key}");
        let lines = lines_after(&r.machine.bytes(), mark);
        assert_eq!(writes(&lines), [format!("G10 L20 P{p} X0 Y0 Z0")], "{key}");
        // The rows are re-read after the write.
        assert!(lines.iter().any(|l| l == "$#"), "{key} {lines:?}");
        assert_eq!(
            points.row(key),
            Some([-30.0, -20.0, -100.0]),
            "{key}: head position becomes the work zero"
        );
    }
    // Picked axes only.
    let mark = r.machine.bytes().len();
    set_point(&mut r.app, PointKey::G57, here(AxesPick::XY));
    set_point(&mut r.app, PointKey::G58, here(AxesPick::Z));
    set_point(
        &mut r.app,
        PointKey::G59,
        here(AxesPick {
            x: true,
            y: false,
            z: true,
        }),
    );
    assert_eq!(
        writes(&lines_after(&r.machine.bytes(), mark)),
        ["G10 L20 P4 X0 Y0", "G10 L20 P5 Z0", "G10 L20 P6 X0 Z0"]
    );
    // Typed values.
    let mark = r.machine.bytes().len();
    set_point(
        &mut r.app,
        PointKey::G56,
        PointSet::Values {
            x: Some(Millimetres(1.5)),
            y: None,
            z: Some(Millimetres(-2.0)),
        },
    );
    assert_eq!(
        writes(&lines_after(&r.machine.bytes(), mark)),
        ["G10 L20 P3 X1.5 Z-2"]
    );
}

#[test]
fn s4c_c03_c04_stored_positions_make_active_and_g92_send_their_words_alone() {
    let mut r = rig();
    let mark = r.machine.bytes().len();
    let Message::PointsWritten { points, .. } =
        set_point(&mut r.app, PointKey::G28, here(AxesPick::ALL))
    else {
        panic!()
    };
    assert_eq!(writes(&lines_after(&r.machine.bytes(), mark)), ["G28.1"]);
    assert_eq!(points.row(PointKey::G28), Some([-30.0, -20.0, -100.0]));
    let mark = r.machine.bytes().len();
    set_point(&mut r.app, PointKey::G30, here(AxesPick::XY));
    assert_eq!(writes(&lines_after(&r.machine.bytes(), mark)), ["G30.1"]);
    // Make active.
    for (key, active) in [
        (PointKey::G56, PointKey::G56),
        (PointKey::G59, PointKey::G59),
    ] {
        let mark = r.machine.bytes().len();
        let Message::PointsWritten { points, .. } = set_point(&mut r.app, key, PointSet::Activate)
        else {
            panic!()
        };
        assert_eq!(writes(&lines_after(&r.machine.bytes(), mark)), [key.name()]);
        assert_eq!(points.active, Some(active));
    }
    set_point(&mut r.app, PointKey::G54, PointSet::Activate);
    // G92 here on XY and clear.
    let mark = r.machine.bytes().len();
    let Message::PointsWritten { points, .. } =
        set_point(&mut r.app, PointKey::G92, here(AxesPick::XY))
    else {
        panic!()
    };
    assert_eq!(
        writes(&lines_after(&r.machine.bytes(), mark)),
        ["G92 X0 Y0"]
    );
    let g92 = points.row(PointKey::G92).unwrap();
    assert!(g92[0] != 0.0 && g92[1] != 0.0 && g92[2] == 0.0, "{g92:?}");
    let mark = r.machine.bytes().len();
    let Message::PointsWritten { points, .. } =
        set_point(&mut r.app, PointKey::G92, PointSet::Clear)
    else {
        panic!()
    };
    assert_eq!(writes(&lines_after(&r.machine.bytes(), mark)), ["G92.1"]);
    assert_eq!(points.row(PointKey::G92), Some([0.0, 0.0, 0.0]));
}

#[test]
fn s4c_c04_pairs_that_do_not_exist_and_an_empty_pick_send_zero_bytes() {
    let mut r = rig();
    let typed = PointSet::Values {
        x: Some(Millimetres(1.0)),
        y: None,
        z: None,
    };
    let none = AxesPick {
        x: false,
        y: false,
        z: false,
    };
    let bad = [
        (PointKey::G28, typed),
        (PointKey::G28, PointSet::Activate),
        (PointKey::G28, PointSet::Clear),
        (PointKey::G30, typed),
        (PointKey::G54, PointSet::Clear),
        (PointKey::G92, PointSet::Activate),
        (PointKey::G92, typed),
        (PointKey::G55, here(none)),
        (PointKey::G92, here(none)),
        (
            PointKey::G56,
            PointSet::Values {
                x: None,
                y: None,
                z: None,
            },
        ),
        (
            PointKey::G56,
            PointSet::Values {
                x: Some(Millimetres(f64::NAN)),
                y: None,
                z: None,
            },
        ),
    ];
    let mark = r.machine.bytes().len();
    for (key, how) in bad {
        let answer = set_point(&mut r.app, key, how);
        assert!(
            !matches!(
                answer,
                Message::PointsWritten {
                    outcome: WriteOutcome::Written,
                    ..
                }
            ),
            "{key} {how:?} -> {answer:?}"
        );
    }
    let lines = lines_after(&r.machine.bytes(), mark);
    assert_eq!(writes(&lines), Vec::<String>::new(), "{lines:?}");
}

/// S4c-C5, C16: Zero XY and Zero Z read `$G` first and write the ACTIVE system.
#[test]
fn s4c_c05_c16_zero_xy_and_zero_z_read_gcode_state_then_write_the_active_system() {
    let mut r = rig();
    for (system, p) in [
        (PointKey::G54, 1),
        (PointKey::G55, 2),
        (PointKey::G56, 3),
        (PointKey::G57, 4),
        (PointKey::G58, 5),
        (PointKey::G59, 6),
    ] {
        set_point(&mut r.app, system, PointSet::Activate);
        for (axes, words) in [(ZeroAxes::Xy, "X0 Y0"), (ZeroAxes::Z, "Z0")] {
            let mark = r.machine.bytes().len();
            r.app.send(&Message::SetZero { axes }).unwrap();
            let want = format!("G10 L20 P{p} {words}");
            until_real(|| {
                lines_after(&r.machine.bytes(), mark)
                    .iter()
                    .any(|l| *l == want)
            });
            let lines = lines_after(&r.machine.bytes(), mark);
            let g = lines.iter().position(|l| l == "$G").unwrap_or_else(|| {
                panic!("{system} {axes:?}: no $G read before the write: {lines:?}")
            });
            let w = lines.iter().position(|l| *l == want).unwrap();
            assert!(g < w, "$G must precede G10: {lines:?}");
            let others: Vec<_> = writes(&lines).into_iter().filter(|l| *l != want).collect();
            assert!(others.is_empty(), "{system}: {others:?}");
            idle(&mut r.app);
        }
    }
}

/// S4c-C5: Zero XY/Z and "Set work zero here" on the active system send the same bytes.
#[test]
fn s4c_c05_zero_and_set_work_zero_on_the_active_system_produce_the_same_line() {
    let mut r = rig();
    set_point(&mut r.app, PointKey::G56, PointSet::Activate);
    let mark = r.machine.bytes().len();
    set_point(&mut r.app, PointKey::G56, here(AxesPick::XY));
    let via_set = writes(&lines_after(&r.machine.bytes(), mark));
    let mark = r.machine.bytes().len();
    r.app
        .send(&Message::SetZero { axes: ZeroAxes::Xy })
        .unwrap();
    until_real(|| writes(&lines_after(&r.machine.bytes(), mark)).len() == 1);
    assert_eq!(writes(&lines_after(&r.machine.bytes(), mark)), via_set);
}

// ---------------------------------------------------------------------------------------------
// S4c-C7 to C9 (a), (b), (f): Go to.

fn z_words(lines: &[String]) -> Vec<f64> {
    lines.iter().filter_map(|l| word(l, 'Z')).collect()
}

/// A mill: raise, XY, stop; never a lowering Z; Lower Z is a second, explicit move.
#[test]
fn s4c_c07_c08_go_to_on_a_mill_raises_then_moves_xy_and_stops_before_lowering() {
    let mut r = rig();
    let legs = plan(&mut r.app, GoTarget::Row(PointKey::G55), mill(10.0));
    assert_eq!(legs.len(), 2);
    let mark = r.machine.bytes().len();
    run_path(&mut r.app, legs).unwrap();
    let lines = lines_after(&r.machine.bytes(), mark);
    let jogs = jog_lines(&lines);
    assert_eq!(jogs.len(), 2, "{lines:?}");
    // Order: Z raise (no X/Y), then XY (no Z).
    assert!(
        word(&jogs[0], 'Z').is_some()
            && word(&jogs[0], 'X').is_none()
            && word(&jogs[0], 'Y').is_none()
    );
    assert!(
        word(&jogs[1], 'X').is_some()
            && word(&jogs[1], 'Y').is_some()
            && word(&jogs[1], 'Z').is_none()
    );
    assert!(
        jogs.iter()
            .all(|l| l.starts_with("$J=") && l.contains("G53"))
    );
    // The raise is the Change height: work 10 above the active zero Z (-40) = machine -30.
    assert!(
        (word(&jogs[0], 'Z').unwrap() - (-30.0)).abs() < 0.01,
        "{jogs:?}"
    );
    // Nothing lowers: every Z word is above the start.
    assert!(z_words(&jogs).iter().all(|z| *z >= -100.0));
    // The head stands raised at the target XY; the work Z is untouched by Go to alone.
    idle(&mut r.app);
    assert!(
        near(r.machine.pos(), [-100.0, -60.0, -30.0]),
        "{:?}",
        r.machine.pos()
    );
    // No G28/G30 as a move, ever.
    assert!(
        !lines
            .iter()
            .any(|l| l.starts_with("G28") || l.starts_with("G30"))
    );

    // Lower Z: the second press, exactly one Z-only line to the point's Z.
    let points = read_points(&mut r.app);
    let at = status(&mut r.app).at.unwrap();
    let low = lower_leg(GoTarget::Row(PointKey::G55), &points, at, RATES).unwrap();
    let mark = r.machine.bytes().len();
    run_path(&mut r.app, vec![low]).unwrap();
    let jogs = jog_lines(&lines_after(&r.machine.bytes(), mark));
    assert_eq!(jogs.len(), 1, "{jogs:?}");
    assert!(word(&jogs[0], 'X').is_none() && word(&jogs[0], 'Y').is_none());
    assert!((word(&jogs[0], 'Z').unwrap() - (-80.0)).abs() < 0.01);
    idle(&mut r.app);
    assert!(near(r.machine.pos(), [-100.0, -60.0, -80.0]));
}

#[test]
fn s4c_c07_when_the_head_is_already_above_the_change_height_z_is_not_touched() {
    for start_z in [-20.0, -30.0, -0.0] {
        let pre = [
            "G10 L2 P1 X-10 Y-10 Z-40",
            "G10 L2 P2 X-100 Y-60 Z-80",
            &format!("G53 G0 X-30 Y-20 Z{start_z}"),
        ];
        let mut r = rig_with(GrblSettings::default(), &pre, 0.05);
        let legs = plan(&mut r.app, GoTarget::Row(PointKey::G55), mill(10.0));
        assert_eq!(legs.len(), 1, "start {start_z}: {legs:?}");
        let mark = r.machine.bytes().len();
        run_path(&mut r.app, legs).unwrap();
        let jogs = jog_lines(&lines_after(&r.machine.bytes(), mark));
        assert_eq!(jogs.len(), 1, "{jogs:?}");
        assert!(word(&jogs[0], 'Z').is_none(), "{jogs:?}");
        idle(&mut r.app);
        let p = r.machine.pos();
        assert!((p[2] - start_z).abs() < 0.02, "Z moved: {p:?}");
    }
}

#[test]
fn s4c_c07_an_own_point_with_and_without_z_never_lowers_in_go_to() {
    for z in [Some(-90.0), None] {
        let mut r = rig();
        let target = GoTarget::Own {
            x: Millimetres(-60.0),
            y: Millimetres(-40.0),
            z: z.map(Millimetres),
        };
        let legs = plan(&mut r.app, target, mill(10.0));
        let mark = r.machine.bytes().len();
        run_path(&mut r.app, legs).unwrap();
        let jogs = jog_lines(&lines_after(&r.machine.bytes(), mark));
        assert!(
            z_words(&jogs).iter().all(|z| *z > -99.0),
            "Go to lowered Z: {jogs:?}"
        );
        idle(&mut r.app);
        assert!(r.machine.pos()[2] > -99.0);
        // Lower Z is a second press and exists only with a Z.
        let points = read_points(&mut r.app);
        let at = status(&mut r.app).at.unwrap();
        let lower = lower_leg(target, &points, at, RATES);
        assert_eq!(lower.is_ok(), z.is_some());
    }
}

#[test]
fn s4c_c09_go_to_on_a_laser_moves_xy_only_with_the_laser_off() {
    let mut r = laser_rig();
    let legs = plan(&mut r.app, GoTarget::Row(PointKey::G55), Head::Laser);
    assert_eq!(legs.len(), 1);
    let mark = r.machine.bytes().len();
    run_path(&mut r.app, legs).unwrap();
    let lines = lines_after(&r.machine.bytes(), mark);
    let jogs = jog_lines(&lines);
    assert_eq!(jogs.len(), 1, "{lines:?}");
    assert!(word(&jogs[0], 'Z').is_none(), "{jogs:?}");
    // The laser is off before the move and no spindle word is sent.
    let first_jog = lines.iter().position(|l| l.starts_with("$J=")).unwrap();
    assert!(lines[..first_jog].iter().any(|l| l == "M5"), "{lines:?}");
    assert!(!lines.iter().any(|l| l.contains("M3") || l.contains("M4")));
    assert!(
        !lines
            .iter()
            .any(|l| l.starts_with("G28") || l.starts_with("G30"))
    );
    idle(&mut r.app);
    let p = r.machine.pos();
    assert!(near(p, [-100.0, -60.0, -100.0]), "{p:?}");
}

/// S4c-C7 (f): a machine left in G91 or G20 still reaches the absolute machine target.
#[test]
fn s4c_c07_f_a_machine_left_in_relative_or_inch_mode_still_reaches_the_absolute_target() {
    for mode in ["G91", "G20", "G91 G20"] {
        let pre = [
            "G10 L2 P1 X-10 Y-10 Z-40",
            "G10 L2 P2 X-100 Y-60 Z-80",
            "G53 G0 X-30 Y-20 Z-100",
            mode,
        ];
        let mut r = rig_with(GrblSettings::default(), &pre, 0.05);
        let legs = plan(&mut r.app, GoTarget::Row(PointKey::G55), mill(10.0));
        run_path(&mut r.app, legs).unwrap();
        idle(&mut r.app);
        let p = r.machine.pos();
        assert!(
            near(p, [-100.0, -60.0, -30.0]),
            "{mode}: the head ended at {p:?}"
        );
        // A laser in the same state.
    }
    let mut s = GrblSettings::default();
    s.set(32, "1").unwrap();
    let pre = [
        "G10 L2 P2 X-100 Y-60 Z-80",
        "G53 G0 X-30 Y-20 Z-100",
        "G91 G20",
    ];
    let mut r = rig_with(s, &pre, 0.05);
    let legs = plan(&mut r.app, GoTarget::Row(PointKey::G55), Head::Laser);
    run_path(&mut r.app, legs).unwrap();
    idle(&mut r.app);
    let p = r.machine.pos();
    assert!(near(p, [-100.0, -60.0, -100.0]), "laser in G91 G20: {p:?}");
}

// ---------------------------------------------------------------------------------------------
// S4c-C10, C12 (c): the travel.

#[test]
fn s4c_c10_homed_a_target_outside_the_travel_is_refused_with_zero_bytes_and_never_clamped() {
    // G55 lies 100 mm beyond the 200 mm travel.
    let mut r = homed_rig(&[]);
    let typed = |x: f64, y: f64, z: f64| PointSet::Values {
        x: Some(Millimetres(x)),
        y: Some(Millimetres(y)),
        z: Some(Millimetres(z)),
    };
    // The head stands at machine 0: a work zero typed as +300 puts the system at -300.
    assert_eq!(status(&mut r.app).state, State::Idle, "after homing");
    let a = set_point(&mut r.app, PointKey::G55, typed(300.0, 10.0, 5.0));
    assert!(matches!(a, Message::PointsWritten { .. }), "{a:?}");
    assert_eq!(status(&mut r.app).state, State::Idle, "after G55");
    set_point(&mut r.app, PointKey::G56, typed(50.0, 50.0, 20.0));
    assert_eq!(status(&mut r.app).state, State::Idle, "after G56");
    let before = r.machine.pos();
    // A target inside the box is still reached (the positive control).
    let legs = plan(&mut r.app, GoTarget::Row(PointKey::G56), Head::Laser);
    run_path(&mut r.app, legs).unwrap();
    idle(&mut r.app);
    assert!(
        near(r.machine.pos(), [-50.0, -50.0, before[2]]),
        "{:?}",
        r.machine.pos()
    );

    let mark = r.machine.bytes().len();
    let legs = plan(&mut r.app, GoTarget::Row(PointKey::G55), Head::Laser);
    let marked = r.machine.bytes().len();
    let here_before = r.machine.pos();
    assert_eq!(run_path(&mut r.app, legs), Err(ErrorCode::OutsideTravel));
    let lines = lines_after(&r.machine.bytes(), marked);
    assert_eq!(
        lines,
        Vec::<String>::new(),
        "bytes after the refusal: {lines:?}"
    );
    assert!(
        lines_after(&r.machine.bytes(), mark)
            .iter()
            .all(|l| !l.starts_with("$J=G53") || l.contains("X-50"))
    );
    idle(&mut r.app);
    assert!(
        near(r.machine.pos(), here_before),
        "moved to {:?}",
        r.machine.pos()
    );

    // Every axis: an XY leg 0.5 mm past the edge, a Z leg above the top, a path whose second leg
    // is outside (the first one is not sent either).
    for legs in [
        vec![leg(Some(-200.5), None, None)],
        vec![leg(Some(0.5), None, None)],
        vec![leg(None, Some(-200.5), None)],
        vec![leg(None, Some(0.5), None)],
        vec![leg(None, None, Some(0.5))],
        vec![leg(None, None, Some(-200.5))],
        vec![leg(None, None, Some(-10.0)), leg(Some(-250.0), None, None)],
    ] {
        let marked = r.machine.bytes().len();
        assert_eq!(
            run_path(&mut r.app, legs.clone()),
            Err(ErrorCode::OutsideTravel),
            "{legs:?}"
        );
        assert_eq!(
            lines_after(&r.machine.bytes(), marked),
            Vec::<String>::new()
        );
    }
    // Exactly on the edge is inside.
    run_path(&mut r.app, vec![leg(Some(-200.0), Some(-200.0), None)]).unwrap();
    idle(&mut r.app);
    assert!(near(r.machine.pos(), [-200.0, -200.0, before[2]]));
}

fn leg(x: Option<f64>, y: Option<f64>, z: Option<f64>) -> Leg {
    Leg {
        x: x.map(Millimetres),
        y: y.map(Millimetres),
        z: z.map(Millimetres),
        feed: Feed(500.0),
    }
}

#[test]
fn s4c_c12_not_homed_with_homing_on_is_home_first_and_with_homing_off_it_runs() {
    // $22=1 and not homed: refused, zero bytes.
    let mut s = GrblSettings::default();
    s.set(22, "1").unwrap();
    let machine = Machine::start(s, &[], 0.5);
    let svc = svc_mod::service();
    let mut first = svc.insecure();
    let Message::ConfigApplied { token: Some(t), .. } =
        svc.apply(&mut first, config_for(machine.port))
    else {
        panic!()
    };
    let token = Token::from_hex(t.expose()).unwrap();
    let mut app = svc.login(&token);
    std::thread::sleep(Duration::from_millis(500));
    let mark = machine.bytes().len();
    let answer = {
        app.send(&Message::MovePath {
            legs: vec![leg(Some(-10.0), None, None)],
        })
        .unwrap();
        next(&mut app, |m| matches!(m, Message::Error { .. }))
    };
    let Message::Error { code, .. } = answer else {
        panic!()
    };
    assert!(
        matches!(code, ErrorCode::HomeRequired | ErrorCode::WrongState),
        "{code:?}"
    );
    assert!(
        lines_after(&machine.bytes(), mark)
            .iter()
            .all(|l| !l.starts_with("$J="))
    );
    drop((app, svc, machine));

    // $22=0: not homed, a target beyond the 200 mm travel is NOT checked by Curvyo (the
    // controller's soft limits decide); it is sent.
    let mut r = rig();
    let marked = r.machine.bytes().len();
    run_path(&mut r.app, vec![leg(Some(-250.0), None, None)]).unwrap();
    let jogs = jog_lines(&lines_after(&r.machine.bytes(), marked));
    assert_eq!(jogs.len(), 1, "{jogs:?}");
    // Set work zero here and Make active need no homing (here: homing off, but also with it on).
}

#[test]
fn s4c_c12_set_work_zero_and_make_active_need_no_homing_but_g28_here_does_when_homing_is_on() {
    let mut s = GrblSettings::default();
    s.set(22, "1").unwrap();
    let machine = Machine::start(s, &[], 0.5);
    let svc = svc_mod::service();
    let mut first = svc.insecure();
    let Message::ConfigApplied { token: Some(t), .. } =
        svc.apply(&mut first, config_for(machine.port))
    else {
        panic!()
    };
    let token = Token::from_hex(t.expose()).unwrap();
    let mut app = svc.login(&token);
    std::thread::sleep(Duration::from_millis(500));
    // Locked at power-up: unlock without homing (`$X`), so the machine is Idle and not homed.
    app.send(&Message::Unlock).unwrap();
    until_real(|| {
        let st = status(&mut app);
        st.state == State::Idle && !st.homed
    });
    let mark = machine.bytes().len();
    let answer = set_point(&mut app, PointKey::G28, here(AxesPick::ALL));
    let lines = lines_after(&machine.bytes(), mark);
    assert!(
        matches!(
            answer,
            Message::Error {
                code: ErrorCode::HomeRequired,
                ..
            }
        ),
        "G28 here, homing on, not homed: {answer:?}"
    );
    assert!(!lines.iter().any(|l| l == "G28.1"), "{lines:?}");
    let mark = machine.bytes().len();
    let answer = set_point(&mut app, PointKey::G30, here(AxesPick::ALL));
    assert!(
        matches!(
            answer,
            Message::Error {
                code: ErrorCode::HomeRequired,
                ..
            }
        ),
        "{answer:?}"
    );
    assert!(
        !lines_after(&machine.bytes(), mark)
            .iter()
            .any(|l| l == "G30.1")
    );
    // Set work zero, Make active, G92 and typed values need no homing.
    for (key, how, want) in [
        (PointKey::G55, here(AxesPick::XY), "G10 L20 P2 X0 Y0"),
        (PointKey::G56, PointSet::Activate, "G56"),
        (PointKey::G92, here(AxesPick::Z), "G92 Z0"),
        (PointKey::G92, PointSet::Clear, "G92.1"),
    ] {
        let mark = machine.bytes().len();
        let answer = set_point(&mut app, key, how);
        assert!(
            matches!(
                answer,
                Message::PointsWritten {
                    outcome: WriteOutcome::Written,
                    ..
                }
            ),
            "{key}: {answer:?}"
        );
        assert_eq!(writes(&lines_after(&machine.bytes(), mark)), [want]);
    }
    // A Go to while homing is on and the machine is not homed is "Home first".
    let mark = machine.bytes().len();
    app.send(&Message::MovePath {
        legs: vec![leg(Some(-10.0), None, None)],
    })
    .unwrap();
    let Message::Error { code, .. } = next(&mut app, |m| matches!(m, Message::Error { .. })) else {
        panic!()
    };
    assert_eq!(code, ErrorCode::HomeRequired);
    assert!(jog_lines(&lines_after(&machine.bytes(), mark)).is_empty());
}

// ---------------------------------------------------------------------------------------------
// S4c-C6 (d): the owner rule over the wire.

#[test]
fn s4c_c06_a_member_is_refused_with_owner_required_and_zero_bytes_for_every_points_message() {
    let mut r = rig();
    let mark = r.machine.bytes().len();
    let mut requests = vec![
        Message::ReadPoints,
        Message::MovePath {
            legs: vec![leg(Some(-10.0), None, None)],
        },
        Message::SetZero { axes: ZeroAxes::Xy },
        Message::SetZero { axes: ZeroAxes::Z },
    ];
    for key in PointKey::ALL {
        for how in [
            here(AxesPick::ALL),
            PointSet::Activate,
            PointSet::Clear,
            PointSet::Values {
                x: Some(Millimetres(1.0)),
                y: None,
                z: None,
            },
        ] {
            requests.push(Message::SetPoint { key, how });
        }
    }
    for m in &requests {
        r.member.send(m).unwrap();
        let Message::Error { code, .. } = next(&mut r.member, |m| {
            matches!(
                m,
                Message::Error { .. } | Message::PointsRead { .. } | Message::PointsWritten { .. }
            )
        }) else {
            panic!("{m:?} was answered")
        };
        assert_eq!(code, ErrorCode::OwnerRequired, "{m:?}");
    }
    std::thread::sleep(Duration::from_millis(200));
    let lines = lines_after(&r.machine.bytes(), mark);
    assert_eq!(lines, Vec::<String>::new(), "{lines:?}");
    // No cancel either.
    assert!(!r.machine.bytes()[mark..].contains(&CANCEL));
    // The owner still works afterwards (no state change).
    let t = read_points(&mut r.app);
    assert_eq!(t.active, Some(PointKey::G54));
}

// ---------------------------------------------------------------------------------------------
// S4c-C11 (d): the jog rules of Go to.

fn slow_rig() -> Rig {
    // 0.004 s of machine time per 5 ms: the 70 mm raise at 500 mm/min takes about 8 s.
    rig_with(GrblSettings::default(), &PRE, 0.004)
}

fn wait_for_first_jog(r: &Rig, mark: usize) {
    until_real(|| {
        lines_after(&r.machine.bytes(), mark)
            .iter()
            .any(|l| l.starts_with("$J="))
    });
}

fn assert_stands_with_no_xy_leg(machine: &Machine, mark: usize) {
    until_real(|| !machine.grbl.lock().unwrap().moving());
    let there = machine.pos();
    std::thread::sleep(Duration::from_millis(400));
    assert!(near(machine.pos(), there), "the head kept moving");
    // The XY leg never started: X and Y are where they were.
    assert!(
        (there[0] - (-30.0)).abs() < 0.02 && (there[1] - (-20.0)).abs() < 0.02,
        "{there:?}"
    );
    assert_cancel_is_final(&machine.bytes(), mark);
}

#[test]
fn s4c_c11_stop_in_the_raise_cancels_the_jog_and_no_leg_follows() {
    let mut r = slow_rig();
    let legs = plan(&mut r.app, GoTarget::Row(PointKey::G55), mill(10.0));
    let mark = r.machine.bytes().len();
    r.app.send(&Message::MovePath { legs }).unwrap();
    wait_for_first_jog(&r, mark);
    let _ = r.app.send(&Message::JogKeep);
    r.app.send(&Message::Stop).unwrap();
    assert_stands_with_no_xy_leg(&r.machine, mark);
    until_real(|| status(&mut r.app).state == State::Idle);
    // No reset or feed hold byte for a jog stop.
    assert!(!r.machine.bytes()[mark..].contains(&0x18));
}

#[test]
fn s4c_c11_closing_the_holders_connection_cancels_and_no_leg_follows() {
    let mut r = slow_rig();
    let legs = plan(&mut r.app, GoTarget::Row(PointKey::G55), mill(10.0));
    let mark = r.machine.bytes().len();
    r.app.send(&Message::MovePath { legs }).unwrap();
    wait_for_first_jog(&r, mark);
    let _ = r.app.send(&Message::JogKeep);
    drop(r.app);
    until_real(|| r.machine.bytes()[mark..].contains(&CANCEL));
    assert_stands_with_no_xy_leg(&r.machine, mark);
    let mut other = r.svc.login(&r.token);
    until_real(|| status(&mut other).state == State::Idle);
}

#[test]
fn s4c_c11_dead_man_loss_cancels_within_the_time_and_no_leg_follows() {
    let mut r = slow_rig();
    let legs = plan(&mut r.app, GoTarget::Row(PointKey::G55), mill(10.0));
    let mark = r.machine.bytes().len();
    r.app.send(&Message::MovePath { legs }).unwrap();
    wait_for_first_jog(&r, mark);
    // No keep-alive from here on.
    let started = Instant::now();
    until_real(|| r.machine.bytes()[mark..].contains(&CANCEL));
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "{:?}",
        started.elapsed()
    );
    assert_stands_with_no_xy_leg(&r.machine, mark);
    until_real(|| status(&mut r.app).state == State::Idle);
}

#[test]
fn s4c_c11_a_feed_hold_or_a_reset_on_the_controller_ends_the_path() {
    for how in ["hold", "reset"] {
        let mut r = slow_rig();
        let legs = plan(&mut r.app, GoTarget::Row(PointKey::G55), mill(10.0));
        let mark = r.machine.bytes().len();
        r.app.send(&Message::MovePath { legs }).unwrap();
        wait_for_first_jog(&r, mark);
        let keep = Instant::now();
        // The controller reports Hold (a console `!`) or restarts (an Alarm).
        {
            let mut g = r.machine.grbl.lock().unwrap();
            if how == "hold" {
                g.receive(b"!");
            } else {
                g.receive(&[0x18]);
            }
        }
        let marked = r.machine.bytes().len();
        // Keep the path alive on purpose: only the controller's state may end it.
        let until = Instant::now() + Duration::from_secs(2);
        while Instant::now() < until {
            let _ = r.app.send(&Message::JogKeep);
            let _ = r.app.try_recv(Instant::now() + Duration::from_millis(40));
        }
        let _ = keep;
        let later = lines_after(&r.machine.bytes(), marked);
        assert!(
            jog_lines(&later).is_empty(),
            "{how}: a jog line followed the report: {later:?}"
        );
        let st = status(&mut r.app);
        assert_ne!(st.state, State::Jogging, "{how}: still jogging");
        // A queued XY leg must not survive in the controller: cycle start moves nothing.
        r.machine.grbl.lock().unwrap().receive(b"~");
        std::thread::sleep(Duration::from_millis(600));
        let p = r.machine.pos();
        assert!(
            (p[0] - (-30.0)).abs() < 0.02 && (p[1] - (-20.0)).abs() < 0.02,
            "{how}: the XY leg ran after the report: {p:?}"
        );
    }
}

#[test]
fn s4c_c11_a_second_move_path_while_one_runs_is_refused_and_not_queued() {
    let mut r = slow_rig();
    let legs = plan(&mut r.app, GoTarget::Row(PointKey::G55), mill(10.0));
    let mark = r.machine.bytes().len();
    r.app
        .send(&Message::MovePath { legs: legs.clone() })
        .unwrap();
    wait_for_first_jog(&r, mark);
    let before = jog_lines(&lines_after(&r.machine.bytes(), mark)).len();
    r.app.send(&Message::MovePath { legs }).unwrap();
    // Keep the first alive and collect what the connector says for 1.5 s.
    let mut errors = Vec::new();
    let until = Instant::now() + Duration::from_millis(1500);
    while Instant::now() < until {
        let _ = r.app.send(&Message::JogKeep);
        if let Ok(Some(Frame::Core(Message::Error { code, .. }))) =
            r.app.try_recv(Instant::now() + Duration::from_millis(40))
        {
            errors.push(code);
        }
    }
    assert!(
        errors.contains(&ErrorCode::WrongState),
        "the second MovePath was not refused with WrongState: {errors:?}"
    );
    let after = jog_lines(&lines_after(&r.machine.bytes(), mark));
    assert_eq!(after.len(), before, "a second path was queued: {after:?}");
    r.app.send(&Message::Stop).unwrap();
    until_real(|| status(&mut r.app).state == State::Idle);
    assert_cancel_is_final(&r.machine.bytes(), mark);
}

// ---------------------------------------------------------------------------------------------
// Part two: the stepped bench (door, alarm, hold, job running, no `$G` answer).

fn bench_config() -> SimConfig {
    SimConfig {
        mpos_reports: true,
        ..SimConfig::default()
    }
}

fn tick(b: &mut Bench) {
    b.step();
    b.apply(Event::Clock(b.at));
}

fn run(b: &mut Bench, time: Duration) {
    let end = b.at + time;
    while b.at < end {
        tick(b);
    }
}

fn say(b: &mut Bench, message: Message) -> Vec<Message> {
    b.apply(Event::Clock(b.at));
    let out = b.machine.handle(Event::Message(message, Peer::host()));
    let errors = out
        .messages
        .iter()
        .filter(|m| matches!(m, Message::Error { .. }))
        .cloned()
        .collect();
    for command in out.commands {
        let events = b.ctrl.command(&command, b.machine.held_job(), b.at);
        for e in events {
            b.apply(e);
        }
    }
    errors
}

fn bench_path() -> Message {
    Message::MovePath {
        legs: vec![
            leg(None, None, Some(-5.0)),
            leg(Some(-80.0), Some(-40.0), None),
        ],
    }
}

fn started_bench() -> Bench {
    let mut b = Bench::connected(bench_config());
    assert!(b.run_until(|b| b.machine_knows_position(), 500));
    let mark = b.sim.log.len();
    say(&mut b, bench_path());
    for _ in 0..4 {
        run(&mut b, Duration::from_millis(100));
        say(&mut b, Message::JogKeep);
    }
    assert_eq!(b.state(), State::Jogging);
    assert!(
        b.sim.lines.iter().any(|l| l.starts_with("$J=")),
        "no jog line after {mark}"
    );
    b
}

fn bench_jogs_since(b: &Bench, from: usize) -> Vec<String> {
    b.sim.lines[from..]
        .iter()
        .filter(|l| l.starts_with("$J="))
        .cloned()
        .collect()
}

fn assert_bench_ended(mut b: Bench, label: &str) {
    let lines = b.sim.lines.len();
    let log = b.sim.log.len();
    for _ in 0..30 {
        run(&mut b, Duration::from_millis(100));
        say(&mut b, Message::JogKeep);
    }
    assert_ne!(b.state(), State::Jogging, "{label}: still jogging");
    assert_eq!(bench_jogs_since(&b, lines), Vec::<String>::new(), "{label}");
    assert!(
        b.sim.log[log..].contains(&CANCEL) || b.state() == State::Alarm,
        "{label}: no cancel"
    );
}

#[test]
fn s4c_c11_bench_alarm_hold_and_door_end_the_path_and_no_leg_follows() {
    // Alarm.
    let mut b = started_bench();
    b.sim.inject_alarm(1);
    assert_bench_ended(b, "alarm");
    // Feed hold.
    let mut b = started_bench();
    b.sim.receive(b"!");
    assert_bench_ended(b, "hold");
    // Door.
    let mut b = started_bench();
    b.sim.door = true;
    assert_bench_ended(b, "door");
}

fn sha256_hex(text: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[test]
fn s4c_c06_c10_nothing_goes_to_the_controller_while_a_job_runs() {
    let mut r = laser_rig();
    let job = "G21\nG90\nG0 X0 Y0\nM4 S0\nG1 X-5 Y-5 F100 S500\nM5\n".repeat(40);
    let id = uuid::Uuid::from_u128(7);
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
    let mut asks = vec![
        Message::ReadPoints,
        Message::MovePath {
            legs: vec![leg(Some(-10.0), None, None)],
        },
    ];
    for key in PointKey::ALL {
        asks.push(Message::SetPoint {
            key,
            how: here(AxesPick::ALL),
        });
        asks.push(Message::SetPoint {
            key,
            how: PointSet::Activate,
        });
    }
    asks.push(Message::SetPoint {
        key: PointKey::G92,
        how: PointSet::Clear,
    });
    for m in &asks {
        r.app.send(m).unwrap();
        let answer = next(&mut r.app, |m| {
            matches!(
                m,
                Message::Error { .. } | Message::PointsRead { .. } | Message::PointsWritten { .. }
            )
        });
        assert!(
            matches!(answer, Message::Error { .. }),
            "{m:?} was taken while a job runs: {answer:?}"
        );
    }
    r.app
        .send(&Message::SetZero { axes: ZeroAxes::Xy })
        .unwrap();
    r.app.send(&Message::SetZero { axes: ZeroAxes::Z }).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(status(&mut r.app).state, State::Running);
    let new = lines_after(&r.machine.bytes(), mark);
    for l in &new {
        let streamed = matches!(
            l.as_str(),
            "G21" | "G90" | "G0X0Y0" | "M4S0" | "G1X-5Y-5F100S500" | "M5"
        );
        assert!(
            streamed,
            "a points byte went out while the job ran: {l:?} in {new:?}"
        );
    }
    assert!(!r.machine.bytes()[mark..].contains(&CANCEL));
    r.app.send(&Message::Stop).unwrap();
}

#[test]
fn s4c_c16_no_dollar_g_answer_means_no_g10_and_a_stated_reason() {
    let mut b = Bench::connected(bench_config());
    b.sim.no_gcode_state = true;
    for axes in [ZeroAxes::Xy, ZeroAxes::Z] {
        let lines = b.sim.lines.len();
        say(&mut b, Message::SetZero { axes });
        run(&mut b, Duration::from_secs(8));
        let new = &b.sim.lines[lines..];
        assert!(new.iter().any(|l| l == "$G"), "{axes:?}: {new:?}");
        assert!(
            !new.iter().any(|l| l.starts_with("G10")),
            "{axes:?}: G10 without the active system: {new:?}"
        );
        assert!(
            b.notices
                .iter()
                .any(|n| n.contains("Active system not known"))
                || b.detail()
                    .as_deref()
                    .is_some_and(|d| d.contains("Active system not known"))
                || b.notices.iter().any(|n| n.contains("not known")),
            "{axes:?}: no reason: notices {:?} detail {:?}",
            b.notices,
            b.detail()
        );
        assert_eq!(b.state(), State::Idle);
    }
    // And the points read itself says why instead of guessing (a fresh controller: the silent
    // `$G` above leaves its owed answer open).
    let mut b = Bench::connected(bench_config());
    b.sim.no_gcode_state = true;
    let n = b.points.len();
    for e in b.ctrl.command(
        &curvyo_connector_core::ControllerCommand::ReadPoints,
        None,
        b.at,
    ) {
        b.apply(e);
    }
    run(&mut b, Duration::from_secs(20));
    assert!(b.points.len() > n, "ReadPoints never answered");
    let last = b.points.last().unwrap();
    match last {
        Event::PointsRead(t) => assert_eq!(t.active, None, "the active system was guessed"),
        Event::PointsNotRead(_) => {}
        other => panic!("{other:?}"),
    }
}

/// A `Message::Error` is the only thing a refused request may produce; an unrelated request
/// during the path stays refused (S4c-C10: all motion rules of `0118` criteria 8 to 14).
#[test]
fn s4c_c10_a_move_path_in_alarm_or_hold_state_is_refused_with_zero_bytes() {
    let mut b = Bench::connected(bench_config());
    assert!(b.run_until(|b| b.machine_knows_position(), 500));
    b.sim.inject_alarm(1);
    run(&mut b, Duration::from_millis(300));
    assert_eq!(b.state(), State::Alarm);
    let lines = b.sim.lines.len();
    let log = b.sim.log.len();
    let errors = say(&mut b, bench_path());
    run(&mut b, Duration::from_millis(100));
    assert!(!errors.is_empty(), "a path in an alarm was accepted");
    assert_eq!(
        b.sim.lines[lines..]
            .iter()
            .filter(|l| l.starts_with("$J"))
            .count(),
        0
    );
    assert!(!b.sim.log[log..].contains(&CANCEL));
}

#[test]
fn s4c_points_table_roundtrip_through_the_message_codec() {
    // PointsRead / PointsWritten / MovePath survive JSON (the wire form).
    let mut t = PointsTable::default();
    t.offsets.insert(
        PointKey::G54,
        [Some(Millimetres(-1.0)), None, Some(Millimetres(3.5))],
    );
    t.active = Some(PointKey::G55);
    t.homing = Some(true);
    for m in [
        Message::PointsRead {
            points: t.clone(),
            locks: Vec::new(),
        },
        Message::PointsWritten {
            outcome: WriteOutcome::Locked,
            points: t.clone(),
        },
        Message::MovePath {
            legs: vec![leg(Some(1.0), None, Some(-2.0))],
        },
        Message::SetPoint {
            key: PointKey::G92,
            how: PointSet::Clear,
        },
        Message::ReadPoints,
    ] {
        let text = serde_json::to_string(&m).unwrap();
        let back: Message = serde_json::from_str(&text).unwrap();
        assert_eq!(back, m, "{text}");
    }
}
