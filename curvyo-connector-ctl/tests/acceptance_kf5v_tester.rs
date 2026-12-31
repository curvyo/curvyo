//! Acceptance tests of `specs/kf5v-go-to-position` (Go to position), the `curvyoctl goto` side
//! (criteria 2 to 15, edge cases), written by the tester from the specification alone: the command
//! line against a configured connector driving the virtual GRBL, whose every received byte is kept.
//!
//! Work coordinates in these tests: the rig's G54 offset is (-10, -10, -40), so
//! machine = work + offset and work = machine - offset.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines,
    clippy::assert_is_empty,
    clippy::unnecessary_wraps,
    clippy::similar_names,
    clippy::manual_contains,
    clippy::redundant_closure_for_method_calls,
    clippy::format_collect,
    clippy::single_element_loop
)]

use std::io::{ErrorKind, Read as _, Write as _};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

mod common;

use common::{Computer, Connector, WAIT, app_login, app_pairs, code_of, computer, connector};
use curvyo_connector_core::virtual_grbl::{GrblSettings, VirtualGrbl};
use curvyo_connector_core::{Message, State};
use curvyo_connector_io::client::Connection;

const CANCEL: u8 = 0x85;

struct Machine {
    port: u16,
    received: Arc<Mutex<Vec<u8>>>,
    grbl: Arc<Mutex<VirtualGrbl>>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Machine {
    fn start(settings: GrblSettings, pre: &[&str]) -> Self {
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
                        g.advance(0.05)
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

fn jogs(lines: &[String]) -> Vec<String> {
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

fn has_axis(line: &str, letter: char) -> bool {
    line.split_whitespace()
        .any(|w| w.starts_with(letter) && w[1..].parse::<f64>().is_ok())
}

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.01)
}

struct Rig {
    machine: Machine,
    marc: Computer,
    connector: Connector,
}

/// G54 is set to (-10, -10, -40) by the first line; the last line puts the head at machine
/// (-30, -20, -100), which is work (-20, -10, -60).
const PRE: [&str; 3] = [
    "G10 L2 P1 X-10 Y-10 Z-40",
    "G10 L2 P2 X-100 Y-60 Z-80",
    "G53 G0 X-30 Y-20 Z-100",
];

fn config_text(port: u16) -> String {
    format!(
        "format = 3\nname = \"workshop-laser\"\nowner = \"Marc\"\n\n[controller]\nkind = \"grbl-tcp\"\nhost = \"127.0.0.1\"\nport = {port}\n"
    )
}

fn rig_with(settings: GrblSettings, pre: &[&str]) -> Rig {
    let homing = settings.homing();
    let machine = Machine::start(settings, pre);
    let connector = connector();
    let mut marc = computer("marc-laptop");
    std::fs::write(&marc.config, config_text(machine.port)).unwrap();
    marc.setup(&connector);
    if !homing {
        let until = Instant::now() + WAIT;
        while marc.run(&["settings", "get"]).code != 0 {
            assert!(Instant::now() < until, "the connector never read settings");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    std::thread::sleep(Duration::from_millis(300));
    Rig {
        machine,
        marc,
        connector,
    }
}

fn rig() -> Rig {
    rig_with(GrblSettings::default(), &PRE)
}

/// An owner app connection, to send what the app sends.
fn owner_app(r: &mut Rig) -> Connection {
    let out = r.marc.ok(&["pair", "--owner", "--name", "app-owner"]);
    let token = app_pairs(&r.connector, &code_of(&out));
    app_login(&r.connector, &token)
}

fn status(c: &mut Connection) -> (State, bool) {
    c.send(&Message::GetStatus).unwrap();
    loop {
        if let Message::Status { state, homed, .. } = c.recv_message(Instant::now() + WAIT).unwrap()
        {
            return (state, homed);
        }
    }
}

fn until_real(mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + WAIT;
    while !condition() {
        assert!(Instant::now() < deadline, "condition never held");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// A rig with homing on, homed once through the owner app.
fn homed_rig() -> (Rig, Connection) {
    let mut s = GrblSettings::default();
    s.set(22, "1").unwrap();
    let mut r = rig_with(s, &[]);
    let mut app = owner_app(&mut r);
    app.send(&Message::Home).unwrap();
    until_real(|| {
        let (state, homed) = status(&mut app);
        state == State::Idle && homed
    });
    (r, app)
}

// ---------------------------------------------------------------------------------------------
// Criterion 2: typed axes move, empty axes stay, nothing typed sends nothing.

#[test]
fn kf5v_c02_only_the_typed_axis_moves_and_the_empty_ones_stay() {
    let mut r = rig();
    let mark = r.machine.bytes().len();
    // Work X -5 is machine X -15 (offset -10); Y and Z stay.
    let ran = r.marc.run(&["goto", "--x", "-5"]);
    assert_eq!(ran.code, 0, "{ran:?}");
    assert!(
        near(r.machine.pos(), [-15.0, -20.0, -100.0]),
        "{:?}",
        r.machine.pos()
    );
    assert_eq!(jogs(&lines_after(&r.machine.bytes(), mark)).len(), 1);
}

#[test]
fn kf5v_c02_no_axis_typed_is_a_usage_error_and_sends_nothing() {
    let mut r = rig();
    let mark = r.machine.bytes().len();
    let here = r.machine.pos();
    let ran = r.marc.run(&["goto"]);
    assert_ne!(ran.code, 0, "{ran:?}");
    assert!(jogs(&lines_after(&r.machine.bytes(), mark)).is_empty());
    assert!(near(r.machine.pos(), here));
}

// ---------------------------------------------------------------------------------------------
// Criterion 3 and 5: work coordinates in, machine coordinates out, one jog line per leg.

#[test]
fn kf5v_c03_c05_the_head_ends_where_the_typed_work_numbers_are_and_each_leg_is_a_machine_jog_line()
{
    let mut r = rig();
    let mark = r.machine.bytes().len();
    // Work (-5, -5, -50) is machine (-15, -15, -90).
    let ran = r
        .marc
        .run(&["goto", "--x", "-5", "--y", "-5", "--z", "-50"]);
    assert_eq!(ran.code, 0, "{ran:?}");
    assert!(
        near(r.machine.pos(), [-15.0, -15.0, -90.0]),
        "{:?}",
        r.machine.pos()
    );
    let lines = jogs(&lines_after(&r.machine.bytes(), mark));
    assert!(!lines.is_empty(), "no jog line");
    for l in &lines {
        assert!(l.starts_with("$J=G90 G53 G21 "), "{l}");
        assert!(l.contains(" F"), "no feed in {l}");
    }
    // The XY leg carries the machine numbers, not the typed work ones.
    let xy = lines.iter().find(|l| has_axis(l, 'X')).expect("an XY leg");
    assert_eq!(word(xy, 'X'), Some(-15.0), "{xy}");
    assert_eq!(word(xy, 'Y'), Some(-15.0), "{xy}");
}

// ---------------------------------------------------------------------------------------------
// Criterion 4: the leg order.

#[test]
fn kf5v_c04_z_goes_up_first_and_the_xy_leg_follows() {
    let mut r = rig();
    let mark = r.machine.bytes().len();
    // Current Z is machine -100 (work -60); work Z -20 is machine -60: up.
    let ran = r
        .marc
        .run(&["goto", "--x", "-5", "--y", "-5", "--z", "-20"]);
    assert_eq!(ran.code, 0, "{ran:?}");
    let lines = jogs(&lines_after(&r.machine.bytes(), mark));
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(
        !has_axis(&lines[0], 'X') && !has_axis(&lines[0], 'Y') && has_axis(&lines[0], 'Z'),
        "first leg is not Z only: {}",
        lines[0]
    );
    assert!(has_axis(&lines[1], 'X') && has_axis(&lines[1], 'Y') && !has_axis(&lines[1], 'Z'));
    assert!(
        near(r.machine.pos(), [-15.0, -15.0, -60.0]),
        "{:?}",
        r.machine.pos()
    );
}

#[test]
fn kf5v_c04_z_goes_down_last_and_the_xy_leg_comes_first() {
    let mut r = rig();
    // Up first, so that the next move goes down.
    let ran = r.marc.run(&["goto", "--z", "-20"]);
    assert_eq!(ran.code, 0, "{ran:?}");
    let mark = r.machine.bytes().len();
    // Work Z -60 is machine -100: down from machine -60.
    let ran = r
        .marc
        .run(&["goto", "--x", "-5", "--y", "-5", "--z", "-60"]);
    assert_eq!(ran.code, 0, "{ran:?}");
    let lines = jogs(&lines_after(&r.machine.bytes(), mark));
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(has_axis(&lines[0], 'X') && has_axis(&lines[0], 'Y') && !has_axis(&lines[0], 'Z'));
    assert!(!has_axis(&lines[1], 'X') && !has_axis(&lines[1], 'Y') && has_axis(&lines[1], 'Z'));
    assert!(
        near(r.machine.pos(), [-15.0, -15.0, -100.0]),
        "{:?}",
        r.machine.pos()
    );
}

#[test]
fn kf5v_c04_only_z_is_one_leg_and_only_xy_never_moves_z() {
    let mut r = rig();
    let mark = r.machine.bytes().len();
    let ran = r.marc.run(&["goto", "--z", "-20"]);
    assert_eq!(ran.code, 0, "{ran:?}");
    let lines = jogs(&lines_after(&r.machine.bytes(), mark));
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(!has_axis(&lines[0], 'X') && !has_axis(&lines[0], 'Y'));

    let mark = r.machine.bytes().len();
    let z_before = r.machine.pos()[2];
    let ran = r.marc.run(&["goto", "--x", "-5", "--y", "-5"]);
    assert_eq!(ran.code, 0, "{ran:?}");
    let lines = jogs(&lines_after(&r.machine.bytes(), mark));
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(!has_axis(&lines[0], 'Z'), "XY only moved Z: {}", lines[0]);
    assert!((r.machine.pos()[2] - z_before).abs() < 0.01);
}

#[test]
fn kf5v_c04_xy_with_z_equal_to_the_current_z_is_one_xy_leg() {
    let mut r = rig();
    let mark = r.machine.bytes().len();
    // Current work Z is -60; typed -60.004 is within 0.01 mm.
    let ran = r
        .marc
        .run(&["goto", "--x", "-5", "--y", "-5", "--z", "-60.004"]);
    assert_eq!(ran.code, 0, "{ran:?}");
    let lines = jogs(&lines_after(&r.machine.bytes(), mark));
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(has_axis(&lines[0], 'X') && has_axis(&lines[0], 'Y') && !has_axis(&lines[0], 'Z'));
}

// ---------------------------------------------------------------------------------------------
// Criterion 2 and 3 edge: the target equal to the position sends nothing and is no error.

#[test]
fn kf5v_edge_target_equal_to_the_position_sends_nothing_and_is_no_error() {
    let mut r = rig();
    let mark = r.machine.bytes().len();
    // The head is at work (-20, -10, -60).
    let ran = r
        .marc
        .run(&["goto", "--x", "-20", "--y", "-10", "--z", "-60"]);
    assert_eq!(ran.code, 0, "{ran:?}");
    assert_eq!(ran.err, "", "{ran:?}");
    assert!(jogs(&lines_after(&r.machine.bytes(), mark)).is_empty());
}

// ---------------------------------------------------------------------------------------------
// Criterion 6: the feed is the fixed fallback capped by the controller, no feed option.

#[test]
fn kf5v_c06_the_feed_is_not_a_typed_option() {
    let mut r = rig();
    let mark = r.machine.bytes().len();
    let ran = r.marc.run(&["goto", "--x", "-5", "--feed", "100"]);
    assert_ne!(ran.code, 0, "{ran:?}");
    assert!(jogs(&lines_after(&r.machine.bytes(), mark)).is_empty());
}

#[test]
fn kf5v_c06_the_feed_is_capped_by_the_controller_setting() {
    let mut s = GrblSettings::default();
    s.set(110, "100").unwrap();
    s.set(111, "100").unwrap();
    s.set(112, "100").unwrap();
    let mut r = rig_with(s, &PRE);
    let mark = r.machine.bytes().len();
    let ran = r.marc.run(&["goto", "--x", "-5", "--z", "-20"]);
    assert_eq!(ran.code, 0, "{ran:?}");
    for l in jogs(&lines_after(&r.machine.bytes(), mark)) {
        let f = word(&l, 'F').expect("a feed");
        assert!(f <= 100.0 + 1e-9, "feed {f} above $110 in {l}");
    }
}

// ---------------------------------------------------------------------------------------------
// Criterion 7: no laser or spindle word, M5 before the first motion.

#[test]
fn kf5v_c07_m5_comes_before_the_first_motion_and_no_spindle_on_word_is_sent() {
    let mut r = rig();
    let mark = r.machine.bytes().len();
    let ran = r
        .marc
        .run(&["goto", "--x", "-5", "--y", "-5", "--z", "-50"]);
    assert_eq!(ran.code, 0, "{ran:?}");
    let lines = lines_after(&r.machine.bytes(), mark);
    let first_motion = lines
        .iter()
        .position(|l| l.starts_with("$J="))
        .expect("a motion");
    let m5 = lines[..first_motion]
        .iter()
        .any(|l| l.split_whitespace().any(|w| w == "M5"));
    assert!(m5, "no M5 before the first motion: {lines:?}");
    for l in &lines {
        let words: Vec<&str> = l.split_whitespace().collect();
        assert!(
            !words.iter().any(|w| *w == "M3" || *w == "M4"),
            "spindle on in {l}"
        );
        for w in words.iter().filter(|w| w.starts_with('S')) {
            assert_eq!(*w, "S0", "spindle speed in {l}");
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Criterion 9 and 10: the travel and homing, with a homed and an unhomed machine.

#[test]
fn kf5v_c09_homed_a_target_outside_the_travel_is_refused_with_no_bytes_and_the_work_range() {
    let (mut r, _app) = homed_rig();
    let mark = r.machine.bytes().len();
    let here = r.machine.pos();
    // Work X 520 is machine 510 (offset -10), far beyond the travel.
    let ran = r.marc.run(&["goto", "--x", "520"]);
    assert_ne!(ran.code, 0, "{ran:?}");
    let text = format!("{}{}", ran.out, ran.err);
    assert!(text.contains("outside the travel"), "{text}");
    assert!(text.contains("520"), "{text}");
    assert!(jogs(&lines_after(&r.machine.bytes(), mark)).is_empty());
    assert!(near(r.machine.pos(), here));
}

/// A rig with homing on, never homed: a fresh machine with `$22=1` powers up in Alarm.
fn unhomed_rig() -> Rig {
    let mut s = GrblSettings::default();
    s.set(22, "1").unwrap();
    rig_with(s, &PRE)
}

#[test]
fn kf5v_c10_homing_on_and_not_homed_is_refused_with_home_first_and_sends_nothing() {
    // The state is checked before homing: unlocked (Idle) but not homed.
    let mut r = unhomed_rig();
    let mut app = owner_app(&mut r);
    app.send(&Message::Unlock).unwrap();
    until_real(|| status(&mut app) == (State::Idle, false));
    let mark = r.machine.bytes().len();
    let ran = r.marc.run(&["goto", "--x", "-5"]);
    assert_ne!(ran.code, 0, "{ran:?}");
    let text = format!("{}{}", ran.out, ran.err);
    assert!(text.contains("Home first"), "{text}");
    assert!(jogs(&lines_after(&r.machine.bytes(), mark)).is_empty());
}

#[test]
fn kf5v_c10_a_fresh_machine_with_homing_on_is_in_alarm_and_is_refused_with_alarm_and_sends_nothing()
{
    let mut r = unhomed_rig();
    let mut app = owner_app(&mut r);
    assert_eq!(status(&mut app).0, State::Alarm);
    let mark = r.machine.bytes().len();
    let ran = r.marc.run(&["goto", "--x", "-5"]);
    assert_ne!(ran.code, 0, "{ran:?}");
    let text = format!("{}{}", ran.out, ran.err);
    assert!(text.contains("Alarm"), "{text}");
    assert!(jogs(&lines_after(&r.machine.bytes(), mark)).is_empty());
}

#[test]
fn kf5v_c10_homing_off_runs_without_homing() {
    let mut r = rig();
    let mark = r.machine.bytes().len();
    let ran = r.marc.run(&["goto", "--x", "-5"]);
    assert_eq!(ran.code, 0, "{ran:?}");
    assert_eq!(jogs(&lines_after(&r.machine.bytes(), mark)).len(), 1);
}

// ---------------------------------------------------------------------------------------------
// Criterion 11 (the CLI part): a value that is not a number is refused and nothing is sent.

#[test]
fn kf5v_c11_a_value_that_is_not_a_finite_number_is_refused_with_zero_bytes() {
    let mut r = rig();
    let mark = r.machine.bytes().len();
    for args in [
        vec!["goto", "--x", "abc"],
        vec!["goto", "--x", "nan"],
        vec!["goto", "--y", "inf"],
        vec!["goto", "--z", "-inf"],
    ] {
        let ran = r.marc.run(&args);
        assert_ne!(ran.code, 0, "{args:?}: {ran:?}");
    }
    assert!(jogs(&lines_after(&r.machine.bytes(), mark)).is_empty());
}

// ---------------------------------------------------------------------------------------------
// Criterion 13 and 15: nothing is printed for a finished motion; the happy path.

#[test]
fn kf5v_c13_c15_a_finished_goto_prints_nothing_and_leaves_the_readout_at_the_target() {
    let mut r = rig();
    let ran = r
        .marc
        .run(&["goto", "--x", "-5", "--y", "-5", "--z", "-50"]);
    assert_eq!(ran.code, 0, "{ran:?}");
    assert_eq!(ran.out.trim(), "", "{ran:?}");
    assert_eq!(ran.err, "", "{ran:?}");
    assert!(near(r.machine.pos(), [-15.0, -15.0, -90.0]));
}

// ---------------------------------------------------------------------------------------------
// Criterion 14: the existing Jog log line covers the motion; no per-press log line.

#[test]
fn kf5v_c14_a_goto_writes_no_line_of_its_own_to_the_logs() {
    let mut r = rig();
    let ran = r.marc.run(&["goto", "--x", "-5"]);
    assert_eq!(ran.code, 0, "{ran:?}");
    // The existing `Jog:` line of the motion is the record (the connector's jobs.log); it must be
    // there, and no line of its own, nor any admin.log line, names the go to.
    let jobs_path = curvyo_connector_io::machine_dir::path_of(r.connector.dir.path(), "jobs.log");
    until_real(|| std::fs::read_to_string(&jobs_path).is_ok_and(|log| log.contains("Jog:")));
    let jobs_log = std::fs::read_to_string(&jobs_path).unwrap_or_default();
    assert!(
        !jobs_log.to_lowercase().contains("goto") && !jobs_log.to_lowercase().contains("position"),
        "a per-press line: {jobs_log}"
    );
    let admin =
        std::fs::read_to_string(r.connector.dir.path().join("admin.log")).unwrap_or_default();
    assert!(
        !admin.to_lowercase().contains("goto") && !admin.to_lowercase().contains("position"),
        "{admin}"
    );
}

// ---------------------------------------------------------------------------------------------
// Criterion 12 (the byte level): a cancel is only sent by Stop; none is sent by a finished goto.

#[test]
fn kf5v_c12_a_finished_goto_sends_no_cancel() {
    let mut r = rig();
    let mark = r.machine.bytes().len();
    let ran = r
        .marc
        .run(&["goto", "--x", "-5", "--y", "-5", "--z", "-50"]);
    assert_eq!(ran.code, 0, "{ran:?}");
    assert!(!r.machine.bytes()[mark..].contains(&CANCEL));
}

// Not covered here (needs a running app, not a black-box CLI run): criterion 1 (fields and
// roles), criterion 8 (the state refusals while a job runs, Door, Check, Sleep, Alarm and the
// tool-change hold), criterion 12 (Stop after the first leg), criterion 16 (locks).
