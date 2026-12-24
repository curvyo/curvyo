//! `specs/3q0n` slice 11 at the byte level: the mill's Mark is `MovePath` legs on the virtual GRBL
//! behind a pty (a recording controller), the Write carries `base` and `reason`, and the virtual
//! GRBL's scripted true steps per mm makes the repeat after the Write land on the commanded length.
//! Waiting is by message, never by sleep.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used)]

mod common;

use std::time::{Duration, Instant};

use common::WAIT;
use common::virtual_pty::{VirtualPty, connected_with_settings};
use curvyo_connector_core::{
    Feed, Leg, MarkAxis, Message, Millimetres, SettingKey, SettingText, SettingWrite, State,
    WriteOutcome, WriteReason, WriteValue, mill_legs,
};
use curvyo_connector_io::client::Connection;
use curvyo_connector_io::frames::Frame;

const CANCEL: u8 = 0x85;
const SCALE: &[(u16, &str)] = &[(100, "800"), (101, "800"), (102, "800")];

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

fn position(c: &mut Connection) -> [f64; 3] {
    c.send(&Message::GetStatus).unwrap();
    let deadline = Instant::now() + WAIT;
    loop {
        if let Message::Status {
            machine_position: Some(p),
            ..
        } = c.recv_message(deadline).unwrap()
        {
            return p.map(|m| m.0);
        }
    }
}

/// Sends one path and keeps it alive until the machine leaves `Jogging`.
fn run_path(c: &mut Connection, legs: Vec<Leg>) {
    c.send(&Message::MovePath { legs }).unwrap();
    let mut jogging = false;
    let deadline = Instant::now() + WAIT;
    loop {
        assert!(Instant::now() < deadline, "the path never ended");
        let _ = c.send(&Message::JogKeep);
        if let Ok(Some(Frame::Core(Message::Status { state, .. }))) =
            c.try_recv(Instant::now() + Duration::from_millis(40))
        {
            if state == State::Jogging {
                jogging = true;
            } else if jogging && state == State::Idle {
                return;
            }
        }
    }
}

fn read_old(c: &mut Connection, n: u16) -> SettingText {
    c.send(&Message::ReadSettings).unwrap();
    let deadline = Instant::now() + WAIT;
    loop {
        if let Message::SettingsRead { table, .. } = c.recv_message(deadline).unwrap() {
            return table.get(&SettingKey::of(n)).unwrap().clone();
        }
    }
}

fn write(c: &mut Connection, row: SettingWrite, reason: Option<WriteReason>) -> Message {
    c.send(&Message::WriteSettings {
        rows: vec![row],
        reason,
        file_base: None,
    })
    .unwrap();
    let deadline = Instant::now() + WAIT;
    loop {
        let m = c.recv_message(deadline).unwrap();
        if matches!(m, Message::SettingsWritten { .. } | Message::Error { .. }) {
            return m;
        }
    }
}

fn row(n: u16, value: &str, base: Option<&SettingText>) -> SettingWrite {
    SettingWrite {
        key: SettingKey::of(n),
        value: WriteValue::new(value).unwrap(),
        base: base.cloned(),
    }
}

fn x_legs(at: [f64; 3], length: f64) -> Vec<Leg> {
    mill_legs(
        at,
        MarkAxis::X,
        Millimetres(length),
        None,
        None,
        Feed(3000.0),
    )
    .unwrap()
}

/// S11-C4: the Mark on a mill is `M5` then one `$J=G53` line per leg, one leg per path, and no
/// cutting move, spindle or laser line goes out.
#[test]
fn s11_c04_the_mill_mark_is_m5_and_one_jog_line_per_leg_and_never_a_cut() {
    connected_with_settings(true, SCALE, |c, pty, _| {
        let at = position(c);
        // The virtual GRBL has no soft limits and stands at Z 0: a top above it gives the raise
        // leg that a real mill, standing lower, has.
        let top = Some(Millimetres(2.0));
        let legs = mill_legs(at, MarkAxis::X, Millimetres(100.0), None, top, Feed(3000.0)).unwrap();
        assert_eq!(legs.len(), 2, "raise Z first, then the move");
        let mark = sent(pty).len();
        for leg in legs {
            let before = sent(pty).len();
            run_path(c, vec![leg]);
            let lines = lines_after(&sent(pty), before);
            let jogs: Vec<_> = lines.iter().filter(|l| l.starts_with("$J=")).collect();
            assert_eq!(jogs.len(), 1, "one line per leg: {lines:?}");
            assert!(jogs[0].contains("G53"), "{jogs:?}");
        }
        let lines = lines_after(&sent(pty), mark);
        let m5 = lines
            .iter()
            .position(|l| l == "M5")
            .unwrap_or_else(|| panic!("M5 first: {lines:?}"));
        let first_jog = lines.iter().position(|l| l.starts_with("$J=")).unwrap();
        assert!(m5 < first_jog, "{lines:?}");
        assert!(
            lines
                .iter()
                .all(|l| !l.starts_with("G1") && !l.starts_with("M3") && !l.starts_with("M4")),
            "{lines:?}"
        );
        assert!(!sent(pty)[mark..].contains(&CANCEL));
    });
}

/// S11-C6: Stop in a leg cancels it at once; no line follows and no motion is pending.
#[test]
fn s11_c06_stop_in_a_leg_cancels_and_leaves_no_motion_pending() {
    connected_with_settings(true, SCALE, |c, pty, _| {
        let at = position(c);
        let mark = sent(pty).len();
        c.send(&Message::MovePath {
            legs: x_legs(at, 250.0),
        })
        .unwrap();
        // Keep it alive until the head is on its way, then Stop.
        let deadline = Instant::now() + WAIT;
        while !pty.grbl.lock().unwrap().moving() {
            assert!(Instant::now() < deadline, "the leg never ran");
            let _ = c.send(&Message::JogKeep);
            let _ = c.try_recv(Instant::now() + Duration::from_millis(20));
        }
        c.send(&Message::Stop).unwrap();
        let end = Instant::now() + WAIT;
        while !sent(pty)[mark..].contains(&CANCEL) && Instant::now() < end {
            std::thread::yield_now();
        }
        let after = &sent(pty)[mark..];
        assert!(
            after.contains(&CANCEL),
            "no cancel: {:?}",
            String::from_utf8_lossy(after)
        );
        // The cancel emptied the machine's buffer in the same turn: nothing is pending.
        let end = Instant::now() + WAIT;
        while pty.grbl.lock().unwrap().moving() {
            assert!(Instant::now() < end, "still moving after the cancel");
            std::thread::yield_now();
        }
        let stands = pty.grbl.lock().unwrap().position();
        assert!(
            stands[0] < at[0] + 250.0 - 1.0,
            "the leg did not run to its end: {stands:?}"
        );
    });
}

/// S11-C7: until the maker's press, the controller has received no `$` write: the Mark, a read
/// and the measured length produce none.
#[test]
fn s11_c07_nothing_is_written_before_the_press() {
    connected_with_settings(true, SCALE, |c, pty, _| {
        let at = position(c);
        let _ = read_old(c, 100);
        run_path(c, x_legs(at, 100.0));
        let _ = read_old(c, 100);
        let sent = String::from_utf8_lossy(&sent(pty)).into_owned();
        assert!(
            !sent.lines().any(|l| {
                l.strip_prefix('$')
                    .and_then(|r| r.split_once('='))
                    .is_some_and(|(n, _)| n.chars().all(|c| c.is_ascii_digit()))
            }),
            "{sent}"
        );
    });
}

/// S11-C8: the write is slice 1's `WriteSettings` with `base` and `reason`; the one `admin.log`
/// line has the old and the new value and the word calibration; a changed controller value
/// (a stale proposal) is not written.
#[test]
fn s11_c08_the_write_has_base_and_reason_and_a_stale_proposal_is_not_sent() {
    connected_with_settings(true, SCALE, |c, pty, state| {
        let old = read_old(c, 100);
        let stale = SettingText::new("123.000").unwrap();
        let before = sent(pty).len();
        let Message::SettingsWritten { results, .. } = write(
            c,
            row(100, "816.327", Some(&stale)),
            Some(WriteReason::Calibration),
        ) else {
            panic!("not written");
        };
        assert_eq!(results[0].outcome, WriteOutcome::Changed);
        assert!(
            !lines_after(&sent(pty), before)
                .iter()
                .any(|l| l.starts_with("$100=")),
            "a stale proposal went out"
        );
        let Message::SettingsWritten { results, .. } = write(
            c,
            row(100, "816.327", Some(&old)),
            Some(WriteReason::Calibration),
        ) else {
            panic!("not written");
        };
        assert_eq!(results[0].outcome, WriteOutcome::Written);
        let lines = lines_after(&sent(pty), before);
        assert_eq!(
            lines.iter().filter(|l| l.starts_with("$100=")).count(),
            1,
            "{lines:?}"
        );
        // A write without a reason keeps its old words.
        let _ = write(c, row(101, "700", None), None);
        let _ = write(c, row(102, "810", None), None);
        let log = std::fs::read_to_string(state.join("admin.log"))
            .map(|t| curvyo_connector_core::log_chain::entries(&t))
            .unwrap();
        let written: Vec<Vec<&str>> = log
            .lines()
            .filter(|l| l.contains("setting-written"))
            .map(|l| l.split('\t').skip(1).collect())
            .collect();
        assert_eq!(written.len(), 3, "{log}");
        assert_eq!(written[0][2], "$100");
        assert_eq!(written[0][3], "800.000 -> 816.327 (calibration)");
        assert_eq!(written[1][3], "800.000 -> 700");
    });
}

/// S11-C12 (the virtual GRBL's half): with a true scale 2 % off the setting, the first Mark
/// is 2 % short; after the corrected Write the second Mark's actual length is within 0.05 mm of
/// the commanded one. The measured length is read from the double's actual position.
#[test]
fn s11_c12_the_repeat_after_the_write_lands_within_five_hundredths_of_a_millimetre() {
    connected_with_settings(true, SCALE, |c, pty, _| {
        pty.grbl
            .lock()
            .unwrap()
            .script_true_steps([816.0, 800.0, 800.0]);
        let old = read_old(c, 100);
        let actual = || pty.grbl.lock().unwrap().actual_position()[0];
        let start = actual();
        let at = position(c);
        run_path(c, x_legs(at, 100.0));
        let measured = actual() - start;
        assert!(
            (measured - 100.0).abs() > 1.5,
            "the first Mark is off: {measured}"
        );
        // The oracle of S11-C1 (`curvyo-library-core`'s `correct` has its own table): this crate
        // does not depend on it.
        let text = format!("{:.3}", old.number().unwrap() * 100.0 / measured);
        let Message::SettingsWritten { results, .. } = write(
            c,
            row(100, &text, Some(&old)),
            Some(WriteReason::Calibration),
        ) else {
            panic!("not written");
        };
        assert_eq!(results[0].outcome, WriteOutcome::Written);
        // The step count is kept, so the head's place in mm moves with `$100`: wait for the
        // connector's status to show it before the next leg is planned from it.
        let end = Instant::now() + WAIT;
        let at = loop {
            let at = position(c);
            if (at[0] - actual()).abs() < 1e-3 || Instant::now() > end {
                break at;
            }
        };
        let start = actual();
        run_path(c, x_legs(at, 100.0));
        let second = actual() - start;
        assert!((second - 100.0).abs() < 0.05, "second Mark {second} mm");
    });
}
