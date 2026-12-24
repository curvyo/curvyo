//! `specs/x0k2-continue-job` criteria 25 and 26 against the GRBL simulator: a laser job whose
//! workpiece moved is continued from a reference point the head was put on. The connector sends
//! the job's lines from the entry shifted, the travel to the entry goes to the shifted point, and
//! nothing is written to the controller: the controller's offsets are the same after the job.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::float_cmp)]

mod common;

use std::fmt::Write as _;
use std::sync::Arc;

use common::grbl_bench::Bench;
use common::grbl_sim::SimConfig;
use curvyo_connector_core::{
    Entry, Item, JobResult, ListEntry, Message, Millimetres, State, StopPoint,
};
use sha2::{Digest, Sha256};
use uuid::Uuid;

fn id() -> Uuid {
    Uuid::from_u128(0x79)
}

/// Line 4 moves to the first burn's start (-100, -50); lines 5 to 44 burn along the diagonal.
fn text() -> String {
    let mut text = "G21\nG90\nM4 S0\nG0 X-100.000 Y-50.000\n".to_owned();
    for i in 1..=40 {
        let _ = writeln!(text, "G1 X{}.000 Y{}.000 F1000 S500", -100 + i, -50 + i);
    }
    text + "M5\n"
}

fn item(text: &str) -> Item {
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
            dialect: curvyo_connector_core::Dialect::Gcode,
            mode: Some(curvyo_connector_core::JobMode::Laser),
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
                machine_position: Some([-60.0, -10.0, 0.0].map(Millimetres)),
                work_offset: Some([0.0; 3].map(Millimetres)),
                run_from: 1,
                exact: true,
                length: None,
            }),
        },
        text: Arc::from(text),
    }
}

fn config() -> SimConfig {
    SimConfig {
        mpos_reports: true,
        homing_lock: true,
        homing_steps: 20,
        travel: [400.0, 300.0],
        ..SimConfig::default()
    }
}

fn row(bench: &Bench) -> Option<ListEntry> {
    match bench.machine.job_list() {
        Message::JobList { waiting, .. } => waiting.into_iter().find(|e| e.position == 0),
        _ => None,
    }
}

/// A homed connector with the interrupted job in its list, the head put on the reference point
/// 1.5 mm right and 0.75 mm below where the job burned it (the workpiece moved).
fn moved() -> Bench {
    let mut bench = Bench::connected(config());
    bench.app(Message::Unlock);
    assert!(bench.run_until(|b| b.state() == State::Idle, 500));
    bench.machine.restore(vec![item(&text())]);
    bench.app(Message::Home);
    assert!(bench.run_until(|b| b.state() == State::Idle, 600));
    bench.run_for(std::time::Duration::from_millis(300));
    bench.sim.pos = [-98.5, -50.75, 0.0];
    bench.sim.planned = bench.sim.pos;
    assert!(bench.run_until(
        |b| matches!(
            b.status(),
            Message::Status { machine_position: Some(p), .. } if (p[0].0 + 98.5).abs() < 0.01
        ),
        1_000
    ));
    bench
}

#[test]
fn the_first_line_burned_after_the_entry_lies_at_the_confirmed_point_and_no_offset_is_written() {
    let mut bench = moved();
    let shown = row(&bench).unwrap();
    assert_eq!(
        shown.reference,
        Some([Millimetres(-100.0), Millimetres(-50.0)])
    );
    assert_eq!(shown.restart_cause, None);
    let line = shown.restart_line.unwrap();
    let before = (bench.sim.config.wco, bench.sim.systems, bench.sim.g92);
    let mark = bench.sim.lines.len();
    bench.app(Message::ContinueJob {
        job_id: id(),
        line,
        workpiece: None,
        references: vec![[Millimetres(-98.5), Millimetres(-50.75)]],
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
    // The text before the line is the point the travel ends at, moved: line `line - 1` ends at
    // (-100 + line - 5, -50 + line - 5).
    let k = f64::from(line) - 5.0;
    let travel = format!("G1X{:.3}Y{:.3}F3000S0", -100.0 + k + 1.5, -50.0 + k - 0.75);
    let travel_at = lines.iter().position(|l| *l == travel).unwrap();
    // The first job line is the shifted line: same F and S words, X and Y moved.
    let first = format!(
        "G1X{:.3}Y{:.3}F1000S500",
        -100.0 + k + 1.0 + 1.5,
        -50.0 + k + 1.0 - 0.75
    );
    let first_at = lines.iter().position(|l| *l == first).unwrap();
    assert!(first_at > travel_at);
    // The count of job lines is the same: line n of the job is line n of the stream.
    let job_lines = lines[first_at..]
        .iter()
        .filter(|l| l.starts_with("G1X") || *l == "M5")
        .count();
    assert_eq!(job_lines, 46 - usize::try_from(line).unwrap());
    // The head ends where the last burn of the job is, moved by the shift.
    assert!(
        (bench.sim.pos[0] - (-60.0 + 1.5)).abs() < 0.01,
        "{:?}",
        bench.sim.pos
    );
    assert!(
        (bench.sim.pos[1] - (-10.0 - 0.75)).abs() < 0.01,
        "{:?}",
        bench.sim.pos
    );
    // Nothing was written to the controller: no G10, G92 or work system, and the offsets are
    // the same after the job.
    for word in ["G10", "G92", "G54", "G28.1", "G30.1"] {
        assert!(lines.iter().all(|l| !l.contains(word)), "{word}: {lines:?}");
    }
    assert_eq!(
        before,
        (bench.sim.config.wco, bench.sim.systems, bench.sim.g92)
    );
}

#[test]
fn a_head_that_was_moved_away_after_the_confirm_is_refused_before_a_byte_is_written() {
    let mut bench = moved();
    let line = row(&bench).unwrap().restart_line.unwrap();
    let mark = bench.sim.lines.len();
    bench.app(Message::ContinueJob {
        job_id: id(),
        line,
        workpiece: None,
        // The owner confirmed 3 mm away from where the head stands now.
        references: vec![[Millimetres(-95.5), Millimetres(-50.75)]],
        tool: None,
    });
    assert_eq!(bench.state(), State::Idle);
    assert_eq!(bench.sim.lines.len(), mark, "nothing was sent");
    assert!(row(&bench).is_some(), "the entry stays in the list");
}
