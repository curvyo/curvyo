//! Acceptance tests of `specs/3q0n-machine-setup-and-jog` slice 16 (probing) for
//! `curvyo-connector-io`: bytes on the recording virtual GRBL with its scriptable scene. The
//! public API and the implementation's own tests were read first, so these are not blind.
//! Attacks: only `G91 G38.2` and `G90` ever go out, a closed probe at every later leg, every end
//! stops all motion, and what an absolute job does after a failed leg (modal state), Apply.
#![cfg(target_os = "linux")]
#![allow(unused_imports)]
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
use curvyo_connector_core::virtual_grbl::{GrblSettings, Scene, Spindle, VirtualGrbl};
use curvyo_connector_core::{
    ClientKind, ConnectorConfig, ControllerConfig, ErrorCode, Feed, JobKind, JogAxis, Message,
    Millimetres, PointKey, PointSet, ProbeSign, Role, State,
};
use curvyo_connector_io::client::{CONNECT_TIMEOUT, Connection, open_paired_as};
use curvyo_connector_io::frames::Frame;
use curvyo_connector_io::token::Token;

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

fn until_real(mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + WAIT;
    while !condition() {
        assert!(Instant::now() < deadline, "condition never held");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn state_of(c: &mut Connection) -> State {
    c.send(&Message::GetStatus).unwrap();
    let deadline = Instant::now() + WAIT;
    loop {
        if let Message::Status { state, .. } = c.recv_message(deadline).unwrap() {
            return state;
        }
    }
}

fn idle(c: &mut Connection) {
    let deadline = Instant::now() + WAIT;
    while state_of(c) != State::Idle {
        assert!(Instant::now() < deadline, "never idle");
        std::thread::sleep(Duration::from_millis(10));
    }
}

struct Rig {
    svc: svc_mod::Service,
    machine: Machine,
    app: Connection,
    member: Connection,
    from: usize,
}

fn rig_with(settings: GrblSettings, step: f64) -> Rig {
    let machine = Machine::start(settings, &[], step);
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
    idle(&mut app);
    idle(&mut member);
    std::thread::sleep(Duration::from_millis(400));
    let from = machine.bytes().len();
    Rig {
        svc,
        machine,
        app,
        member,
        from,
    }
}

/// A fast virtual machine (50 simulated seconds per real second).
fn laser_settings() -> GrblSettings {
    let mut s = GrblSettings::default();
    s.set(32, "1").unwrap();
    s
}

fn rig() -> Rig {
    rig_with(laser_settings(), 0.25)
}

/// A slow one, for legs that must still run when the test acts.
fn slow_rig() -> Rig {
    rig_with(laser_settings(), 0.005)
}

impl Rig {
    fn mark(&mut self) {
        std::thread::sleep(Duration::from_millis(150));
        self.from = self.machine.bytes().len();
    }

    fn lines(&self) -> Vec<String> {
        lines_after(&self.machine.bytes(), self.from)
    }

    fn scene(&self, scene: Scene) {
        self.machine.grbl.lock().unwrap().set_probe_scene(scene);
    }

    fn receive(&self, bytes: &[u8]) {
        self.machine.grbl.lock().unwrap().receive(bytes);
    }

    /// Moves the head behind the connector's back. The move's `ok` is taken here and dropped: had
    /// the machine thread sent it, the connector would read an answer to a line it never wrote,
    /// and when it lands after a leg's fresh report it is taken as the leg's answer.
    fn goto(&self, to: [f64; 3]) {
        {
            let mut g = self.machine.grbl.lock().unwrap();
            g.receive(format!("G53 G0 X{} Y{} Z{}\n", to[0], to[1], to[2]).as_bytes());
            let out = g.advance(0.0);
            assert_eq!(out, b"ok\r\n", "{}", String::from_utf8_lossy(&out));
        }
        until_real(|| {
            let p = self.machine.pos();
            (0..3).all(|i| (p[i] - to[i]).abs() < 1e-3)
        });
    }
}

fn probe(c: &mut Connection, axis: JogAxis, sign: ProbeSign, travel: f64, feed: f64) {
    let _ = c.send(&Message::Probe {
        axis,
        direction: sign,
        max_travel: Millimetres(travel),
        feed: Feed(feed),
    });
}

/// The answer to a leg: the contact, the words of a leg without one, or the error code.
#[derive(Debug, PartialEq)]
enum Ans {
    Contact([f64; 3]),
    Words(String),
    Err(ErrorCode),
}

fn answer(c: &mut Connection) -> Ans {
    let deadline = Instant::now() + WAIT;
    loop {
        match c.recv_message(deadline).unwrap() {
            Message::Probed {
                contact: Some(at), ..
            } => return Ans::Contact(at.map(|v| v.0)),
            Message::Probed {
                contact: None,
                text,
            } => return Ans::Words(text.unwrap_or_default()),
            Message::Error { code, .. } => return Ans::Err(code),
            _ => {}
        }
    }
}

fn pulsing(c: &mut Connection) {
    let deadline = Instant::now() + WAIT;
    loop {
        if let Message::Status {
            state: State::Pulsing,
            ..
        } = c.recv_message(deadline).unwrap()
        {
            return;
        }
    }
}

fn status_state(c: &mut Connection) -> State {
    state_of(c)
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 0.01, "{a} vs {b}");
}

fn sha256_hex(text: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Runs `text` as a spindle-mode G-code job and waits until the machine is idle and still.
fn run_job(r: &mut Rig, text: &str, last_line: &str) {
    let id = uuid::Uuid::from_u128(16);
    r.app
        .send(&Message::SubmitJob {
            job_id: id,
            name: "j.gcode".into(),
            kind: JobKind::Job,
            dialect: curvyo_connector_core::Dialect::Gcode,
            mode: Some(curvyo_connector_core::JobMode::Laser),
            bytes: text.len() as u64,
            sha256: sha256_hex(text),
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
            text: text.to_owned(),
        })
        .unwrap();
    let deadline = Instant::now() + WAIT;
    let mut seen: Vec<String> = Vec::new();
    loop {
        r.app.send(&Message::GetStatus).unwrap();
        match r.app.recv_message(deadline).unwrap() {
            Message::Status {
                state: State::Ready,
                ..
            } => break,
            m @ Message::Error { .. } => panic!("job refused: {m:?} after {seen:?}"),
            m => seen.push(format!("{m:?}").chars().take(80).collect::<String>()),
        }
        assert!(Instant::now() < deadline, "never ready");
        std::thread::sleep(Duration::from_millis(10));
    }
    r.app.send(&Message::Start { job_id: id }).unwrap();
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        let st = status_state(&mut r.app);
        if r.lines().iter().any(|l| l.contains(last_line))
            && matches!(st, State::Idle | State::Done { .. })
            && !r.machine.grbl.lock().unwrap().moving()
        {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the job did not finish: state {st:?}, lines {:?}",
            r.lines()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Unlocks an alarmed machine and waits for Idle.
fn recover(r: &mut Rig) {
    let deadline = Instant::now() + WAIT;
    let mut last_unlock = Instant::now().checked_sub(Duration::from_secs(5)).unwrap();
    loop {
        match status_state(&mut r.app) {
            State::Idle => break,
            State::Alarm if last_unlock.elapsed() > Duration::from_millis(700) => {
                r.app.send(&Message::Unlock).unwrap();
                last_unlock = Instant::now();
            }
            _ => {}
        }
        assert!(
            Instant::now() < deadline,
            "never idle again: {:?}, lines {:?}",
            status_state(&mut r.app),
            r.lines()
        );
        std::thread::sleep(Duration::from_millis(30));
    }
}

fn is_probe_wire(l: &str) -> bool {
    l.starts_with("G91 G38.2 ") || l == "G90"
}

// ---- (a) the wire ----------------------------------------------------------------------------

#[test]
fn s16_c03_only_g91_g38_2_and_g90_go_out_with_the_asked_numbers() {
    let mut r = rig();
    // walls around the head: X and Y at 6 mm, the table at Z -4
    r.scene(
        Scene::default()
            .with_top(-4.0)
            .with_ceiling(10.0)
            .with_edge(0, -6.0, false)
            .with_edge(0, 6.0, true)
            .with_edge(1, -6.0, false)
            .with_edge(1, 6.0, true),
    );
    r.mark();
    let legs = [
        (JogAxis::X, ProbeSign::Minus, 8.0, 600.0, -6.0),
        (JogAxis::X, ProbeSign::Plus, 8.0, 600.0, 6.0),
        (JogAxis::Y, ProbeSign::Minus, 8.0, 600.0, -6.0),
        (JogAxis::Y, ProbeSign::Plus, 8.0, 600.0, 6.0),
        (JogAxis::Z, ProbeSign::Minus, 6.0, 300.0, -4.0),
    ];
    for (axis, sign, travel, feed, stop) in legs {
        r.goto([0.0, 0.0, 0.0]);
        probe(&mut r.app, axis, sign, travel, feed);
        let Ans::Contact(at) = answer(&mut r.app) else {
            panic!("no contact on {axis:?}")
        };
        near(at[axis.index()], stop);
    }
    let lines = r.lines();
    for l in &lines {
        if l.contains("G53") {
            continue; // the test's own set-up moves
        }
        assert!(
            is_probe_wire(l) || l == "M5" || l == "M9" || l == "$G" || l == "$#",
            "unexpected line {l:?} in {lines:?}"
        );
        assert!(l.len() <= 79, "{l}");
        assert!(!l.contains("G38.3") && !l.contains("G38.4") && !l.contains("G38.5"));
        assert!(!l.contains("G1 ") && !l.starts_with("G1"), "{l}");
    }
    let g38: Vec<&String> = lines.iter().filter(|l| l.contains("G38.2")).collect();
    assert_eq!(g38.len(), 5, "{lines:?}");
    assert_eq!(g38[0], "G91 G38.2 X-8.000 F600");
    assert_eq!(g38[1], "G91 G38.2 X8.000 F600");
    assert_eq!(g38[2], "G91 G38.2 Y-8.000 F600");
    assert_eq!(g38[3], "G91 G38.2 Y8.000 F600");
    assert_eq!(g38[4], "G91 G38.2 Z-6.000 F300");
    // G90 only after a contact: one per leg
    assert_eq!(lines.iter().filter(|l| *l == "G90").count(), 5, "{lines:?}");
}

#[test]
fn s16_c02_hostile_numbers_write_nothing() {
    let mut r = rig();
    r.mark();
    let hostile: [(f64, f64); 12] = [
        (0.0, 100.0),
        (-5.0, 100.0),
        (-0.0, 100.0),
        (0.99, 100.0),
        (500.5, 100.0),
        (1.0e9, 100.0),
        (10.0, 0.0),
        (10.0, -1.0),
        (10.0, 0.5),
        (10.0, 2000.5),
        (10.0, 1.0e9),
        (1.0e308, 1.0e308),
    ];
    for (t, f) in hostile {
        probe(&mut r.app, JogAxis::X, ProbeSign::Minus, t, f);
        assert_eq!(
            answer(&mut r.app),
            Ans::Err(ErrorCode::Malformed),
            "{t} {f}"
        );
    }
    // an axis the machine does not have has no letter in the protocol (the enum is X, Y, Z)
    std::thread::sleep(Duration::from_millis(300));
    assert!(r.lines().is_empty(), "{:?}", r.lines());
}

#[test]
fn s16_c02_nan_and_inf_over_the_wire_write_nothing() {
    let mut r = rig();
    r.mark();
    for (t, f) in [
        (f64::NAN, 100.0),
        (10.0, f64::NAN),
        (f64::INFINITY, 100.0),
        (10.0, f64::INFINITY),
    ] {
        // JSON has no NaN: whatever the connector answers or does with the connection, no byte
        // reaches the controller
        probe(&mut r.app, JogAxis::X, ProbeSign::Minus, t, f);
    }
    std::thread::sleep(Duration::from_millis(500));
    assert!(r.lines().is_empty(), "{:?}", r.lines());
}

// ---- (b) already closed at every later leg ---------------------------------------------------

#[test]
fn s16_c05_a_closed_probe_refuses_every_later_leg_with_zero_bytes() {
    let mut r = rig();
    r.scene(
        Scene::default()
            .with_edge(0, -6.0, false)
            .with_edge(1, -6.0, false)
            .with_top(-4.0),
    );
    // a first touch closes the pin and the head stays on it: the next leg of any cycle (the second
    // touch of a corner, a slow touch without its back-off) finds the pin closed
    for second in [
        (JogAxis::X, ProbeSign::Minus),
        (JogAxis::X, ProbeSign::Plus),
        (JogAxis::Y, ProbeSign::Minus),
        (JogAxis::Z, ProbeSign::Minus),
    ] {
        r.goto([0.0, 0.0, 0.0]);
        probe(&mut r.app, JogAxis::X, ProbeSign::Minus, 8.0, 600.0);
        let Ans::Contact(at) = answer(&mut r.app) else {
            panic!("no first contact")
        };
        near(at[0], -6.0);
        std::thread::sleep(Duration::from_millis(300));
        r.mark();
        probe(&mut r.app, second.0, second.1, 8.0, 600.0);
        assert_eq!(
            answer(&mut r.app),
            Ans::Err(ErrorCode::ProbeClosed),
            "{second:?}"
        );
        std::thread::sleep(Duration::from_millis(300));
        assert!(r.lines().is_empty(), "{second:?}: {:?}", r.lines());
    }
}

// ---- (c) every end, and the modal state after it ---------------------------------------------

/// A leg ends in some way; then the machine is made usable again by what the maker would do and
/// an absolute job `G21 / G0 X-3` runs. Returns where X ended up and the lines after the leg.
fn after_end(how: &str) -> (f64, Vec<String>) {
    let mut r = if matches!(how, "stop" | "hold" | "door" | "reset" | "alarm") {
        slow_rig()
    } else {
        rig()
    };
    r.goto([10.0, 0.0, 0.0]);
    r.mark();
    match how {
        "no_touch" => {
            probe(&mut r.app, JogAxis::X, ProbeSign::Plus, 5.0, 600.0);
            assert!(matches!(answer(&mut r.app), Ans::Words(_)));
        }
        "error_line" => {
            r.machine.grbl.lock().unwrap().script_error("G91G38.2", 22);
            probe(&mut r.app, JogAxis::X, ProbeSign::Plus, 5.0, 600.0);
            assert!(matches!(answer(&mut r.app), Ans::Words(_)));
        }
        _ => {
            probe(&mut r.app, JogAxis::X, ProbeSign::Plus, 20.0, 60.0);
            pulsing(&mut r.app);
            until_real(|| r.lines().iter().any(|l| l.contains("G38.2")));
            std::thread::sleep(Duration::from_millis(100));
            match how {
                "stop" => r.app.send(&Message::Stop).unwrap(),
                "hold" => r.receive(b"!"),
                "door" => r.receive(&[0x84]),
                "reset" => r.receive(&[0x18]),
                "alarm" => r.machine.grbl.lock().unwrap().raise_alarm(1),
                _ => unreachable!(),
            }
            assert!(matches!(answer(&mut r.app), Ans::Words(_)), "{how}");
        }
    }
    std::thread::sleep(Duration::from_millis(800));
    let lines = r.lines();
    // the cycle's end: no motion line went out after the one probe line
    let at = lines.iter().position(|l| l.contains("G38.2")).unwrap();
    for l in &lines[at + 1..] {
        assert!(
            !l.contains("G38")
                && !l.starts_with("G0")
                && !l.starts_with("G1")
                && !l.starts_with("$J")
                && l != "G90",
            "{how}: a line after the failed leg: {l:?} in {lines:?}"
        );
    }
    recover(&mut r);
    if how == "stop" || how == "hold" || how == "door" {
        // the connector's stop resets the controller; let it settle
        std::thread::sleep(Duration::from_millis(500));
        recover(&mut r);
    }
    let before = r.machine.pos();
    r.mark();
    run_job(&mut r, "G21\nG0 X-3\n", "G0X-3");
    let after = r.machine.pos();
    let _ = before;
    (after[0], lines)
}

#[test]
fn s16_c04_control_an_absolute_job_goes_to_absolute_minus_three() {
    let mut r = rig();
    r.goto([10.0, 0.0, 0.0]);
    r.mark();
    run_job(&mut r, "G21\nG0 X-3\n", "G0X-3");
    near(r.machine.pos()[0], -3.0);
}

#[test]
fn s16_c04_after_no_touch_alarm_an_absolute_job_still_lands_absolute() {
    let (x, lines) = after_end("no_touch");
    assert!(
        (x - -3.0).abs() < 0.01,
        "after ALARM:5 + unlock a job without G90 landed at X {x} (absolute is -3): the controller stayed in G91 ({lines:?})"
    );
}

#[test]
fn s16_c04_after_an_error_line_an_absolute_job_still_lands_absolute() {
    let (x, lines) = after_end("error_line");
    assert!(
        (x - -3.0).abs() < 0.01,
        "after error:22 on the probe line a job without G90 landed at X {x} (absolute is -3): the controller stayed in G91 ({lines:?})"
    );
}

#[test]
fn s16_c11_after_stop_hold_door_reset_and_alarm_no_motion_follows_and_a_job_is_absolute() {
    // (a hard-limit style `ALARM:1` is critical and needs the controller's reset: only its
    // "nothing continues" half is checked, in the test below)
    for how in ["stop", "hold", "door", "reset"] {
        let (x, lines) = after_end(how);
        assert!(
            (x - -3.0).abs() < 0.01,
            "{how}: a job without G90 landed at X {x} ({lines:?})"
        );
    }
}

#[test]
fn s16_c11_a_critical_alarm_during_a_leg_ends_it_and_writes_nothing_more() {
    let mut r = slow_rig();
    r.mark();
    probe(&mut r.app, JogAxis::X, ProbeSign::Plus, 20.0, 60.0);
    pulsing(&mut r.app);
    until_real(|| r.lines().iter().any(|l| l.contains("G38.2")));
    r.machine.grbl.lock().unwrap().raise_alarm(1);
    assert!(matches!(answer(&mut r.app), Ans::Words(_)));
    std::thread::sleep(Duration::from_millis(800));
    let lines = r.lines();
    let at = lines.iter().position(|l| l.contains("G38.2")).unwrap();
    assert!(
        lines[at + 1..].iter().all(|l| !l.contains("G38")
            && l != "G90"
            && !l.starts_with("G0")
            && !l.starts_with("G1")
            && !l.starts_with("$J")),
        "{lines:?}"
    );
}

#[test]
fn s16_c11_nothing_continues_after_a_contact_without_a_new_message() {
    let mut r = rig();
    r.scene(Scene::default().with_edge(0, -6.0, false));
    r.mark();
    probe(&mut r.app, JogAxis::X, ProbeSign::Minus, 8.0, 600.0);
    assert!(matches!(answer(&mut r.app), Ans::Contact(_)));
    std::thread::sleep(Duration::from_millis(1500));
    let lines = r.lines();
    assert_eq!(
        lines.iter().filter(|l| l.contains("G38.2")).count(),
        1,
        "{lines:?}"
    );
    assert_eq!(lines.last().map(String::as_str), Some("G90"), "{lines:?}");
}

#[test]
fn s16_c11_the_holders_connection_closing_stops_a_leg_and_nothing_follows() {
    let r = slow_rig();
    let Rig {
        svc,
        machine,
        mut app,
        member,
        ..
    } = r;
    let from = machine.bytes().len();
    probe(&mut app, JogAxis::X, ProbeSign::Plus, 20.0, 60.0);
    pulsing(&mut app);
    until_real(|| {
        lines_after(&machine.bytes(), from)
            .iter()
            .any(|l| l.contains("G38.2"))
    });
    app.close();
    let t = Instant::now() + Duration::from_secs(6);
    while !machine.bytes()[from..].contains(&0x18) {
        assert!(
            Instant::now() < t,
            "no reset after the holder left: {:?}",
            lines_after(&machine.bytes(), from)
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    std::thread::sleep(Duration::from_millis(800));
    let lines = lines_after(&machine.bytes(), from);
    assert_eq!(
        lines.iter().filter(|l| l.contains("G38.2")).count(),
        1,
        "{lines:?}"
    );
    assert!(!lines.iter().any(|l| l == "G90"), "{lines:?}");
    drop(member);
    drop(svc);
}

// ---- (e) Apply and the member ----------------------------------------------------------------

fn points(c: &mut Connection, key: PointKey, how: PointSet) -> Message {
    c.send(&Message::SetPoint { key, how }).unwrap();
    let deadline = Instant::now() + WAIT;
    loop {
        let m = c.recv_message(deadline).unwrap();
        if matches!(m, Message::PointsWritten { .. } | Message::Error { .. }) {
            return m;
        }
    }
}

#[test]
fn s16_c08_apply_with_g55_active_reads_g_then_writes_one_g10_l20_p2() {
    let mut r = rig();
    assert!(matches!(
        points(&mut r.app, PointKey::G55, PointSet::Activate),
        Message::PointsWritten { .. }
    ));
    // the head stands 5 mm from X zero after backing off the wall at X -12.5
    r.goto([-5.0, 0.0, 0.0]);
    r.mark();
    std::thread::sleep(Duration::from_millis(500));
    // zero bytes before Apply
    assert!(r.lines().is_empty(), "{:?}", r.lines());
    // the session's value: head -5 minus the probed zero -12.5 = 7.5
    let Message::PointsWritten { points: table, .. } = points(
        &mut r.app,
        PointKey::G55,
        PointSet::Values {
            x: Some(Millimetres(7.5)),
            y: None,
            z: None,
        },
    ) else {
        panic!("not written")
    };
    let lines = r.lines();
    let g10: Vec<&String> = lines.iter().filter(|l| l.starts_with("G10")).collect();
    assert_eq!(g10.len(), 1, "{lines:?}");
    assert!(g10[0].starts_with("G10 L20 P2 "), "{lines:?}");
    let g10_at = lines.iter().position(|l| l.starts_with("G10")).unwrap();
    assert!(
        lines[..g10_at].iter().any(|l| l == "$G"),
        "no $G read before the write: {lines:?}"
    );
    // work X zero is at machine -12.5
    let x = table.offsets[&PointKey::G55][0].unwrap().0;
    near(x, -12.5);
}

#[test]
fn s16_c12_a_member_gets_owner_required_for_probe_and_apply_with_zero_bytes() {
    let mut r = rig();
    r.mark();
    probe(&mut r.member, JogAxis::X, ProbeSign::Minus, 5.0, 100.0);
    assert_eq!(answer(&mut r.member), Ans::Err(ErrorCode::OwnerRequired));
    let m = points(
        &mut r.member,
        PointKey::G54,
        PointSet::Values {
            x: Some(Millimetres(7.5)),
            y: None,
            z: None,
        },
    );
    assert!(
        matches!(
            m,
            Message::Error {
                code: ErrorCode::OwnerRequired,
                ..
            }
        ),
        "{m:?}"
    );
    std::thread::sleep(Duration::from_millis(400));
    assert!(r.lines().is_empty(), "{:?}", r.lines());
}
