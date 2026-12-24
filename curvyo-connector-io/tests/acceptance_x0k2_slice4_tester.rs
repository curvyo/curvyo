//! Independent acceptance test on the virtual GRBL for `specs/x0k2-continue-job` slice 4 (criteria
//! 20 and 21, laser part), written from `specification.md` and `adrs.md` X8 and X11 before reading
//! the slice's implementation. The simulator is a machine that cannot home (`$22=0`, the default
//! simulator config): it is never homed, it starts at machine zero, and the interrupted laser job
//! stands at (-40, -20). The position differs, so the reference step is open; the owner confirms
//! the head where it stands (machine (0, 0)), and the job's lines are shifted by that point.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_lines
)]

mod common;

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Duration;

use common::grbl_bench::{Bench, PORT};
use common::grbl_sim::SimConfig;
use curvyo_connector_core::{
    Dialect, Entry, Item, JobResult, Message, Millimetres, State, StopPoint,
};
use curvyo_connector_io::grbl::{GrblController, Timing};
use sha2::{Digest, Sha256};
use uuid::Uuid;

fn id() -> Uuid {
    Uuid::from_u128(9)
}

/// Lines 1 to 3 set the state; lines 4 to 43 burn `G1 X-{i} Y-5` for i in 0..40, so the first burn
/// is at work (0, -5); line 44 ends.
fn laser_text() -> String {
    let mut text = "G21\nG90\nM4 S0\n".to_owned();
    for i in 0..40 {
        let _ = writeln!(text, "G1 X-{i} Y-5 F600 S500");
    }
    text.push_str("M5\n");
    text
}

/// The default simulator is `$22=0`: no homing lock and no homing cycle that answers.
fn config() -> SimConfig {
    SimConfig {
        mpos_reports: true,
        travel: [400.0, 300.0],
        laser_mode: true,
        ..SimConfig::default()
    }
}

fn item() -> Item {
    let text = laser_text();
    let sha256 = Sha256::digest(text.as_bytes())
        .iter()
        .fold(String::new(), |mut hex, b| {
            let _ = write!(hex, "{b:02x}");
            hex
        });
    Item {
        entry: Entry {
            job_id: id(),
            name: "sign.gcode".into(),
            lines: u32::try_from(text.lines().count()).unwrap(),
            bytes: text.len() as u64,
            sha256,
            dialect: Dialect::Gcode,
            mode: None,
            sent_by: "Phone".into(),
            run_next_by: None,
            map: None,
            change_plan: None,
            run_offset: None,
            turn: None,
            references: Default::default(),
            interrupted_at: Some(43),
            interrupt_cause: None,
            stop: Some(StopPoint {
                machine_position: Some([-40.0, -20.0, 0.0].map(Millimetres)),
                work_offset: Some([0.0; 3].map(Millimetres)),
                run_from: 1,
                exact: true,
                length: None,
            }),
        },
        text: Arc::from(text.as_str()),
    }
}

/// A connected, never-homed simulator with the interrupted laser job restored. Returns the bench,
/// the head's machine XY from the controller's status, and the proposed entry of the row.
fn stopped_bench() -> (Bench, [f64; 2], [f64; 2]) {
    let mut bench = Bench::new(config());
    bench.ctrl = GrblController::new(PORT, 115_200, Timing::default(), Duration::ZERO);
    assert!(bench.run_until(|b| b.state() != State::NoController, 1_000));
    assert!(bench.run_until(|b| b.state() == State::Idle, 500));
    bench.machine.restore(vec![item()]);
    bench.run_for(Duration::from_millis(300));
    let head = match bench.status() {
        Message::Status {
            position: Some(p), ..
        } => [p[0].0, p[1].0],
        other => panic!("a position from the machine: {other:?}"),
    };
    let shown = match bench.machine.job_list() {
        Message::JobList { waiting, .. } => waiting
            .into_iter()
            .find(|e| e.interrupted_at.is_some())
            .expect("the interrupted row"),
        other => panic!("{other:?}"),
    };
    let entry_point = shown.entry_points[0].clone();
    (bench, head, entry_point.at.map(|v| v.0))
}

/// Without a reference point the reference step stays open: nothing is burned, the job does not
/// run, and the controller receives no burning move.
#[test]
fn x0k2_s4_c21_without_a_reference_point_nothing_runs_on_a_machine_that_cannot_home() {
    let (mut bench, _, _) = stopped_bench();
    let mark = bench.sim.lines.len();
    let line = match bench.machine.job_list() {
        Message::JobList { waiting, .. } => {
            waiting
                .into_iter()
                .find(|e| e.interrupted_at.is_some())
                .expect("the row")
                .entry_points[0]
                .line
        }
        other => panic!("{other:?}"),
    };
    bench.app(Message::ContinueJob {
        job_id: id(),
        line,
        workpiece: None,
        references: Vec::new(),
        tool: None,
    });
    bench.run_for(Duration::from_millis(800));
    let sent = bench.sim.lines[mark..].join("\n").replace(' ', "");
    assert!(
        !sent.contains("G1X") && !sent.contains("G1Y"),
        "no burning move without the reference point: {sent}"
    );
    assert!(
        !matches!(bench.state(), State::Done { .. }),
        "the job did not run: {:?}",
        bench.state()
    );
    assert_eq!(bench.sim.faults, Vec::<String>::new());
}

/// With the head confirmed on the reference point the job runs to its end: the travel to the entry
/// and every burn are shifted by the head minus the point the job burned first (0, -5), and the
/// controller's offsets are not written.
#[test]
fn x0k2_s4_c21_the_head_on_the_reference_point_shifts_the_job_and_writes_no_offset() {
    let (mut bench, head, at) = stopped_bench();
    let mark = bench.sim.lines.len();
    let line = match bench.machine.job_list() {
        Message::JobList { waiting, .. } => {
            waiting
                .into_iter()
                .find(|e| e.interrupted_at.is_some())
                .expect("the row")
                .entry_points[0]
                .line
        }
        other => panic!("{other:?}"),
    };
    bench.app(Message::ContinueJob {
        job_id: id(),
        line,
        workpiece: None,
        references: vec![head.map(Millimetres)],
        tool: None,
    });
    assert!(
        bench.run_until(|b| matches!(b.state(), State::Done { .. }), 9_000),
        "the job runs to its end: {:?}; notices {:?}",
        bench.state(),
        bench.notices
    );
    assert_eq!(
        bench.state(),
        State::Done {
            result: JobResult::Completed
        }
    );
    assert_eq!(bench.sim.faults, Vec::<String>::new());
    let sent = bench.sim.lines[mark..].join("\n").replace(' ', "");
    let travel = format!("X{:.3}Y{:.3}", at[0] + head[0], at[1] + head[1] + 5.0);
    assert!(
        sent.contains(&travel),
        "the travel to the entry is shifted ({travel}): {sent}"
    );
    for word in ["G10", "G92", "G54"] {
        assert!(!sent.contains(word), "{word} written to the controller");
    }
}
