//! Independent acceptance test on the virtual GRBL for `specs/x0k2-continue-job` slice 2 (criterion
//! 25 and the no-offset part of criterion 26), written from `specification.md` and `adrs.md` X11
//! and X12 before reading the slice's implementation. The laser job is stopped with the head at
//! machine zero, the owner confirms the head where it stands, so the shift is (head - (0, 5)): the
//! job's reference point is the first burning move at work (0, 5).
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

/// Lines 1 to 3 set the state; lines 4 to 43 burn `G1 X-{i} Y-5` for i in 0..40 (negative, inside
/// the travel of a machine homed at its corner); line 44 ends.
fn laser_text() -> String {
    let mut text = "G21\nG90\nM4 S0\n".to_owned();
    for i in 0..40 {
        let _ = writeln!(text, "G1 X{} Y-5 F600 S500", -i);
    }
    text.push_str("M5\n");
    text
}

fn config() -> SimConfig {
    SimConfig {
        mpos_reports: true,
        homing_lock: true,
        homing_steps: 20,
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

/// Stops the laser job at line 43, restores it and continues from the proposed entry with the
/// given reference points. Returns the lines the simulator received, the head's machine XY and
/// the proposed entry point's work XY.
fn continue_laser(references_at_head: bool) -> (String, [f64; 2], [f64; 2]) {
    let mut bench = Bench::new(config());
    bench.ctrl = GrblController::new(PORT, 115_200, Timing::default(), Duration::ZERO);
    assert!(bench.run_until(|b| b.state() != State::NoController, 1_000));
    bench.app(Message::Unlock);
    assert!(bench.run_until(|b| b.state() == State::Idle, 500));
    bench.machine.restore(vec![item()]);
    bench.app(Message::Home);
    assert!(bench.run_until(|b| b.state() == State::Idle, 600));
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
    let mark = bench.sim.lines.len();
    let references = if references_at_head {
        vec![head.map(Millimetres)]
    } else {
        Vec::new()
    };
    bench.app(Message::ContinueJob {
        job_id: id(),
        line: entry_point.line,
        workpiece: None,
        references,
        tool: None,
    });
    let after = bench.status();
    assert!(
        bench.run_until(|b| matches!(b.state(), State::Done { .. }), 9_000),
        "the job runs to its end: {:?}; status after the press {:?}; list {:?}; notices {:?}",
        bench.state(),
        after,
        bench.machine.job_list(),
        bench.notices
    );
    assert_eq!(
        bench.state(),
        State::Done {
            result: JobResult::Completed
        }
    );
    assert_eq!(bench.sim.faults, Vec::<String>::new());
    (
        bench.sim.lines[mark..].join("\n"),
        head,
        entry_point.at.map(|v| v.0),
    )
}

/// Control: with nothing confirmed the continue travels to the entry and burns from it.
#[test]
fn x0k2_s2_c25_control_an_unshifted_continue_starts_at_the_entry() {
    // The simulator's log has no spaces between the words of a line.
    let (sent, _, at) = continue_laser(false);
    let sent = sent.replace(' ', "");
    let travel = format!("X{:.3}Y{:.3}", at[0], at[1]);
    assert!(
        sent.contains(&travel),
        "travel to the entry ({travel}): {sent}"
    );
    assert!(
        !sent.contains("G1X0.000Y-5.000"),
        "not from the first burn: {sent}"
    );
}

#[test]
fn x0k2_s2_c25_the_virtual_grbl_burns_the_shifted_lines_and_writes_no_offset() {
    let (sent, head, at) = continue_laser(true);
    let sent = sent.replace(' ', "");
    // The travel to the entry goes to the entry's work point shifted by (head - (0, -5)): the
    // job's reference point is the first burn at work (0, -5).
    let travel = format!("X{:.3}Y{:.3}", at[0] + head[0], at[1] + head[1] + 5.0);
    assert!(
        sent.contains(&travel),
        "the travel to the entry is shifted ({travel}): {sent}"
    );
    for word in ["G10", "G92", "G54"] {
        assert!(!sent.contains(word), "{word} written to the controller");
    }
}
