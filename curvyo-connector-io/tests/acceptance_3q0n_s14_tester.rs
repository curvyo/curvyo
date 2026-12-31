//! Acceptance tests of `specs/3q0n` slice 14 (measure and correct) at the connector: what the
//! connector does with a probe leg, a calibration write and a work-zero write while a job runs, is
//! paused, or when a member sends them. Bytes on the recording virtual GRBL. The rig is the one of
//! the slice 16 tester file (the head is moved behind the connector's back only with the `goto`
//! that drops its `ok`).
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

use curvyo_connector_core::{
    SettingKey, SettingText, SettingWrite, WriteOutcome, WriteReason, WriteValue,
};

/// Submits a slow job and starts it; returns once the connector says Running.
fn start_long_job(r: &mut Rig) {
    let text = "G21\nG90\nG1 X-60 F300\nG1 X-120 F300\n";
    let id = uuid::Uuid::from_u128(14);
    r.app
        .send(&Message::SubmitJob {
            job_id: id,
            name: "long.gcode".into(),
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
    while state_of(&mut r.app) != State::Ready {
        assert!(Instant::now() < deadline, "never ready");
        std::thread::sleep(Duration::from_millis(10));
    }
    r.app.send(&Message::Start { job_id: id }).unwrap();
    let deadline = Instant::now() + WAIT;
    while !matches!(state_of(&mut r.app), State::Running) {
        assert!(Instant::now() < deadline, "never running");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn read_x(c: &mut Connection) -> SettingText {
    c.send(&Message::ReadSettings).unwrap();
    let deadline = Instant::now() + WAIT;
    loop {
        if let Message::SettingsRead { table, .. } = c.recv_message(deadline).unwrap() {
            return table.get(&SettingKey::of(100)).unwrap().clone();
        }
    }
}

fn write_x(c: &mut Connection, base: Option<SettingText>) -> Message {
    c.send(&Message::WriteSettings {
        rows: vec![SettingWrite {
            key: SettingKey::of(100),
            value: WriteValue::new("261.000").unwrap(),
            base,
        }],
        reason: Some(WriteReason::calibration_of(98.6)),
        file_base: None,
    })
    .unwrap();
    let deadline = Instant::now() + WAIT;
    loop {
        let m = c.recv_message(deadline).unwrap();
        if matches!(m, Message::SettingsWritten { .. } | Message::Error { .. }) {
            return m;
        }
    }
}

fn wrote_setting(r: &Rig) -> bool {
    r.lines().iter().any(|l| l.starts_with("$100="))
}

#[test]
fn s14_c5_probe_while_a_job_runs_sends_no_probe_byte() {
    let mut r = slow_rig();
    start_long_job(&mut r);
    r.mark();
    // The request that names no state (the connector has none in the message).
    probe(&mut r.app, JogAxis::X, ProbeSign::Minus, 5.0, 100.0);
    let ans = answer(&mut r.app);
    std::thread::sleep(Duration::from_millis(300));
    let probe_lines: Vec<String> = r
        .lines()
        .into_iter()
        .filter(|l| l.contains("G38"))
        .collect();
    assert!(
        matches!(ans, Ans::Err(_)),
        "a probe leg during a running job was answered {ans:?}"
    );
    assert!(
        probe_lines.is_empty(),
        "G38 reached the controller during a job: {probe_lines:?}"
    );
}

#[test]
fn s14_c5_probe_while_paused_or_held_sends_no_probe_byte() {
    let mut r = slow_rig();
    start_long_job(&mut r);
    r.app.send(&Message::Pause).unwrap();
    let deadline = Instant::now() + WAIT;
    while !matches!(state_of(&mut r.app), State::Paused) {
        assert!(Instant::now() < deadline, "never paused");
        std::thread::sleep(Duration::from_millis(10));
    }
    r.mark();
    probe(&mut r.app, JogAxis::X, ProbeSign::Minus, 5.0, 100.0);
    let ans = answer(&mut r.app);
    std::thread::sleep(Duration::from_millis(300));
    let probe_lines: Vec<String> = r
        .lines()
        .into_iter()
        .filter(|l| l.contains("G38"))
        .collect();
    assert!(matches!(ans, Ans::Err(_)), "paused: answered {ans:?}");
    assert!(probe_lines.is_empty(), "paused: {probe_lines:?}");
}

#[test]
fn s14_c5_a_calibration_write_and_a_work_zero_write_during_a_job_reach_no_byte() {
    let mut r = slow_rig();
    let old = read_x(&mut r.app);
    start_long_job(&mut r);
    r.mark();
    let m = write_x(&mut r.app, Some(old));
    std::thread::sleep(Duration::from_millis(300));
    let refused = matches!(m, Message::Error { .. })
        || matches!(&m, Message::SettingsWritten { results, .. }
            if results.iter().all(|x| x.outcome != WriteOutcome::Written));
    assert!(
        refused,
        "a calibration write during a job was answered {m:?}"
    );
    assert!(
        !wrote_setting(&r),
        "$100 reached the controller during a job: {:?}",
        r.lines()
    );
    let p = points(
        &mut r.app,
        PointKey::G54,
        PointSet::Values {
            x: Some(Millimetres(7.5)),
            y: None,
            z: None,
        },
    );
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        matches!(p, Message::Error { .. }),
        "a work-zero write during a job: {p:?}"
    );
    assert!(
        !r.lines().iter().any(|l| l.starts_with("G10")),
        "G10 reached the controller during a job: {:?}",
        r.lines()
    );
}

#[test]
fn s14_c9_a_member_gets_owner_required_for_a_calibration_write_with_zero_bytes() {
    let mut r = rig();
    let old = read_x(&mut r.app);
    r.mark();
    let m = write_x(&mut r.member, Some(old));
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
    std::thread::sleep(Duration::from_millis(300));
    assert!(!wrote_setting(&r), "{:?}", r.lines());
}

#[test]
fn s14_c4_a_calibration_write_with_a_stale_base_writes_nothing_and_says_changed() {
    let mut r = rig();
    let _first = read_x(&mut r.app);
    // The base the proposal was computed from is not what the controller has now.
    let old = SettingText::new("123.456").unwrap();
    r.mark();
    let m = write_x(&mut r.app, Some(old));
    std::thread::sleep(Duration::from_millis(300));
    match m {
        Message::SettingsWritten { results, .. } => {
            assert_eq!(results[0].outcome, WriteOutcome::Changed, "{results:?}");
        }
        other => panic!("{other:?}"),
    }
    assert!(!wrote_setting(&r), "{:?}", r.lines());
}
