//! `specs/0161-cnc-output` slice 8 end to end (criteria 96, 97, 99, 101, 103): the real
//! grbl-serial controller on a pseudo-terminal against the virtual GRBL. Zero X Y makes the work
//! position 0 with the machine position unchanged; a Z jog writes `M5` first and its feed capped
//! at `$112`; the tool change holds at its `M0`, takes Z jogs and Zero Z, and the cuts after it lie
//! 2 mm lower; a job of the other mode is refused.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used)]

mod common;

use std::sync::{Arc, Mutex};
use std::time::Instant;

use common::virtual_pty::connected;
use common::{WAIT, state_of, wait_for, wait_state};
use curvyo_connector_core::virtual_grbl::VirtualGrbl;
use curvyo_connector_core::{
    JobKind, JobMode, JobResult, JobShape, JogAxis, JogDirection, JogStep, Message, Millimetres,
    RejectReason, State, ZeroAxes,
};
use curvyo_connector_io::client::Connection;
use curvyo_connector_io::job_send::SendError;
use uuid::Uuid;

const TOOL_CHANGE: &str =
    include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_grbl_tool_change.nc");

const MM: f64 = 0.001;

fn jog(c: &mut Connection, axis: JogAxis, direction: JogDirection, step: JogStep) {
    c.send(&Message::Jog {
        axis,
        direction,
        step,
        hold: false,
    })
    .unwrap();
}

/// One jog step from `back` (Idle or the hold's Paused) and back to it.
fn step(c: &mut Connection, axis: JogAxis, direction: JogDirection, step: JogStep, back: State) {
    jog(c, axis, direction, step);
    wait_state(c, State::Jogging);
    wait_state(c, back);
}

fn axis_of(position: Option<[Millimetres; 3]>, axis: usize) -> Option<f64> {
    position.map(|p| p[axis].0)
}

/// The work position, machine position and work offset of a status, `None` for another message.
fn positions(m: &Message) -> Option<[Option<[Millimetres; 3]>; 3]> {
    match m {
        Message::Status {
            position,
            machine_position,
            work_offset,
            ..
        } => Some([*position, *machine_position, *work_offset]),
        _ => None,
    }
}

/// Asks for the status until one satisfies `done` (a status is pushed only on a change, so the
/// one that showed it may have been read already); panics after `WAIT`.
fn poll(c: &mut Connection, done: impl Fn(&Message) -> bool) -> Message {
    let deadline = Instant::now() + WAIT;
    loop {
        c.send(&Message::GetStatus).unwrap();
        let status = wait_for(c, |_| true);
        if done(&status) {
            return status;
        }
        assert!(Instant::now() < deadline, "no such status: {status:?}");
    }
}

fn lines(grbl: &Arc<Mutex<VirtualGrbl>>) -> Vec<String> {
    grbl.lock().unwrap().lines.clone()
}

#[test]
fn c96_c97_zero_xy_keeps_the_machine_position_and_a_z_jog_writes_m5_and_caps_at_112() {
    connected(true, |c, grbl, _| {
        step(c, JogAxis::X, JogDirection::Plus, JogStep::Ten, State::Idle);
        let moved = poll(c, |m| {
            positions(m).is_some_and(|p| axis_of(p[1], 0).is_some_and(|x| (x - 10.0).abs() < MM))
        });
        let machine_y = axis_of(positions(&moved).unwrap()[1], 1).unwrap();
        c.send(&Message::SetZero { axes: ZeroAxes::Xy }).unwrap();
        let zeroed = poll(c, |m| {
            positions(m).is_some_and(|p| {
                axis_of(p[0], 0).is_some_and(|x| x.abs() < MM)
                    && axis_of(p[0], 1).is_some_and(|y| y.abs() < MM)
            })
        });
        let [_, machine, _] = positions(&zeroed).unwrap();
        assert!(
            (axis_of(machine, 0).unwrap() - 10.0).abs() < MM,
            "{machine:?}"
        );
        assert!((axis_of(machine, 1).unwrap() - machine_y).abs() < MM);
        step(
            c,
            JogAxis::Z,
            JogDirection::Minus,
            JogStep::One,
            State::Idle,
        );
        let sent = lines(grbl);
        assert!(sent.iter().any(|l| l == "G10 L20 P1 X0 Y0"), "{sent:?}");
        let z = sent
            .iter()
            .position(|l| l.starts_with("$J=") && l.contains('Z'));
        assert_eq!(z.map(|i| sent[i].as_str()), Some("$J=G91 G21 Z-1.000 F500"));
        let first_jog = sent.iter().position(|l| l.starts_with("$J=")).unwrap();
        assert!(
            sent[..first_jog].iter().any(|l| l == "M5"),
            "M5 before the first jog"
        );
    });
}

/// Runs the tool change golden to its hold, lets `in_hold` act there, resumes and runs it to its
/// end: the end state, the lowest machine Z after the resume, the lines GRBL got and `jobs.log`.
fn tool_change(in_hold: impl FnOnce(&mut Connection)) -> (State, f64, Vec<String>, String) {
    connected(true, |c, grbl, state_dir| {
        let job = c
            .send_job("change.nc", TOOL_CHANGE, Instant::now() + WAIT)
            .unwrap();
        wait_state(c, State::Ready);
        c.send(&Message::Start { job_id: job.job_id }).unwrap();
        let held = wait_state(c, State::Paused);
        let Message::Status {
            tool_change, job, ..
        } = &held
        else {
            unreachable!()
        };
        assert_eq!(
            tool_change.as_deref(),
            Some("Tool change: T2 Flat 3.175 mm")
        );
        let answered = usize::try_from(job.as_ref().unwrap().line).unwrap();
        assert_eq!(TOOL_CHANGE.lines().nth(answered), Some("M0"));
        in_hold(c);
        let from = grbl.lock().unwrap().executed.len();
        c.send(&Message::Resume { skip_addons: false }).unwrap();
        let deadline = Instant::now() + 6 * WAIT;
        let end = loop {
            let message = c.recv_message(deadline).unwrap();
            if matches!(state_of(&message), State::Done { .. }) {
                break state_of(&message);
            }
        };
        let g = grbl.lock().unwrap();
        assert!(g.faults.is_empty(), "{:?}", g.faults);
        let lowest = g.executed[from..]
            .iter()
            .map(|e| e.target[2])
            .fold(f64::INFINITY, f64::min);
        let log = std::fs::read_to_string(curvyo_connector_io::machine_dir::path_of(
            state_dir, "jobs.log",
        ))
        .unwrap_or_default();
        (end, lowest, g.lines.clone(), log)
    })
}

#[test]
fn c99_the_change_holds_takes_z_jogs_and_zero_z_and_cuts_2_mm_lower() {
    let done = State::Done {
        result: JobResult::Completed,
    };
    let (end, plain, sent, _) = tool_change(|_| {});
    assert_eq!(end, done);
    assert!(!sent.iter().any(|l| l == "M0"), "the M0 is never sent");
    assert!(
        !sent.iter().any(|l| l.starts_with("G90 G0 Z")),
        "nothing moved"
    );
    let (end, lowered, sent, log) = tool_change(|c| {
        // Down to the old work Z 0 and 2 mm further, then that place is Z 0.
        for _ in 0..3 {
            step(
                c,
                JogAxis::Z,
                JogDirection::Minus,
                JogStep::Ten,
                State::Paused,
            );
        }
        for _ in 0..2 {
            step(
                c,
                JogAxis::Z,
                JogDirection::Minus,
                JogStep::One,
                State::Paused,
            );
        }
        c.send(&Message::SetZero { axes: ZeroAxes::Z }).unwrap();
        poll(c, |m| {
            positions(m).is_some_and(|p| axis_of(p[2], 2).is_some_and(|z| (z + 2.0).abs() < MM))
        });
    });
    assert_eq!(end, done);
    assert!(
        (plain - lowered - 2.0).abs() < MM,
        "the cuts after the change lie 2 mm lower: {plain} and {lowered}"
    );
    assert!(sent.iter().any(|l| l == "G10 L20 P1 Z0"), "{sent:?}");
    assert!(
        sent.iter().any(|l| l == "G90 G0 Z30"),
        "the resume rapids to Z30 first"
    );
    assert!(log.contains("Added line: G90 G0 Z30"), "{log}");
}

fn refused(spindle: bool, mode: JobMode) -> Option<RejectReason> {
    connected(spindle, |c, _, _| {
        let shape = JobShape {
            mode: Some(mode),
            ..JobShape::laser(JobKind::Job)
        };
        let sent = c.send_shaped(
            Uuid::from_u128(0x0161_0101),
            shape,
            "a.nc",
            "G0 X1\n",
            Instant::now() + WAIT,
        );
        match sent {
            Err(SendError::Rejected(reason)) => Some(reason),
            _ => None,
        }
    })
}

#[test]
fn c101_a_laser_job_is_refused_in_spindle_mode_and_the_reverse() {
    assert_eq!(
        refused(true, JobMode::Laser),
        Some(RejectReason::ModeMismatch)
    );
    assert_eq!(
        refused(false, JobMode::Spindle),
        Some(RejectReason::ModeMismatch)
    );
}

const FRAMES: [&str; 2] = [
    include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_frame_rectangle.nc"),
    include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_frame_hull.nc"),
];

/// Criterion 98: each frame golden runs on the virtual GRBL through a spindle connector to its
/// end, never below its safe height and with the spindle off.
#[test]
fn c98_the_frame_goldens_run_to_their_end_above_the_safe_height() {
    for (n, frame) in FRAMES.iter().enumerate() {
        connected(true, |c, grbl, _| {
            let id = Uuid::from_u128(0x0161_0098 + n as u128);
            c.send_kind(id, JobKind::Frame, "frame", frame, Instant::now() + WAIT)
                .unwrap();
            wait_state(c, State::Framing);
            let back = wait_for(c, |m| state_of(m) != State::Framing);
            let Message::Status { state, detail, .. } = back else {
                unreachable!()
            };
            assert_eq!((state, detail), (State::Idle, None), "frame {n}");
            let g = grbl.lock().unwrap();
            assert!(g.faults.is_empty(), "{:?}", g.faults);
            assert!(g.executed.len() >= 5, "frame {n} ran its moves");
            assert!(
                g.executed
                    .iter()
                    .all(|e| e.target[2] >= 5.0 - MM && !e.spindle_on),
                "frame {n}"
            );
        });
    }
}
