//! `specs/x0k2-continue-job` criteria 40 and 41 against the GRBL simulator: a mill job that cut its
//! two reference spots first, interrupted before a planned tool change, continued with both
//! points confirmed on the turned and moved workpiece. Every work-coordinate move after the entry
//! (the cuts, the stop at the change position, the return to the cut) lies within 0.01 mm of the map; the
//! `G53` lines and every Z word are the job's own; nothing is written to the controller. A Z
//! offset written while the points are confirmed is the new Z reference (no refusal).
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Duration;

use common::grbl_bench::{Bench, PORT};
use common::grbl_sim::SimConfig;
use curvyo_connector_core::change_guide::{ChangePlan, PlannedChange, PlannedHold, Row};
use curvyo_connector_core::{
    Dialect, Entry, Item, JobMap, JobMode, ListEntry, MapOperation, Message, Millimetres, Rigid,
    State, StopPoint,
};
use curvyo_connector_io::grbl::{GrblController, Timing};
use sha2::{Digest, Sha256};
use uuid::Uuid;

/// The centres of the two spots (work XY, the offset is zero): 80 mm apart.
const P1: [f64; 2] = [-120.0, -100.0];
const P2: [f64; 2] = [-40.0, -100.0];

fn id() -> Uuid {
    Uuid::from_u128(0x79)
}

struct Job {
    text: String,
    map: JobMap,
    plan: ChangePlan,
    /// The first pass of tool 1 and the lines of the change.
    pass: u32,
}

/// The preamble, the two spots on lines 6 to 11, one pass of tool 1, a change to tool 2 (the hand sets Z) with
/// a return to the cut in work coordinates, then a pass of tool 2. The simulator does not model the
/// probe, so the change has no G38.2: the return's turned XY is checked, the probe is not.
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
    for c in [P1, P2] {
        push(format!("G0 X{} Y{}", c[0], c[1]));
        push("G1 Z-0.3 F300".into());
        push("G0 Z-1".into());
    }
    let pass = push("G0 X-100 Y-20".into()) + 1;
    push("G1 Z-3 F300".into());
    for k in 0..30 {
        push(format!("G1 X{} Y-{} F800", -100 - k, 20 + k));
    }
    for line in ["G0 Z-1", "M5", "G53 G0 Z-5", "G53 G0 X-10 Y-20"] {
        push(line.to_owned());
    }
    let hold = push("M0".into());
    for line in ["G53 G0 Z-5", "G0 Z-1", "G0 X-70 Y-60", "M3 S9000", "G4 P2"] {
        push(line.to_owned());
    }
    let second = push("G0 Z-1".into()) + 2;
    push("G0 X-60 Y-80".into());
    push("G1 Z-3 F300".into());
    for k in 0..10 {
        push(format!("G1 X{} Y-{} F800", -60 - k, 80 + k));
    }
    push("M5".into());
    Job {
        text,
        pass,
        map: JobMap {
            references: Some([P1, P2].map(|p| p.map(Millimetres))),
            marks: Some([6, 11]),
            operations: vec![
                MapOperation {
                    name: "Profile".into(),
                    tool: 1,
                    passes: vec![pass],
                },
                MapOperation {
                    name: "Pocket".into(),
                    tool: 2,
                    passes: vec![second],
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

fn item(job: &Job, acked: u32, turn: Option<Rigid>) -> Item {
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
            turn,
            references: Default::default(),
            interrupted_at: Some(acked),
            interrupt_cause: None,
            stop: Some(StopPoint {
                machine_position: Some([-110.0, -30.0, -3.0].map(Millimetres)),
                work_offset: Some([0.0; 3].map(Millimetres)),
                run_from: 1,
                exact: true,
                length: None,
            }),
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
        override_reports: true,
        ..SimConfig::default()
    }
}

fn row(bench: &Bench) -> Option<ListEntry> {
    match bench.machine.job_list() {
        Message::JobList { waiting, .. } => waiting.into_iter().find(|e| e.position == 0),
        _ => None,
    }
}

/// The move of the workpiece: a turn of `degrees` about the machine origin, then `t`.
fn moved(degrees: f64, t: [f64; 2], p: [f64; 2]) -> [f64; 2] {
    let a = degrees * (core::f64::consts::PI / 180.0);
    [
        libm::cos(a) * p[0] - libm::sin(a) * p[1] + t[0],
        libm::sin(a) * p[0] + libm::cos(a) * p[1] + t[1],
    ]
}

fn word(line: &str, c: char) -> Option<f64> {
    let at = line.find(c)? + 1;
    let end = line[at..]
        .find(|ch: char| ch.is_ascii_alphabetic())
        .map_or(line.len(), |e| at + e);
    line[at..end].trim().parse::<f64>().ok()
}

fn place(bench: &mut Bench, at: [f64; 2]) {
    bench.sim.pos = [at[0], at[1], 0.0];
    bench.sim.planned = bench.sim.pos;
    assert!(bench.run_until(
        |b| matches!(
            b.status(),
            Message::Status { machine_position: Some(p), .. }
                if (p[0].0 - at[0]).abs() < 0.01 && (p[1].0 - at[1]).abs() < 0.01
        ),
        1_000
    ));
}

fn homed_bench(job: &Job, acked: u32) -> Bench {
    homed_bench_turned(job, acked, None)
}

fn homed_bench_turned(job: &Job, acked: u32, turn: Option<Rigid>) -> Bench {
    let mut bench = Bench::new(config());
    bench.ctrl =
        GrblController::new(PORT, 115_200, Timing::default(), Duration::ZERO).with_spindle(true);
    assert!(bench.run_until(|b| b.state() != State::NoController, 1_000));
    bench.app(Message::Unlock);
    assert!(bench.run_until(|b| b.state() == State::Idle, 500));
    bench.machine.restore(vec![item(job, acked, turn)]);
    bench.app(Message::Home);
    assert!(bench.run_until(|b| b.state() == State::Idle, 600));
    bench.run_for(Duration::from_millis(300));
    bench
}

#[test]
fn c40_a_mill_entry_shows_the_spots_as_its_two_reference_points() {
    let job = job();
    let bench = homed_bench(&job, job.pass + 20);
    let shown = row(&bench).unwrap();
    assert_eq!(shown.restart_cause, None, "{shown:?}");
    assert_eq!(
        shown.references.map(|p| p.map(|p| [p[0].0, p[1].0])),
        [Some(P1), Some(P2)],
        "the spots' centres, without a press"
    );
    assert_eq!(shown.reference, None, "the one point is the laser's");
    assert!(shown.run_offset.is_some());
}

#[test]
fn c40_c41_a_turned_mill_remainder_keeps_g53_and_z_and_turns_the_plate_and_the_return() {
    let job = job();
    let mut bench = homed_bench(&job, job.pass + 20);
    let shown = row(&bench).unwrap();
    let line = shown.restart_line.unwrap();
    assert!(line > 11, "{line}");
    let (degrees, shift) = (2.5, [6.0, -4.0]);
    let q = [P1, P2].map(|p| moved(degrees, shift, p));
    place(&mut bench, q[1]);
    // The Z offset written in the Jog tab while the step is open is the new Z reference.
    bench.sim.config.wco[2] += 0.4;
    bench.run_for(Duration::from_millis(400));
    let offsets = (bench.sim.config.wco, bench.sim.systems, bench.sim.g92);
    let mark = bench.sim.lines.len();
    bench.app(Message::ContinueJob {
        job_id: id(),
        line,
        workpiece: None,
        references: q.map(|p| p.map(Millimetres)).to_vec(),
        tool: None,
    });
    assert_eq!(bench.state(), State::Running, "{:?}", bench.detail());
    // The job holds at the change's `M0`; the lines up to there are the pass.
    assert!(bench.run_until(|b| b.state() == State::Paused, 12_000));
    bench.run_for(Duration::from_millis(3_000));
    bench.app(Message::ConfirmChangeRow { row: Row::Release });
    bench.app(Message::Resume { skip_addons: false });
    let finished = bench.run_until(|b| matches!(b.state(), State::Done { .. }), 12_000);
    assert!(
        finished,
        "{:?} {:?} {:?}",
        bench.state(),
        bench.status(),
        (bench.sim.lines.len() - mark, bench.sim.spindle)
    );
    assert_eq!(bench.sim.faults, Vec::<String>::new());
    let sent: Vec<String> = bench.sim.lines[mark..].to_vec();
    // Every work-coordinate XY move of the remainder: the cuts, the plate's `G0 X-70 Y-60` and the
    // return of tool 2.
    let want: Vec<[f64; 2]> = job
        .text
        .lines()
        .skip(usize::try_from(line - 1).unwrap())
        .filter(|l| !l.contains("G53") && l.contains(" X") && l.contains(" Y"))
        .map(|l| {
            moved(
                degrees,
                shift,
                [word(l, 'X').unwrap(), word(l, 'Y').unwrap()],
            )
        })
        .collect();
    let got: Vec<[f64; 2]> = sent
        .iter()
        .filter(|l| !l.contains("G53") && l.contains('X') && l.contains('Y'))
        .filter(|l| l.starts_with("G0X") || l.starts_with("G1X"))
        .map(|l| [word(l, 'X').unwrap(), word(l, 'Y').unwrap()])
        .collect();
    let plate = moved(degrees, shift, [-70.0, -60.0]);
    assert!(
        got.iter()
            .any(|g| (g[0] - plate[0]).abs() < 0.01 && (g[1] - plate[1]).abs() < 0.01),
        "the return to the cut is turned: {got:?}"
    );
    assert!(
        got.len() >= want.len(),
        "{} {} {:?} {:?}",
        got.len(),
        want.len(),
        bench.state(),
        bench.sim.faults
    );
    for w in &want {
        assert!(
            got.iter()
                .any(|g| (g[0] - w[0]).abs() < 0.01 && (g[1] - w[1]).abs() < 0.01),
            "{w:?} not on the map in {got:?}"
        );
    }
    // The reverse: nothing XY was sent unturned. Every work move after the entry is a turned
    // point of the job or the entry's own start.
    let entry_start = moved(degrees, shift, [-100.0, -20.0]);
    for g in &got {
        let known = want
            .iter()
            .chain(std::iter::once(&entry_start))
            .any(|w| (g[0] - w[0]).abs() < 0.01 && (g[1] - w[1]).abs() < 0.01);
        assert!(known, "{g:?} is not a turned point of the job");
    }
    // The machine's own positions are the job's own words.
    assert!(sent.iter().any(|l| l == "G53G0X-10Y-20"), "{sent:?}");
    assert!(sent.iter().any(|l| l == "G53G0Z-5.000"), "{sent:?}");
    // No Z word changed: the pass and the probe's own.
    for z in ["G1Z-3F300", "G0Z-1"] {
        assert!(sent.iter().any(|l| l.contains(z)), "{z} in {sent:?}");
    }
    assert_eq!(
        offsets.1, bench.sim.systems,
        "nothing is written to the controller's systems"
    );
    assert_eq!(offsets.2, bench.sim.g92);
}

#[test]
fn c40_one_point_is_no_turn_for_a_mill_whose_entry_has_the_pair() {
    let job = job();
    let mut bench = homed_bench(&job, job.pass + 20);
    let line = row(&bench).unwrap().restart_line.unwrap();
    bench.app(Message::ContinueJob {
        job_id: id(),
        line,
        workpiece: None,
        references: vec![[Millimetres(-120.0), Millimetres(-100.0)]],
        tool: None,
    });
    assert_ne!(
        bench.state(),
        State::Running,
        "one point is no turn for a mill"
    );
}

#[test]
fn c40_a_second_stop_of_a_turned_mill_applies_the_stored_turn_again_without_confirms() {
    let job = job();
    let (degrees, shift) = (2.5, [6.0, -4.0]);
    let q = [P1, P2].map(|p| moved(degrees, shift, p).map(Millimetres));
    let stored = Rigid::from_points([P1, P2].map(|p| p.map(Millimetres)), q).unwrap();
    let mut bench = homed_bench_turned(&job, job.pass + 20, Some(stored));
    let line = row(&bench).unwrap().restart_line.unwrap();
    let mark = bench.sim.lines.len();
    bench.app(Message::ContinueJob {
        job_id: id(),
        line,
        workpiece: None,
        references: vec![],
        tool: None,
    });
    assert_eq!(bench.state(), State::Running, "{:?}", bench.detail());
    assert!(bench.run_until(|b| b.state() == State::Paused, 12_000));
    let sent: Vec<String> = bench.sim.lines[mark..].to_vec();
    let plate = moved(degrees, shift, [-100.0, -20.0]);
    let points: Vec<[f64; 2]> = sent
        .iter()
        .filter(|l| l.starts_with("G0X") || l.starts_with("G1X"))
        .filter_map(|l| Some([word(l, 'X')?, word(l, 'Y')?]))
        .collect();
    assert!(
        points
            .iter()
            .any(|p| (p[0] - plate[0]).abs() < 0.01 && (p[1] - plate[1]).abs() < 0.01),
        "the stored turn is applied again: {sent:?}"
    );
}
