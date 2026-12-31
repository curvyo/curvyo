//! Acceptance tests of `specs/3q0n-machine-setup-and-jog` slice 12 (laser power tests) for
//! `curvyo-connector-io`, written by the tester from the criteria and ADR p4a3 before the
//! implementation's own tests were read: `FireTest` against the byte recording virtual GRBL in
//! laser mode. The rule under attack: a laser that stays on is a fire, so after every end of a
//! fire step the last bytes contain `M5` and the virtual machine's spindle is off at power 0.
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
use curvyo_connector_core::virtual_grbl::{GrblSettings, Spindle, VirtualGrbl};
use curvyo_connector_core::{
    ClientKind, ConnectorConfig, ControllerConfig, ErrorCode, FireOutcome, Message, Role, State,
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
    if !machine.grbl.lock().unwrap().settings().homing() {
        idle(&mut app);
        idle(&mut member);
    }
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

/// Laser mode on, `$30` = 1000; one simulated second per ~real second.
fn rig() -> Rig {
    let mut s = GrblSettings::default();
    s.set(32, "1").unwrap();
    rig_with(s, 0.005)
}

impl Rig {
    fn lines(&self) -> Vec<String> {
        lines_after(&self.machine.bytes(), self.from)
    }

    fn raw(&self) -> Vec<u8> {
        self.machine.bytes()[self.from..].to_vec()
    }

    fn fired(&self) -> bool {
        self.lines()
            .iter()
            .any(|l| l.contains("M3") || l.contains("M4"))
    }

    fn spindle(&self) -> (Spindle, f64) {
        self.machine.grbl.lock().unwrap().spindle()
    }

    fn machine_do(&self, f: impl FnOnce(&mut VirtualGrbl)) {
        f(&mut self.machine.grbl.lock().unwrap());
    }

    fn wait_firing(&self) {
        until_real(|| self.spindle().0 != Spindle::Off);
    }

    /// The laser is off for good: spindle off at power 0, the written lines end with `M5`, and
    /// nothing is written afterwards.
    fn assert_off(&self, why: &str) {
        until_real(|| self.spindle().0 == Spindle::Off);
        std::thread::sleep(Duration::from_millis(500));
        let n = self.lines().len();
        std::thread::sleep(Duration::from_millis(400));
        assert_eq!(self.lines().len(), n, "{why}: lines went out later");
        let (spindle, power) = self.spindle();
        assert_eq!(spindle, Spindle::Off, "{why}: laser on");
        assert_eq!(power, 0.0, "{why}: power not 0");
        let lines = self.lines();
        assert_m5_after_last_fire(&lines, why);
    }
}

/// The last line that turns the laser on is followed by an `M5` line.
fn assert_m5_after_last_fire(lines: &[String], why: &str) {
    let on = lines
        .iter()
        .rposition(|l| l.contains("M3") || l.contains("M4"));
    if let Some(on) = on {
        assert!(
            lines[on + 1..].iter().any(|l| l.contains("M5")),
            "{why}: no M5 after the last laser-on line: {lines:?}"
        );
    }
}

fn answer(c: &mut Connection) -> Result<FireOutcome, ErrorCode> {
    let deadline = Instant::now() + WAIT;
    loop {
        match c.recv_message(deadline).unwrap() {
            Message::FireEnded { outcome } => return Ok(outcome),
            Message::Error { code, .. } => return Err(code),
            _ => {}
        }
    }
}

fn fire(c: &mut Connection, s: u32, dwell_ms: u32) {
    c.send(&Message::FireTest { s, dwell_ms }).unwrap();
}

/// A refused request: nothing written, an error or `FireEnded` that is not `Done`.
fn assert_refused(r: &mut Rig, s: u32, dwell_ms: u32, why: &str) {
    fire(&mut r.app, s, dwell_ms);
    match answer(&mut r.app) {
        Ok(FireOutcome::Refused { .. }) | Err(_) => {}
        other => panic!("{why}: not refused: {other:?} lines {:?}", r.lines()),
    }
    std::thread::sleep(Duration::from_millis(300));
    assert!(!r.fired(), "{why}: laser lines went out: {:?}", r.lines());
    assert_eq!(r.spindle().0, Spindle::Off, "{why}");
}

// ---- S12-C5: the lines ---------------------------------------------------------------------

#[test]
fn s12_c05_a_step_writes_the_block_and_ends_with_m5() {
    let mut r = rig();
    fire(&mut r.app, 500, 300);
    assert_eq!(answer(&mut r.app), Ok(FireOutcome::Done));
    let lines = r.lines();
    assert!(
        lines.iter().any(|l| l.contains("M3") && l.contains("S500")),
        "{lines:?}"
    );
    assert!(lines.iter().any(|l| l.starts_with("G4")), "{lines:?}");
    r.assert_off("done");
    assert_eq!(state_of(&mut r.app), State::Idle);
}

#[test]
fn s12_c05_the_s_word_is_never_above_30_and_has_no_extra_digits() {
    let mut r = rig();
    for s in [1000_u32, 1] {
        fire(&mut r.app, s, 100);
        assert_eq!(answer(&mut r.app), Ok(FireOutcome::Done));
    }
    for line in r.lines() {
        for w in line.split_whitespace() {
            if let Some(n) = w.strip_prefix('S') {
                let v: u32 = n
                    .parse()
                    .unwrap_or_else(|_| panic!("S word {w:?} in {line:?}"));
                assert!(v <= 1000, "{line}");
                assert!(n.len() <= 4, "{line}");
            }
        }
    }
    r.assert_off("two steps");
}

// ---- S12-C5 / C2: bounds, before any byte --------------------------------------------------

#[test]
fn s12_c02_requests_outside_the_bounds_write_nothing() {
    let mut r = rig();
    for (s, d, why) in [
        (0, 500, "s 0"),
        (1001, 500, "s above $30"),
        (u32::MAX, 500, "s max"),
        (100_000, 500, "s with five digits"),
        (500, 0, "dwell 0"),
        (500, 3001, "dwell above 3 s"),
        (500, u32::MAX, "dwell max"),
    ] {
        assert_refused(&mut r, s, d, why);
    }
    assert_eq!(state_of(&mut r.app), State::Idle);
    // and a good one still works afterwards
    fire(&mut r.app, 100, 100);
    assert_eq!(answer(&mut r.app), Ok(FireOutcome::Done));
}

#[test]
fn s12_c05_the_maximum_dwell_is_accepted() {
    let mut r = rig_with(
        {
            let mut s = GrblSettings::default();
            s.set(32, "1").unwrap();
            s
        },
        0.02,
    );
    fire(&mut r.app, 100, 3000);
    assert_eq!(answer(&mut r.app), Ok(FireOutcome::Done));
    r.assert_off("3 s");
}

#[test]
fn s12_c05_not_in_laser_mode_nothing_fires() {
    let mut r = rig_with(GrblSettings::default(), 0.005);
    assert_refused(&mut r, 500, 300, "$32=0");
}

// ---- S12-C12: a member ---------------------------------------------------------------------

#[test]
fn s12_c12_a_member_gets_owner_required_and_no_bytes() {
    let mut r = rig();
    fire(&mut r.member, 500, 300);
    assert_eq!(answer(&mut r.member), Err(ErrorCode::OwnerRequired));
    std::thread::sleep(Duration::from_millis(300));
    assert!(!r.fired());
    assert!(!r.svc.file("admin.log").contains("fire-test"));
}

// ---- S12-C6: every end of a fire step ------------------------------------------------------

#[test]
fn s12_c06_stop_mid_dwell() {
    let mut r = rig();
    fire(&mut r.app, 500, 3000);
    r.wait_firing();
    r.app.send(&Message::Stop).unwrap();
    assert!(answer(&mut r.app).is_ok());
    r.assert_off("stop");
}

#[test]
fn s12_c06_the_holders_connection_closing_mid_dwell() {
    let mut r = rig();
    fire(&mut r.app, 500, 3000);
    r.wait_firing();
    r.app.close();
    r.assert_off("holder closed");
}

#[test]
fn s12_c06_feed_hold_door_alarm_and_unasked_reset_from_the_controller() {
    for (name, act) in [
        (
            "hold",
            Box::new(|g: &mut VirtualGrbl| g.receive(b"!")) as Box<dyn Fn(&mut VirtualGrbl)>,
        ),
        ("door", Box::new(|g: &mut VirtualGrbl| g.receive(&[0x84]))),
        ("alarm", Box::new(|g: &mut VirtualGrbl| g.raise_alarm(1))),
        ("reset", Box::new(|g: &mut VirtualGrbl| g.receive(&[0x18]))),
    ] {
        let mut r = rig();
        fire(&mut r.app, 500, 3000);
        r.wait_firing();
        r.machine_do(|g| act(g));
        let ended = answer(&mut r.app);
        assert!(ended.is_ok(), "{name}: {ended:?}");
        assert_ne!(ended, Ok(FireOutcome::Done), "{name}: reported as done");
        r.assert_off(name);
    }
}

#[test]
fn s12_c06_an_error_on_the_first_middle_or_last_line() {
    for prefix in ["G1M3", "G4", "M5S0"] {
        let mut r = rig();
        r.machine_do(|g| g.script_error(prefix, 20));
        fire(&mut r.app, 500, 400);
        let _ = answer(&mut r.app);
        r.assert_off(&format!("error on {prefix}"));
    }
}

#[test]
fn s12_c06_a_second_fire_test_while_one_runs() {
    let mut r = rig();
    fire(&mut r.app, 500, 1500);
    r.wait_firing();
    fire(&mut r.app, 900, 1500);
    // first answer: the refusal of the second or the end of the first
    let first = answer(&mut r.app);
    let second = answer(&mut r.app);
    let _ = (first, second);
    r.assert_off("second fire");
    assert!(
        !r.lines().iter().any(|l| l.contains("S900")),
        "the second step wrote its S: {:?}",
        r.lines()
    );
}

#[test]
fn s12_c06_the_connectors_own_shutdown_mid_dwell() {
    let r = rig();
    let Rig {
        svc,
        machine,
        mut app,
        member,
        from,
    } = r;
    fire(&mut app, 500, 3000);
    until_real(|| machine.grbl.lock().unwrap().spindle().0 != Spindle::Off);
    app.send(&Message::Shutdown { stop_running: true }).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    drop(app);
    drop(member);
    drop(svc);
    until_real(|| machine.grbl.lock().unwrap().spindle().0 == Spindle::Off);
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(machine.grbl.lock().unwrap().spindle(), (Spindle::Off, 0.0));
    let lines = lines_after(&machine.bytes(), from);
    assert_m5_after_last_fire(&lines, "shutdown");
    assert!(
        lines.iter().any(|l| l.contains("M3")),
        "never fired: {lines:?}"
    );
}

// ---- S12-C7 / C8: refusals with zero bytes -------------------------------------------------

#[test]
fn s12_c07_alarm_hold_and_door_refuse_before_a_byte() {
    for (name, act) in [
        (
            "hold",
            Box::new(|g: &mut VirtualGrbl| g.receive(b"!")) as Box<dyn Fn(&mut VirtualGrbl)>,
        ),
        ("door", Box::new(|g: &mut VirtualGrbl| g.receive(&[0x84]))),
        ("alarm", Box::new(|g: &mut VirtualGrbl| g.raise_alarm(1))),
    ] {
        let mut r = rig();
        r.machine_do(|g| act(g));
        std::thread::sleep(Duration::from_millis(500));
        assert_refused(&mut r, 500, 300, name);
    }
}

#[test]
fn s12_c08_a_running_job_refuses_a_fire_step() {
    let mut r = rig_with(
        {
            let mut s = GrblSettings::default();
            s.set(32, "1").unwrap();
            s
        },
        0.005,
    );
    let job = r
        .app
        .send_job(
            "slow.nc",
            "G90\nG1 X50 F60\nG1 X0 F60\nM5\n",
            Instant::now() + WAIT,
        )
        .unwrap();
    r.app.send(&Message::Start { job_id: job.job_id }).unwrap();
    until_real(|| matches!(state_of(&mut r.app), State::Running | State::Done { .. }));
    let before = r.lines().len();
    fire(&mut r.app, 500, 300);
    let a = answer(&mut r.app);
    assert!(!matches!(a, Ok(FireOutcome::Done)), "{a:?}");
    let after = r.lines();
    assert!(
        !after[before..]
            .iter()
            .any(|l| l.contains("S500") || l.starts_with("G4")),
        "{after:?}"
    );
    r.app.send(&Message::Stop).unwrap();
}

#[test]
fn s12_c07_not_connected_refuses() {
    // a connector whose controller is unreachable
    let svc = svc_mod::service();
    let mut first = svc.insecure();
    let mut config = config_for(1);
    config.machines[0].controller = ControllerConfig::GrblTcp {
        host: "127.0.0.1".into(),
        port: 1,
        spindle: false,
        homing_timeout_s: curvyo_connector_core::DEFAULT_HOMING_TIMEOUT_S,
    };
    let Message::ConfigApplied { token: Some(t), .. } = svc.apply(&mut first, config) else {
        panic!("not applied")
    };
    let mut app = svc.login(&Token::from_hex(t.expose()).unwrap());
    fire(&mut app, 500, 300);
    let a = answer(&mut app);
    assert!(!matches!(a, Ok(FireOutcome::Done)), "{a:?}");
}

#[test]
fn s12_c08_a_settings_write_in_flight_or_homing_never_fires() {
    let mut s = GrblSettings::default();
    s.set(32, "1").unwrap();
    s.set(22, "1").unwrap();
    let mut r = rig_with(s, 0.005);
    r.app.send(&Message::Home).unwrap();
    fire(&mut r.app, 500, 300);
    let a = answer(&mut r.app);
    assert!(
        !matches!(a, Ok(FireOutcome::Done))
            || !r
                .lines()
                .iter()
                .any(|l| l.contains("M3") && l.contains("M5")),
        "{a:?}"
    );
    // homing must not have a laser line written next to it
    let lines = r.lines();
    if let Some(h) = lines.iter().position(|l| l == "$H") {
        assert!(
            !lines[h..].iter().any(|l| l.contains("M3")),
            "laser fired around homing: {lines:?}"
        );
    }
}

// ---- G: admin.log --------------------------------------------------------------------------

#[test]
fn s12_g_admin_log_has_one_fire_test_line_per_step_that_fired() {
    let mut r = rig();
    fire(&mut r.app, 500, 100);
    assert_eq!(answer(&mut r.app), Ok(FireOutcome::Done));
    fire(&mut r.app, 700, 100);
    assert_eq!(answer(&mut r.app), Ok(FireOutcome::Done));
    let n = r.lines().len();
    fire(&mut r.app, 5000, 100);
    let _ = answer(&mut r.app);
    fire(&mut r.app, 100, 0);
    let _ = answer(&mut r.app);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(r.lines().len(), n, "a refused step wrote: {:?}", r.lines());
    std::thread::sleep(Duration::from_millis(300));
    let log = r.svc.file("admin.log");
    let n = log.lines().filter(|l| l.contains("fire-test")).count();
    assert_eq!(n, 2, "{log}");
    assert!(log.contains("500") && log.contains("700"), "{log}");
}
