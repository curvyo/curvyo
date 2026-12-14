//! `specs/3q0n` slice 4c at the connector, over the wire on the core's virtual GRBL: `ReadPoints`
//! and `SetPoint` answers, the bytes they send, a locked row that sends nothing while Go to
//! still works, and the admin log line (S4c-C2, C3, C6, C15). Waiting is by message.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used)]

mod common;

use std::time::Instant;

use common::virtual_pty::{VirtualPty, connected_with_ctl};
use common::{WAIT, wait_state};
use curvyo_connector_core::{
    AxesPick, Feed, Leg, Message, Millimetres, PointKey, PointSet, SettingKey, State, WriteOutcome,
};
use curvyo_connector_io::client::Connection;

fn ask(c: &mut Connection, message: &Message) -> Message {
    c.request(message, Instant::now() + WAIT).unwrap()
}

/// The text the connector wrote, without the realtime status poll `?` (polls come and go with the load).
fn sent(pty: &VirtualPty) -> String {
    String::from_utf8_lossy(&pty.received.lock().unwrap().clone()).replace('?', "")
}

fn lines_with(pty: &VirtualPty, word: &str) -> usize {
    sent(pty).lines().filter(|l| l.contains(word)).count()
}

fn lock(ctl: &mut Connection, keys: &[&str]) {
    let keys = keys
        .iter()
        .map(|k| k.parse::<SettingKey>().unwrap())
        .collect();
    ask(ctl, &Message::LockSettings { keys, all: false });
}

#[test]
fn s4c_c02_c03_a_read_asks_hash_and_gcode_state_and_a_set_writes_its_one_line_then_reads() {
    connected_with_ctl(|app, _ctl, pty, _| {
        assert_eq!(
            lines_with(pty, "$#"),
            0,
            "nothing reads the points on its own"
        );
        let Message::PointsRead { points, .. } = ask(app, &Message::ReadPoints) else {
            panic!("not read");
        };
        assert_eq!(points.active, Some(PointKey::G54));
        assert!(points.row(PointKey::G54).is_some());
        assert_eq!(lines_with(pty, "$#"), 1);
        assert_eq!(lines_with(pty, "$G"), 1);
        let answer = ask(
            app,
            &Message::SetPoint {
                key: PointKey::G55,
                how: PointSet::Here { axes: AxesPick::XY },
            },
        );
        let Message::PointsWritten { outcome, points } = answer else {
            panic!("{answer:?}");
        };
        assert_eq!(outcome, WriteOutcome::Written);
        assert!(points.row(PointKey::G55).is_some());
        assert_eq!(lines_with(pty, "G10 L20 P2 X0 Y0"), 1);
        let answer = ask(
            app,
            &Message::SetPoint {
                key: PointKey::G28,
                how: PointSet::Here {
                    axes: AxesPick::ALL,
                },
            },
        );
        assert!(matches!(
            answer,
            Message::PointsWritten {
                outcome: WriteOutcome::Written,
                ..
            }
        ));
        assert_eq!(lines_with(pty, "G28.1"), 1);
    });
}

#[test]
fn s4c_c06_a_locked_row_sends_zero_bytes_and_go_to_on_it_still_works() {
    connected_with_ctl(|app, ctl, pty, _| {
        ask(app, &Message::ReadPoints);
        lock(ctl, &["G54", "active-system"]);
        let before = sent(pty);
        for how in [
            PointSet::Here {
                axes: AxesPick::ALL,
            },
            PointSet::Activate,
        ] {
            let key = if how == PointSet::Activate {
                PointKey::G56
            } else {
                PointKey::G54
            };
            let answer = ask(app, &Message::SetPoint { key, how });
            assert!(
                matches!(
                    answer,
                    Message::PointsWritten {
                        outcome: WriteOutcome::Locked,
                        ..
                    }
                ),
                "{answer:?}"
            );
        }
        assert_eq!(sent(pty), before, "zero bytes");
        // The lock list rides on the read.
        let Message::PointsRead { locks, .. } = ask(app, &Message::ReadPoints) else {
            panic!("not read");
        };
        let names: Vec<String> = locks.iter().map(|l| l.key.to_string()).collect();
        assert_eq!(names, ["G54", "active-system"]);
        // Go to is not a write: a path to the locked row runs.
        let leg = Leg {
            x: Some(Millimetres(-5.0)),
            y: Some(Millimetres(-5.0)),
            z: None,
            feed: Feed(3000.0),
        };
        app.send(&Message::MovePath { legs: vec![leg] }).unwrap();
        let deadline = Instant::now() + WAIT;
        loop {
            match app.recv_message(deadline).unwrap() {
                Message::Status {
                    state: State::Jogging,
                    ..
                } => break,
                err @ Message::Error { .. } => panic!("{err:?}"),
                _ => {}
            }
        }
        wait_state(app, State::Idle);
        let text = sent(pty);
        assert!(
            text.contains("$J=G90 G53 G21 X-5.000 Y-5.000 F500"),
            "{text}"
        );
    });
}

#[test]
fn s4c_c06_the_admin_log_names_the_written_point_line() {
    connected_with_ctl(|app, _ctl, _pty, state| {
        ask(app, &Message::ReadPoints);
        ask(
            app,
            &Message::SetPoint {
                key: PointKey::G92,
                how: PointSet::Clear,
            },
        );
        let log = std::fs::read_to_string(state.join("admin.log")).unwrap();
        assert!(log.contains("point-set") && log.contains("G92.1"), "{log}");
    });
}
