//! Acceptance tests of `specs/3q0n-machine-setup-and-jog` slice 11 (S11-C11) for `curvyoctl settings
//! calibrate`, written by the tester from the criteria and ADR p4a3 alone before the
//! implementation's tests were read: the command line against a configured connector driving the
//! virtual GRBL, whose every received byte is kept. The attack: nothing is written without
//! `--write`, hostile numbers write nothing, above 5 % an agreeing `--again` is needed, a locked row
//! is not written, exactly one `$n=` line and the `admin.log` line say calibration.
#![allow(
    unused_imports,
    dead_code,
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

fn steps_lines(r: &Rig, mark: usize) -> Vec<String> {
    lines_after(&r.machine.bytes(), mark)
        .into_iter()
        .filter(|l| l.starts_with("$100=") || l.starts_with("$101=") || l.starts_with("$102="))
        .collect()
}

fn any_setting_line(r: &Rig, mark: usize) -> Vec<String> {
    lines_after(&r.machine.bytes(), mark)
        .into_iter()
        .filter(|l| l.starts_with('$') && l.contains('=') && !l.starts_with("$J="))
        .collect()
}

fn value(r: &Rig, n: u16) -> f64 {
    r.machine.grbl.lock().unwrap().settings().get(n)
}

#[test]
fn s11_c11_prints_the_proposal_and_sends_nothing_without_write() {
    let mut r = rig();
    let mark = r.machine.bytes().len();
    let out = r.marc.ok(&[
        "settings",
        "calibrate",
        "X",
        "--commanded",
        "100",
        "--measured",
        "98",
    ]);
    assert_eq!(
        out,
        "$100 X steps per mm\nold     250.000\nnew     255.102\nchange  +2.04 %\n"
    );
    let out = r.marc.ok(&[
        "settings",
        "calibrate",
        "Y",
        "--commanded",
        "100",
        "--measured",
        "102",
    ]);
    assert!(
        out.contains("$101") && out.contains("245.098") && out.contains("−1.96 %"),
        "{out}"
    );
    let out = r.marc.ok(&[
        "settings",
        "calibrate",
        "z",
        "--commanded",
        "10",
        "--measured",
        "9.8",
    ]);
    assert!(out.contains("$102") && out.contains("255.102"), "{out}");
    assert_eq!(any_setting_line(&r, mark), Vec::<String>::new());
    assert_eq!(value(&r, 100), 250.0);
}

#[test]
fn s11_c11_within_tolerance_proposes_nothing_even_with_write() {
    let mut r = rig();
    let mark = r.machine.bytes().len();
    for extra in [vec![], vec!["--write"]] {
        let mut a = vec![
            "settings",
            "calibrate",
            "X",
            "--commanded",
            "100",
            "--measured",
            "100.03",
        ];
        a.extend(extra);
        let ran = r.marc.run(&a);
        assert_eq!(ran.code, 0, "{ran:?}");
        assert!(
            ran.out.contains("Within tolerance, no change proposed"),
            "{ran:?}"
        );
    }
    assert_eq!(any_setting_line(&r, mark), Vec::<String>::new());
}

#[test]
fn s11_c11_hostile_numbers_write_nothing_even_with_write() {
    let mut r = rig();
    let mark = r.machine.bytes().len();
    let mut ok_codes = Vec::new();
    for (c, m) in [
        ("100", "0"),
        ("100", "-5"),
        ("100", "NaN"),
        ("100", "inf"),
        ("100", "abc"),
        ("100", ""),
        ("100", "1e999"),
        ("0", "98"),
        ("-100", "98"),
        ("NaN", "98"),
        ("abc", "98"),
        ("1e-9", "98"),
        ("100", "1e-9"),
        ("100", "1e308"),
        ("1e308", "1"),
    ] {
        let ran = r.marc.run(&[
            "settings",
            "calibrate",
            "X",
            "--commanded",
            c,
            "--measured",
            m,
            "--write",
        ]);
        if ran.code == 0 {
            ok_codes.push(format!("{c} {m}: exit 0 {ran:?}"));
        }
    }
    assert!(ok_codes.is_empty(), "{ok_codes:#?}");
    assert_eq!(any_setting_line(&r, mark), Vec::<String>::new());
    assert_eq!(value(&r, 100), 250.0);
}

#[test]
fn s11_c11_write_sends_exactly_one_line_and_the_log_says_calibration() {
    let mut r = rig();
    let mark = r.machine.bytes().len();
    let ran = r.marc.run(&[
        "settings",
        "calibrate",
        "X",
        "--commanded",
        "100",
        "--measured",
        "98",
        "--write",
    ]);
    assert_eq!(ran.code, 0, "{ran:?}");
    assert_eq!(any_setting_line(&r, mark), ["$100=255.102"]);
    assert_eq!(value(&r, 100), 255.102);
    assert_eq!(value(&r, 101), 250.0);
    let log = std::fs::read_to_string(r.connector.dir.path().join("admin.log")).unwrap();
    let l: Vec<&str> = log.lines().filter(|l| l.contains("$100")).collect();
    assert_eq!(l.len(), 1, "{log}");
    assert!(
        l[0].contains("250")
            && l[0].contains("255.102")
            && l[0].to_lowercase().contains("calibration"),
        "{}",
        l[0]
    );
    // Y writes only $101
    let mark = r.machine.bytes().len();
    r.marc.ok(&[
        "settings",
        "calibrate",
        "Y",
        "--commanded",
        "100",
        "--measured",
        "102",
        "--write",
    ]);
    assert_eq!(any_setting_line(&r, mark), ["$101=245.098"]);
}

#[test]
fn s11_c11_above_five_percent_needs_an_agreeing_again() {
    let mut r = rig();
    let mark = r.machine.bytes().len();
    // no --again: printed, not written; with --write it is a failure with zero bytes
    let ran = r.marc.run(&[
        "settings",
        "calibrate",
        "X",
        "--commanded",
        "100",
        "--measured",
        "90",
    ]);
    assert!(ran.out.contains("277.778"), "{ran:?}");
    let ran = r.marc.run(&[
        "settings",
        "calibrate",
        "X",
        "--commanded",
        "100",
        "--measured",
        "90",
        "--write",
    ]);
    assert_ne!(ran.code, 0, "{ran:?}");
    // a disagreeing second measurement
    let ran = r.marc.run(&[
        "settings",
        "calibrate",
        "X",
        "--commanded",
        "100",
        "--measured",
        "90",
        "--again",
        "91",
        "--write",
    ]);
    assert_ne!(ran.code, 0, "{ran:?}");
    // hostile second measurements
    for again in ["0", "-90", "NaN", "inf", "abc"] {
        let ran = r.marc.run(&[
            "settings",
            "calibrate",
            "X",
            "--commanded",
            "100",
            "--measured",
            "90",
            "--again",
            again,
            "--write",
        ]);
        assert_ne!(ran.code, 0, "{again}: {ran:?}");
    }
    assert_eq!(any_setting_line(&r, mark), Vec::<String>::new());
    // an agreeing one writes
    let ran = r.marc.run(&[
        "settings",
        "calibrate",
        "X",
        "--commanded",
        "100",
        "--measured",
        "90",
        "--again",
        "90.02",
        "--write",
    ]);
    assert_eq!(ran.code, 0, "{ran:?}");
    assert_eq!(any_setting_line(&r, mark), ["$100=277.778"]);
    // a second measurement given for a small correction is not needed and changes nothing
    let mark = r.machine.bytes().len();
    r.marc.ok(&[
        "settings",
        "calibrate",
        "Y",
        "--commanded",
        "100",
        "--measured",
        "98",
        "--again",
        "50",
    ]);
    assert_eq!(any_setting_line(&r, mark), Vec::<String>::new());
}

#[test]
fn s11_c11_a_locked_row_is_not_written() {
    let mut r = rig();
    r.marc.ok(&["settings", "lock", "100"]);
    let mark = r.machine.bytes().len();
    let ran = r.marc.run(&[
        "settings",
        "calibrate",
        "X",
        "--commanded",
        "100",
        "--measured",
        "98",
        "--write",
    ]);
    assert_ne!(ran.code, 0, "{ran:?}");
    assert!(
        format!("{}{}", ran.out, ran.err)
            .to_lowercase()
            .contains("locked"),
        "{ran:?}"
    );
    assert_eq!(steps_lines(&r, mark), Vec::<String>::new());
    assert_eq!(value(&r, 100), 250.0);
    // the other axis is still writable
    let ran = r.marc.run(&[
        "settings",
        "calibrate",
        "Y",
        "--commanded",
        "100",
        "--measured",
        "98",
        "--write",
    ]);
    assert_eq!(ran.code, 0, "{ran:?}");
}

#[test]
fn s11_c11_there_is_no_apply_all_and_usage_errors_send_nothing() {
    let mut r = rig();
    let mark = r.machine.bytes().len();
    for args in [
        vec![
            "settings",
            "calibrate",
            "--commanded",
            "100",
            "--measured",
            "98",
            "--write",
        ],
        vec![
            "settings",
            "calibrate",
            "all",
            "--commanded",
            "100",
            "--measured",
            "98",
            "--write",
        ],
        vec![
            "settings",
            "calibrate",
            "--all",
            "--commanded",
            "100",
            "--measured",
            "98",
            "--write",
        ],
        vec![
            "settings",
            "calibrate",
            "X",
            "Y",
            "--commanded",
            "100",
            "--measured",
            "98",
            "--write",
        ],
        vec![
            "settings",
            "calibrate",
            "A",
            "--commanded",
            "100",
            "--measured",
            "98",
            "--write",
        ],
        vec!["settings", "calibrate", "X", "--measured", "98", "--write"],
        vec![
            "settings",
            "calibrate",
            "X",
            "--commanded",
            "100",
            "--write",
        ],
    ] {
        let ran = r.marc.run(&args);
        assert_ne!(ran.code, 0, "{args:?}: {ran:?}");
    }
    assert_eq!(any_setting_line(&r, mark), Vec::<String>::new());
}
