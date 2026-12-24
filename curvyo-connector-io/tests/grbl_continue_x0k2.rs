//! `specs/x0k2-continue-job` criterion 7 against the GRBL simulator: a mill job interrupted after
//! a probed tool change is continued at an earlier pass start of the tool in the spindle. The
//! entry is the retract, the travel, the spin-up with its dwell and the descent at feed, line by
//! line; the job runs on from the entry to its end with no controller fault.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Duration;

use common::grbl_bench::{Bench, PORT};
use common::grbl_sim::SimConfig;
use curvyo_connector_core::change_guide::{ChangePlan, PlannedChange, PlannedHold, Row};
use curvyo_connector_core::{
    Dialect, Entry, Item, JobMap, JobMode, JobResult, ListEntry, MapOperation, Message,
    Millimetres, State, StopPoint,
};
use curvyo_connector_io::grbl::{GrblController, Timing};
use sha2::{Digest, Sha256};
use uuid::Uuid;

fn id() -> Uuid {
    Uuid::from_u128(0x78)
}

struct Job {
    text: String,
    map: JobMap,
    plan: ChangePlan,
}

/// Tool 1 cuts one pass, a probed change follows, tool 2 drills two passes of 30 cuts; every
/// point lies inside the simulator's travel (work X and Y negative).
fn job() -> Job {
    let mut text = String::new();
    let mut push = |line: String| -> u32 {
        text.push_str(&line);
        text.push('\n');
        u32::try_from(text.lines().count()).unwrap()
    };
    for head in ["G21", "G90", "G17", "M3 S9000", "G4 P2"] {
        push(head.to_owned());
    }
    let pass = |push: &mut dyn FnMut(String) -> u32, x: i32| {
        push("G0 Z-1".into());
        push(format!("G0 X{x} Y-20"));
        let start = push("G1 Z-3 F300".into());
        for k in 0..30 {
            push(format!("G1 X{} Y-{} F800", x - k, 20 + k));
        }
        start
    };
    let first = pass(&mut push, -10);
    for line in ["M5", "G53 G0 Z-5", "G53 G0 X-10 Y-20"] {
        push(line.to_owned());
    }
    let hold = push("M0".into());
    for line in [
        "G91 G38.2 Z-45 F50",
        "G90",
        "G10 L20 P0 Z12.5",
        "G53 G0 Z-5",
        "G0 Z-1",
        "G0 X-10 Y-20",
        "M3 S9000",
        "G4 P2",
    ] {
        push(line.to_owned());
    }
    let (second, third) = (pass(&mut push, -50), pass(&mut push, -60));
    push("M5".into());
    Job {
        text,
        map: JobMap {
            references: None,
            marks: None,
            operations: vec![
                MapOperation {
                    name: "Pocket".into(),
                    tool: 1,
                    passes: vec![first],
                },
                MapOperation {
                    name: "Drill".into(),
                    tool: 2,
                    passes: vec![second, third],
                },
            ],
        },
        plan: ChangePlan {
            safe_z: Millimetres(-5.0),
            changes: vec![PlannedChange {
                tool: 2,
                reference: false,
                change_at: None,
                holds: vec![PlannedHold {
                    line: hold,
                    rows: vec![Row::Stopped, Row::Release],
                }],
                measure: None,
            }],
        },
    }
}

fn item(job: &Job, acked: u32) -> Item {
    let text = &job.text;
    let sha256 = Sha256::digest(text.as_bytes())
        .iter()
        .fold(String::new(), |mut hex, b| {
            let _ = write!(hex, "{b:02x}");
            hex
        });
    Item {
        entry: Entry {
            job_id: id(),
            name: "parts.nc".into(),
            lines: u32::try_from(text.lines().count()).unwrap(),
            bytes: text.len() as u64,
            sha256,
            dialect: Dialect::Gcode,
            mode: Some(JobMode::Spindle),
            sent_by: "Phone".into(),
            run_next_by: None,
            map: Some(job.map.clone()),
            change_plan: Some(job.plan.clone()),
            run_offset: None,
            turn: None,
            references: Default::default(),
            interrupted_at: Some(acked),
            stop: Some(StopPoint {
                machine_position: Some([-40.0, -20.0, -3.0].map(Millimetres)),
                work_offset: Some([0.0; 3].map(Millimetres)),
                run_from: 1,
                exact: true,
                length: None,
            }),
            interrupt_cause: None,
        },
        text: Arc::from(text.as_str()),
    }
}

fn config() -> SimConfig {
    SimConfig {
        mpos_reports: true,
        homing_lock: true,
        homing_steps: 20,
        travel: [400.0, 300.0],
        laser_mode: false,
        ..SimConfig::default()
    }
}

fn row(bench: &Bench) -> Option<ListEntry> {
    match bench.machine.job_list() {
        Message::JobList { waiting, .. } => waiting.into_iter().find(|e| e.position == 0),
        _ => None,
    }
}

#[test]
fn an_earlier_pass_of_the_tool_after_a_probed_change_runs_on_the_virtual_grbl() {
    let job = job();
    let drill = job.map.operations[1].passes.clone();
    let mut bench = Bench::new(config());
    bench.ctrl =
        GrblController::new(PORT, 115_200, Timing::default(), Duration::ZERO).with_spindle(true);
    assert!(bench.run_until(|b| b.state() != State::NoController, 1_000));
    bench.app(Message::Unlock);
    assert!(bench.run_until(|b| b.state() == State::Idle, 500));
    // Interrupted 20 cuts into the second drill pass: the proposal is that pass, Earlier the first.
    bench.machine.restore(vec![item(&job, drill[1] + 20)]);
    bench.app(Message::Home);
    assert!(bench.run_until(|b| b.state() == State::Idle, 600));
    bench.run_for(Duration::from_millis(300));
    let shown = row(&bench).unwrap();
    assert_eq!(shown.restart_cause, None, "{shown:?}");
    assert_eq!(
        shown
            .entry_points
            .iter()
            .map(|p| p.line)
            .collect::<Vec<_>>(),
        [drill[1], drill[0]]
    );

    let mark = bench.sim.lines.len();
    bench.app(Message::ContinueJob {
        job_id: id(),
        line: drill[0],
        workpiece: None,
        references: Vec::new(),
        tool: None,
    });
    assert_eq!(bench.state(), State::Running);
    assert!(bench.run_until(|b| matches!(b.state(), State::Done { .. }), 9_000));
    assert_eq!(
        bench.state(),
        State::Done {
            result: JobResult::Completed
        }
    );
    assert_eq!(bench.sim.faults, Vec::<String>::new());
    let lines = &bench.sim.lines[mark..];
    let at = lines.iter().position(|l| l == "M5").unwrap();
    assert_eq!(
        lines[at..at + 4],
        ["M5", "M9", "G21G90G17G94", "G53G0Z-5.000"],
        "{lines:?}"
    );
    assert!(lines.contains(&"S9000M3".to_owned()), "{lines:?}");
    assert!(lines.contains(&"G4P2".to_owned()), "{lines:?}");
    // The job's own lines from the entry on follow the entry sequence in order.
    let entry_line = job
        .text
        .lines()
        .nth(usize::try_from(drill[0]).unwrap() - 1)
        .unwrap();
    let first_job = lines
        .iter()
        .position(|l| *l == entry_line.replace(' ', ""))
        .expect("the entry line itself is sent");
    assert!(first_job > at + 4);
    assert_eq!(lines.last().map(String::as_str), Some("M5"));
    match bench.status() {
        Message::Status { job: Some(p), .. } => assert_eq!(p.from_line, Some(drill[0])),
        other => panic!("{other:?}"),
    }
    assert_eq!(row(&bench), None, "a completed continue leaves no row");
}
