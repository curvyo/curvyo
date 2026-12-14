//! A `T<n> M6` the controller refuses (`error:20`) is streamed alone (`specs/3q0n` S9-C8): the cuts
//! queued behind it in the job never reach the machine, the controller's words end the job, the
//! spindle is commanded off and neither an alarm nor a reset costs the homing.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::format_push_string)]

mod common;

use std::time::{Duration, Instant};

use common::virtual_pty::connected_with_settings;
use common::{WAIT, wait_for, wait_state};
use curvyo_connector_core::{Message, State};

const HOMES: [(u16, &str); 1] = [(22, "1")];

#[test]
fn cuts_queued_behind_a_refused_m6_never_go_out_and_the_homing_stays() {
    connected_with_settings(true, &HOMES, |c, pty, _| {
        c.send(&Message::Home).unwrap();
        let deadline = Instant::now() + WAIT;
        loop {
            c.send(&Message::GetStatus).unwrap();
            if matches!(
                wait_for(c, |_| true),
                Message::Status {
                    homed: true,
                    state: State::Idle,
                    ..
                }
            ) {
                break;
            }
            assert!(Instant::now() < deadline, "not homed");
            std::thread::sleep(Duration::from_millis(5));
        }
        let job = "G21\nG90\nM3 S12000\nT2 M6\nG1 X5 Y5 F300\nG1 X9 Y9\nM5\nM30\n";
        let sent = c.send_job("m6.nc", job, Instant::now() + WAIT).unwrap();
        wait_state(c, State::Ready);
        c.send(&Message::Start {
            job_id: sent.job_id,
        })
        .unwrap();
        let deadline = Instant::now() + WAIT;
        let mut words = String::new();
        loop {
            let m = c.recv_message(deadline).unwrap();
            if let Message::Status { state, .. } = &m {
                words.push_str(&format!("{m:?}\n"));
                if matches!(state, State::Done { .. } | State::Alarm) {
                    break;
                }
            }
        }
        assert!(
            words.contains("error 20") || words.contains("Unsupported"),
            "{words}"
        );
        std::thread::sleep(Duration::from_millis(500));
        let lines = pty.grbl.lock().unwrap().lines.clone();
        let m6 = lines.iter().position(|l| l.contains("M6")).unwrap();
        assert!(
            !lines[m6 + 1..]
                .iter()
                .any(|l| l.starts_with("G1") || l.starts_with("G0")),
            "no cut behind the refused change: {lines:?}"
        );
        assert!(
            lines[m6 + 1..].iter().any(|l| l.trim() == "M5"),
            "{lines:?}"
        );
        c.send(&Message::GetStatus).unwrap();
        let status = wait_for(c, |m| matches!(m, Message::Status { .. }));
        assert!(
            matches!(status, Message::Status { homed: true, state, .. } if state != State::Alarm),
            "the homing is kept, no alarm: {status:?}"
        );
    });
}
