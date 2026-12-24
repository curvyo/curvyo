//! `specs/x0k2-continue-job` criteria 20 and 21 against the GRBL simulator with `$22=0`: a
//! machine that cannot home continues a mill job with the retract in work coordinates (never
//! `G53`) and a laser job from its reference point, in the order the real start has (the
//! connector reads `$22` before the first machine position, so the crash proof can run).
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Duration;

use common::grbl_bench::{Bench, PORT};
use common::grbl_sim::SimConfig;
use curvyo_connector_core::{
    Dialect, Entry, Item, JobMode, JobResult, ListEntry, Message, Millimetres, State, StopPoint,
};
use curvyo_connector_io::grbl::{GrblController, Timing};
use sha2::{Digest, Sha256};
use uuid::Uuid;

fn id() -> Uuid {
    Uuid::from_u128(0x7a)
}

/// A mill job: line 6 is the rapid to the clearance height Z 5; 30 cuts follow from line 9.
fn mill_text() -> String {
    let mut text = "G21\nG90\nG17\nM3 S9000\nG4 P2\nG0 Z5\nG0 X-10 Y-20\nG1 Z-1 F300\n".to_owned();
    for k in 0..30 {
        let _ = writeln!(text, "G1 X{} Y{} F800", -10 - k, -20 - k);
    }
    text + "M5\n"
}

/// A laser job: line 4 moves to the first burn's start (-100, -50); lines 5 to 44 burn on.
fn laser_text() -> String {
    let mut text = "G21\nG90\nM4 S0\nG0 X-100.000 Y-50.000\n".to_owned();
    for i in 1..=40 {
        let _ = writeln!(text, "G1 X{}.000 Y{}.000 F1000 S500", -100 + i, -50 + i);
    }
    text + "M5\n"
}

fn item(text: &str, mode: JobMode, stopped_at: [f64; 3]) -> Item {
    let sha256 = Sha256::digest(text.as_bytes())
        .iter()
        .fold(String::new(), |mut hex, b| {
            let _ = write!(hex, "{b:02x}");
            hex
        });
    Item {
        entry: Entry {
            job_id: id(),
            name: "part.nc".into(),
            lines: u32::try_from(text.lines().count()).unwrap(),
            bytes: text.len() as u64,
            sha256,
            dialect: Dialect::Gcode,
            mode: Some(mode),
            sent_by: "Phone".into(),
            run_next_by: None,
            map: None,
            change_plan: None,
            run_offset: None,
            turn: None,
            references: Default::default(),
            interrupted_at: Some(30),
            interrupt_cause: None,
            stop: Some(StopPoint {
                machine_position: Some(stopped_at.map(Millimetres)),
                work_offset: Some([0.0; 3].map(Millimetres)),
                run_from: 1,
                exact: true,
                length: None,
            }),
        },
        text: Arc::from(text),
    }
}

/// `$22=0`: no homing lock, so the controller is Idle at once and `$H` does not exist.
fn config(laser: bool) -> SimConfig {
    SimConfig {
        mpos_reports: true,
        homing_lock: false,
        laser_mode: laser,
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

/// A connector that restarted: the entry is restored before the controller connects, the head
/// stands at `head` (where a board that kept its count after the crash would read it).
fn restarted(text: &str, mode: JobMode, stopped_at: [f64; 3], head: [f64; 3]) -> Bench {
    let mut bench = Bench::new(config(mode == JobMode::Laser));
    if mode == JobMode::Spindle {
        bench.ctrl = GrblController::new(PORT, 115_200, Timing::default(), Duration::ZERO)
            .with_spindle(true);
    }
    bench.sim.pos = head;
    bench.sim.planned = head;
    bench.machine.restore(vec![item(text, mode, stopped_at)]);
    assert!(bench.run_until(|b| b.state() == State::Idle, 1_000));
    bench.run_for(Duration::from_millis(300));
    bench
}

fn continue_job(bench: &mut Bench, workpiece: Option<[f64; 3]>, references: Vec<[f64; 2]>) {
    let line = row(bench).unwrap().restart_line.unwrap();
    bench.app(Message::ContinueJob {
        job_id: id(),
        line,
        workpiece: workpiece.map(|v| v.map(Millimetres)),
        references: references.into_iter().map(|r| r.map(Millimetres)).collect(),
        tool: None,
    });
}

fn homed(bench: &Bench) -> bool {
    matches!(bench.status(), Message::Status { homed: true, .. })
}

#[test]
fn a_crash_at_rest_proves_the_position_because_homing_is_read_before_the_first_position() {
    // The head stands where it was stored and not at machine zero: nothing is asked. This holds
    // only when `$22` is read before the first machine position (the proof needs it).
    let stopped = [-40.0, -30.0, -1.0];
    let text = mill_text();
    let mut bench = restarted(&text, JobMode::Spindle, stopped, stopped);
    let shown = row(&bench).unwrap();
    assert_eq!(shown.restart_cause, None, "{shown:?}");
    let mark = bench.sim.lines.len();
    continue_job(&mut bench, None, Vec::new());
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
    // The entry: the lift in work coordinates to the highest rapid Z of the job, no `G53`.
    let at = lines.iter().position(|l| l == "M5").unwrap();
    assert_eq!(lines[at..at + 4], ["M5", "M9", "G21G90G17G94", "G0Z5.000"]);
    assert!(lines.iter().all(|l| !l.contains("G53")), "{lines:?}");
    assert!(lines.contains(&"G4P2".to_owned()), "{lines:?}");
    assert!(!homed(&bench), "Position is your word: never homed");
    assert_eq!(row(&bench), None, "a completed continue leaves no row");
}

#[test]
fn a_head_that_moved_on_after_the_crash_needs_the_workpiece_confirm() {
    let text = mill_text();
    let mut bench = restarted(
        &text,
        JobMode::Spindle,
        [-40.0, -30.0, -1.0],
        [-55.0, -30.0, -1.0],
    );
    assert_eq!(
        row(&bench).unwrap().restart_cause.as_deref(),
        Some("Position unknown")
    );
    let mark = bench.sim.lines.len();
    continue_job(&mut bench, None, Vec::new());
    assert_eq!(bench.state(), State::Idle);
    assert_eq!(bench.sim.lines.len(), mark, "nothing was sent");
    // The owner confirms the controller's offset: the job goes on, the retract is a work move.
    continue_job(&mut bench, Some([0.0; 3]), Vec::new());
    assert!(bench.run_until(|b| matches!(b.state(), State::Done { .. }), 9_000));
    assert_eq!(bench.sim.faults, Vec::<String>::new());
    let lines = &bench.sim.lines[mark..];
    assert!(lines.contains(&"G0Z5.000".to_owned()), "{lines:?}");
    assert!(lines.iter().all(|l| !l.contains("G53")), "{lines:?}");
    assert!(!homed(&bench));
}

#[test]
fn a_laser_without_homing_burns_on_at_the_confirmed_point_and_writes_no_offset() {
    let text = laser_text();
    // The board counts from where it stands now: the head is on the reference point, 1.5 mm
    // right and 0.75 mm below where the job burned it, in a frame the stored position knows
    // nothing of.
    let on_the_point = [-98.5, -50.75, 0.0];
    let mut bench = restarted(&text, JobMode::Laser, [-60.0, -10.0, 0.0], on_the_point);
    let shown = row(&bench).unwrap();
    assert_eq!(shown.restart_cause.as_deref(), Some("Position unknown"));
    assert_eq!(
        shown.reference,
        Some([Millimetres(-100.0), Millimetres(-50.0)])
    );
    let line = shown.restart_line.unwrap();
    let before = (bench.sim.config.wco, bench.sim.systems, bench.sim.g92);
    let mark = bench.sim.lines.len();
    continue_job(&mut bench, None, vec![[-98.5, -50.75]]);
    assert_eq!(bench.state(), State::Running);
    assert!(bench.run_until(|b| matches!(b.state(), State::Done { .. }), 9_000));
    assert_eq!(bench.sim.faults, Vec::<String>::new());
    let lines = &bench.sim.lines[mark..];
    // The first line burned after the entry lies at the confirmed point, moved by the shift.
    let k = f64::from(line) - 5.0;
    let first = format!(
        "G1X{:.3}Y{:.3}F1000S500",
        -100.0 + k + 1.0 + 1.5,
        -50.0 + k + 1.0 - 0.75
    );
    assert!(lines.contains(&first), "{first}: {lines:?}");
    for word in ["G10", "G92", "G54", "G53", "G28.1", "G30.1"] {
        assert!(lines.iter().all(|l| !l.contains(word)), "{word}: {lines:?}");
    }
    assert_eq!(
        before,
        (bench.sim.config.wco, bench.sim.systems, bench.sim.g92)
    );
    assert!(!homed(&bench));
}
