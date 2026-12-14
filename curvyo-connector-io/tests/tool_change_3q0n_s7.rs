//! `specs/3q0n` slice 7 end to end (S7-C5, C6, C9, C10, C12 to C14, C17, C23, ADR 5r7c, bnmk): the
//! scenario goldens of `curvyo-cnc-core` run against the virtual GRBL behind a pseudo-terminal
//! through the real connector. The bytes the machine got are the recording; time is the virtual
//! GRBL's own fast clock.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::too_many_lines)]

mod common;

use std::sync::{Arc, Mutex};
use std::time::Instant;

use common::virtual_pty::connected_with_settings;
use common::{WAIT, state_of, wait_for, wait_state};
use curvyo_connector_core::change_guide::{
    ChangePlan, GuideView, MeasureKind, MeasurePlan, PlannedChange, PlannedHold, Row, RowState,
};
use curvyo_connector_core::virtual_grbl::VirtualGrbl;
use curvyo_connector_core::{
    ErrorCode, JobResult, JogAxis, JogDirection, JogStep, Message, Millimetres, State,
};
use curvyo_connector_io::client::Connection;

const A: &str = include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_grbl_toolchange_a.nc");
const B: &str = include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_grbl_toolchange_b.nc");
const C: &str = include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_grbl_toolchange_c.nc");
const D: &str = include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_grbl_toolchange_d.nc");

const SAFE: f64 = -5.0;
const HOMES: [(u16, &str); 1] = [(22, "1")];

/// The 1-based lines of the `M0` lines of `text`.
fn m0_lines(text: &str) -> Vec<u32> {
    text.lines()
        .enumerate()
        .filter(|(_, l)| *l == "M0")
        .map(|(i, _)| u32::try_from(i + 1).unwrap())
        .collect()
}

fn rows(list: &[Row]) -> Vec<Row> {
    list.to_vec()
}

const CHANGE_AT: [Millimetres; 2] = [Millimetres(-10.0), Millimetres(-10.0)];

fn first_rows(extra: &[Row], last: Row) -> Vec<Row> {
    let mut v = rows(&[
        Row::Stopped,
        Row::ZSafe,
        Row::AtChangePosition,
        Row::SpindleOff,
        Row::MotorsHeld,
        Row::ToolIn,
    ]);
    v.extend_from_slice(extra);
    v.push(last);
    v
}

/// The plan of a golden: the holds are its `M0` lines, the rows are the scenario's.
fn plan_of(text: &str, scenario: char) -> ChangePlan {
    let m0 = m0_lines(text);
    let thickness = MeasureKind::Plate {
        thickness_mm: Millimetres(10.0),
    };
    let measure = |hold: u32, end: u32, kind| MeasurePlan {
        first: hold + 1,
        last: end - 2,
        kind,
    };
    let changes = match scenario {
        'a' => vec![PlannedChange {
            tool: 2,
            reference: false,
            change_at: Some(CHANGE_AT),
            holds: vec![PlannedHold {
                line: m0[0],
                rows: first_rows(&[Row::ZIsSet], Row::Release),
            }],
            measure: None,
        }],
        'b' | 'd' => vec![PlannedChange {
            tool: 2,
            reference: false,
            change_at: Some(CHANGE_AT),
            holds: vec![
                PlannedHold {
                    line: m0[0],
                    rows: first_rows(&[Row::ClipOn, Row::PlateInPlace], Row::Measure),
                },
                PlannedHold {
                    line: m0[1],
                    rows: rows(&[Row::ProbeTouched, Row::ZSet, Row::ClipOff, Row::Release]),
                },
            ],
            measure: Some(measure(
                m0[0],
                m0[1],
                if scenario == 'b' {
                    thickness
                } else {
                    MeasureKind::OnStock {
                        thickness_mm: Millimetres(10.0),
                    }
                },
            )),
        }],
        _ => {
            let g49 = u32::try_from(text.lines().position(|l| l == "G49").unwrap() + 1).unwrap();
            vec![
                PlannedChange {
                    tool: 1,
                    reference: true,
                    change_at: None,
                    holds: vec![PlannedHold {
                        line: m0[0],
                        rows: rows(&[Row::ProbeTouched, Row::LengthStored, Row::Release]),
                    }],
                    measure: Some(measure(g49 - 1, m0[0], MeasureKind::Sensor)),
                },
                PlannedChange {
                    tool: 2,
                    reference: false,
                    change_at: Some(CHANGE_AT),
                    holds: vec![
                        PlannedHold {
                            line: m0[1],
                            rows: first_rows(&[], Row::Measure),
                        },
                        PlannedHold {
                            line: m0[2],
                            rows: rows(&[Row::ProbeTouched, Row::LengthStored, Row::Release]),
                        },
                    ],
                    measure: Some(measure(m0[1], m0[2], MeasureKind::Sensor)),
                },
            ]
        }
    };
    ChangePlan {
        safe_z: Millimetres(SAFE),
        changes,
    }
}

/// The lines the machine got, their spaces dropped: the connector strips a job's lines and writes
/// its own with spaces, and a test names either the same way.
fn lines(grbl: &Arc<Mutex<VirtualGrbl>>) -> Vec<String> {
    grbl.lock()
        .unwrap()
        .lines
        .iter()
        .map(|l| l.replace(' ', ""))
        .collect()
}

/// Asks for the status until its guide satisfies `done`.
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
    }
}

fn row_state(view: &GuideView, row: Row) -> RowState {
    view.rows.iter().find(|r| r.row == row).unwrap().state
}

/// The first `Error` the connector sends.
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
    }
}

/// Sends `text` with its plan and starts it.
fn start(c: &mut Connection, text: &str, scenario: char, expect_error: Option<ErrorCode>) {
    let job = c
        .send_job("change.nc", text, Instant::now() + WAIT)
        .unwrap();
    wait_state(c, State::Ready);
    c.send(&Message::SubmitChangePlan {
        job_id: job.job_id,
        plan: plan_of(text, scenario),
    })
    .unwrap();
    c.send(&Message::Start { job_id: job.job_id }).unwrap();
    if let Some(code) = expect_error {
        assert_eq!(error_code(c), code);
    }
}

fn confirm(c: &mut Connection, rows: &[Row]) {
    for row in rows {
        c.send(&Message::ConfirmChangeRow { row: *row }).unwrap();
    }
}

fn finish(c: &mut Connection) {
    let deadline = Instant::now() + 6 * WAIT;
    loop {
        let message = c.recv_message(deadline).unwrap();
        if matches!(message, Message::Status { .. })
            && matches!(state_of(&message), State::Done { .. })
        {
            assert_eq!(
                state_of(&message),
                State::Done {
                    result: JobResult::Completed
                }
            );
            return;
        }
    }
}

fn index_of(sent: &[String], line: &str) -> usize {
    sent.iter()
        .position(|l| l == line)
        .unwrap_or_else(|| panic!("{line} not in {sent:?}"))
}

#[test]
fn s7_c23_a_job_with_a_plan_is_refused_start_while_the_machine_is_not_homed() {
    connected_with_settings(true, &HOMES, |c, pty, _| {
        let job = c.send_job("change.nc", A, Instant::now() + WAIT).unwrap();
        wait_state(c, State::Ready);
        c.send(&Message::SubmitChangePlan {
            job_id: job.job_id,
            plan: plan_of(A, 'a'),
        })
        .unwrap();
        c.send(&Message::Start { job_id: job.job_id }).unwrap();
        assert_eq!(error_code(c), ErrorCode::HomeRequired);
        assert!(
            lines(&pty.grbl).iter().all(|l| l != "G21G90G17G94"),
            "no byte was sent"
        );
    });
}

#[test]
fn s7_c13_c14_scenario_a_stops_retracts_holds_and_resumes_only_after_the_rows() {
    connected_with_settings(true, &HOMES, |c, pty, _| {
        home(c);
        start(c, A, 'a', None);
        wait_state(c, State::Paused);
        let view = guide(c, |v| v.offered);
        assert_eq!(row_state(&view, Row::Stopped), RowState::Done);
        let sent = lines(&pty.grbl);
        let m5 = sent.iter().rposition(|l| l == "M5").unwrap();
        assert_eq!(
            sent[m5..],
            ["M5", "G4P3", "G53G0Z-5", "G53G0X-10Y-10"],
            "the stream stopped at the hold: nothing after the move to the change position"
        );
        let view = guide(c, |v| row_state(v, Row::AtChangePosition) == RowState::Done);
        assert_eq!(
            row_state(&view, Row::ZSafe),
            RowState::Done,
            "from the position report"
        );
        c.send(&Message::Resume { skip_addons: false }).unwrap();
        assert_eq!(error_code(c), ErrorCode::ChangeNotConfirmed);
        let before = lines(&pty.grbl).len();
        confirm(
            c,
            &[Row::SpindleOff, Row::MotorsHeld, Row::ToolIn, Row::ZIsSet],
        );
        guide(c, |v| row_state(v, Row::ZIsSet) == RowState::Confirmed);
        assert_eq!(lines(&pty.grbl).len(), before, "no byte while a row waits");
        confirm(c, &[Row::Release]);
        finish(c);
        let sent = lines(&pty.grbl);
        let at = sent.iter().rposition(|l| l == "M3S12000").unwrap();
        assert!(
            sent[at..].starts_with(&["M3S12000".to_owned(), "G4P3".to_owned()]),
            "{sent:?}"
        );
        assert!(!sent.iter().any(|l| l == "M0"));
    });
}

#[test]
fn s7_c5_scenario_b_probes_the_plate_and_sets_the_work_z_from_the_contact() {
    connected_with_settings(true, &HOMES, |c, pty, _| {
        pty.grbl.lock().unwrap().set_probe_z(Some(-40.0));
        home(c);
        start(c, B, 'b', None);
        wait_state(c, State::Paused);
        guide(c, |v| v.offered);
        confirm(
            c,
            &[
                Row::SpindleOff,
                Row::MotorsHeld,
                Row::ToolIn,
                Row::ClipOn,
                Row::PlateInPlace,
            ],
        );
        let before = lines(&pty.grbl).len();
        confirm(c, &[Row::Measure]);
        let view = guide(c, |v| {
            v.hold == Some(1) && row_state(v, Row::ProbeTouched) == RowState::Done
        });
        assert!(lines(&pty.grbl).len() > before);
        assert_eq!(row_state(&view, Row::ProbeTouched), RowState::Done);
        let view = guide(c, |v| row_state(v, Row::ZSet) == RowState::Done);
        assert_eq!(
            row_state(&view, Row::ZSet),
            RowState::Done,
            "from the WCO report"
        );
        let sent = lines(&pty.grbl);
        let probe = index_of(&sent, "G91G38.2Z-45F50");
        assert_eq!(
            sent[probe - 1..probe + 4],
            [
                "G53G0X-100Y-50",
                "G91G38.2Z-45F50",
                "G90",
                "G10L20P0Z10",
                "G53G0Z-5"
            ]
        );
        let work_zero = pty.grbl.lock().unwrap().coords().systems[0][2];
        assert!(
            (work_zero - (-50.0)).abs() < 0.01,
            "the work zero is the plate thickness below the contact: {work_zero}"
        );
        confirm(c, &[Row::ClipOff, Row::Release]);
        finish(c);
    });
}

#[test]
fn s7_c9_a_probe_that_never_touches_keeps_the_job_held_and_retry_runs_the_same_bytes() {
    connected_with_settings(true, &HOMES, |c, pty, _| {
        pty.grbl.lock().unwrap().set_probe_z(None);
        home(c);
        start(c, B, 'b', None);
        wait_state(c, State::Paused);
        guide(c, |v| v.offered);
        confirm(
            c,
            &[
                Row::SpindleOff,
                Row::MotorsHeld,
                Row::ToolIn,
                Row::ClipOn,
                Row::PlateInPlace,
            ],
        );
        confirm(c, &[Row::Measure]);
        let view = guide(c, |v| v.failure.is_some());
        assert_eq!(row_state(&view, Row::ProbeTouched), RowState::Failed);
        assert_eq!(
            row_state(&view, Row::PlateInPlace),
            RowState::Confirmed,
            "rows stay confirmed"
        );
        let state = wait_state(c, State::Paused);
        assert_eq!(state_of(&state), State::Paused, "the job does not end");
        let sent = lines(&pty.grbl);
        let probe = index_of(&sent, "G91G38.2Z-45F50");
        // Nothing of the job after the probe line; only the connector's unlock and, once GRBL
        // stands Idle, its `G90` that ends the file's `G91` (S16-C4).
        assert!(
            sent[probe + 1..].iter().all(|l| l == "$X" || l == "G90"),
            "nothing after the probe line is sent: {sent:?}"
        );
        c.send(&Message::Resume { skip_addons: false }).unwrap();
        assert_eq!(
            error_code(c),
            ErrorCode::ChangeNotConfirmed,
            "never resumes"
        );
        // Jog works in the failure.
        c.send(&Message::Jog {
            axis: JogAxis::Z,
            direction: JogDirection::Plus,
            step: JogStep::One,
            hold: false,
        })
        .unwrap();
        wait_state(c, State::Jogging);
        wait_state(c, State::Paused);
        pty.grbl.lock().unwrap().set_probe_z(Some(-40.0));
        c.send(&Message::RetryChange).unwrap();
        guide(c, |v| {
            v.hold == Some(1) && row_state(v, Row::ProbeTouched) == RowState::Done
        });
        let sent = lines(&pty.grbl);
        let probes: Vec<usize> = sent
            .iter()
            .enumerate()
            .filter(|(_, l)| *l == "G91G38.2Z-45F50")
            .map(|(i, _)| i)
            .collect();
        assert_eq!(probes.len(), 2, "the same bytes again");
        assert!(sent[probes[0]..probes[1]].iter().any(|l| l == "G53G0Z-5"));
        guide(c, |v| row_state(v, Row::ZSet) == RowState::Done);
        confirm(c, &[Row::ClipOff, Row::Release]);
        finish(c);
    });
}

#[test]
fn s7_c9_a_failed_measuring_probe_leaves_grbl_in_g90_once_it_stands_unlocked() {
    connected_with_settings(true, &HOMES, |c, pty, _| {
        pty.grbl.lock().unwrap().set_probe_z(None);
        home(c);
        start(c, B, 'b', None);
        wait_state(c, State::Paused);
        guide(c, |v| v.offered);
        confirm(
            c,
            &[
                Row::SpindleOff,
                Row::MotorsHeld,
                Row::ToolIn,
                Row::ClipOn,
                Row::PlateInPlace,
            ],
        );
        confirm(c, &[Row::Measure]);
        guide(c, |v| v.failure.is_some());
        // No Stop and no Unlock of the maker: the job stays held and GRBL is not left relative.
        let deadline = Instant::now() + WAIT;
        while !pty.grbl.lock().unwrap().absolute() {
            assert!(Instant::now() < deadline, "GRBL stayed in G91");
            std::thread::yield_now();
        }
        let sent = lines(&pty.grbl);
        let probe = index_of(&sent, "G91G38.2Z-45F50");
        assert_eq!(sent[probe + 1..], ["$X", "G90"], "{sent:?}");
    });
}

#[test]
fn s7_c10_a_closed_probe_sends_no_probe_line_and_measure_is_offered_again_when_it_opens() {
    connected_with_settings(true, &HOMES, |c, pty, _| {
        pty.grbl.lock().unwrap().set_probe_z(Some(-3.0));
        home(c);
        start(c, B, 'b', None);
        wait_state(c, State::Paused);
        guide(c, |v| v.offered);
        confirm(
            c,
            &[
                Row::SpindleOff,
                Row::MotorsHeld,
                Row::ToolIn,
                Row::ClipOn,
                Row::PlateInPlace,
            ],
        );
        guide(c, |v| {
            row_state(v, Row::PlateInPlace) == RowState::Confirmed
        });
        confirm(c, &[Row::Measure]);
        let view = guide(c, |v| v.failure.is_some());
        assert_eq!(view.hold, Some(0), "nothing resumed");
        assert!(
            !lines(&pty.grbl).iter().any(|l| l.contains("G38.2")),
            "the probe line is not sent"
        );
        pty.grbl.lock().unwrap().set_probe_z(Some(-40.0));
        guide(c, |v| v.failure.is_none());
        confirm(c, &[Row::Measure]);
        guide(c, |v| row_state(v, Row::ProbeTouched) == RowState::Done);
        guide(c, |v| row_state(v, Row::ZSet) == RowState::Done);
        confirm(c, &[Row::ClipOff, Row::Release]);
        finish(c);
    });
}

#[test]
fn s7_c6_scenario_c_the_connector_inserts_the_offset_and_reads_it_back() {
    connected_with_settings(true, &HOMES, |c, pty, _| {
        pty.grbl.lock().unwrap().set_probe_z(Some(-40.0));
        home(c);
        start(c, C, 'c', None);
        // The reference run: probe at the sensor, `G43.1 Z0`, `$#`, then Release.
        wait_state(c, State::Paused);
        let view = guide(c, |v| row_state(v, Row::LengthStored) == RowState::Done);
        assert!(view.reference);
        let sent = lines(&pty.grbl);
        assert!(
            sent.iter().any(|l| l == "G43.1Z0") && sent.iter().any(|l| l == "$#"),
            "{sent:?}"
        );
        assert!(!C.contains("G43.1"), "never in the file");
        confirm(c, &[Row::Release]);
        // The tool to change is 2.5 mm longer: contact 2.5 mm higher.
        guide(c, |v| !v.reference && v.offered);
        pty.grbl.lock().unwrap().set_probe_z(Some(-37.5));
        confirm(
            c,
            &[Row::SpindleOff, Row::MotorsHeld, Row::ToolIn, Row::Measure],
        );
        let view = guide(c, |v| row_state(v, Row::LengthStored) == RowState::Done);
        assert_eq!(row_state(&view, Row::ProbeTouched), RowState::Done);
        assert!(lines(&pty.grbl).iter().any(|l| l == "G43.1Z2.5"));
        let tlo = pty.grbl.lock().unwrap().coords().tool_length;
        assert!(
            (tlo - 2.5).abs() < 0.01,
            "the controller holds the offset: {tlo}"
        );
        confirm(c, &[Row::Release]);
        finish(c);
    });
}

#[test]
fn s7_c7_scenario_d_touches_on_the_stock_and_sets_the_work_z() {
    connected_with_settings(true, &HOMES, |c, pty, _| {
        pty.grbl.lock().unwrap().set_probe_z(Some(-40.0));
        home(c);
        start(c, D, 'd', None);
        wait_state(c, State::Paused);
        guide(c, |v| v.offered);
        confirm(
            c,
            &[
                Row::SpindleOff,
                Row::MotorsHeld,
                Row::ToolIn,
                Row::ClipOn,
                Row::PlateInPlace,
            ],
        );
        guide(c, |v| {
            row_state(v, Row::PlateInPlace) == RowState::Confirmed
        });
        confirm(c, &[Row::Measure]);
        guide(c, |v| row_state(v, Row::ZSet) == RowState::Done);
        assert!(lines(&pty.grbl).iter().any(|l| l == "G0X100Y75"));
        confirm(c, &[Row::ClipOff, Row::Release]);
        finish(c);
    });
}

#[test]
fn s7_c17_stop_in_the_hold_clears_the_rows_and_nothing_resumes() {
    connected_with_settings(true, &HOMES, |c, pty, _| {
        home(c);
        start(c, A, 'a', None);
        wait_state(c, State::Paused);
        guide(c, |v| v.offered);
        confirm(c, &[Row::SpindleOff]);
        c.send(&Message::Stop).unwrap();
        let end = wait_for(c, |m| matches!(state_of(m), State::Done { .. }));
        assert!(matches!(end, Message::Status { change: None, .. }));
        let sent = lines(&pty.grbl);
        let m5 = sent.iter().rposition(|l| l == "M5").unwrap();
        assert!(
            !sent[m5..].iter().any(|l| l.starts_with("M3")),
            "nothing resumed: {sent:?}"
        );
    });
}

/// The golden with its long cuts cut short: the head up to the first plunge, the change itself
/// and a stub after it, so a test runs several jobs in a few seconds.
fn trim(text: &str) -> String {
    let l: Vec<&str> = text.lines().collect();
    let plunge = l.iter().position(|x| x.starts_with("G1 Z")).unwrap();
    let m5 = l.iter().position(|x| *x == "M5").unwrap();
    let last_m0 = l.iter().rposition(|x| *x == "M0").unwrap();
    let mut out: Vec<&str> = l[..=plunge].to_vec();
    out.push("G0 Z5");
    out.extend_from_slice(&l[m5..=last_m0 + 4]);
    out.extend_from_slice(&["G0 Z5", "M5", "M30"]);
    out.join("\n") + "\n"
}

/// Runs scenario C to its end: the reference touches at -40, tool 2 at -37.5.
fn run_c(c: &mut Connection, grbl: &Arc<Mutex<VirtualGrbl>>) {
    grbl.lock().unwrap().set_probe_z(Some(-40.0));
    start(c, &trim(C), 'c', None);
    wait_state(c, State::Paused);
    guide(c, |v| row_state(v, Row::LengthStored) == RowState::Done);
    confirm(c, &[Row::Release]);
    guide(c, |v| !v.reference && v.offered);
    grbl.lock().unwrap().set_probe_z(Some(-37.5));
    confirm(
        c,
        &[Row::SpindleOff, Row::MotorsHeld, Row::ToolIn, Row::Measure],
    );
    guide(c, |v| row_state(v, Row::LengthStored) == RowState::Done);
    assert!((grbl.lock().unwrap().coords().tool_length - 2.5).abs() < 0.01);
    confirm(c, &[Row::Release]);
    finish(c);
}

/// Runs scenario C and checks that its end cleared the offset with `G49` after the last
/// `G43.1`; the number of lines the machine got by then.
fn run_c_and_check(c: &mut Connection, grbl: &Arc<Mutex<VirtualGrbl>>) -> usize {
    run_c(c, grbl);
    assert_eq!(
        grbl.lock().unwrap().coords().tool_length,
        0.0,
        "the job's end cleared it"
    );
    let sent = lines(grbl);
    let last_set = sent.iter().rposition(|l| l.starts_with("G43.1")).unwrap();
    assert!(
        sent[last_set..].iter().any(|l| l == "G49"),
        "G49 after the last G43.1: {sent:?}"
    );
    sent.len()
}

#[test]
fn s7_c6_no_tool_length_outlives_a_scenario_c_job_into_a_plain_job() {
    connected_with_settings(true, &HOMES, |c, pty, _| {
        home(c);
        let before = run_c_and_check(c, &pty.grbl);
        let plain = "G21 G90\nG0 Z5\nG0 X1 Y1\n";
        let job = c
            .send_job("plain.nc", plain, Instant::now() + WAIT)
            .unwrap();
        wait_state(c, State::Ready);
        c.send(&Message::Start { job_id: job.job_id }).unwrap();
        finish(c);
        let sent = lines(&pty.grbl);
        assert!(!sent[before..].iter().any(|l| l.starts_with("G43")));
        assert_eq!(pty.grbl.lock().unwrap().coords().tool_length, 0.0);
    });
}

#[test]
fn s7_c6_no_tool_length_outlives_a_scenario_c_job_into_a_scenario_a_job() {
    connected_with_settings(true, &HOMES, |c, pty, _| {
        home(c);
        let before = run_c_and_check(c, &pty.grbl);
        start(c, &trim(A), 'a', None);
        wait_state(c, State::Paused);
        guide(c, |v| v.offered);
        assert_eq!(pty.grbl.lock().unwrap().coords().tool_length, 0.0);
        confirm(
            c,
            &[
                Row::SpindleOff,
                Row::MotorsHeld,
                Row::ToolIn,
                Row::ZIsSet,
                Row::Release,
            ],
        );
        finish(c);
        let sent = lines(&pty.grbl);
        assert!(!sent[before..].iter().any(|l| l.starts_with("G43")));
        assert_eq!(pty.grbl.lock().unwrap().coords().tool_length, 0.0);
    });
}
