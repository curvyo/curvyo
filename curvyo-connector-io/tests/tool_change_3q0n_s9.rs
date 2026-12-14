//! `specs/3q0n` slice 9 on the virtual GRBL (S9-C5, S9-C6, S9-C8, S9-C15, S9-C18, S9-C19, ADR
//! qyhc): the goldens of `curvyo-cnc-core` for the changer's written moves run through the real
//! connector against the virtual GRBL behind a pseudo-terminal. The recording is the bytes the
//! machine got; time is the virtual GRBL's own fast clock.
//!
//! What the virtual GRBL stands for here is only what GRBL 1.1 documents: `M7`, `M8` and `M9` are
//! accepted, `M6` answers `error:20`, and `G38.2` ends with `ALARM:5` when nothing is touched. It
//! knows no drawbar and no magazine, so no grblHAL changer behaviour is covered (needs simulator
//! issue #55).
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::too_many_lines)]

mod common;

use std::sync::{Arc, Mutex};
use std::time::Instant;

use common::virtual_pty::connected_with_settings;
use common::{WAIT, state_of, wait_for, wait_state};
use curvyo_connector_core::change_guide::{
    ChangePlan, Failure, GuideView, MeasureKind, MeasurePlan, PlannedChange, PlannedHold, Row,
    RowState,
};
use curvyo_connector_core::virtual_grbl::VirtualGrbl;
use curvyo_connector_core::{
    ErrorCode, JobResult, JogAxis, JogDirection, JogStep, Message, Millimetres, State,
};
use curvyo_connector_io::client::Connection;

const ROUTE_3: &str = include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_grbl_atc_route_3.nc");
const M6: &str = include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_grblhal_atc_m6.nc");

const SAFE: f64 = -5.0;
const HOMES: [(u16, &str); 1] = [(22, "1")];
const SENSOR: [f64; 2] = [-30.0, -40.0];

fn mm(p: [f64; 2]) -> [Millimetres; 2] {
    [Millimetres(p[0]), Millimetres(p[1])]
}

/// The golden with the bodies of its cuts left out, so a run is short: the reference run, every
/// change in full and the spin-up and first move after it.
fn trim(text: &str) -> String {
    let l: Vec<&str> = text.lines().collect();
    let first_m3 = l.iter().position(|x| x.starts_with("M3 S")).unwrap();
    let mut out: Vec<&str> = l[..=first_m3].to_vec();
    out.push("G0 Z5");
    for (i, line) in l.iter().enumerate() {
        if *line == "M5" && l[i + 1].starts_with("G4") && l[i + 2].starts_with("G53") {
            let m3 = i + l[i..].iter().position(|x| x.starts_with("M3 S")).unwrap();
            out.extend_from_slice(&l[i..=m3 + 3]);
            out.push("G0 Z5");
        }
    }
    out.extend_from_slice(&["G0 Z5", "M5", "M30"]);
    out.join("\n") + "\n"
}

fn m0_lines(text: &str) -> Vec<u32> {
    text.lines()
        .enumerate()
        .filter(|(_, l)| *l == "M0")
        .map(|(i, _)| u32::try_from(i + 1).unwrap())
        .collect()
}

fn hold(line: u32, rows: &[Row]) -> PlannedHold {
    PlannedHold {
        line,
        rows: rows.to_vec(),
    }
}

/// The plan of the trimmed three-tool golden: the reference run of T1, then T1 to T2 and T2 to T3.
fn plan_of(text: &str) -> ChangePlan {
    let m0 = m0_lines(text);
    assert_eq!(m0.len(), 7, "{text}");
    let g49 = u32::try_from(text.lines().position(|l| l == "G49").unwrap() + 1).unwrap();
    let pocket = |tool: u32| mm([-100.0 - 20.0 * f64::from(tool - 1), -20.0]);
    let mut changes = vec![PlannedChange {
        tool: 1,
        reference: true,
        change_at: None,
        holds: vec![hold(
            m0[0],
            &[Row::ProbeTouched, Row::LengthStored, Row::Release],
        )],
        measure: Some(MeasurePlan {
            first: g49,
            last: m0[0] - 2,
            kind: MeasureKind::Sensor,
        }),
    }];
    for k in 0..2_u32 {
        let at = usize::try_from(1 + 3 * k).unwrap();
        changes.push(PlannedChange {
            tool: k + 2,
            reference: false,
            change_at: None,
            holds: vec![
                hold(
                    m0[at],
                    &[Row::Stopped, Row::AtPocketOut, Row::ToolOutOfHolder],
                ),
                hold(m0[at + 1], &[Row::AtPocketIn, Row::ToolInHolder]),
                hold(
                    m0[at + 2],
                    &[Row::ProbeTouched, Row::LengthStored, Row::Release],
                ),
            ],
            measure: Some(MeasurePlan {
                first: m0[at + 1] + 1,
                last: m0[at + 2] - 2,
                kind: MeasureKind::ChangerSensor {
                    out: pocket(k + 1),
                    into: pocket(k + 2),
                    sensor: mm(SENSOR),
                },
            }),
        });
    }
    ChangePlan {
        safe_z: Millimetres(SAFE),
        changes,
    }
}

fn lines(grbl: &Arc<Mutex<VirtualGrbl>>) -> Vec<String> {
    grbl.lock()
        .unwrap()
        .lines
        .iter()
        .map(|l| l.replace(' ', ""))
        .collect()
}

fn guide(c: &mut Connection, done: impl Fn(&GuideView) -> bool) -> GuideView {
    let deadline = Instant::now() + WAIT;
    let mut last = None;
    loop {
        c.send(&Message::GetStatus).unwrap();
        let status = wait_for(c, |_| true);
        if let Message::Status {
            change: Some(view), ..
        } = status
        {
            if done(&view) {
                return view;
            }
            last = Some(view);
        }
        assert!(
            Instant::now() < deadline,
            "no such guide, the last was {last:?}"
        );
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

fn start(c: &mut Connection, text: &str) {
    let job = c.send_job("atc.nc", text, Instant::now() + WAIT).unwrap();
    wait_state(c, State::Ready);
    c.send(&Message::SubmitChangePlan {
        job_id: job.job_id,
        plan: plan_of(text),
    })
    .unwrap();
    c.send(&Message::Start { job_id: job.job_id }).unwrap();
}

fn confirm(c: &mut Connection, row: Row) {
    c.send(&Message::ConfirmChangeRow { row }).unwrap();
}

fn finish(c: &mut Connection) {
    let deadline = Instant::now() + 6 * WAIT;
    loop {
        let message = c.recv_message(deadline).unwrap();
        if matches!(message, Message::Status { .. })
            && matches!(state_of(&message), State::Done { .. })
        {
            if let Message::Status { stopped_at, .. } = &message {
                assert!(stopped_at.is_none(), "a job that finished left no stop");
            }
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

/// The reference run of T1: the sensor touches at -40, the offset is stored, the maker releases.
fn reference(c: &mut Connection, grbl: &Arc<Mutex<VirtualGrbl>>) {
    grbl.lock().unwrap().set_probe_z(Some(-40.0));
    start(c, &trim(ROUTE_3));
    wait_state(c, State::Paused);
    let view = guide(c, |v| row_state(v, Row::LengthStored) == RowState::Done);
    assert!(view.reference);
    confirm(c, Row::Release);
}

/// The two holds of a change up to the probe: the old tool out of its pocket and the new one in.
/// A pocket row is done only on the reported position (S9-C15).
fn pockets(c: &mut Connection, tool: u32) {
    guide(c, |v| v.tool == tool && v.hold == Some(0) && v.offered);
    let view = guide(c, |v| row_state(v, Row::AtPocketOut) == RowState::Done);
    assert_eq!(row_state(&view, Row::Stopped), RowState::Done);
    confirm(c, Row::ToolOutOfHolder);
    guide(c, |v| v.tool == tool && v.hold == Some(1) && v.offered);
    guide(c, |v| row_state(v, Row::AtPocketIn) == RowState::Done);
    confirm(c, Row::ToolInHolder);
}

#[test]
fn s9_c05_c15_a_job_with_three_tools_runs_end_to_end_on_the_written_moves() {
    connected_with_settings(true, &HOMES, |c, pty, _| {
        home(c);
        reference(c, &pty.grbl);
        // T1 back to pocket 1, T2 from pocket 2, the sensor touches 2.5 mm higher.
        pockets(c, 2);
        pty.grbl.lock().unwrap().set_probe_z(Some(-37.5));
        guide(c, |v| row_state(v, Row::LengthStored) == RowState::Done);
        let tlo = pty.grbl.lock().unwrap().coords().tool_length;
        assert!((tlo - 2.5).abs() < 0.01, "the controller holds {tlo}");
        confirm(c, Row::Release);
        // T2 back to pocket 2, T3 from pocket 3; this one is 2 mm shorter than the reference.
        pty.grbl.lock().unwrap().set_probe_z(Some(-42.0));
        pockets(c, 3);
        guide(c, |v| row_state(v, Row::LengthStored) == RowState::Done);
        confirm(c, Row::Release);
        finish(c);
        let sent = lines(&pty.grbl);
        for word in ["M8", "M9", "G43.1Z0", "G43.1Z2.5", "G43.1Z-2"] {
            assert!(sent.iter().any(|l| l == word), "{word} in {sent:?}");
        }
        assert_eq!(
            sent.iter().filter(|l| *l == "M8").count(),
            2,
            "one release per change"
        );
        // The drawbar closes before the sensor is touched, in every change.
        let at = |f: &dyn Fn(&String) -> bool| sent.iter().rposition(f).unwrap();
        let (open, close, probe) = (
            at(&|l| l == "M8"),
            at(&|l| l == "M9"),
            at(&|l| l.starts_with("G91G38.2")),
        );
        assert!(open < close && close < probe, "{sent:?}");
        assert_eq!(
            pty.grbl.lock().unwrap().coords().tool_length,
            0.0,
            "no tool length outlives the job"
        );
    });
}

#[test]
fn s9_c06_a_sensor_that_is_not_touched_stops_names_the_sensor_and_retry_goes_on() {
    connected_with_settings(true, &HOMES, |c, pty, _| {
        home(c);
        reference(c, &pty.grbl);
        pty.grbl.lock().unwrap().set_probe_z(None);
        pockets(c, 2);
        let view = guide(c, |v| v.failure.is_some());
        assert_eq!(
            view.failure,
            Some(Failure::SensorNotTriggered {
                text: view_text(&view),
                at: mm(SENSOR)
            })
        );
        assert_eq!(row_state(&view, Row::ProbeTouched), RowState::Failed);
        assert_eq!(
            row_state(&view, Row::ToolInHolder),
            RowState::Confirmed,
            "rows stay confirmed"
        );
        wait_state(c, State::Paused);
        c.send(&Message::Resume { skip_addons: false }).unwrap();
        assert_eq!(
            error_code(c),
            ErrorCode::ChangeNotConfirmed,
            "never resumes"
        );
        c.send(&Message::Jog {
            axis: JogAxis::Z,
            direction: JogDirection::Plus,
            step: JogStep::One,
            hold: false,
        })
        .unwrap();
        wait_state(c, State::Jogging);
        wait_state(c, State::Paused);
        pty.grbl.lock().unwrap().set_probe_z(Some(-37.5));
        c.send(&Message::RetryChange).unwrap();
        guide(c, |v| row_state(v, Row::LengthStored) == RowState::Done);
        confirm(c, Row::Release);
        pty.grbl.lock().unwrap().set_probe_z(Some(-42.0));
        pockets(c, 3);
        guide(c, |v| row_state(v, Row::LengthStored) == RowState::Done);
        confirm(c, Row::Release);
        finish(c);
    });
}

fn view_text(view: &GuideView) -> String {
    match &view.failure {
        Some(Failure::SensorNotTriggered { text, .. }) => text.clone(),
        other => panic!("not the sensor's failure: {other:?}"),
    }
}

#[test]
fn s9_c19_stop_in_the_tool_hold_clears_the_rows_and_nothing_resumes() {
    connected_with_settings(true, &HOMES, |c, pty, _| {
        home(c);
        reference(c, &pty.grbl);
        guide(c, |v| v.tool == 2 && v.hold == Some(0) && v.offered);
        c.send(&Message::Stop).unwrap();
        let deadline = Instant::now() + WAIT;
        loop {
            c.send(&Message::GetStatus).unwrap();
            let status = wait_for(c, |_| true);
            if matches!(state_of(&status), State::Done { .. } | State::Idle) {
                if let Message::Status {
                    change, stopped_at, ..
                } = status
                {
                    assert!(change.is_none(), "every row is cleared");
                    // The pane says where it stopped: the tool, the row it stood at, the head.
                    let stop = stopped_at.unwrap();
                    assert_eq!((stop.tool, stop.row), (2, Some(Row::ToolOutOfHolder)));
                    assert!(stop.mpos.is_some());
                }
                break;
            }
            assert!(Instant::now() < deadline, "not stopped");
        }
        c.send(&Message::Resume { skip_addons: false }).unwrap();
        let sent = lines(&pty.grbl);
        let before = sent.iter().rposition(|l| l == "G4P1.5").unwrap() + 1;
        assert!(
            sent[before..].iter().all(|l| l == "M5" || l == "M9"),
            "Stop sends the controller's own M5 and M9 (the drawbar clamps) and nothing else, \
             nothing resumes: {sent:?}"
        );
    });
}

#[test]
fn s9_c08_the_controller_macro_job_stops_at_its_m6_line_on_error_20() {
    // GRBL 1.1 has no `M6`: the virtual GRBL answers `error:20`, as it documents. What a grblHAL
    // changer answers is an assumption (needs simulator issue #55). The job is the golden up to
    // its first `T<n> M6` and a spindle stop: no motion follows the line, so the controller's
    // buffer holds nothing that moves when the connector ends the job at the error.
    let head: Vec<&str> = M6.lines().take_while(|l| *l != "T1 M6").collect();
    let text = format!("{}\nT1 M6\nM5\n", head.join("\n"));
    assert!(
        M6.starts_with(&text[..text.len() - 3]),
        "the golden's own lines"
    );
    connected_with_settings(true, &[], |c, pty, _| {
        let job = c.send_job("m6.nc", &text, Instant::now() + WAIT).unwrap();
        wait_state(c, State::Ready);
        c.send(&Message::Start { job_id: job.job_id }).unwrap();
        let deadline = Instant::now() + WAIT;
        let detail = loop {
            let m = c.recv_message(deadline).unwrap();
            if let Message::Status {
                state:
                    State::Done {
                        result: JobResult::Failed,
                    },
                detail,
                ..
            } = m
            {
                break detail;
            }
        };
        let detail = detail.unwrap();
        assert!(
            detail == "Failed at line 7: Unsupported command (error 20)",
            "the controller's words and the line: {detail}"
        );
        let sent = lines(&pty.grbl);
        assert!(sent.iter().any(|l| l == "T1M6"), "{sent:?}");
        // Nothing resumes by itself.
        let before = sent.len();
        c.send(&Message::Resume { skip_addons: false }).unwrap();
        assert_eq!(lines(&pty.grbl).len(), before);
    });
}
