//! Acceptance tests of spec `3q0n` slice 7, the tool-change guide on the virtual GRBL behind a
//! pseudo-terminal through the real connector (S7-C5, C6, C9, C10, C12 to C14, C16, C17, C20,
//! C23, ADR 5r7c and bnmk). Written from the specification and the ADRs before the
//! implementation's tests were read; the bytes the machine got are the recording.
#![cfg(target_os = "linux")]
#![allow(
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
    ChangePlan, GuideView, MeasureKind, MeasurePlan, PlannedChange, PlannedHold, Row, RowState,
};
use curvyo_connector_core::virtual_grbl::VirtualGrbl;
use curvyo_connector_core::{ErrorCode, JobResult, Message, Millimetres, State};
use curvyo_connector_io::client::Connection;

const B: &str = include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_grbl_toolchange_b.nc");
const C: &str = include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_grbl_toolchange_c.nc");
const A: &str = include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_grbl_toolchange_a.nc");

/// The golden with its long cuts cut short: the head of the file up to the first plunge, the
/// last cut line before the change, the change itself and a stub after it. The lines of the
/// change are the golden's, so the plan's numbers come from the trimmed text.
fn trim(text: &str) -> String {
    let l: Vec<&str> = text.lines().collect();
    let plunge = l.iter().position(|x| x.starts_with("G1 Z")).unwrap();
    let m5 = l.iter().position(|x| *x == "M5").unwrap();
    let last_m0 = l.iter().rposition(|x| *x == "M0").unwrap();
    let mut out: Vec<&str> = l[..=plunge].to_vec();
    out.extend_from_slice(&["G0 Z5"]);
    out.extend_from_slice(&l[m5..=last_m0 + 4]);
    out.extend_from_slice(&["G0 Z5", "M5", "G0 Z5", "M30"]);
    out.join("\n") + "\n"
}

fn text_a() -> String {
    trim(A)
}

fn text_b() -> String {
    trim(B)
}

fn text_c() -> String {
    trim(C)
}

const HOMES: [(u16, &str); 1] = [(22, "1")];
const SAFE: f64 = -5.0;
const AT: [Millimetres; 2] = [Millimetres(-10.0), Millimetres(-10.0)];

fn m0_lines(text: &str) -> Vec<u32> {
    text.lines()
        .enumerate()
        .filter(|(_, l)| *l == "M0")
        .map(|(i, _)| u32::try_from(i + 1).unwrap())
        .collect()
}

fn hold0(extra: &[Row], last: Row) -> Vec<Row> {
    let mut rows = vec![
        Row::Stopped,
        Row::ZSafe,
        Row::AtChangePosition,
        Row::SpindleOff,
        Row::MotorsHeld,
        Row::ToolIn,
    ];
    rows.extend_from_slice(extra);
    rows.push(last);
    rows
}

const YOU_B: [Row; 5] = [
    Row::SpindleOff,
    Row::MotorsHeld,
    Row::ToolIn,
    Row::ClipOn,
    Row::PlateInPlace,
];
const YOU_C: [Row; 3] = [Row::SpindleOff, Row::MotorsHeld, Row::ToolIn];

fn plan_b() -> ChangePlan {
    let m0 = m0_lines(&text_b());
    ChangePlan {
        safe_z: Millimetres(SAFE),
        changes: vec![PlannedChange {
            tool: 2,
            reference: false,
            change_at: Some(AT),
            holds: vec![
                PlannedHold {
                    line: m0[0],
                    rows: hold0(&[Row::ClipOn, Row::PlateInPlace], Row::Measure),
                },
                PlannedHold {
                    line: m0[1],
                    rows: vec![Row::ProbeTouched, Row::ZSet, Row::ClipOff, Row::Release],
                },
            ],
            measure: Some(MeasurePlan {
                first: m0[0] + 1,
                last: m0[1] - 2,
                kind: MeasureKind::Plate {
                    thickness_mm: Millimetres(10.0),
                },
            }),
        }],
    }
}

fn plan_c() -> ChangePlan {
    let m0 = m0_lines(&text_c());
    let g49 = u32::try_from(text_c().lines().position(|l| l == "G49").unwrap() + 1).unwrap();
    let rest = vec![Row::ProbeTouched, Row::LengthStored, Row::Release];
    let m = |first, last| MeasurePlan {
        first,
        last,
        kind: MeasureKind::Sensor,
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
                    rows: rest.clone(),
                }],
                measure: Some(m(g49, m0[0] - 2)),
            },
            PlannedChange {
                tool: 2,
                reference: false,
                change_at: Some(AT),
                holds: vec![
                    PlannedHold {
                        line: m0[1],
                        rows: hold0(&[], Row::Measure),
                    },
                    PlannedHold {
                        line: m0[2],
                        rows: rest,
                    },
                ],
                measure: Some(m(m0[1] + 1, m0[2] - 2)),
            },
        ],
    }
}

/// The lines the machine got without spaces.
fn lines(grbl: &Arc<Mutex<VirtualGrbl>>) -> Vec<String> {
    grbl.lock()
        .unwrap()
        .lines
        .iter()
        .map(|l| l.replace(' ', ""))
        .collect()
}

/// The lines that can move the head or change its offsets.
fn moving(grbl: &Arc<Mutex<VirtualGrbl>>) -> Vec<String> {
    lines(grbl)
        .into_iter()
        .filter(|l| {
            l.starts_with('G')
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
        let status = wait_for(c, |_| true);
        if let Message::Status {
            change: Some(view), ..
        } = status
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

fn status_state(c: &mut Connection) -> State {
    c.send(&Message::GetStatus).unwrap();
    match wait_for(c, |_| true) {
        Message::Status { state, .. } => state,
        other => panic!("{other:?}"),
    }
}

fn home(c: &mut Connection) {
    c.send(&Message::Home).unwrap();
    let deadline = Instant::now() + WAIT;
    loop {
        c.send(&Message::GetStatus).unwrap();
        let status = wait_for(c, |_| true);
        if matches!(
            status,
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

fn start(c: &mut Connection, text: &str, plan: &ChangePlan) {
    let job = c
        .send_job("change.nc", text, Instant::now() + WAIT)
        .unwrap();
    wait_state(c, State::Ready);
    c.send(&Message::SubmitChangePlan {
        job_id: job.job_id,
        plan: plan.clone(),
    })
    .unwrap();
    c.send(&Message::Start { job_id: job.job_id }).unwrap();
}

fn confirm(c: &mut Connection, rows: &[Row]) {
    for row in rows {
        c.send(&Message::ConfirmChangeRow { row: *row }).unwrap();
    }
}

fn until(mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + WAIT;
    while !done() {
        assert!(Instant::now() < deadline, "condition never held");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The recording stays as it is for `for_ms` of real time.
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

fn index_of(sent: &[String], line: &str) -> usize {
    sent.iter()
        .position(|l| l == line)
        .unwrap_or_else(|| panic!("{line} not in {sent:?}"))
}

fn finish_done(c: &mut Connection, result: JobResult) {
    let deadline = Instant::now() + WAIT;
    loop {
        let m = c.recv_message(deadline).unwrap();
        if let Message::Status { state, .. } = m
            && matches!(state, State::Done { .. })
        {
            assert_eq!(state, State::Done { result });
            return;
        }
    }
}

fn admin_log(state: &std::path::Path) -> String {
    std::fs::read_to_string(state.join("admin.log")).unwrap_or_default()
}

// ---------------------------------------------------------------------------------------------

#[test]
fn s7_c23_an_unhomed_planned_job_sends_zero_bytes() {
    connected_with_settings(true, &HOMES, |c, pty, _| {
        let before = lines(&pty.grbl).len();
        start(c, &text_b(), &plan_b());
        assert_eq!(error_code(c), ErrorCode::HomeRequired);
        assert_eq!(
            lines(&pty.grbl).len(),
            before,
            "no byte after a refused Start"
        );
        assert!(moving(&pty.grbl).iter().all(|l| !l.starts_with("G21")));
    });
}

#[test]
fn s7_c13_c14_c16_scenario_b_nothing_moves_while_a_you_row_waits_then_the_measure_and_release_run()
{
    connected_with_settings(true, &HOMES, |c, pty, _| {
        pty.grbl.lock().unwrap().set_probe_z(Some(-30.0));
        home(c);
        start(c, &text_b(), &plan_b());
        wait_state(c, State::Paused);
        let view = guide(c, |v| v.offered);
        assert_eq!(row_state(&view, Row::Stopped), RowState::Done);
        // order of bytes: the lines up to M5 and the dwell, the retract, the change position
        let sent = moving(&pty.grbl);
        let m5 = sent.iter().position(|l| l == "M5").unwrap();
        assert_eq!(
            sent[m5..],
            ["M5", "G4P3", "G53G0Z-5", "G53G0X-10Y-10"],
            "stopped at the hold with nothing after the change position"
        );
        // Resume first, a future row, a row at a time: nothing goes out
        c.send(&Message::Resume { skip_addons: false }).unwrap();
        assert_eq!(error_code(c), ErrorCode::ChangeNotConfirmed);
        c.send(&Message::ConfirmChangeRow { row: Row::Release })
            .unwrap();
        error_code(c);
        c.send(&Message::ConfirmChangeRow { row: Row::Stopped })
            .unwrap();
        error_code(c);
        for row in &YOU_B[..4] {
            confirm(c, &[*row]);
            c.send(&Message::Resume { skip_addons: false }).unwrap();
            assert_eq!(error_code(c), ErrorCode::ChangeNotConfirmed);
            c.send(&Message::ConfirmChangeRow { row: Row::Measure })
                .unwrap();
            assert_eq!(error_code(c), ErrorCode::ChangeNotConfirmed);
        }
        assert_eq!(stays(&pty.grbl, 300), sent);
        assert_eq!(status_state(c), State::Paused);
        // the last You row, then the Resume is the Measure
        confirm(c, &YOU_B[4..]);
        guide(c, |v| v.ready);
        c.send(&Message::Resume { skip_addons: false }).unwrap();
        until(|| {
            moving(&pty.grbl).iter().any(|l| l == "G53G0Z-5")
                && moving(&pty.grbl).len() > sent.len() + 4
        });
        let all = moving(&pty.grbl);
        let measuring = &all[sent.len()..sent.len() + 5];
        assert_eq!(
            measuring,
            [
                "G53G0X-100Y-50",
                "G91G38.2Z-45F50",
                "G90",
                "G10L20P0Z10",
                "G53G0Z-5"
            ],
            "only the measuring lines, incremental and bounded"
        );
        // the measure hold: contact and the work Z come from the controller's reports
        let view = guide(c, |v| {
            v.hold == Some(1) && row_state(v, Row::ProbeTouched) == RowState::Done
        });
        assert!(view.failure.is_none());
        let view = guide(c, |v| row_state(v, Row::ZSet) == RowState::Done);
        assert_eq!(row_state(&view, Row::ClipOff), RowState::Waiting);
        assert_eq!(status_state(c), State::Paused);
        let at_hold2 = stays(&pty.grbl, 200);
        // Release is refused until the clip is off
        c.send(&Message::Resume { skip_addons: false }).unwrap();
        assert_eq!(error_code(c), ErrorCode::ChangeNotConfirmed);
        assert_eq!(stays(&pty.grbl, 100), at_hold2);
        confirm(c, &[Row::ClipOff]);
        c.send(&Message::Resume { skip_addons: false }).unwrap();
        finish_done(c, JobResult::Completed);
        let all = moving(&pty.grbl);
        let m3 = all.iter().rposition(|l| l.starts_with("M3S")).unwrap();
        assert_eq!(all[m3 + 1], "G4P3", "the spin-up dwell follows the restart");
        assert!(m3 > index_of(&all, "G10L20P0Z10"));
        // the work Z zero equals the plate thickness above the contact (S7-C5)
        let g = pty.grbl.lock().unwrap();
        assert!(
            (g.coords().systems[0][2] - (-30.0 - 10.0)).abs() < 1e-6,
            "{:?}",
            g.coords()
        );
        drop(g);
    });
}

#[test]
fn s7_c09_a_probe_that_never_touches_stops_the_job_and_retry_replays_only_the_measuring_lines() {
    connected_with_settings(true, &HOMES, |c, pty, _| {
        // no plate: G38.2 ends in ALARM:5
        pty.grbl.lock().unwrap().set_probe_z(None);
        home(c);
        start(c, &text_b(), &plan_b());
        wait_state(c, State::Paused);
        guide(c, |v| v.offered);
        confirm(c, &YOU_B);
        guide(c, |v| v.ready);
        c.send(&Message::Resume { skip_addons: false }).unwrap();
        let view = guide(c, |v| v.failure.is_some());
        assert_eq!(row_state(&view, Row::ToolIn), RowState::Confirmed);
        let at_failure = {
            until(|| moving(&pty.grbl).iter().any(|l| l == "G91G38.2Z-45F50"));
            std::thread::sleep(Duration::from_millis(300));
            moving(&pty.grbl)
        };
        // nothing after the probe line went out and the job did not finish by itself
        let probe = index_of(&at_failure, "G91G38.2Z-45F50");
        assert!(
            at_failure[probe + 1..]
                .iter()
                .all(|l| l == "G90" || l == "$X" || l.starts_with("G10") || l.starts_with("G53")),
            "{at_failure:?}"
        );
        assert!(!at_failure.iter().any(|l| l.starts_with("M3S12000")
            && at_failure.iter().position(|x| x == l).unwrap() > probe));
        assert!(
            !matches!(status_state(c), State::Done { .. } | State::Running),
            "{:?}",
            status_state(c)
        );
        // Resume, Release and Measure are refused; the bytes stay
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
        // a plate appears: Retry sends $X, the safe Z and the same measuring lines only
        pty.grbl.lock().unwrap().set_probe_z(Some(-30.0));
        c.send(&Message::RetryChange).unwrap();
        until(|| {
            let m = moving(&pty.grbl);
            m.len() > before.len() + 4 && m.iter().filter(|l| *l == "G91G38.2Z-45F50").count() == 2
        });
        let all = moving(&pty.grbl);
        let tail = &all[before.len()..before.len() + 6.min(all.len() - before.len())];
        assert_eq!(tail[0], "$X", "{tail:?}");
        assert_eq!(tail[1], "G53G0Z-5", "{tail:?}");
        assert_eq!(
            &tail[2..6],
            ["G53G0X-100Y-50", "G91G38.2Z-45F50", "G90", "G10L20P0Z10"],
            "the same bytes"
        );
        assert_eq!(
            all.iter().filter(|l| *l == "M3S12000").count(),
            1,
            "the spindle did not restart: only the job's own first start"
        );
        let view = guide(c, |v| {
            v.hold == Some(1)
                && row_state(v, Row::ProbeTouched) == RowState::Done
                && row_state(v, Row::ZSet) == RowState::Done
        });
        assert!(view.failure.is_none());
        confirm(c, &[Row::ClipOff]);
        c.send(&Message::Resume { skip_addons: false }).unwrap();
        finish_done(c, JobResult::Completed);
    });
}

#[test]
fn s7_c09_a_probe_already_closed_alarm_4_never_resumes_and_stop_ends_the_job() {
    connected_with_settings(true, &HOMES, |c, pty, _| {
        // the plate is above the safe Z: the probe is closed before the move (ALARM:4)
        pty.grbl.lock().unwrap().set_probe_z(Some(-2.0));
        home(c);
        start(c, &text_b(), &plan_b());
        wait_state(c, State::Paused);
        guide(c, |v| v.offered);
        confirm(c, &YOU_B);
        guide(c, |v| v.ready);
        c.send(&Message::Resume { skip_addons: false }).unwrap();
        guide(c, |v| v.failure.is_some());
        std::thread::sleep(Duration::from_millis(300));
        let before = moving(&pty.grbl);
        assert!(
            !before.iter().any(|l| l == "G10L20P0Z10"),
            "the work Z must not be set: {before:?}"
        );
        assert!(!matches!(
            status_state(c),
            State::Done { .. } | State::Running
        ));
        c.send(&Message::Resume { skip_addons: false }).unwrap();
        assert_eq!(error_code(c), ErrorCode::ChangeNotConfirmed);
        c.send(&Message::Stop).unwrap();
        finish_done(c, JobResult::Stopped);
        // after Stop nothing of the job goes out, and a Retry or Resume is refused
        let after_stop = moving(&pty.grbl);
        for message in [Message::RetryChange, Message::Resume { skip_addons: false }] {
            c.send(&message).unwrap();
            error_code(c);
        }
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(moving(&pty.grbl), after_stop);
        assert!(!after_stop.iter().any(|l| l.starts_with("M3S12000")
            && after_stop.iter().position(|x| x == l)
                != after_stop.iter().position(|x| x == "M3S12000")));
        let tlo = pty.grbl.lock().unwrap().coords().tool_length;
        assert_eq!(tlo, 0.0);
    });
}

#[test]
fn s7_c06_c14_scenario_c_applies_the_measured_length_once_per_change_and_clears_it_at_the_end() {
    connected_with_settings(true, &HOMES, |c, pty, _| {
        // reference tool touches at -30
        pty.grbl.lock().unwrap().set_probe_z(Some(-30.0));
        home(c);
        start(c, &text_c(), &plan_c());
        // the reference run: probe, G43.1 Z0, a hold whose only You press is Release
        wait_state(c, State::Paused);
        let view = guide(c, |v| {
            v.reference && v.hold == Some(0) && row_state(v, Row::LengthStored) == RowState::Done
        });
        assert_eq!(row_state(&view, Row::ProbeTouched), RowState::Done);
        let sent = moving(&pty.grbl);
        assert_eq!(
            sent.iter().filter(|l| l.starts_with("G43.1")).count(),
            1,
            "{sent:?}"
        );
        assert!(sent.contains(&"G43.1Z0".to_owned()), "{sent:?}");
        assert!(
            index_of(&sent, "G49") < index_of(&sent, "G43.1Z0"),
            "the preamble clears the stale offset first"
        );
        assert!(
            !sent.iter().any(|l| l.starts_with("M3S")),
            "spindle never on in the reference run"
        );
        c.send(&Message::Resume { skip_addons: false }).unwrap();
        // change 2: a longer tool touches 3 mm higher
        wait_for(
            c,
            |s| matches!(s, Message::Status { change: Some(v), .. } if v.tool == 2),
        );
        guide(c, |v| v.tool == 2 && v.offered);
        pty.grbl.lock().unwrap().set_probe_z(Some(-27.0));
        confirm(c, &YOU_C);
        guide(c, |v| v.ready);
        c.send(&Message::Resume { skip_addons: false }).unwrap();
        let view = guide(c, |v| {
            v.tool == 2 && v.hold == Some(1) && row_state(v, Row::LengthStored) == RowState::Done
        });
        assert_eq!(row_state(&view, Row::ProbeTouched), RowState::Done);
        let sent = moving(&pty.grbl);
        assert_eq!(
            sent.iter()
                .filter(|l| l.starts_with("G43.1"))
                .collect::<Vec<_>>(),
            ["G43.1Z0", "G43.1Z3"],
            "exactly once per change, relative to the reference"
        );
        let tlo = pty.grbl.lock().unwrap().coords().tool_length;
        assert_eq!(tlo, 3.0);
        // the first, still-open measure hold cannot be passed before the read-back: it was
        // read, so Release is the Resume now
        c.send(&Message::Resume { skip_addons: false }).unwrap();
        finish_done(c, JobResult::Completed);
        let sent = moving(&pty.grbl);
        assert_eq!(sent.iter().filter(|l| l.starts_with("G43.1")).count(), 2);
        // the offset must not outlive the job (ADR 5r7c: "a stale length cannot outlive a job")
        let tlo = pty.grbl.lock().unwrap().coords().tool_length;
        assert_eq!(
            tlo, 0.0,
            "G43.1 is still active after the job ended: the next job starts with a stale length"
        );
    });
}

#[test]
fn s7_c17_stop_in_a_sensor_hold_clears_the_offset_and_a_new_start_begins_at_the_first_row() {
    connected_with_settings(true, &HOMES, |c, pty, _| {
        pty.grbl.lock().unwrap().set_probe_z(Some(-30.0));
        home(c);
        start(c, &text_c(), &plan_c());
        wait_state(c, State::Paused);
        guide(c, |v| {
            v.reference && row_state(v, Row::LengthStored) == RowState::Done
        });
        c.send(&Message::Stop).unwrap();
        finish_done(c, JobResult::Stopped);
        until(|| pty.grbl.lock().unwrap().coords().tool_length == 0.0);
        c.send(&Message::GetStatus).unwrap();
        let Message::Status { change, .. } = wait_for(c, |_| true) else {
            unreachable!()
        };
        assert!(change.is_none(), "the guide is gone after Stop");
        let before = moving(&pty.grbl);
        for message in [
            Message::Resume { skip_addons: false },
            Message::ConfirmChangeRow { row: Row::Release },
        ] {
            c.send(&message).unwrap();
            error_code(c);
        }
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(moving(&pty.grbl), before);
    });
}

#[test]
fn s7_c13_scenario_a_a_jog_in_the_hold_keeps_the_rows_and_the_resume_goes_to_the_machine_safe_z() {
    use curvyo_connector_core::{JogAxis, JogDirection, JogStep};
    connected_with_settings(true, &HOMES, |c, pty, _| {
        home(c);
        start(c, &text_a(), &{
            let m0 = m0_lines(&text_a());
            ChangePlan {
                safe_z: Millimetres(SAFE),
                changes: vec![PlannedChange {
                    tool: 2,
                    reference: false,
                    change_at: Some(AT),
                    holds: vec![PlannedHold {
                        line: m0[0],
                        rows: hold0(&[Row::ZIsSet], Row::Release),
                    }],
                    measure: None,
                }],
            }
        });
        wait_state(c, State::Paused);
        guide(c, |v| v.offered);
        confirm(c, &[Row::SpindleOff, Row::MotorsHeld, Row::ToolIn]);
        // the operator jogs Z down to zero the new tool
        c.send(&Message::Jog {
            axis: JogAxis::Z,
            direction: JogDirection::Minus,
            step: JogStep::One,
            hold: false,
        })
        .unwrap();
        let view = guide(c, |v| row_state(v, Row::AtChangePosition) != RowState::Done);
        assert_eq!(row_state(&view, Row::ToolIn), RowState::Confirmed);
        until(|| pty.grbl.lock().unwrap().position()[2] < -5.5);
        wait_state(c, State::Paused);
        confirm(c, &[Row::ZIsSet]);
        guide(c, |v| v.ready);
        let before = moving(&pty.grbl).len();
        c.send(&Message::Resume { skip_addons: false }).unwrap();
        finish_done(c, JobResult::Completed);
        let all = moving(&pty.grbl);
        let after = &all[before..];
        let z = after
            .iter()
            .position(|l| l == "G53G0Z-5")
            .unwrap_or(usize::MAX);
        let m3 = after.iter().position(|l| l.starts_with("M3S")).unwrap();
        let first_xy = after.iter().position(|l| l.starts_with("G0X")).unwrap();
        assert!(
            z < m3 && z < first_xy,
            "after a jog the resume goes to G53 G0 Z-5 before the spindle starts and before any XY: {after:?}"
        );
    });
}

#[test]
fn s7_c20_every_confirmation_and_the_release_are_written_to_admin_log_with_the_client() {
    connected_with_settings(true, &HOMES, |c, _pty, state| {
        home(c);
        let m0 = m0_lines(&text_a());
        start(
            c,
            &text_a(),
            &ChangePlan {
                safe_z: Millimetres(SAFE),
                changes: vec![PlannedChange {
                    tool: 2,
                    reference: false,
                    change_at: Some(AT),
                    holds: vec![PlannedHold {
                        line: m0[0],
                        rows: hold0(&[Row::ZIsSet], Row::Release),
                    }],
                    measure: None,
                }],
            },
        );
        wait_state(c, State::Paused);
        guide(c, |v| v.offered);
        let rows = [Row::SpindleOff, Row::MotorsHeld, Row::ToolIn, Row::ZIsSet];
        confirm(c, &rows);
        guide(c, |v| v.ready);
        c.send(&Message::Resume { skip_addons: false }).unwrap();
        finish_done(c, JobResult::Completed);
        let log = admin_log(state);
        for key in [
            "spindle_off",
            "motors_held",
            "tool_in",
            "z_is_set",
            "release",
        ] {
            assert!(
                log.lines().any(|l| l.contains("change-confirm")
                    && l.contains(key)
                    && l.contains("Laptop")),
                "{key} with the client in admin.log:\n{log}"
            );
        }
    });
}
