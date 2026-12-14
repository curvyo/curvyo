//! `specs/3q0n` slice 16, the safety rework at the byte level on the virtual GRBL behind a pty:
//! a failed leg never leaves GRBL relative for what follows (S16-C4: the `G91` of `G91 G38.2`
//! is ended by `G90` after the unlock and before any stream), and Apply writes a work zero only
//! after `$G` names the active system, never a locked or another one (S16-C8).
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used)]

mod common;

use std::time::Instant;

use common::virtual_pty::{VirtualPty, connected_with_ctl, connected_with_settings};
use common::{WAIT, wait_for, wait_state};
use curvyo_connector_core::virtual_grbl::Scene;
use curvyo_connector_core::{
    Feed, JogAxis, Message, Millimetres, PointKey, PointSet, ProbeSign, SettingKey, State,
    WriteOutcome,
};
use curvyo_connector_io::client::Connection;

fn sent(pty: &VirtualPty) -> Vec<u8> {
    pty.received.lock().unwrap().clone()
}

/// The lines written after `from`, without the status polls.
fn lines_after(pty: &VirtualPty, from: usize) -> Vec<String> {
    String::from_utf8_lossy(&sent(pty)[from..])
        .lines()
        .map(|l| l.replace('?', "").trim().to_owned())
        .filter(|l| !l.is_empty() && l != "$$")
        .collect()
}

fn probe(c: &mut Connection, travel: f64) -> Message {
    c.send(&Message::Probe {
        axis: JogAxis::X,
        direction: ProbeSign::Plus,
        max_travel: Millimetres(travel),
        feed: Feed(600.0),
    })
    .unwrap();
    let deadline = Instant::now() + WAIT;
    loop {
        let m = c.recv_message(deadline).unwrap();
        if matches!(m, Message::Probed { .. } | Message::Error { .. }) {
            return m;
        }
    }
}

fn idle(c: &mut Connection) {
    let deadline = Instant::now() + WAIT;
    loop {
        c.send(&Message::GetStatus).unwrap();
        if let Message::Status { state, .. } = wait_for(c, |m| matches!(m, Message::Status { .. }))
        {
            if state == State::Idle {
                return;
            }
            if state == State::Alarm {
                c.send(&Message::Unlock).unwrap();
            }
        }
        assert!(Instant::now() < deadline, "never idle");
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
}

/// Streams `text` as a job and waits for its end.
fn run_job(c: &mut Connection, text: &str) {
    let job = c.send_job("j.nc", text, Instant::now() + WAIT).unwrap();
    wait_state(c, State::Ready);
    c.send(&Message::Start { job_id: job.job_id }).unwrap();
    wait_for(c, |m| {
        matches!(
            m,
            Message::Status {
                state: State::Done { .. },
                ..
            }
        )
    });
}

fn wait_absolute(pty: &VirtualPty) {
    let deadline = Instant::now() + WAIT;
    while !pty.grbl.lock().unwrap().absolute() {
        assert!(Instant::now() < deadline, "GRBL stayed in G91");
        std::thread::yield_now();
    }
}

#[test]
fn s16_c04_no_touch_then_unlock_writes_g90_after_the_unlock_and_a_job_lands_absolute() {
    connected_with_settings(true, &[], |c, pty, _| {
        let mark = sent(pty).len();
        assert!(matches!(
            probe(c, 5.0),
            Message::Probed { contact: None, .. }
        ));
        assert!(!pty.grbl.lock().unwrap().absolute(), "the leg left G91");
        let failed = lines_after(pty, mark);
        assert!(
            !failed.iter().any(|l| l == "G90"),
            "nothing after the failed leg: {failed:?}"
        );
        idle(c);
        wait_absolute(pty);
        let lines = lines_after(pty, mark);
        let unlock = lines.iter().position(|l| l == "$X").unwrap();
        assert_eq!(lines[unlock + 1], "G90", "{lines:?}");
        // A file without its own G90 moves to the absolute work X -3.
        run_job(c, "G21\nG0 X-3\n");
        let at = pty.grbl.lock().unwrap().position();
        assert!((at[0] - -3.0).abs() < 0.01, "{at:?}");
    });
}

#[test]
fn s16_c04_an_error_on_the_probe_line_puts_g90_before_the_next_jobs_first_line() {
    connected_with_settings(true, &[], |c, pty, _| {
        pty.grbl.lock().unwrap().script_error("G91G38.2", 22);
        let mark = sent(pty).len();
        assert!(matches!(
            probe(c, 5.0),
            Message::Probed { contact: None, .. }
        ));
        run_job(c, "G21\nG0 X-3\n");
        let lines = lines_after(pty, mark);
        let g90 = lines.iter().position(|l| l == "G90").unwrap();
        let first = lines.iter().position(|l| l == "G21").unwrap();
        assert!(g90 < first, "{lines:?}");
        assert!(pty.grbl.lock().unwrap().absolute());
    });
}

#[test]
fn s16_c04_a_contact_still_ends_in_g90_and_nothing_more() {
    connected_with_settings(true, &[], |c, pty, _| {
        let scene = Scene::default().with_edge(0, 6.0, true);
        pty.grbl.lock().unwrap().set_probe_scene(scene);
        let mark = sent(pty).len();
        assert!(matches!(
            probe(c, 10.0),
            Message::Probed {
                contact: Some(_),
                ..
            }
        ));
        run_job(c, "G21\nG0 X-3\n");
        let lines = lines_after(pty, mark);
        let at = lines.iter().position(|l| l.contains("G38.2")).unwrap();
        assert_eq!(lines[at + 1..at + 3], ["G90", "G21"], "{lines:?}");
    });
}

fn set(c: &mut Connection, key: PointKey, how: PointSet) -> (WriteOutcome, Option<PointKey>) {
    let answer = c
        .request(&Message::SetPoint { key, how }, Instant::now() + WAIT)
        .unwrap();
    let Message::PointsWritten { outcome, points } = answer else {
        panic!("{answer:?}")
    };
    (outcome, points.active)
}

fn apply_x(value: f64) -> PointSet {
    PointSet::ActiveValues {
        x: Some(Millimetres(value)),
        y: None,
        z: None,
    }
}

#[test]
fn s16_c08_apply_reads_g_first_and_writes_the_active_systems_line() {
    connected_with_ctl(|app, _ctl, pty, _| {
        set(app, PointKey::G55, PointSet::Activate);
        let mark = sent(pty).len();
        let (outcome, _) = set(app, PointKey::G55, apply_x(7.5));
        assert_eq!(outcome, WriteOutcome::Written);
        assert_eq!(
            lines_after(pty, mark),
            ["$G", "G10 L20 P2 X7.5", "$#", "$G"]
        );
    });
}

#[test]
fn s16_c08_apply_meant_for_another_system_than_the_active_one_is_refused_with_words() {
    connected_with_ctl(|app, _ctl, pty, _| {
        // The client took G54 for active; a maker activated G56 since.
        set(app, PointKey::G56, PointSet::Activate);
        let mark = sent(pty).len();
        let (outcome, active) = set(app, PointKey::G54, apply_x(7.5));
        let WriteOutcome::Refused { text } = outcome else {
            panic!("{outcome:?}")
        };
        assert_eq!(text, "G56 is active, not G54: not written.");
        assert_eq!(active, Some(PointKey::G56), "the read rides on the answer");
        let lines = lines_after(pty, mark);
        assert!(!lines.iter().any(|l| l.starts_with("G10")), "{lines:?}");
        assert_eq!(lines[0], "$G", "{lines:?}");
    });
}

#[test]
fn s16_c08_apply_on_a_locked_active_system_writes_nothing_and_says_locked() {
    connected_with_ctl(|app, ctl, pty, _| {
        app.request(&Message::ReadPoints, Instant::now() + WAIT)
            .unwrap();
        let keys = vec!["G54".parse::<SettingKey>().unwrap()];
        ctl.request(
            &Message::LockSettings { keys, all: false },
            Instant::now() + WAIT,
        )
        .unwrap();
        let mark = sent(pty).len();
        let (outcome, _) = set(app, PointKey::G54, apply_x(7.5));
        assert_eq!(outcome, WriteOutcome::Locked);
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert!(lines_after(pty, mark).is_empty(), "zero bytes");
    });
}
