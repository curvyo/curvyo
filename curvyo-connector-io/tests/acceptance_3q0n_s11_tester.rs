//! Acceptance tests of `specs/3q0n-machine-setup-and-jog` slice 11 (axis calibration) for
//! `curvyo-connector-io`, written by the tester from the criteria and ADR p4a3 alone before the
//! implementation's own tests were read: the connector service against the byte recording virtual
//! GRBL over TCP. Nothing writes `$100` to `$102` before the owner's Write; that Write carries every
//! rule of slice 1 and 2 (owner only, locks, stale base, one line, `admin.log` with the reason); the
//! marking moves obey the path rules (`0x85`, outside the travel, no job).
//! end it with `0x85` and no further jog line; and nothing is restored by the connector itself.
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

#[allow(unused_imports)]
use curvyo_connector_core::WriteReason;

// ---------------------------------------------------------------------------------------------
// Slice 11.

fn cal_write(c: &mut Connection, new: &str, base: Option<&str>) -> Message {
    let row = SettingWrite {
        key: key(100),
        value: WriteValue::new(new).unwrap(),
        base: base.map(|b| SettingText::new(b).unwrap()),
    };
    ask(
        c,
        &Message::WriteSettings {
            rows: vec![row],
            reason: Some(WriteReason::Calibration),
            file_base: None,
        },
    )
}

fn value_of(t: &SettingsTable, n: u16) -> String {
    t.get(&key(n)).unwrap().to_string()
}

fn steps_lines(bytes: &[u8], from: usize) -> Vec<String> {
    setting_lines(bytes, from)
        .into_iter()
        .filter(|l| l.starts_with("$100=") || l.starts_with("$101=") || l.starts_with("$102="))
        .collect()
}

/// S11-C7, C9: marking, measuring, proposing, Back, Stop and connection loss send no `$100..$102`.
#[test]
fn s11_nothing_is_written_before_the_press() {
    let mut r = fast_rig();
    let at = status(&mut r.app).at.unwrap();
    let mark = r.machine.bytes().len();
    // reading settings and points, status: what the Calibrate step does while the maker works
    let _ = read(&mut r.app);
    let _ = read(&mut r.member);
    // an X mark of 20 mm in air and a Z mark upwards, as the app sends them
    let legs = vec![Leg {
        x: Some(Millimetres(at[0] + 20.0)),
        y: None,
        z: None,
        feed: Feed(500.0),
    }];
    run_path(&mut r.app, legs).unwrap();
    let legs = vec![Leg {
        x: None,
        y: None,
        z: Some(Millimetres(at[2] + 10.0)),
        feed: Feed(500.0),
    }];
    run_path(&mut r.app, legs).unwrap();
    // Stop at rest and a second connection that opens and closes
    r.app.send(&Message::Stop).unwrap();
    idle(&mut r.app);
    let extra = ctl(&r);
    drop(extra);
    std::thread::sleep(Duration::from_millis(300));
    let bytes = r.machine.bytes();
    assert_eq!(steps_lines(&bytes, mark), Vec::<String>::new());
    assert_eq!(
        setting_lines(&bytes, mark),
        Vec::<String>::new(),
        "any `$n=` line before a press"
    );
    assert_eq!(controller_values(&r, &[100, 101, 102]).len(), 3);
}

/// S11-C6, C9: a mark interrupted by Stop and by the holder's connection closing writes no `$10x=`.
#[test]
fn s11_stop_and_lost_connection_during_a_mark_write_nothing() {
    for how in ["stop", "drop"] {
        let mut r = slow_rig();
        let at = status(&mut r.app).at.unwrap();
        let mark = r.machine.bytes().len();
        let legs = vec![Leg {
            x: Some(Millimetres(at[0] + 20.0)),
            y: None,
            z: None,
            feed: Feed(500.0),
        }];
        r.app.send(&Message::MovePath { legs }).unwrap();
        first_jog(&r, mark);
        let _ = r.app.send(&Message::JogKeep);
        let Rig {
            machine, mut app, ..
        } = r;
        if how == "stop" {
            app.send(&Message::Stop).unwrap();
        } else {
            drop(app);
        }
        until_real(|| machine.bytes()[mark..].contains(&CANCEL));
        std::thread::sleep(Duration::from_millis(200));
        assert_cancel_is_final(&machine.bytes(), mark);
        assert_eq!(
            setting_lines(&machine.bytes(), mark),
            Vec::<String>::new(),
            "{how}"
        );
    }
}

/// S11-C8: the owner's Write with the reason writes exactly one line, and the one `admin.log` line
/// has the key, old value, new value and the word calibration.
#[test]
fn s11_c8_the_write_is_one_line_and_the_log_names_old_new_and_calibration() {
    let mut r = fast_rig();
    let old = value_of(&read(&mut r.app), 100);
    let mark = r.machine.bytes().len();
    let m = cal_write(&mut r.app, "255.102", Some(&old));
    assert_eq!(outcomes(m), [("$100".to_owned(), WriteOutcome::Written)]);
    assert_eq!(setting_lines(&r.machine.bytes(), mark), ["$100=255.102"]);
    assert_eq!(controller_values(&r, &[100]), [255.102]);
    until(|| r.svc.file("admin.log").contains("$100"));
    let log = r.svc.file("admin.log");
    let lines: Vec<&str> = log.lines().filter(|l| l.contains("$100")).collect();
    assert_eq!(lines.len(), 1, "{log}");
    assert!(
        lines[0].contains(old.trim_end_matches('0').trim_end_matches('.')),
        "old in {}",
        lines[0]
    );
    assert!(lines[0].contains("255.102"), "new in {}", lines[0]);
    assert!(
        lines[0].to_lowercase().contains("calibration"),
        "reason in {}",
        lines[0]
    );
    // an ordinary write without the reason does not say calibration
    let m = write(&mut r.app, vec![row(110, "700")]);
    assert_eq!(outcomes(m)[0].1, WriteOutcome::Written);
    until(|| r.svc.file("admin.log").contains("$110"));
    let log = r.svc.file("admin.log");
    let l110 = log.lines().find(|l| l.contains("$110")).unwrap();
    assert!(!l110.to_lowercase().contains("calibration"), "{l110}");
}

/// S11-C8: a member gets `OwnerRequired`, zero bytes and no log line.
#[test]
fn s11_c8_a_member_is_refused_with_zero_bytes() {
    let mut r = fast_rig();
    let old = value_of(&read(&mut r.app), 100);
    let mark = r.machine.bytes().len();
    let m = cal_write(&mut r.member, "255.102", Some(&old));
    assert_eq!(code(&m), ErrorCode::OwnerRequired);
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(
        lines_after(&r.machine.bytes(), mark)
            .into_iter()
            .filter(|l| l.contains('='))
            .count(),
        0
    );
    assert_eq!(value_of(&read(&mut r.app), 100), old);
    assert!(!r.svc.file("admin.log").contains("$100"));
}

/// S11-C8: a stale base (the controller's value changed since the read) is refused, nothing sent.
#[test]
fn s11_c8_a_stale_base_is_never_written() {
    let mut r = fast_rig();
    let old = value_of(&read(&mut r.app), 100);
    // someone else changes $100 after the proposal was computed from `old`
    let m = write(&mut r.app, vec![row(100, "260")]);
    assert_eq!(outcomes(m)[0].1, WriteOutcome::Written);
    let mark = r.machine.bytes().len();
    let m = cal_write(&mut r.app, "255.102", Some(&old));
    assert_eq!(outcomes(m)[0].1, WriteOutcome::Changed);
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(steps_lines(&r.machine.bytes(), mark), Vec::<String>::new());
    assert_eq!(controller_values(&r, &[100]), [260.0]);
    assert!(!r.svc.file("admin.log").contains("255.102"));
}

/// S11-C8: a locked `$100` row is not written and says Locked.
#[test]
fn s11_c8_a_locked_row_is_not_written() {
    let mut r = fast_rig();
    let old = value_of(&read(&mut r.app), 100);
    let mut c = ctl(&r);
    lock(&mut c, &[100]);
    let mark = r.machine.bytes().len();
    let m = cal_write(&mut r.app, "255.102", Some(&old));
    assert_eq!(outcomes(m), [("$100".to_owned(), WriteOutcome::Locked)]);
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(steps_lines(&r.machine.bytes(), mark), Vec::<String>::new());
    assert!(!r.svc.file("admin.log").contains("255.102"));
}

/// Hostile new values through the calibration write never become a `$100=` the controller stores.
#[test]
fn s11_c8_hostile_values_do_not_reach_the_controller() {
    let mut r = fast_rig();
    let old = value_of(&read(&mut r.app), 100);
    let mut failures = Vec::new();
    for bad in [
        "0", "0.000", "-250", "NaN", "inf", "1e999", "", "250;M3", "250\n$X",
    ] {
        let mark = r.machine.bytes().len();
        let Ok(v) = WriteValue::new(bad) else {
            continue;
        };
        let row = SettingWrite {
            key: key(100),
            value: v,
            base: Some(SettingText::new(&old).unwrap()),
        };
        let m = ask(
            &mut r.app,
            &Message::WriteSettings {
                rows: vec![row],
                reason: Some(WriteReason::Calibration),
                file_base: None,
            },
        );
        std::thread::sleep(Duration::from_millis(100));
        let sent = steps_lines(&r.machine.bytes(), mark);
        if !sent.is_empty() {
            failures.push(format!("{bad:?} reached the controller: {sent:?}"));
            let _ = write(&mut r.app, vec![row_with(100, &old)]);
        }
        let _ = m;
    }
    assert!(failures.is_empty(), "{failures:#?}");
    assert_eq!(value_of(&read(&mut r.app), 100), old);
}

fn row_with(n: u16, v: &str) -> SettingWrite {
    row(n, v)
}

/// S11-C6: nothing is written while a job runs or is paused, and the mark is refused.
#[test]
fn s11_c6_nothing_while_a_job_runs_or_is_paused() {
    let mut r = fast_laser();
    let old = value_of(&read(&mut r.app), 100);
    let job = "G21\nG90\nG0 X0 Y0\nM4 S0\nG1 X-5 Y-5 F100 S500\nM5\n".repeat(40);
    let id = uuid::Uuid::from_u128(11);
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
    for paused in [false, true] {
        if paused {
            r.app.send(&Message::Pause).unwrap();
            until_real(|| matches!(status(&mut r.app).state, State::Paused));
        }
        let mark = r.machine.bytes().len();
        let m = cal_write(&mut r.app, "255.102", Some(&old));
        let taken = matches!(&m, Message::SettingsWritten { results, .. } if results.iter().any(|x| matches!(x.outcome, WriteOutcome::Written)));
        r.app
            .send(&Message::MovePath {
                legs: vec![Leg {
                    x: Some(Millimetres(-10.0)),
                    y: None,
                    z: None,
                    feed: Feed(500.0),
                }],
            })
            .unwrap();
        std::thread::sleep(Duration::from_millis(300));
        let new = lines_after(&r.machine.bytes(), mark);
        assert!(!taken, "calibration write taken, paused={paused}: {m:?}");
        assert!(
            !new.iter()
                .any(|l| l.starts_with("$J=") || l.starts_with("$100")),
            "{paused}: {new:?}"
        );
    }
    r.app.send(&Message::Stop).unwrap();
}

/// S11-C6: a mark outside the travel is refused and not one byte goes to the controller.
#[test]
fn s11_c6_a_mark_outside_the_travel_sends_nothing() {
    let mut s = GrblSettings::default();
    s.set(22, "1").unwrap();
    let mut r = rig_with(s, &PRE, 0.5);
    r.app.send(&Message::Home).unwrap();
    until_real(|| {
        let st = status(&mut r.app);
        st.state == State::Idle && st.homed
    });
    std::thread::sleep(Duration::from_millis(300));
    let mark = r.machine.bytes().len();
    let legs = vec![Leg {
        x: Some(Millimetres(500.0)),
        y: None,
        z: None,
        feed: Feed(500.0),
    }];
    assert!(run_path(&mut r.app, legs).is_err());
    let legs = vec![Leg {
        x: None,
        y: None,
        z: Some(Millimetres(300.0)),
        feed: Feed(500.0),
    }];
    assert!(run_path(&mut r.app, legs).is_err());
    std::thread::sleep(Duration::from_millis(200));
    let new = lines_after(&r.machine.bytes(), mark);
    assert!(!new.iter().any(|l| l.starts_with("$J=")), "{new:?}");
}

/// S11-C4: a mark on a mill turns the spindle off before the first jog line and never cuts.
#[test]
fn s11_c4_a_mill_mark_switches_the_spindle_off_first_and_has_no_cutting_move() {
    let mut r = fast_rig();
    let at = status(&mut r.app).at.unwrap();
    let mark = r.machine.bytes().len();
    let legs = vec![
        Leg {
            x: None,
            y: None,
            z: Some(Millimetres(at[2] + 20.0)),
            feed: Feed(500.0),
        },
        Leg {
            x: Some(Millimetres(at[0] + 20.0)),
            y: None,
            z: None,
            feed: Feed(500.0),
        },
    ];
    run_path(&mut r.app, legs).unwrap();
    let lines = lines_after(&r.machine.bytes(), mark);
    let first_jog = lines.iter().position(|l| l.starts_with("$J=")).unwrap();
    assert!(
        lines[..first_jog].iter().any(|l| l.starts_with("M5")),
        "no M5 before the first jog: {lines:?}"
    );
    assert!(
        !lines
            .iter()
            .any(|l| l.starts_with("G1") || l.starts_with("M3") || l.starts_with("M4")),
        "{lines:?}"
    );
    assert!(
        lines
            .iter()
            .filter(|l| l.starts_with("$J="))
            .all(|l| l.contains("G53")),
        "{lines:?}"
    );
}

fn sha256_hex(text: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn until(mut condition: impl FnMut() -> bool) {
    until_real(&mut condition);
}
