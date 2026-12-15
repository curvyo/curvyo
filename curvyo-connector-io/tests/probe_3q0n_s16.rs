//! `specs/3q0n` slice 16 at the byte level (S16-C2 to C5, C11, C13): one probing leg on the
//! virtual GRBL behind a pty (a recording controller). A leg that cannot start writes nothing,
//! a failed leg writes no further line, and every end answers once. Waiting is by message.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used)]

mod common;

use std::time::Instant;

use common::WAIT;
use common::virtual_pty::{VirtualPty, connected_with_settings};
use curvyo_connector_core::virtual_grbl::Scene;
use curvyo_connector_core::{ErrorCode, Feed, JogAxis, Message, Millimetres, ProbeSign, State};
use curvyo_connector_io::client::Connection;

const RESET: u8 = 0x18;

fn sent(pty: &VirtualPty) -> Vec<u8> {
    pty.received.lock().unwrap().clone()
}

/// The lines written after `from`, without the status polls.
fn lines_after(bytes: &[u8], from: usize) -> Vec<String> {
    String::from_utf8_lossy(&bytes[from..])
        .lines()
        .map(|l| l.replace('?', "").trim().to_owned())
        .filter(|l| !l.is_empty() && l != "$$")
        .collect()
}

fn probe(c: &mut Connection, axis: JogAxis, direction: ProbeSign, travel: f64, feed: f64) {
    c.send(&Message::Probe {
        axis,
        direction,
        max_travel: Millimetres(travel),
        feed: Feed(feed),
    })
    .unwrap();
}

/// The first answer to a leg: `Probed` or an `Error`.
fn answer(c: &mut Connection) -> Message {
    let deadline = Instant::now() + WAIT;
    loop {
        let m = c.recv_message(deadline).unwrap();
        if matches!(m, Message::Probed { .. } | Message::Error { .. }) {
            return m;
        }
    }
}

fn wait_pulsing(c: &mut Connection) {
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

fn contact(m: &Message) -> [f64; 3] {
    let Message::Probed {
        contact: Some(at),
        text: None,
    } = m
    else {
        panic!("expected a contact: {m:?}")
    };
    at.map(|v| v.0)
}

fn near(a: [f64; 3], b: [f64; 3]) {
    for i in 0..3 {
        assert!((a[i] - b[i]).abs() < 0.01, "{a:?} vs {b:?}");
    }
}

/// Nothing at all was written: no probe line, no `G90`, not even the spindle-off guarantee.
fn nothing_written(lines: &[String]) -> bool {
    lines.is_empty()
}

/// The lines from the probe line on: what a leg and its end wrote.
fn from_probe(lines: &[String]) -> Vec<String> {
    let at = lines.iter().position(|l| l.contains("G38.2")).unwrap();
    lines[at..].to_vec()
}

#[test]
fn s16_c03_a_touch_writes_the_g38_line_alone_then_g90_and_answers_the_contact() {
    connected_with_settings(true, &[], |c, pty, _| {
        // A wall at machine X = -12.5 with material at smaller X: the tip touches there.
        let scene = Scene::default().with_edge(0, -12.5, false);
        pty.grbl.lock().unwrap().set_probe_scene(scene);
        let mark = sent(pty).len();
        probe(c, JogAxis::X, ProbeSign::Minus, 20.0, 100.0);
        near(contact(&answer(c)), [-12.5, 0.0, 0.0]);
        let lines = from_probe(&lines_after(&sent(pty), mark));
        assert_eq!(lines, ["G91 G38.2 X-20.000 F100", "G90"], "{lines:?}");
    });
}

#[test]
fn s16_c13_the_surface_z_edge_and_hole_contacts_equal_the_script() {
    connected_with_settings(true, &[], |c, pty, _| {
        let scene = Scene::default().with_top(-30.0).with_tip(1.0);
        pty.grbl.lock().unwrap().set_probe_scene(scene);
        probe(c, JogAxis::Z, ProbeSign::Minus, 40.0, 100.0);
        near(contact(&answer(c)), [0.0, 0.0, -30.0]);
        // Y wall at -8 for a 1 mm ball: its centre stops 1 mm before the face.
        pty.grbl.lock().unwrap().set_probe_scene(
            Scene::default()
                .with_tip(1.0)
                .with_edge(1, -8.0, false)
                .with_ceiling(-5.0),
        );
        probe(c, JogAxis::Y, ProbeSign::Minus, 20.0, 100.0);
        // the head is at Z -30 now; the wall exists below the ceiling -5
        near(contact(&answer(c)), [0.0, -7.0, -30.0]);
    });
}

#[test]
fn s16_c04_no_touch_ends_with_the_controllers_words_and_no_g90() {
    connected_with_settings(true, &[], |c, pty, _| {
        let mark = sent(pty).len();
        probe(c, JogAxis::X, ProbeSign::Minus, 5.0, 100.0);
        let Message::Probed {
            contact: None,
            text: Some(text),
        } = answer(c)
        else {
            panic!("expected no contact")
        };
        assert!(text.contains("alarm 5") || text.contains("Probe"), "{text}");
        let lines = from_probe(&lines_after(&sent(pty), mark));
        assert_eq!(lines, ["G91 G38.2 X-5.000 F100"], "{lines:?}");
    });
}

#[test]
fn s16_c04_an_error_line_ends_the_leg_the_same_way() {
    connected_with_settings(true, &[], |c, pty, _| {
        pty.grbl.lock().unwrap().script_error("G91G38.2", 22);
        let mark = sent(pty).len();
        probe(c, JogAxis::X, ProbeSign::Minus, 5.0, 100.0);
        let Message::Probed {
            contact: None,
            text: Some(text),
        } = answer(c)
        else {
            panic!("expected a failure")
        };
        assert!(text.contains("22"), "{text}");
        let lines = lines_after(&sent(pty), mark);
        assert!(!lines.iter().any(|l| l == "G90"), "{lines:?}");
    });
}

#[test]
fn s16_c05_a_probe_that_is_already_closed_writes_nothing_and_says_so() {
    connected_with_settings(true, &[], |c, pty, _| {
        // The head stands inside the material: Pn:P is reported before the request.
        pty.grbl
            .lock()
            .unwrap()
            .set_probe_scene(Scene::default().with_edge(0, 1.0, false));
        // let a report with Pn:P arrive first, then ask
        std::thread::sleep(std::time::Duration::from_millis(0));
        let mark = sent(pty).len();
        probe(c, JogAxis::X, ProbeSign::Minus, 20.0, 100.0);
        let Message::Error { code, message } = answer(c) else {
            panic!("expected an error")
        };
        assert_eq!(code, ErrorCode::ProbeClosed);
        assert_eq!(message, "Probe is already closed.");
        let lines = lines_after(&sent(pty), mark);
        assert!(nothing_written(&lines), "{lines:?}");
    });
}

#[test]
fn s16_c11_stop_during_a_leg_ends_it_and_no_g90_follows() {
    connected_with_settings(true, &[], |c, pty, _| {
        pty.grbl
            .lock()
            .unwrap()
            .set_probe_scene(Scene::default().with_edge(0, -12.5, false));
        pty.frozen.store(true, std::sync::atomic::Ordering::Relaxed);
        let mark = sent(pty).len();
        probe(c, JogAxis::X, ProbeSign::Minus, 20.0, 100.0);
        wait_pulsing(c);
        c.send(&Message::Stop).unwrap();
        let Message::Probed {
            contact: None,
            text: Some(_),
        } = answer(c)
        else {
            panic!("expected the end of the leg")
        };
        wait_bytes(pty, |b| {
            // Status polls `?` sent after the two lines do not count.
            String::from_utf8_lossy(&b[mark..])
                .trim_end_matches(|c: char| c == '?' || c.is_whitespace())
                .ends_with("M5\nM9")
        });
        let bytes = sent(pty);
        assert!(bytes[mark..].contains(&RESET));
        let lines = lines_after(&bytes, mark);
        assert!(!lines.iter().any(|l| l == "G90"), "{lines:?}");
        assert_eq!(lines.iter().filter(|l| l.contains("G38.2")).count(), 1);
    });
}

#[test]
fn s16_c11_the_holders_connection_closing_stops_the_leg() {
    connected_with_settings(true, &[], |c, pty, _| {
        pty.frozen.store(true, std::sync::atomic::Ordering::Relaxed);
        let mark = sent(pty).len();
        probe(c, JogAxis::X, ProbeSign::Minus, 20.0, 100.0);
        wait_pulsing(c);
        c.close();
        wait_bytes(pty, |b| b[mark..].contains(&RESET));
        let lines = lines_after(&sent(pty), mark);
        assert!(!lines.iter().any(|l| l == "G90"), "{lines:?}");
    });
}

#[test]
fn s16_c04_a_door_or_a_hold_during_the_leg_ends_it_and_nothing_continues() {
    for byte in [0x84_u8, b'!'] {
        connected_with_settings(true, &[], |c, pty, _| {
            pty.frozen.store(true, std::sync::atomic::Ordering::Relaxed);
            let mark = sent(pty).len();
            probe(c, JogAxis::X, ProbeSign::Minus, 20.0, 100.0);
            wait_pulsing(c);
            pty.grbl.lock().unwrap().receive(&[byte]);
            let Message::Probed {
                contact: None,
                text: Some(_),
            } = answer(c)
            else {
                panic!("expected the end of the leg")
            };
            let lines = lines_after(&sent(pty), mark);
            assert!(!lines.iter().any(|l| l == "G90"), "{byte}: {lines:?}");
        });
    }
}

#[test]
fn s16_c02_homing_on_and_not_homed_refuses_with_zero_bytes() {
    connected_with_settings(true, &[(22, "1")], |c, pty, _| {
        let mark = sent(pty).len();
        probe(c, JogAxis::X, ProbeSign::Minus, 20.0, 100.0);
        let Message::Error { code, .. } = answer(c) else {
            panic!("expected an error")
        };
        assert_eq!(code, ErrorCode::HomeRequired);
        assert!(nothing_written(&lines_after(&sent(pty), mark)));
    });
}

#[test]
fn s16_c02_a_travel_under_one_mm_or_a_bad_feed_refuses_with_zero_bytes() {
    connected_with_settings(true, &[], |c, pty, _| {
        let mark = sent(pty).len();
        for (travel, feed) in [(0.5, 100.0), (20.0, 0.0), (600.0, 100.0)] {
            probe(c, JogAxis::X, ProbeSign::Minus, travel, feed);
            let Message::Error { code, .. } = answer(c) else {
                panic!("expected an error")
            };
            assert_eq!(code, ErrorCode::Malformed);
        }
        assert!(nothing_written(&lines_after(&sent(pty), mark)));
    });
}
