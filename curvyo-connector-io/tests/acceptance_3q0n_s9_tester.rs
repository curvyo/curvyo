//! Acceptance tests of spec `3q0n` slice 9, the changer's written moves on the virtual GRBL
//! behind a pseudo-terminal through the real connector (S9-C5, C6, C7, C8, C15, C18, C19, ADR
//! qyhc and bnmk). Written from the specification and the ADRs before the implementation's tests
//! were read; the bytes the machine got are the recording. The job is the committed golden
//! `cnc_grbl_atc_route.nc` with its long cuts cut short; the plan is built from its `M0` lines.
#![cfg(target_os = "linux")]
#![allow(
    clippy::expect_used,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::items_after_statements,
    clippy::format_push_string,
    clippy::map_unwrap_or,
    clippy::unwrap_used,
    clippy::assert_is_empty,
    clippy::manual_assert,
    clippy::too_many_lines,
    clippy::float_cmp
)]

mod common;

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::virtual_pty::connected_with_settings;
use common::{WAIT, wait_for, wait_state};
use curvyo_connector_core::change_guide::{
    ChangePlan, Failure, GuideView, MeasureKind, MeasurePlan, PlannedChange, PlannedHold, Row,
    RowState, StopRecord,
};
use curvyo_connector_core::virtual_grbl::VirtualGrbl;
use curvyo_connector_core::{ErrorCode, JobResult, Message, Millimetres, State};
use curvyo_connector_io::client::Connection;

const GOLDEN: &str = include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_grbl_atc_route.nc");
const HOMES: [(u16, &str); 1] = [(22, "1")];
const SAFE: f64 = -5.0;

fn m2(v: [f64; 2]) -> [Millimetres; 2] {
    v.map(Millimetres)
}

/// The golden with its long cuts cut short: the head up to the first plunge, the change itself
/// (from the first `M5` to the spin-up after the last hold) and a stub.
fn trim(text: &str) -> String {
    let l: Vec<&str> = text.lines().collect();
    let plunge = l.iter().position(|x| x.starts_with("G1 Z")).unwrap();
    let m5 = l.iter().position(|x| *x == "M5").unwrap();
    let last_m0 = l.iter().rposition(|x| *x == "M0").unwrap();
    let mut out: Vec<&str> = l[..=plunge].to_vec();
    out.push("G0 Z5");
    out.extend_from_slice(&l[m5..=last_m0 + 3]);
    out.extend_from_slice(&["G0 Z5", "M5", "G0 Z5", "M30"]);
    out.join("\n") + "\n"
}

fn m0_lines(text: &str) -> Vec<u32> {
    text.lines()
        .enumerate()
        .filter(|(_, l)| *l == "M0")
        .map(|(i, _)| u32::try_from(i + 1).unwrap())
        .collect()
}

fn text() -> String {
    trim(GOLDEN)
}

/// The plan of the golden: the reference run (hold 1 of the file), then the change to T2.
fn plan() -> ChangePlan {
    let t = text();
    let m0 = m0_lines(&t);
    assert_eq!(m0.len(), 4, "reference, tool out, tool in, measure");
    let g49 = u32::try_from(t.lines().position(|l| l == "G49").unwrap() + 1).unwrap();
    let kind = MeasureKind::ChangerSensor {
        out: m2([-100.0, -20.0]),
        into: m2([-120.0, -20.0]),
        sensor: m2([-30.0, -40.0]),
    };
    ChangePlan {
        safe_z: Millimetres(SAFE),
        changes: vec![
            PlannedChange {
                tool: 1,
                reference: true,
                change_at: None,
                holds: vec![PlannedHold {
                    line: m0[0],
                    rows: vec![Row::ProbeTouched, Row::LengthStored, Row::Release],
                }],
                measure: Some(MeasurePlan {
                    first: g49,
                    last: m0[0] - 2,
                    kind: MeasureKind::Sensor,
                }),
            },
            PlannedChange {
                tool: 2,
                reference: false,
                change_at: None,
                holds: vec![
                    PlannedHold {
                        line: m0[1],
                        rows: vec![Row::AtPocketOut, Row::ToolOutOfHolder],
                    },
                    PlannedHold {
                        line: m0[2],
                        rows: vec![Row::AtPocketIn, Row::ToolInHolder],
                    },
                    PlannedHold {
                        line: m0[3],
                        rows: vec![Row::ProbeTouched, Row::LengthStored, Row::Release],
                    },
                ],
                measure: Some(MeasurePlan {
                    first: m0[2] + 1,
                    last: m0[3] - 2,
                    kind,
                }),
            },
        ],
    }
}

/// The lines the machine got that can move the head, switch an output or change offsets.
fn moving(grbl: &Arc<Mutex<VirtualGrbl>>) -> Vec<String> {
    grbl.lock()
        .unwrap()
        .lines
        .iter()
        .map(|l| l.replace(' ', ""))
        .filter(|l| {
            l.starts_with('G')
                || l.starts_with('T')
                || l.starts_with('M')
                || l.starts_with("$J=")
                || l == "$X"
                || l == "$H"
        })
        .collect()
}

fn guide(c: &mut Connection, done: impl Fn(&GuideView) -> bool) -> GuideView {
    let deadline = Instant::now() + WAIT;
    loop {
        c.send(&Message::GetStatus).unwrap();
        if let Message::Status {
            change: Some(view), ..
        } = wait_for(c, |_| true)
            && done(&view)
        {
            return view;
        }
        assert!(Instant::now() < deadline, "no such guide");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn row_state(view: &GuideView, row: Row) -> RowState {
    view.rows.iter().find(|r| r.row == row).unwrap().state
}

fn error_code(c: &mut Connection) -> ErrorCode {
    let deadline = Instant::now() + WAIT;
    loop {
        if let Message::Error { code, .. } = c.recv_message(deadline).unwrap() {
            return code;
        }
    }
}

fn home(c: &mut Connection) {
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
            return;
        }
        assert!(Instant::now() < deadline, "not homed");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn start(c: &mut Connection, text: &str, plan: Option<&ChangePlan>) {
    let job = c
        .send_job("changer.nc", text, Instant::now() + WAIT)
        .unwrap();
    wait_state(c, State::Ready);
    if let Some(plan) = plan {
        c.send(&Message::SubmitChangePlan {
            job_id: job.job_id,
            plan: plan.clone(),
        })
        .unwrap();
    }
    c.send(&Message::Start { job_id: job.job_id }).unwrap();
}

fn confirm(c: &mut Connection, row: Row) {
    c.send(&Message::ConfirmChangeRow { row }).unwrap();
}

fn until(mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + WAIT;
    while !done() {
        assert!(Instant::now() < deadline, "condition never held");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn stays(grbl: &Arc<Mutex<VirtualGrbl>>, for_ms: u64) -> Vec<String> {
    let first = moving(grbl);
    std::thread::sleep(Duration::from_millis(for_ms));
    assert_eq!(
        moving(grbl),
        first,
        "bytes went out while nothing was pressed"
    );
    first
}

fn finish(c: &mut Connection, result: JobResult) -> Option<String> {
    let deadline = Instant::now() + WAIT;
    let mut seen = Vec::new();
    loop {
        let m = c
            .recv_message(deadline)
            .unwrap_or_else(|e| panic!("{e:?}: saw {seen:?}"));
        seen.push(format!("{m:?}").chars().take(160).collect::<String>());
        if let Message::Status { state, detail, .. } = m
            && matches!(state, State::Done { .. })
        {
            assert_eq!(state, State::Done { result });
            return detail;
        }
    }
}

fn status_of(c: &mut Connection) -> Message {
    c.send(&Message::GetStatus).unwrap();
    wait_for(c, |_| true)
}

fn stopped_at(c: &mut Connection) -> Option<StopRecord> {
    match status_of(c) {
        Message::Status { stopped_at, .. } => stopped_at.map(|b| *b),
        other => panic!("{other:?}"),
    }
}

/// Runs the job to the tool-out hold of T2: the reference run is released, the head stands at
/// the old pocket with the drawbar word sent.
fn to_tool_out(c: &mut Connection, grbl: &Arc<Mutex<VirtualGrbl>>) {
    grbl.lock().unwrap().set_probe_z(Some(-45.0));
    home(c);
    start(c, &text(), Some(&plan()));
    wait_state(c, State::Paused);
    guide(c, |v| {
        v.reference && row_state(v, Row::LengthStored) == RowState::Done
    });
    c.send(&Message::Resume { skip_addons: false }).unwrap();
    guide(c, |v| v.tool == 2 && v.hold == Some(0) && v.offered);
}

// ---------------------------------------------------------------------------------------------

#[test]
fn s9_c05_c07_three_holds_nothing_moves_while_a_you_row_waits_and_every_word_is_in_order() {
    connected_with_settings(true, &HOMES, |c, pty, _| {
        to_tool_out(c, &pty.grbl);
        // the drawbar is released at the old pocket with the spindle off, at the pick height
        let at_out = stays(&pty.grbl, 300);
        let m5 = at_out.iter().rposition(|l| l == "M5").unwrap();
        assert_eq!(
            at_out[m5..],
            [
                "M5",
                "G4P3",
                "G53G0Z-5",
                "G53G0X-100Y-20",
                "G53G0Z-30",
                "M8",
                "G4P1.5"
            ],
            "stopped at the tool-out hold with nothing after the release"
        );
        let view = guide(c, |v| row_state(v, Row::AtPocketOut) == RowState::Done);
        assert_eq!(
            row_state(&view, Row::ToolOutOfHolder),
            RowState::Waiting,
            "the You row is the owner's"
        );
        // a row of another hold and a future row are refused and move nothing
        for row in [Row::ToolInHolder, Row::Release, Row::Measure] {
            confirm(c, row);
            error_code(c);
        }
        assert_eq!(stays(&pty.grbl, 200), at_out);
        // the owner presses: only now the old tool is put away and the new one taken
        confirm(c, Row::ToolOutOfHolder);
        guide(c, |v| v.tool == 2 && v.hold == Some(1) && v.offered);
        let at_in = stays(&pty.grbl, 300);
        assert_eq!(
            at_in[at_out.len()..],
            ["G53G0Z-5", "G53G0X-120Y-20", "G53G0Z-30", "M9", "G4P1.5"],
            "the tool is taken at the new pocket only after the old one is out"
        );
        let view = guide(c, |v| row_state(v, Row::AtPocketIn) == RowState::Done);
        assert_eq!(row_state(&view, Row::ToolInHolder), RowState::Waiting);
        // change 2's contact is 3 mm higher than the reference
        pty.grbl.lock().unwrap().set_probe_z(Some(-42.0));
        confirm(c, Row::ToolInHolder);
        let view = guide(c, |v| {
            v.tool == 2 && v.hold == Some(2) && row_state(v, Row::LengthStored) == RowState::Done
        });
        assert_eq!(row_state(&view, Row::ProbeTouched), RowState::Done);
        let sent = moving(&pty.grbl);
        assert_eq!(
            sent.iter()
                .filter(|l| l.starts_with("G43.1"))
                .collect::<Vec<_>>(),
            ["G43.1Z0", "G43.1Z3"],
            "the offset is stored exactly once per change, against the reference"
        );
        let probe = sent
            .iter()
            .rposition(|l| l.starts_with("G91G38.2"))
            .unwrap();
        assert_eq!(
            sent[at_in.len()..=probe],
            [
                "G53G0Z-5",
                "G53G0X-60Y-10",
                "G53G0X-30Y-40",
                "G91G38.2Z-55F50"
            ],
            "safe Z, the route, the sensor, the bounded probe"
        );
        // no spindle start before the last hold is released
        assert!(
            !sent[at_out.len() - 7..]
                .iter()
                .any(|l| l.starts_with("M3S") || l.starts_with("M4S")),
            "{sent:?}"
        );
        c.send(&Message::Resume { skip_addons: false }).unwrap();
        finish(c, JobResult::Completed);
        let all = moving(&pty.grbl);
        let m3 = all.iter().rposition(|l| l.starts_with("M3S")).unwrap();
        assert_eq!(all[m3 + 1], "G4P3", "the spin-up dwell follows");
        assert!(m3 > all.iter().rposition(|l| l == "G43.1Z3").unwrap());
        // every XY move of a change is at the safe Z, the drawbar only at a pick height
        let mut z = None;
        for l in &all {
            if let Some(v) = l.strip_prefix("G53G0Z") {
                z = Some(v.parse::<f64>().unwrap());
            } else if l.starts_with("G91G38.2") {
                z = None;
            } else if l.starts_with("G53G0X") {
                assert_eq!(z, Some(SAFE), "XY move below the safe Z: {l}");
            } else if l == "M8" || l == "M9" {
                assert_eq!(z, Some(-30.0), "drawbar word away from the pick height");
            }
        }
        // the offset does not outlive the job
        until(|| pty.grbl.lock().unwrap().coords().tool_length == 0.0);
    });
}

#[test]
fn s9_c18_a_bare_resume_at_a_tool_hold_is_the_owners_press_and_is_logged() {
    // OBSERVATION F2: the hold's only You row is its Resume row, so Resume alone releases it.
    connected_with_settings(true, &HOMES, |c, pty, state| {
        to_tool_out(c, &pty.grbl);
        let before = stays(&pty.grbl, 200);
        c.send(&Message::Resume { skip_addons: false }).unwrap();
        guide(c, |v| v.tool == 2 && v.hold == Some(1));
        assert!(moving(&pty.grbl).len() > before.len());
        let log = std::fs::read_to_string(state.join("admin.log")).unwrap_or_default();
        assert!(
            log.lines().any(|l| l.contains("change-confirm")
                && l.contains("tool_out_of_holder")
                && l.contains("Laptop")),
            "{log}"
        );
    });
}

#[test]
fn s9_c06_a_sensor_that_does_not_touch_names_the_sensor_nothing_resumes_and_retry_replays() {
    connected_with_settings(true, &HOMES, |c, pty, _| {
        to_tool_out(c, &pty.grbl);
        confirm(c, Row::ToolOutOfHolder);
        guide(c, |v| v.hold == Some(1) && v.offered);
        // no contact within the travel: G38.2 ends in ALARM:5
        pty.grbl.lock().unwrap().set_probe_z(None);
        confirm(c, Row::ToolInHolder);
        let view = guide(c, |v| v.failure.is_some());
        match view.failure.as_ref().unwrap() {
            Failure::SensorNotTriggered { at, .. } => assert_eq!(*at, m2([-30.0, -40.0])),
            other => panic!("{other:?}"),
        }
        until(|| moving(&pty.grbl).iter().any(|l| l == "G91G38.2Z-55F50"));
        std::thread::sleep(Duration::from_millis(300));
        let failed = moving(&pty.grbl);
        let probe = failed.iter().rposition(|l| l == "G91G38.2Z-55F50").unwrap();
        assert!(
            failed[probe + 1..]
                .iter()
                .all(|l| l == "G90" || l == "$X" || l.starts_with("G53")),
            "nothing after the failed probe but the safe restore: {failed:?}"
        );
        assert!(
            !failed.iter().any(|l| l.starts_with("M3S12000")
                && failed.iter().rposition(|x| x == l).unwrap() > probe),
            "the spindle never starts after a failed measure"
        );
        let state = status_of(c);
        assert!(
            !matches!(
                state,
                Message::Status {
                    state: State::Done { .. } | State::Running,
                    ..
                }
            ),
            "{state:?}"
        );
        // Resume, Release and Measure are refused and the bytes stay
        let before = moving(&pty.grbl);
        for message in [
            Message::Resume { skip_addons: false },
            Message::ConfirmChangeRow { row: Row::Release },
            Message::ConfirmChangeRow { row: Row::Measure },
        ] {
            c.send(&message).unwrap();
            error_code(c);
        }
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(moving(&pty.grbl), before);
        // the sensor works now: Retry sends $X, the safe Z and the same measuring lines only
        pty.grbl.lock().unwrap().set_probe_z(Some(-42.0));
        c.send(&Message::RetryChange).unwrap();
        until(|| {
            moving(&pty.grbl)
                .iter()
                .filter(|l| *l == "G91G38.2Z-55F50")
                .count()
                == 3
        });
        let all = moving(&pty.grbl);
        let tail = &all[before.len()..];
        assert_eq!(tail[0], "$X", "{tail:?}");
        assert_eq!(tail[1], "G53G0Z-5", "{tail:?}");
        assert!(
            !tail
                .iter()
                .any(|l| matches!(l.as_str(), "M8" | "M9" | "M5")),
            "a retry never touches the drawbar or the pockets: {tail:?}"
        );
        guide(c, |v| row_state(v, Row::LengthStored) == RowState::Done);
        c.send(&Message::Resume { skip_addons: false }).unwrap();
        finish(c, JobResult::Completed);
    });
}

#[test]
fn s9_c19_stop_in_the_middle_names_the_stop_and_no_further_byte_moves_the_machine() {
    connected_with_settings(true, &HOMES, |c, pty, _| {
        to_tool_out(c, &pty.grbl);
        let at = stays(&pty.grbl, 200);
        c.send(&Message::Stop).unwrap();
        finish(c, JobResult::Stopped);
        until(|| pty.grbl.lock().unwrap().coords().tool_length == 0.0);
        let stop = stopped_at(c).expect("Status.stopped_at names where it stopped");
        assert_eq!(stop.tool, 2);
        assert_eq!(stop.change, 1);
        assert!(
            matches!(stop.row, Some(Row::ToolOutOfHolder)),
            "{:?}: the pocket was reached, the owner had not pressed",
            stop.row
        );
        let mpos = stop.mpos.unwrap();
        assert!(
            (mpos[0] + 100.0).abs() < 0.1 && (mpos[1] + 20.0).abs() < 0.1,
            "{mpos:?}"
        );
        assert!(
            matches!(status_of(c), Message::Status { change: None, .. }),
            "the rows are gone"
        );
        let after_stop = moving(&pty.grbl);
        for message in [
            Message::Resume { skip_addons: false },
            Message::ConfirmChangeRow {
                row: Row::ToolOutOfHolder,
            },
            Message::ConfirmChangeRow {
                row: Row::ToolInHolder,
            },
            Message::RetryChange,
        ] {
            c.send(&message).unwrap();
            error_code(c);
        }
        std::thread::sleep(Duration::from_millis(300));
        let end = moving(&pty.grbl);
        assert_eq!(
            end[after_stop.len().min(at.len())..],
            after_stop[after_stop.len().min(at.len())..],
            "nothing moved after the stop"
        );
        assert!(
            !end.iter().any(|l| l.starts_with("G53G0X-120")),
            "the new pocket was never visited: {end:?}"
        );
    });
}

#[test]
fn s9_c19_a_reset_in_the_hold_ends_the_change_and_resumes_nothing() {
    connected_with_settings(true, &HOMES, |c, pty, _| {
        to_tool_out(c, &pty.grbl);
        let at = stays(&pty.grbl, 100);
        pty.grbl.lock().unwrap().reset();
        std::thread::sleep(Duration::from_millis(500));
        let after = moving(&pty.grbl);
        assert!(
            !after[at.len()..]
                .iter()
                .any(|l| l.starts_with("G53G0X") || l == "M9" || l.starts_with("G91G38")),
            "no further move after the reset: {:?}",
            &after[at.len()..]
        );
        for message in [
            Message::Resume { skip_addons: false },
            Message::ConfirmChangeRow {
                row: Row::ToolOutOfHolder,
            },
        ] {
            c.send(&message).unwrap();
            error_code(c);
        }
        std::thread::sleep(Duration::from_millis(300));
        assert!(
            !moving(&pty.grbl)[at.len()..]
                .iter()
                .any(|l| l.starts_with("G53G0X") || l == "M9"),
            "a press after the reset moved the machine"
        );
        let state = status_of(c);
        assert!(
            matches!(
                state,
                Message::Status {
                    state: State::Done { .. } | State::Idle | State::Alarm | State::NoController,
                    ..
                }
            ),
            "{state:?}"
        );
    });
}

/// What a job with `T2 M6` after `lead` (lines that move) shows on a machine with `settings`:
/// every status text until the job ended or alarmed and a second after.
fn m6_run(settings: &[(u16, &str)], lead: &str, tail: &str) -> (String, Vec<String>, bool) {
    connected_with_settings(true, settings, |c, pty, _| {
        if !settings.is_empty() {
            home(c);
        }
        let job = format!("G21\nG90\nM3 S12000\n{lead}T2 M6\n{tail}");
        start(c, &job, None);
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
        let late = Instant::now() + Duration::from_secs(1);
        while let Ok(m) = c.recv_message(late) {
            if matches!(m, Message::Status { .. }) {
                words.push_str(&format!("{m:?}\n"));
            }
        }
        let sent = moving(&pty.grbl);
        let off = format!("{:?}", pty.grbl.lock().unwrap().spindle().0) == "Off";
        (words, sent, off)
    })
}

/// The checks of S9-C8 on one run of [`m6_run`].
fn check_m6(name: &str, words: &str, sent: &[String], off: bool) {
    assert!(
        words.contains("error 20") || words.contains("Unsupported"),
        "{name}: the controller's words are shown: {words}"
    );
    assert!(!words.contains("Completed"), "{name}: {words}");
    let m6 = sent.iter().position(|l| l.contains("M6")).unwrap();
    assert!(
        !sent[m6 + 1..]
            .iter()
            .any(|l| l.starts_with("G1") || l.starts_with("M3S")),
        "{name}: nothing after the refused M6 cuts or restarts the spindle: {sent:?}"
    );
    assert!(off, "{name}: the spindle is commanded off");
}

#[test]
fn s9_c08_a_grblhal_t_m6_job_fails_with_words_the_spindle_is_off_and_nothing_resumes() {
    // the job ends at the refused line; nothing is queued behind it, with and without homing
    for (name, settings) in [("no homing", &[][..]), ("homing", &HOMES[..])] {
        let (words, sent, off) = m6_run(settings, "", "M5\nM30\n");
        check_m6(name, &words, &sent, off);
    }
}

#[test]
fn s9_c08_finding_motion_behind_a_refused_m6_must_not_start_and_the_words_must_be_shown() {
    for (name, settings) in [("no homing", &[][..]), ("homing", &HOMES[..])] {
        let (words, sent, off) = m6_run(settings, "", "M3 S12000\nG1 X5 Y5 F300\nM5\nM30\n");
        check_m6(name, &words, &sent, off);
    }
}

#[test]
fn s9_c05_an_unhomed_changer_job_sends_zero_bytes() {
    connected_with_settings(true, &HOMES, |c, pty, _| {
        let before = pty.grbl.lock().unwrap().lines.len();
        start(c, &text(), Some(&plan()));
        assert_eq!(error_code(c), ErrorCode::HomeRequired);
        assert_eq!(pty.grbl.lock().unwrap().lines.len(), before);
    });
}
