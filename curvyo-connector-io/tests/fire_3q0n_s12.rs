//! `specs/3q0n` slice 12 at the byte level (S12-C5 to C8, C14): the fire step on the virtual GRBL
//! behind a pty (a recording controller). Every end leaves the laser off, proven on the bytes the
//! connector sent and on the machine's own spindle. Waiting is by message, never by sleep.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used)]

mod common;

use std::time::Instant;

use common::WAIT;
use common::virtual_pty::{VirtualPty, connected_with_settings};
use curvyo_connector_core::virtual_grbl::Spindle;
use curvyo_connector_core::{ErrorCode, FireOutcome, Message, State};
use curvyo_connector_io::client::Connection;

const RESET: u8 = 0x18;
/// Laser mode on, `$30` 1000.
const LASER: &[(u16, &str)] = &[(32, "1"), (30, "1000")];

fn sent(pty: &VirtualPty) -> Vec<u8> {
    pty.received.lock().unwrap().clone()
}

fn lines_after(bytes: &[u8], from: usize) -> Vec<String> {
    String::from_utf8_lossy(&bytes[from..])
        .lines()
        .map(|l| l.trim_start_matches('?').trim().to_owned())
        .filter(|l| !l.is_empty() && l != "?" && l != "$$")
        .collect()
}

/// Whether the last lines are `M5` and `M9`; status polls `?` sent after them do not count.
fn ends_with_m5_m9(text: &str) -> bool {
    text.trim_end_matches(|c: char| c == '?' || c.is_whitespace())
        .ends_with("M5\nM9")
}

fn fire(c: &mut Connection, s: u32, dwell_ms: u32) {
    c.send(&Message::FireTest { s, dwell_ms }).unwrap();
}

/// The first answer to a fire request: `FireEnded` or an `Error`.
fn answer(c: &mut Connection) -> Message {
    let deadline = Instant::now() + WAIT;
    loop {
        let m = c.recv_message(deadline).unwrap();
        if matches!(m, Message::FireEnded { .. } | Message::Error { .. }) {
            return m;
        }
    }
}

fn wait_pulsing(c: &mut Connection) {
    let deadline = Instant::now() + WAIT;
    loop {
        match c.recv_message(deadline).unwrap() {
            Message::Status {
                state: State::Pulsing,
                ..
            } => return,
            Message::FireEnded { outcome } => panic!("ended before it was seen: {outcome:?}"),
            _ => {}
        }
    }
}

fn spindle_off(pty: &VirtualPty) -> bool {
    pty.grbl.lock().unwrap().spindle() == (Spindle::Off, 0.0)
}

fn has_fire_lines(lines: &[String]) -> bool {
    lines
        .iter()
        .any(|l| l.starts_with("G1 M3 S") || l.starts_with("G4 P"))
}

/// The text written since `mark`, without the realtime status poll `?`, which comes and goes with the load.
fn text_since(bytes: &[u8], mark: usize) -> String {
    String::from_utf8_lossy(&bytes[mark..]).replace('?', "")
}

/// Waits until `done(bytes)` holds on the recorded bytes, bounded by the deadline.
fn wait_bytes(pty: &VirtualPty, done: impl Fn(&[u8]) -> bool) {
    let deadline = Instant::now() + WAIT;
    while !done(&sent(pty)) {
        assert!(
            Instant::now() < deadline,
            "the bytes never came: {:?}",
            String::from_utf8_lossy(&sent(pty))
        );
        std::thread::yield_now();
    }
}

#[test]
fn s12_c05_a_step_writes_the_block_and_ends_with_m5_s0_and_the_laser_off() {
    connected_with_settings(true, LASER, |c, pty, _| {
        let mark = sent(pty).len();
        fire(c, 600, 200);
        assert_eq!(
            answer(c),
            Message::FireEnded {
                outcome: FireOutcome::Done
            }
        );
        let lines = lines_after(&sent(pty), mark);
        let block: Vec<_> = lines
            .iter()
            .filter(|l| l.starts_with("G1 M3") || l.starts_with("G4") || l.starts_with("M5 S0"))
            .cloned()
            .collect();
        assert_eq!(block, ["G1 M3 S600", "G4 P0.200", "M5 S0"], "{lines:?}");
        assert!(spindle_off(pty));
    });
}

#[test]
fn s12_c05_s_above_the_controllers_maximum_writes_nothing() {
    connected_with_settings(true, LASER, |c, pty, _| {
        let mark = sent(pty).len();
        fire(c, 1_001, 200);
        let Message::FireEnded {
            outcome: FireOutcome::Refused { detail },
        } = answer(c)
        else {
            panic!("expected a refusal")
        };
        assert_eq!(detail, "S is above the controller's maximum.");
        assert!(!has_fire_lines(&lines_after(&sent(pty), mark)));
    });
}

#[test]
fn s12_c05_bounds_outside_the_limits_write_nothing() {
    connected_with_settings(true, LASER, |c, pty, _| {
        let mark = sent(pty).len();
        for (s, ms) in [(0, 200), (10, 49), (10, 3_001)] {
            fire(c, s, ms);
            let Message::Error { code, .. } = answer(c) else {
                panic!("expected an error")
            };
            assert_eq!(code, ErrorCode::WrongState);
        }
        assert!(!has_fire_lines(&lines_after(&sent(pty), mark)));
    });
}

#[test]
fn s12_c07_laser_mode_off_refuses_and_writes_nothing() {
    connected_with_settings(true, &[(32, "0"), (30, "1000")], |c, pty, _| {
        let mark = sent(pty).len();
        fire(c, 10, 200);
        // The machine refuses once it has read `$32`, the controller before that: both in words.
        let text = match answer(c) {
            Message::Error { code, message } => {
                assert_eq!(code, ErrorCode::WrongState);
                message
            }
            Message::FireEnded {
                outcome: FireOutcome::Refused { detail },
            } => detail,
            other => panic!("expected a refusal: {other:?}"),
        };
        assert_eq!(text, "Laser mode is off.");
        assert!(!has_fire_lines(&lines_after(&sent(pty), mark)));
    });
}

#[test]
fn s12_c08_a_second_step_while_one_fires_is_refused_and_stop_ends_the_first() {
    connected_with_settings(true, LASER, |c, pty, _| {
        pty.frozen.store(true, std::sync::atomic::Ordering::Relaxed);
        let mark = sent(pty).len();
        fire(c, 10, 3_000);
        wait_pulsing(c);
        fire(c, 10, 3_000);
        let Message::Error { code, .. } = answer(c) else {
            panic!("expected an error")
        };
        assert_eq!(code, ErrorCode::WrongState);
        c.send(&Message::Stop).unwrap();
        assert_eq!(
            answer(c),
            Message::FireEnded {
                outcome: FireOutcome::Stopped
            }
        );
        let lines = lines_after(&sent(pty), mark);
        assert_eq!(
            lines.iter().filter(|l| l.starts_with("G1 M3 S")).count(),
            1,
            "{lines:?}"
        );
        assert!(spindle_off(pty));
    });
}

#[test]
fn s12_c06_stop_resets_and_the_last_bytes_contain_m5() {
    connected_with_settings(true, LASER, |c, pty, _| {
        pty.frozen.store(true, std::sync::atomic::Ordering::Relaxed);
        let mark = sent(pty).len();
        fire(c, 10, 3_000);
        wait_pulsing(c);
        c.send(&Message::Stop).unwrap();
        answer(c);
        wait_bytes(pty, |b| ends_with_m5_m9(&text_since(b, mark)));
        let bytes = sent(pty);
        assert!(bytes[mark..].contains(&RESET));
        let tail = String::from_utf8_lossy(&bytes[mark..]).into_owned();
        assert!(ends_with_m5_m9(&tail), "{tail:?}");
        assert!(spindle_off(pty));
    });
}

#[test]
fn s12_c06_the_holders_connection_closing_stops_the_step_with_m5() {
    connected_with_settings(true, LASER, |c, pty, _| {
        pty.frozen.store(true, std::sync::atomic::Ordering::Relaxed);
        let mark = sent(pty).len();
        fire(c, 10, 3_000);
        wait_pulsing(c);
        // The connection ends while the step runs: the connector stops it on its own.
        c.close();
        wait_bytes(pty, |b| ends_with_m5_m9(&text_since(b, mark)));
        assert!(spindle_off(pty));
    });
}

#[test]
fn s12_c06_a_door_opened_during_the_step_stops_it_with_m5() {
    connected_with_settings(true, LASER, |c, pty, _| {
        pty.frozen.store(true, std::sync::atomic::Ordering::Relaxed);
        let mark = sent(pty).len();
        fire(c, 10, 3_000);
        wait_pulsing(c);
        pty.grbl.lock().unwrap().receive(&[0x84]);
        let Message::FireEnded { outcome } = answer(c) else {
            panic!("expected an end")
        };
        assert!(
            matches!(outcome, FireOutcome::Failed { .. } | FireOutcome::Stopped),
            "{outcome:?}"
        );
        wait_bytes(pty, |b| ends_with_m5_m9(&text_since(b, mark)));
        assert!(spindle_off(pty));
    });
}

#[test]
fn s12_c06_a_block_that_does_not_end_in_time_is_stopped_and_ends_with_m5() {
    connected_with_settings(true, LASER, |c, pty, _| {
        let mark = sent(pty).len();
        pty.frozen.store(true, std::sync::atomic::Ordering::Relaxed);
        fire(c, 10, 100);
        // The machine's clock stands still, so the block never ends by itself: the connector's
        // own deadline (dwell and one second) stops it.
        let Message::FireEnded { outcome } = answer(c) else {
            panic!("expected an end")
        };
        assert_eq!(
            outcome,
            FireOutcome::Failed {
                detail: "The pulse did not end".to_owned()
            }
        );
        wait_bytes(pty, |b| ends_with_m5_m9(&text_since(b, mark)));
        assert!(sent(pty)[mark..].contains(&RESET));
        assert!(spindle_off(pty));
    });
}

#[test]
fn s12_c06_a_feed_hold_during_the_step_stops_it_with_m5() {
    connected_with_settings(true, LASER, |c, pty, _| {
        let mark = sent(pty).len();
        pty.frozen.store(true, std::sync::atomic::Ordering::Relaxed);
        fire(c, 10, 3_000);
        wait_pulsing(c);
        pty.grbl.lock().unwrap().receive(b"!");
        let Message::FireEnded { outcome } = answer(c) else {
            panic!("expected an end")
        };
        assert!(
            matches!(outcome, FireOutcome::Failed { .. } | FireOutcome::Stopped),
            "{outcome:?}"
        );
        wait_bytes(pty, |b| ends_with_m5_m9(&text_since(b, mark)));
        assert!(spindle_off(pty));
    });
}

#[test]
fn s12_c06_a_reset_nobody_asked_for_ends_the_step_and_the_connector_writes_m5() {
    connected_with_settings(true, LASER, |c, pty, _| {
        let mark = sent(pty).len();
        pty.frozen.store(true, std::sync::atomic::Ordering::Relaxed);
        fire(c, 10, 3_000);
        wait_pulsing(c);
        pty.grbl.lock().unwrap().receive(&[RESET]);
        let Message::FireEnded { outcome } = answer(c) else {
            panic!("expected an end")
        };
        assert!(matches!(outcome, FireOutcome::Failed { .. }), "{outcome:?}");
        // The block's own `M5 S0` was written before the reset; the connector's `M5` comes after.
        wait_bytes(pty, |b| {
            text_since(b, mark)
                .split("M5 S0\n")
                .nth(1)
                .is_some_and(|rest| rest.contains("M5\n"))
        });
        assert!(spindle_off(pty));
    });
}

/// The lines the connector wrote since `mark`, once they end in `tail` (status polls `?` aside)
/// and a round trip proved nothing else was in flight.
fn settled_lines(c: &mut Connection, pty: &VirtualPty, mark: usize, tail: &str) -> Vec<String> {
    wait_bytes(pty, |b| {
        text_since(b, mark)
            .replace('?', "")
            .trim_end()
            .ends_with(tail)
    });
    c.send(&Message::GetStatus).unwrap();
    let deadline = Instant::now() + WAIT;
    while !matches!(c.recv_message(deadline).unwrap(), Message::Status { .. }) {}
    // The real-time bytes (`!`, `?`, the reset) are not lines: the test reads what is G-code.
    lines_after(&sent(pty), mark)
        .into_iter()
        .map(|l| l.replace(['!', '?', '\u{18}'], ""))
        .collect()
}

#[test]
fn s12_c06_an_error_on_the_last_line_of_the_block_ends_with_m5_and_nothing_follows() {
    connected_with_settings(true, LASER, |c, pty, _| {
        pty.grbl.lock().unwrap().script_error("M5S0", 9);
        let mark = sent(pty).len();
        fire(c, 10, 100);
        let Message::FireEnded { outcome } = answer(c) else {
            panic!("expected an end")
        };
        // An error on the block's last line runs the stop of G12: reset, `M5`, `M9`.
        assert_eq!(outcome, FireOutcome::Stopped);
        let lines = settled_lines(c, pty, mark, "M5\nM9");
        let at = lines.iter().position(|l| l == "M5 S0").unwrap();
        assert_eq!(
            &lines[at - 2..],
            ["G1 M3 S10", "G4 P0.100", "M5 S0", "M5", "M9"],
            "the connector's own M5 follows and nothing after it: {lines:?}"
        );
        assert_eq!(lines.iter().filter(|l| l.starts_with("G1 M3")).count(), 1);
        assert!(spindle_off(pty));
    });
}

#[test]
fn s12_c06_an_alarm_during_the_dwell_ends_with_m5_and_nothing_follows() {
    connected_with_settings(true, LASER, |c, pty, _| {
        pty.frozen.store(true, std::sync::atomic::Ordering::Relaxed);
        let mark = sent(pty).len();
        fire(c, 10, 3_000);
        wait_pulsing(c);
        pty.grbl.lock().unwrap().raise_alarm(1);
        let Message::FireEnded { outcome } = answer(c) else {
            panic!("expected an end")
        };
        assert!(matches!(outcome, FireOutcome::Failed { .. }), "{outcome:?}");
        let lines = settled_lines(c, pty, mark, "M5 S0\nM5");
        // The block's own lines, then the connector's `M5`, and nothing after it.
        assert_eq!(
            lines,
            ["G1 M3 S10", "G4 P3.000", "M5 S0", "M5"],
            "{lines:?}"
        );
        assert!(spindle_off(pty));
    });
}

#[test]
fn s12_c12_a_members_fire_test_is_refused_with_owner_required_and_writes_nothing() {
    use common::service::{code_of, deadline, fake_config, service};
    use curvyo_connector_core::{ControllerConfig, Role};
    use std::io::Read as _;
    use std::sync::{Arc, Mutex};

    use serialport::{SerialPort as _, TTYPort};

    let (mut master, slave) = TTYPort::pair().unwrap();
    let slave_path = slave.name().unwrap();
    drop(slave);
    master
        .set_timeout(std::time::Duration::from_millis(5))
        .unwrap();
    let read = Arc::new(Mutex::new(Vec::new()));
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let reader = {
        let (read, stop) = (Arc::clone(&read), Arc::clone(&stop));
        std::thread::spawn(move || {
            let mut buf = [0_u8; 256];
            while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                let n = master.read(&mut buf).unwrap_or(0);
                read.lock().unwrap().extend_from_slice(&buf[..n]);
            }
        })
    };
    let svc = service();
    let mut setup = svc.insecure();
    let mut config = fake_config(20);
    config.machines[0].controller = ControllerConfig::GrblSerial {
        port: slave_path,
        baud: 115_200,
        spindle: false,
        homing_timeout_s: 120,
    };
    let Message::ConfigApplied {
        token: Some(token), ..
    } = svc.apply(&mut setup, config)
    else {
        panic!("not applied")
    };
    let mut owner =
        svc.login(&curvyo_connector_io::token::Token::from_hex(token.expose()).unwrap());
    let (_token, mut member) = svc.pair(&mut owner, "Phone", Role::Member);
    let answer = member
        .request(
            &Message::FireTest {
                s: 10,
                dwell_ms: 200,
            },
            deadline(),
        )
        .unwrap();
    assert_eq!(
        code_of(&answer),
        Some(ErrorCode::OwnerRequired),
        "{answer:?}"
    );
    // The refusal was answered, so it was handled: no fire line went to the port.
    let bytes = String::from_utf8_lossy(&read.lock().unwrap()).into_owned();
    for word in ["M3", "G4", "S10", "M5"] {
        assert!(!bytes.contains(word), "{word} reached the port: {bytes:?}");
    }
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    drop(svc);
    reader.join().unwrap();
}

#[test]
fn s12_c05_a_step_that_fires_writes_one_admin_log_line_with_client_power_and_duration() {
    connected_with_settings(true, LASER, |c, pty, state| {
        fire(c, 600, 200);
        answer(c);
        // A refused step (S above `$30`) writes no line.
        fire(c, 1_001, 200);
        answer(c);
        let log = std::fs::read_to_string(state.join("admin.log"))
            .map(|t| curvyo_connector_core::log_chain::entries(&t))
            .unwrap();
        let lines: Vec<_> = log
            .lines()
            .filter(|l| l.contains("\tfire-test\t"))
            .collect();
        assert_eq!(lines.len(), 1, "{log}");
        let fields: Vec<_> = lines[0].split('\t').collect();
        assert_eq!(fields[2], "Laptop", "the client's name: {log}");
        assert_eq!(&fields[3..], ["S600", "200 ms"], "{log}");
        assert!(spindle_off(pty));
    });
}

/// A ramp job keeps `M4` on across its `G0` travels, which only stays dark in laser mode: a
/// controller whose `$32` is 0, or is not known, takes none of it (the same check as the fire step).
#[test]
fn s12_c03_a_ramp_job_is_refused_before_a_byte_without_laser_mode() {
    const RAMP: &str =
        "G21\nG91\nM5\nM4 S0\nG1 X5.000 F3000 S50\nG0 X7.000\nG1 X5.000 S100\nM5\nS0\nG90\n";
    connected_with_settings(true, &[(32, "0"), (30, "1000")], |c, pty, _| {
        let mark = sent(pty).len();
        let sent_job = c.send_job("laser_power_ramp.nc", RAMP, Instant::now() + WAIT);
        std::thread::sleep(std::time::Duration::from_millis(500));
        let lines = lines_after(&sent(pty), mark);
        assert!(
            !lines
                .iter()
                .any(|l| l.contains("M4") || l.starts_with("G0")),
            "{sent_job:?} {lines:?}"
        );
    });
}
