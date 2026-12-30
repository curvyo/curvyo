//! `specs/bkdk-canonical-machine-interface` S1b-C26 against the GRBL simulator: a canonical mill job
//! (the two-tool job of S1-C24, placed inside the simulator's travel) whose machine holds a described tool change (a plate, so `G53` moves and a probe) is run on the
//! virtual GRBL, stopped at every output line, and what Continue offers is what the same job sent as
//! dialect text offers, except inside a change, where it is the stop at the change (S1-C24). A
//! refused `ContinueJob` carries its reason (the answers the bench collects).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::format_push_string
)]

mod common;

use std::time::Duration;

use common::grbl_bench::{Bench, PORT};
use common::grbl_sim::SimConfig;
use curvyo_connector_core::canonical::{CanonicalFacts, Family, StoredConfig};
use curvyo_connector_core::{
    Dialect, Event, JobKind, JobMap, JobMode, Machine, MapOperation, Message, Options, State,
    machine_config,
};
use curvyo_connector_io::grbl::{GrblController, Timing};
use serde_json::json;
use sha2::{Digest, Sha256};
use uuid::Uuid;

/// Two tools with three passes of twenty moves each: the canonical text and the canonical line each
/// pass starts on (the job of slice 1's S1-C24 check, `canonical_continue_bkdk.rs`).
fn two_tool_job() -> (String, Vec<Vec<u32>>) {
    let mut text = String::from("(curvyo canonical 1 spindle)\nG21 G90 G17 G94\n");
    let mut line = 2_u32;
    let mut passes = Vec::new();
    for tool in 1..=2 {
        text.push_str(&format!("T{tool} M6\nM3 S12000\n"));
        line += 2;
        let mut starts = Vec::new();
        for pass in 0..3 {
            let y = tool * 20 + pass * 2;
            text.push_str(&format!("G0 Z5\nG0 X-10 Y-{y}\nG1 Z-1 F300\n"));
            starts.push(line + 2);
            line += 3;
            for i in 1..=20 {
                text.push_str(&format!("G1 X-{} Y-{y} F600\n", 10 + i));
                line += 1;
            }
        }
        text.push_str("G0 Z5\n");
        line += 1;
        passes.push(starts);
    }
    text.push_str("M5\nM2\n");
    (text, passes)
}

fn id() -> Uuid {
    Uuid::from_u128(0xc26)
}

fn sha(text: &str) -> String {
    use std::fmt::Write as _;
    Sha256::digest(text.as_bytes())
        .iter()
        .fold(String::new(), |mut hex, b| {
            let _ = write!(hex, "{b:02x}");
            hex
        })
}

/// The machine's stored config: a plate change (G53 moves, a probe) and the dialect `mill-grbl`.
fn stored() -> StoredConfig {
    let config = json!({"format": 1, "spindle": {
        "dialect": "mill-grbl",
        "change": {
            "safe_z_mm": -5.0,
            "change_at_mm": [-10.0, -10.0],
            "spin_down_s": 3.0,
            "measure": {"plate": {"at_mm": [-100.0, -50.0], "thickness_mm": 10.0}},
            "probe_feed_mm_min": 50.0,
            "max_probe_travel_mm": 45.0,
            "route_mm": []
        }
    }});
    let read = machine_config::read(&config).unwrap();
    let (file, _) = machine_config::file_text(&read).unwrap();
    StoredConfig {
        config: read,
        base: sha(&file),
    }
}

/// The canonical map of the job: two operations, three passes each (canonical lines).
fn canonical_map() -> JobMap {
    let (_, passes) = two_tool_job();
    JobMap {
        operations: passes
            .into_iter()
            .enumerate()
            .map(|(i, passes)| MapOperation {
                name: format!("Op {}", i + 1),
                tool: u32::try_from(i + 1).unwrap(),
                passes,
            })
            .collect(),
        references: None,
        marks: None,
    }
}

fn spoken(mode: JobMode) -> Machine {
    Machine::confirming(Options::default())
        .speaking(Dialect::Gcode, Some(mode))
        .of_family(Family::Grbl)
}

/// What the machine translates `hello_mill.ngc` to with the stored config: the text, its map in
/// output lines and the output lines of the changes.
fn translated() -> (String, JobMap, Vec<(u32, u32)>) {
    let mut m = spoken(JobMode::Spindle);
    m.handle(Event::ControllerConnected);
    m.handle(Event::ControllerFacts(CanonicalFacts {
        family: Family::Grbl,
        s_max: Some(1000),
    }));
    m.set_machine_config(Some(stored()));
    let mut bench = Bench::new(config());
    bench.machine = m;
    submit(&mut bench, true, &two_tool_job().0, None);
    let held = bench.machine.held_job().unwrap().text.to_string();
    let blocks = bench.machine.stored_blocks().remove(0).1;
    (
        held,
        blocks.to_output(&canonical_map()).unwrap(),
        blocks.change_spans(),
    )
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

fn submit(bench: &mut Bench, canonical: bool, text: &str, map: Option<JobMap>) {
    let (dialect, mode) = if canonical {
        (Dialect::Rs274ngc, None)
    } else {
        (Dialect::Gcode, Some(JobMode::Spindle))
    };
    bench.app(Message::SubmitJob {
        job_id: id(),
        name: "two_tools.ngc".into(),
        kind: JobKind::Job,
        dialect,
        mode,
        bytes: text.len() as u64,
        sha256: sha(text),
        step_um: None,
        tools: Vec::new(),
        looped: false,
        replaces: None,
    });
    bench.app(Message::JobChunk {
        job_id: id(),
        index: 0,
        text: text.to_owned(),
    });
    if let Some(map) = map {
        bench.app(Message::SubmitJobMap { job_id: id(), map });
    }
}

/// A homed bench of a mill whose machine holds the config (canonical) or speaks plain G-code.
fn bench(canonical: bool) -> Bench {
    let mut bench = Bench::new(config());
    bench.machine = spoken(JobMode::Spindle);
    bench.ctrl =
        GrblController::new(PORT, 115_200, Timing::default(), Duration::ZERO).with_spindle(true);
    assert!(bench.run_until(|b| b.state() != State::NoController, 1_000));
    bench.apply(Event::ControllerFacts(CanonicalFacts {
        family: Family::Grbl,
        s_max: Some(1000),
    }));
    if canonical {
        bench.machine.set_machine_config(Some(stored()));
    }
    bench.app(Message::Unlock);
    assert!(bench.run_until(|b| b.state() == State::Idle, 500));
    bench.app(Message::Home);
    assert!(bench.run_until(|b| b.state() == State::Idle, 600));
    bench
}

/// What Continue shows of the interrupted row.
#[derive(Debug, PartialEq)]
struct Offer {
    restart_line: Option<u32>,
    cause: Option<String>,
    points: Vec<(u32, Option<String>, Option<u32>, bool)>,
    /// The last line the streamer saw acknowledged when the job stopped.
    interrupted_at: Option<u32>,
}

fn offer(bench: &Bench) -> Option<Offer> {
    let Message::JobList { waiting, .. } = bench.machine.job_list() else {
        panic!("a job list")
    };
    let row = waiting.into_iter().find(|e| e.interrupted_at.is_some())?;
    Some(Offer {
        interrupted_at: row.interrupted_at,
        restart_line: row.restart_line,
        cause: row.restart_cause.clone(),
        points: row
            .entry_points
            .iter()
            .map(|p| (p.line, p.operation.clone(), p.pass, p.after_change))
            .collect(),
    })
}

/// Runs the held job until the controller acknowledged `line` lines (a hold is resumed), stops it
/// and lets the machine settle; `false` when the job ended before that line.
fn run_and_stop(bench: &mut Bench, line: u32, settle: Duration) -> bool {
    bench.app(Message::Start { job_id: id() });
    for _ in 0..20_000 {
        match bench.state() {
            State::Paused => bench.app(Message::Resume { skip_addons: false }),
            State::Done { .. } | State::Idle => return false,
            _ => {}
        }
        if bench.line() >= line {
            break;
        }
        bench.step();
    }
    if bench.line() < line {
        return false;
    }
    // Let the controller work off what it has queued: the planner holds blocks ahead of the line
    // the streamer has seen acknowledged.
    let end = bench.at + settle;
    while bench.at < end && bench.state() == State::Running {
        bench.step();
    }
    if !matches!(bench.state(), State::Running | State::Paused) {
        return false;
    }
    bench.app(Message::Stop);
    assert!(
        bench.run_until(
            |b| matches!(b.state(), State::Idle | State::Done { .. } | State::Alarm),
            20_000
        ),
        "after Stop: {:?}",
        bench.status()
    );
    if matches!(
        bench.state(),
        State::Done {
            result: curvyo_connector_core::JobResult::Completed
        }
    ) {
        return false;
    }
    // A reset while moving locks the controller: unlock and home it again, as the owner does.
    if bench.state() == State::Alarm {
        bench.app(Message::Unlock);
        assert!(bench.run_until(|b| b.state() == State::Idle, 500));
    }
    bench.app(Message::Home);
    assert!(bench.run_until(|b| b.state() == State::Idle, 600));
    bench.run_for(Duration::from_millis(300));
    true
}

/// The job as a bench holds it, stopped after `line` lines.
fn stopped(canonical: bool, line: u32, settle: Duration) -> Option<Bench> {
    let (text, map, _) = translated();
    let mut b = bench(canonical);
    if canonical {
        submit(&mut b, true, &two_tool_job().0, Some(canonical_map()));
    } else {
        submit(&mut b, false, &text, Some(map));
    }
    run_and_stop(&mut b, line, settle).then_some(b)
}

#[test]
fn s1b_c26_every_stop_offers_what_the_dialect_job_offers_and_a_stop_in_a_change_is_a_stop_at_it() {
    let (text, _, spans) = translated();
    assert!(!spans.is_empty(), "the second tool is a described change");
    let lines = u32::try_from(text.lines().count()).unwrap();
    let (mut offered, mut compared, mut in_change) = (0, 0, 0);
    let mut reached = Vec::new();
    for line in 1..=lines {
        let settle = Duration::from_millis(150);
        let (canonical, dialect) = (stopped(true, line, settle), stopped(false, line, settle));
        // the two ran alike: both reached the line or neither did
        assert_eq!(canonical.is_some(), dialect.is_some(), "line {line}");
        let (Some(canonical), Some(dialect)) = (canonical, dialect) else {
            continue;
        };
        reached.push(line);
        let (canonical, dialect) = (offer(&canonical), offer(&dialect));
        let Some(canonical) = canonical else {
            panic!("line {line}: no interrupted row");
        };
        if canonical.cause.as_deref() == Some("Stopped at a tool change") {
            // a stop in a change is a stop at it: nothing of the tool before it is released
            assert!(canonical.points.is_empty(), "line {line}: {canonical:?}");
            // the controller may have been in the change: lines of it were acknowledged and the
            // line it had executed is not past it
            let (acked, at) = (
                canonical.interrupted_at.unwrap(),
                canonical.restart_line.unwrap(),
            );
            assert!(
                spans
                    .iter()
                    .any(|&(first, last)| first <= acked && at <= last),
                "line {line}: {canonical:?} is not in {spans:?}"
            );
            // the restart is before the change (S1-C24, R2): an interrupted change is never done
            assert!(
                spans.iter().any(|&(first, _)| at <= first),
                "line {line}: restart {at} is not before the change {spans:?}"
            );
            // the dialect job offers today's restart, the last pass start before the stop; the
            // canonical restart is at the change, never before that line (an earlier pass is not
            // cut again) and never inside the change
            let dialect = dialect.as_ref().expect("the dialect job's row");
            assert!(
                dialect.restart_line.is_none_or(|d| d <= at),
                "line {line}: {canonical:?} against {dialect:?}"
            );
            in_change += 1;
        } else {
            let mut dialect = dialect;
            // the acknowledged line is the streamer's, the same on both
            assert_eq!(
                Some(&canonical),
                dialect.as_mut().map(|d| &*d),
                "stopped at line {line}"
            );
            compared += 1;
        }
        offered += usize::from(!canonical.points.is_empty());
    }
    // every output line was run to, the last one too: the lines reached are 1..=lines, and each
    // was compared with the dialect job or is a stop in a change
    let last = *reached.last().expect("some line is reached");
    assert_eq!(
        reached,
        (1..=last).collect::<Vec<_>>(),
        "a line was skipped between the first and the last stop"
    );
    assert!(last == lines, "the stops end at {last} of {lines} lines");
    assert_eq!(compared + in_change, reached.len(), "every line is judged");
    assert!(in_change > 0, "a stop inside a change is exercised");
    assert!(
        compared > 5,
        "lines compared with the dialect job: {compared}"
    );
    assert!(offered > 0, "entries are offered: {offered}");
}

/// A refused `ContinueJob` carries its reason to the requester (the bench keeps every answer): a stop
/// before the first pass has only the head position to restart from, and says so.
#[test]
fn s1b_c26_a_refused_continue_says_why() {
    let mut b = stopped(true, 3, Duration::ZERO).expect("the job reaches line 3");
    let row = offer(&b).unwrap();
    assert_eq!(
        row.cause.as_deref(),
        Some("Starts at the head position"),
        "{row:?}"
    );
    let at = row.restart_line.unwrap();
    b.answers.clear();
    b.app(Message::ContinueJob {
        job_id: id(),
        line: at,
        workpiece: None,
        references: Vec::new(),
        tool: None,
    });
    let said: Vec<&Message> = b
        .answers
        .iter()
        .filter(|m| matches!(m, Message::Error { .. }))
        .collect();
    let [Message::Error { message, .. }] = said.as_slice() else {
        panic!("one refusal with its reason: {:?}", b.answers)
    };
    assert_eq!(message, "Starts at the head position");
    assert!(offer(&b).is_some(), "the interrupted job stays listed");
}

/// Runs a bench to its end after a continue, a pause resumed; the bytes the simulator got meanwhile.
fn continued(b: &mut Bench, line: u32) -> String {
    let mark = b.sim.log.len();
    b.app(Message::ContinueJob {
        job_id: id(),
        line,
        workpiece: None,
        references: Vec::new(),
        tool: None,
    });
    let errors: Vec<&Message> = b
        .answers
        .iter()
        .filter(|m| matches!(m, Message::Error { .. }))
        .collect();
    assert_eq!(b.state(), State::Running, "line {line} errors {errors:?}");
    for _ in 0..20_000 {
        match b.state() {
            State::Paused => b.app(Message::Resume { skip_addons: false }),
            State::Done { .. } => break,
            _ => b.step(),
        }
    }
    assert_eq!(
        b.state(),
        State::Done {
            result: curvyo_connector_core::JobResult::Completed
        }
    );
    assert_eq!(b.sim.faults, Vec::<String>::new());
    b.lines_after(mark)
}

/// Continue at every entry a canonical job offers streams on to the end with no fault, and the
/// state rebuilt at the entry is the dialect job's: the same bytes follow the same stop (S1-C24).
#[test]
fn s1b_c26_continue_at_an_offered_pass_runs_on_to_the_end() {
    let (text, _, _) = translated();
    let lines = u32::try_from(text.lines().count()).unwrap();
    let settle = Duration::from_millis(300);
    // the last stop that offers an entry: the most passes behind it (outside a change, where the
    // dialect job offers the same)
    let (stop, entries) = (10..=lines)
        .rev()
        .find_map(|line| {
            let b = stopped(true, line, settle)?;
            let entries: Vec<u32> = offer(&b)?.points.iter().map(|p| p.0).collect();
            (!entries.is_empty()).then_some((line, entries))
        })
        .expect("some stop offers an entry");
    let dialect_offers: Vec<u32> =
        offer(&stopped(false, stop, settle).expect("the dialect job stops too"))
            .expect("the dialect job's row")
            .points
            .iter()
            .map(|p| p.0)
            .collect();
    for line in entries {
        assert!(
            dialect_offers.contains(&line),
            "entry {line} of the stop at {stop}: the dialect job offers {dialect_offers:?}"
        );
        let mut canonical = stopped(true, stop, settle).expect("the canonical job stops again");
        let mut dialect = stopped(false, stop, settle).expect("the dialect job stops again");
        let canonical_bytes = continued(&mut canonical, line);
        let dialect_bytes = continued(&mut dialect, line);
        assert_ne!(canonical_bytes, "", "entry {line}");
        assert_eq!(
            canonical_bytes, dialect_bytes,
            "entry {line} of the stop at {stop}: the rebuilt state and the rest"
        );
    }
}
