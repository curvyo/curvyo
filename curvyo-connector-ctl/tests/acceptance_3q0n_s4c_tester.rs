//! Acceptance tests of `specs/3q0n-machine-setup-and-jog` slice 4c (Points on the Jog tab), the
//! `curvyoctl points` side (S4c-C6, C7, C10, C12, C14), written by the tester from the criteria
//! and ADR sznq alone: the command line against a configured connector driving the virtual GRBL,
//! whose every received byte is kept.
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
use curvyo_connector_core::{
    AxesPick, ErrorCode, Message, Millimetres, PointKey, PointSet, State, WriteOutcome, ZeroAxes,
};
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

fn writes(lines: &[String]) -> Vec<String> {
    lines
        .iter()
        .filter(|l| *l != "$#" && *l != "$G")
        .cloned()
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

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.02)
}

struct Rig {
    machine: Machine,
    marc: Computer,
    connector: Connector,
}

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

fn laser_rig() -> Rig {
    let mut s = GrblSettings::default();
    s.set(32, "1").unwrap();
    rig_with(s, &PRE)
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

fn answer(c: &mut Connection, m: &Message) -> Message {
    c.send(m).unwrap();
    let deadline = Instant::now() + WAIT;
    loop {
        let a = c.recv_message(deadline).unwrap();
        if matches!(
            a,
            Message::Error { .. } | Message::PointsRead { .. } | Message::PointsWritten { .. }
        ) {
            return a;
        }
    }
}

// ---------------------------------------------------------------------------------------------
// S4c-C14: the lines of set / active / clear.

#[test]
fn s4c_c14_set_active_and_clear_send_exactly_their_lines() {
    let mut r = rig();
    for (args, want) in [
        (
            vec!["points", "set", "G54", "--here"],
            "G10 L20 P1 X0 Y0 Z0",
        ),
        (
            vec!["points", "set", "G55", "--here"],
            "G10 L20 P2 X0 Y0 Z0",
        ),
        (
            vec!["points", "set", "G56", "--here"],
            "G10 L20 P3 X0 Y0 Z0",
        ),
        (
            vec!["points", "set", "G57", "--here"],
            "G10 L20 P4 X0 Y0 Z0",
        ),
        (
            vec!["points", "set", "G58", "--here"],
            "G10 L20 P5 X0 Y0 Z0",
        ),
        (
            vec!["points", "set", "G59", "--here"],
            "G10 L20 P6 X0 Y0 Z0",
        ),
        (
            vec!["points", "set", "G55", "--here", "--axes", "X,Y"],
            "G10 L20 P2 X0 Y0",
        ),
        (
            vec!["points", "set", "G55", "--here", "--axes", "z"],
            "G10 L20 P2 Z0",
        ),
        (
            vec!["points", "set", "G56", "--x", "1.5", "--z", "-2"],
            "G10 L20 P3 X1.5 Z-2",
        ),
        (vec!["points", "set", "G28", "--here"], "G28.1"),
        (vec!["points", "set", "G30", "--here"], "G30.1"),
        (
            vec!["points", "set", "G92", "--here", "--axes", "X,Y"],
            "G92 X0 Y0",
        ),
        (vec!["points", "clear", "G92"], "G92.1"),
        (vec!["points", "active", "G57"], "G57"),
        (vec!["points", "active", "G54"], "G54"),
    ] {
        let mark = r.machine.bytes().len();
        let ran = r.marc.run(&args);
        assert_eq!(ran.code, 0, "{args:?}: {ran:?}");
        let lines = lines_after(&r.machine.bytes(), mark);
        assert_eq!(writes(&lines), [want], "{args:?}");
        // The result is printed per row.
        assert!(!ran.out.trim().is_empty(), "{args:?}: nothing printed");
    }
}

#[test]
fn s4c_c14_wrong_options_are_usage_errors_with_zero_bytes() {
    let mut r = rig();
    let mark = r.machine.bytes().len();
    for args in [
        // typed values only for work-zero rows
        vec!["points", "set", "G28", "--x", "1"],
        vec!["points", "set", "G30", "--x", "1", "--y", "2"],
        vec!["points", "set", "G92", "--x", "1"],
        // --here and typed together, or neither
        vec!["points", "set", "G55", "--here", "--x", "1"],
        vec!["points", "set", "G55"],
        // --axes only with --here, and only X, Y, Z
        vec!["points", "set", "G55", "--x", "1", "--axes", "X"],
        vec!["points", "set", "G55", "--here", "--axes", "A"],
        vec!["points", "set", "G28", "--here", "--axes", "X"],
        // not a number
        vec!["points", "set", "G55", "--x", "abc"],
        vec!["points", "set", "G55", "--x", "nan"],
        vec!["points", "set", "G55", "--x", "inf"],
        // unknown rows and verbs
        vec!["points", "set", "G53", "--here"],
        vec!["points", "set", "G54.1", "--here"],
        vec!["points", "active", "G28"],
        vec!["points", "active", "G92"],
        vec!["points", "active"],
        vec!["points", "clear", "G54"],
        vec!["points", "clear"],
        vec!["points", "go"],
        vec!["points", "go", "G55", "--raise", "x"],
        vec!["points", "fly"],
        vec!["points"],
        vec!["points", "list", "extra"],
    ] {
        let ran = r.marc.run(&args);
        assert_eq!(ran.code, 2, "{args:?}: {ran:?}");
    }
    let lines = lines_after(&r.machine.bytes(), mark);
    assert_eq!(writes(&lines), Vec::<String>::new(), "{lines:?}");
}

#[test]
fn s4c_c14_list_prints_every_row_and_reads_with_dollar_hash_and_dollar_g() {
    let mut r = rig();
    let mark = r.machine.bytes().len();
    let out = r.marc.ok(&["points", "list"]);
    for key in ["G54", "G55", "G56", "G57", "G58", "G59", "G28", "G30"] {
        assert!(out.contains(key), "{key} missing from {out}");
    }
    let lines = lines_after(&r.machine.bytes(), mark);
    assert_eq!(lines, ["$#", "$G"], "a list reads and writes nothing");
    // The numbers of the rows are in the text.
    assert!(
        out.contains("-100") && out.contains("-60") && out.contains("-80"),
        "{out}"
    );
    // Another active system changes the marked row (one line differs).
    let before = out;
    r.marc.ok(&["points", "active", "G55"]);
    let after = r.marc.ok(&["points", "list"]);
    assert_ne!(before, after);
}

// ---------------------------------------------------------------------------------------------
// S4c-C7 to C9: points go.

#[test]
fn s4c_c07_go_on_a_mill_needs_the_raise_and_refuses_without_it_with_zero_bytes() {
    let mut r = rig();
    // `$32=0` is cached after the connector's reads: a mill.
    let mark = r.machine.bytes().len();
    let ran = r.marc.run(&["points", "go", "G55"]);
    assert_ne!(ran.code, 0, "{ran:?}");
    let lines = lines_after(&r.machine.bytes(), mark);
    assert!(
        jogs(&lines).is_empty(),
        "a jog without a Change height: {lines:?}"
    );
    assert!(
        lines
            .iter()
            .all(|l| l != "G55" && !l.starts_with("G28") && !l.starts_with("G30")),
        "{lines:?}"
    );
    assert!(
        near(r.machine.pos(), [-30.0, -20.0, -100.0]),
        "{:?}",
        r.machine.pos()
    );
}

#[test]
fn s4c_c07_c08_go_with_raise_goes_z_then_xy_and_never_lowers_and_lower_is_the_second_step() {
    let mut r = rig();
    let mark = r.machine.bytes().len();
    let ran = r.marc.run(&["points", "go", "G55", "--raise", "10"]);
    assert_eq!(ran.code, 0, "{ran:?}");
    let lines = lines_after(&r.machine.bytes(), mark);
    let j = jogs(&lines);
    assert_eq!(j.len(), 2, "{lines:?}");
    assert!(word(&j[0], 'Z').is_some() && word(&j[0], 'X').is_none() && word(&j[0], 'Y').is_none());
    assert!(word(&j[1], 'X').is_some() && word(&j[1], 'Y').is_some() && word(&j[1], 'Z').is_none());
    // Change height 10 above the active work zero (machine -40): -30.
    assert!((word(&j[0], 'Z').unwrap() - (-30.0)).abs() < 0.01, "{j:?}");
    assert!(
        near(r.machine.pos(), [-100.0, -60.0, -30.0]),
        "{:?}",
        r.machine.pos()
    );
    // Not lowered: the head stands at the raise height until the second step.
    std::thread::sleep(Duration::from_millis(300));
    assert!((r.machine.pos()[2] - (-30.0)).abs() < 0.02);
    // The second step: one Z-only line to the point's Z.
    let mark = r.machine.bytes().len();
    let ran = r
        .marc
        .run(&["points", "go", "G55", "--raise", "10", "--lower"]);
    assert_eq!(ran.code, 0, "{ran:?}");
    let j = jogs(&lines_after(&r.machine.bytes(), mark));
    assert_eq!(j.len(), 1, "{j:?}");
    assert!(word(&j[0], 'X').is_none() && word(&j[0], 'Y').is_none());
    assert!((word(&j[0], 'Z').unwrap() - (-80.0)).abs() < 0.01, "{j:?}");
    assert!(
        near(r.machine.pos(), [-100.0, -60.0, -80.0]),
        "{:?}",
        r.machine.pos()
    );
}

#[test]
fn s4c_c08_lower_when_the_head_is_not_at_the_point_sends_nothing() {
    let mut r = rig();
    let mark = r.machine.bytes().len();
    let ran = r
        .marc
        .run(&["points", "go", "G55", "--raise", "10", "--lower"]);
    // The head is at (-30,-20): not there; whatever the exit, no lowering line goes out.
    let j = jogs(&lines_after(&r.machine.bytes(), mark));
    assert!(
        j.iter()
            .all(|l| word(l, 'Z').is_none_or(|z| z >= -100.0 - 1e-6)),
        "{ran:?} {j:?}"
    );
    assert!(
        !j.iter()
            .any(|l| word(l, 'X').is_none()
                && word(l, 'Z').is_some_and(|z| (z - (-80.0)).abs() < 0.01)),
        "a Lower Z line went out away from the point: {ran:?} {j:?}"
    );
}

#[test]
fn s4c_c07_when_the_head_is_already_above_the_change_height_z_is_never_touched() {
    let pre = [
        "G10 L2 P1 X-10 Y-10 Z-40",
        "G10 L2 P2 X-100 Y-60 Z-80",
        "G53 G0 X-30 Y-20 Z-10",
    ];
    let mut r = rig_with(GrblSettings::default(), &pre);
    let mark = r.machine.bytes().len();
    let ran = r.marc.run(&["points", "go", "G55", "--raise", "10"]);
    assert_eq!(ran.code, 0, "{ran:?}");
    let j = jogs(&lines_after(&r.machine.bytes(), mark));
    assert_eq!(j.len(), 1, "{j:?}");
    assert!(word(&j[0], 'Z').is_none());
    assert!(
        near(r.machine.pos(), [-100.0, -60.0, -10.0]),
        "{:?}",
        r.machine.pos()
    );
}

#[test]
fn s4c_c09_go_on_a_laser_needs_no_raise_and_moves_xy_only() {
    let mut r = laser_rig();
    let mark = r.machine.bytes().len();
    let ran = r.marc.run(&["points", "go", "G55"]);
    assert_eq!(ran.code, 0, "{ran:?}");
    let lines = lines_after(&r.machine.bytes(), mark);
    let j = jogs(&lines);
    assert_eq!(j.len(), 1, "{lines:?}");
    assert!(word(&j[0], 'Z').is_none());
    assert!(!lines.iter().any(|l| l.contains("M3") || l.contains("M4")));
    assert!(
        near(r.machine.pos(), [-100.0, -60.0, -100.0]),
        "{:?}",
        r.machine.pos()
    );
    // A laser has no second step: Lower Z is never a line.
    let mark = r.machine.bytes().len();
    let ran = r.marc.run(&["points", "go", "G55", "--lower"]);
    assert!(
        jogs(&lines_after(&r.machine.bytes(), mark))
            .iter()
            .all(|l| word(l, 'Z').is_none()),
        "a laser got a Z move from --lower: {ran:?}, head at {:?}",
        r.machine.pos()
    );
}

#[test]
fn s4c_c07_f_a_machine_left_in_g91_or_g20_still_reaches_the_absolute_target() {
    for mode in ["G91", "G20", "G91 G20"] {
        let pre = [
            "G10 L2 P1 X-10 Y-10 Z-40",
            "G10 L2 P2 X-100 Y-60 Z-80",
            "G53 G0 X-30 Y-20 Z-100",
            mode,
        ];
        let mut r = rig_with(GrblSettings::default(), &pre);
        let ran = r.marc.run(&["points", "go", "G55", "--raise", "10"]);
        assert_eq!(ran.code, 0, "{mode}: {ran:?}");
        assert!(
            near(r.machine.pos(), [-100.0, -60.0, -30.0]),
            "{mode}: {:?}",
            r.machine.pos()
        );
    }
}

// ---------------------------------------------------------------------------------------------
// S4c-C10, C12: the travel and homing, with a homed machine.

fn homed_rig() -> (Rig, Connection) {
    let mut s = GrblSettings::default();
    s.set(22, "1").unwrap();
    let mut r = rig_with(s, &[]);
    let mut app = owner_app(&mut r);
    // Not homed with homing on: Go to is "Home first" and sends nothing.
    let mark = r.machine.bytes().len();
    let ran = r.marc.run(&["points", "go", "G54", "--raise", "5"]);
    assert_ne!(ran.code, 0, "{ran:?}");
    assert!(jogs(&lines_after(&r.machine.bytes(), mark)).is_empty());
    app.send(&Message::Home).unwrap();
    until_real(|| {
        let (state, homed) = status(&mut app);
        state == State::Idle && homed
    });
    until_real(|| r.marc.run(&["points", "list"]).code == 0);
    (r, app)
}

#[test]
fn s4c_c10_homed_a_target_outside_the_travel_is_refused_and_never_clamped() {
    let (mut r, _app) = homed_rig();
    r.marc.ok(&[
        "points", "set", "G55", "--x", "300", "--y", "10", "--z", "5",
    ]);
    r.marc.ok(&[
        "points", "set", "G56", "--x", "50", "--y", "50", "--z", "20",
    ]);
    // G54 is 40 mm below the top, so the Change height lands inside the travel.
    r.marc
        .ok(&["points", "set", "G54", "--x", "0", "--y", "0", "--z", "40"]);
    // Inside: the positive control.
    let ran = r.marc.run(&["points", "go", "G56", "--raise", "5"]);
    assert_eq!(ran.code, 0, "{ran:?}");
    assert!(
        near(r.machine.pos(), [-50.0, -50.0, 0.0]),
        "{:?}",
        r.machine.pos()
    );
    // Outside: refused with zero bytes and the head stays.
    let mark = r.machine.bytes().len();
    let here = r.machine.pos();
    let ran = r.marc.run(&["points", "go", "G55", "--raise", "5"]);
    assert_ne!(ran.code, 0, "{ran:?}");
    let lines = lines_after(&r.machine.bytes(), mark);
    assert!(
        !lines
            .iter()
            .any(|l| l.starts_with("$J=") || l.starts_with("G53")),
        "{lines:?}"
    );
    assert!(near(r.machine.pos(), here));
    assert!(
        format!("{}{}", ran.out, ran.err)
            .to_lowercase()
            .contains("travel"),
        "{ran:?}"
    );
}

/// ADR sznq decision 5: the raise is "capped at the top of the Z travel". A work zero at the top
/// of the machine with a Change height above it must still go (to the top), not be refused.
#[test]
fn s4c_c07_a_raise_above_the_top_of_the_travel_is_capped_not_refused() {
    let (mut r, _app) = homed_rig();
    r.marc.ok(&[
        "points", "set", "G56", "--x", "50", "--y", "50", "--z", "20",
    ]);
    // G54 still at machine zero (the top): the Change height 5 is above the top.
    let ran = r.marc.run(&["points", "go", "G56", "--raise", "5"]);
    assert_eq!(ran.code, 0, "{ran:?}");
    assert!(
        near(r.machine.pos(), [-50.0, -50.0, 0.0]),
        "{:?}",
        r.machine.pos()
    );
}

// ---------------------------------------------------------------------------------------------
// S4c-C6 (g): locks.

fn lock(r: &mut Rig, keys: &[&str]) {
    let mut line = vec!["settings", "lock"];
    line.extend_from_slice(keys);
    r.marc.ok(&line);
}

#[test]
fn s4c_c06_a_locked_point_key_blocks_set_clear_and_activate_with_zero_bytes_from_ctl() {
    let mut r = rig();
    lock(&mut r, &["G54", "G55", "G28", "G92", "active-system"]);
    let out = r.marc.ok(&["settings", "locks"]);
    for key in ["G54", "G55", "G28", "G92", "active-system"] {
        assert!(out.contains(key), "{key} missing: {out}");
    }
    let mark = r.machine.bytes().len();
    for args in [
        vec!["points", "set", "G54", "--here"],
        vec!["points", "set", "G55", "--x", "1"],
        vec!["points", "set", "G28", "--here"],
        vec!["points", "set", "G92", "--here"],
        vec!["points", "clear", "G92"],
        vec!["points", "active", "G56"],
    ] {
        let ran = r.marc.run(&args);
        assert!(
            format!("{}{}", ran.out, ran.err)
                .to_lowercase()
                .contains("locked"),
            "{args:?}: {ran:?}"
        );
    }
    let lines = lines_after(&r.machine.bytes(), mark);
    assert_eq!(writes(&lines), Vec::<String>::new(), "{lines:?}");
    // An unlocked key still writes; Go to still works on a locked row.
    let mark = r.machine.bytes().len();
    r.marc.ok(&["points", "set", "G57", "--here"]);
    assert_eq!(
        writes(&lines_after(&r.machine.bytes(), mark)),
        ["G10 L20 P4 X0 Y0 Z0"]
    );
    let mark = r.machine.bytes().len();
    let ran = r.marc.run(&["points", "go", "G55", "--raise", "10"]);
    assert_eq!(ran.code, 0, "Go to must work on a locked row: {ran:?}");
    assert_eq!(jogs(&lines_after(&r.machine.bytes(), mark)).len(), 2);
    // Unlocking lifts it.
    r.marc.ok(&["settings", "unlock", "G54"]);
    let mark = r.machine.bytes().len();
    r.marc.ok(&["points", "set", "G54", "--here"]);
    assert_eq!(
        writes(&lines_after(&r.machine.bytes(), mark)),
        ["G10 L20 P1 X0 Y0 Z0"]
    );
}

#[test]
fn s4c_c06_a_locked_point_key_blocks_the_apps_set_point_with_a_locked_outcome_and_zero_bytes() {
    let mut r = rig();
    let mut app = owner_app(&mut r);
    lock(&mut r, &["G55", "G92", "G28", "active-system"]);
    let mark = r.machine.bytes().len();
    for (key, how) in [
        (
            PointKey::G55,
            PointSet::Here {
                axes: AxesPick::ALL,
            },
        ),
        (
            PointKey::G55,
            PointSet::Values {
                x: Some(Millimetres(1.0)),
                y: None,
                z: None,
            },
        ),
        (PointKey::G92, PointSet::Clear),
        (
            PointKey::G28,
            PointSet::Here {
                axes: AxesPick::ALL,
            },
        ),
        (PointKey::G56, PointSet::Activate),
    ] {
        let a = answer(&mut app, &Message::SetPoint { key, how });
        assert!(
            matches!(
                a,
                Message::PointsWritten {
                    outcome: WriteOutcome::Locked,
                    ..
                }
            ),
            "{key} {how:?}: {a:?}"
        );
    }
    let lines = lines_after(&r.machine.bytes(), mark);
    assert_eq!(writes(&lines), Vec::<String>::new(), "{lines:?}");
    // ReadPoints carries the lock list.
    let Message::PointsRead { locks, .. } = answer(&mut app, &Message::ReadPoints) else {
        panic!()
    };
    let names: Vec<String> = locks.iter().map(|l| l.key.to_string()).collect();
    for key in ["G55", "G92", "G28", "active-system"] {
        assert!(names.iter().any(|n| n == key), "{key} not in {names:?}");
    }
    // The app cannot lift or set a lock.
    let a = answer(
        &mut app,
        &Message::UnlockSettings {
            keys: vec!["G55".parse().unwrap()],
            all: false,
        },
    );
    assert!(matches!(a, Message::Error { .. }), "{a:?}");
}

#[test]
fn s4c_c06_lock_all_locks_the_dollar_keys_only_so_points_stay_unlocked() {
    let mut r = rig();
    r.marc.ok(&["settings", "lock", "--all"]);
    let locks = r.marc.ok(&["settings", "locks"]);
    for key in ["G54", "G55", "G92", "G28", "G30", "active-system"] {
        assert!(!locks.contains(key), "--all locked {key}: {locks}");
    }
    let mark = r.machine.bytes().len();
    r.marc.ok(&["points", "set", "G55", "--here"]);
    r.marc.ok(&["points", "active", "G56"]);
    r.marc
        .ok(&["points", "set", "G92", "--here", "--axes", "X"]);
    r.marc.ok(&["points", "clear", "G92"]);
    assert_eq!(
        writes(&lines_after(&r.machine.bytes(), mark)),
        ["G10 L20 P2 X0 Y0 Z0", "G56", "G92 X0", "G92.1"]
    );
    // The pad's Zero XY and Zero Z are not blocked by "Lock everything" either.
    let mut app = owner_app(&mut r);
    let mark = r.machine.bytes().len();
    app.send(&Message::SetZero { axes: ZeroAxes::Xy }).unwrap();
    until_real(|| writes(&lines_after(&r.machine.bytes(), mark)).len() == 1);
    assert_eq!(
        writes(&lines_after(&r.machine.bytes(), mark)),
        ["G10 L20 P3 X0 Y0"]
    );
}

/// The implementer reports that the pad's Zero XY / Zero Z does not look at locks. The ADR (sznq
/// decisions 2 and 3) says a locked key blocks Set / Make active / Clear and that Zero is the
/// same function on the active system; S4c-C6 says a locked row's "Set, Make active or Clear"
/// sends zero bytes. The Zero buttons write a work zero (G54) as well. This test states the
/// expectation of the spec's sentence: a locked active system is not rewritten by Zero.
#[test]
fn s4c_c06_zero_xy_and_z_on_a_locked_active_system_is_not_written() {
    let mut r = rig();
    let mut app = owner_app(&mut r);
    lock(&mut r, &["G54"]);
    let mark = r.machine.bytes().len();
    app.send(&Message::SetZero { axes: ZeroAxes::Xy }).unwrap();
    std::thread::sleep(Duration::from_millis(800));
    let lines = lines_after(&r.machine.bytes(), mark);
    assert!(
        !writes(&lines).iter().any(|l| l.starts_with("G10")),
        "Zero XY rewrote the locked G54: {lines:?}"
    );
}

#[test]
fn s4c_c06_a_member_app_is_refused_for_points_and_nothing_reaches_the_machine() {
    let mut r = rig();
    let out = r.marc.ok(&["pair", "--name", "app-member"]);
    let token = app_pairs(&r.connector, &code_of(&out));
    let mut member = app_login(&r.connector, &token);
    let mark = r.machine.bytes().len();
    for m in [
        Message::ReadPoints,
        Message::SetPoint {
            key: PointKey::G54,
            how: PointSet::Here {
                axes: AxesPick::ALL,
            },
        },
        Message::SetPoint {
            key: PointKey::G56,
            how: PointSet::Activate,
        },
    ] {
        let a = answer(&mut member, &m);
        assert!(
            matches!(
                a,
                Message::Error {
                    code: ErrorCode::OwnerRequired,
                    ..
                }
            ),
            "{m:?}: {a:?}"
        );
    }
    assert_eq!(lines_after(&r.machine.bytes(), mark), Vec::<String>::new());
    assert!(!r.machine.bytes()[mark..].contains(&CANCEL));
}
