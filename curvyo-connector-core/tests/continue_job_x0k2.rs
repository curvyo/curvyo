//! Continue job, slice 1 (`specs/x0k2-continue-job` criteria 2 to 10; adrs X1 to X5): the entry
//! points the connector releases for a mill job with a job map, the scoped rebuild that releases
//! them after a probed change, the stored map and plan, and `ContinueJob` with the entry of
//! `restart::mill_entry` at the chosen point.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::unnecessary_wraps)]

mod common;

use std::fmt::Write as _;
use std::sync::Arc;

use common::sha256_hex;
use curvyo_connector_core::change_guide::{ChangePlan, PlannedChange, PlannedHold, Row};
use curvyo_connector_core::{
    ControllerCommand, Dialect, Entry, EntryKind, EntryPoint, ErrorCode, Event, Item, JobMap,
    JobMode, ListEntry, ListLog, Machine, MapOperation, Message, Millimetres, Options, Output,
    Peer, Role, StopPoint, restore,
};
use uuid::Uuid;

/// The text of a job of three operations: Pocket (T1, 3 passes) and Profile (T1, 2 passes), a
/// probed tool change, Drill (T2, 2 passes); each pass is a plunge and 40 cuts.
struct Job {
    text: String,
    map: JobMap,
    plan: ChangePlan,
    /// The line of the change's `M0`.
    hold: u32,
}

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
    let operation = |push: &mut dyn FnMut(String) -> u32, name: &str, tool, depths: &[u32]| {
        let passes = depths
            .iter()
            .map(|d| {
                push("G0 Z5".into());
                push(format!("G0 X{} Y10", 10 * d));
                let start = push(format!("G1 Z-{d} F300"));
                for k in 0..40 {
                    push(format!("G1 X{} Y{} F800", 10 * d + k, 10 + k));
                }
                start
            })
            .collect();
        MapOperation {
            name: name.to_owned(),
            tool,
            passes,
        }
    };
    let pocket = operation(&mut push, "Pocket 2", 1, &[1, 2, 3]);
    let profile = operation(&mut push, "Profile", 1, &[4, 5]);
    for line in ["M5", "G53 G0 Z-5", "G53 G0 X-10 Y-20"] {
        push(line.to_owned());
    }
    let hold = push("M0".into());
    for line in [
        "G91 G38.2 Z-45 F50",
        "G90",
        "G10 L20 P0 Z12.5",
        "G53 G0 Z-5",
        "G0 Z5",
        "G0 X10 Y10",
        "M3 S9000",
        "G4 P2",
    ] {
        push(line.to_owned());
    }
    let drill = operation(&mut push, "Drill", 2, &[6, 7]);
    push("M5".into());
    Job {
        text,
        map: JobMap {
            references: None,
            marks: None,
            operations: vec![pocket, profile, drill],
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
        hold,
    }
}

fn id() -> Uuid {
    Uuid::from_u128(7)
}

fn mm(v: [f64; 3]) -> Option<[Millimetres; 3]> {
    Some(v.map(Millimetres))
}

fn entry(text: &str, acked: u32, mode: JobMode) -> Entry {
    Entry {
        job_id: id(),
        name: "parts.nc".into(),
        lines: u32::try_from(text.lines().count()).unwrap(),
        bytes: text.len() as u64,
        sha256: sha256_hex(text),
        dialect: Dialect::Gcode,
        mode: Some(mode),
        sent_by: "Laptop".into(),
        run_next_by: None,
        map: None,
        change_plan: None,
        run_offset: None,
        turn: None,
        references: Default::default(),
        interrupted_at: Some(acked),
        stop: Some(StopPoint {
            machine_position: mm([-100.0, -100.0, -5.0]),
            work_offset: mm([0.0; 3]),
            run_from: 1,
            exact: true,
            length: None,
        }),
        interrupt_cause: None,
    }
}

fn owner() -> Peer {
    Peer::new("Laptop", Role::Owner)
}

fn send(m: &mut Machine, message: Message) -> Output {
    m.handle(Event::Message(message, owner()))
}

fn error_of(out: &Output) -> Option<(ErrorCode, String)> {
    out.messages.iter().find_map(|m| match m {
        Message::Error { code, message } => Some((*code, message.clone())),
        _ => None,
    })
}

/// A homed machine with `job` interrupted at `acked`; its map and plan submitted when asked.
fn interrupted(job: &Job, acked: u32, (map, plan): (bool, bool)) -> Machine {
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    // The map comes with the stored entry: a map is submitted for a held or waiting job only.
    let mut stored = entry(&job.text, acked, JobMode::Spindle);
    stored.map = map.then(|| job.map.clone());
    m.restore(vec![Item {
        entry: stored,
        text: Arc::from(job.text.as_str()),
    }]);
    if plan {
        let out = send(
            &mut m,
            Message::SubmitChangePlan {
                job_id: id(),
                plan: job.plan.clone(),
            },
        );
        assert_eq!(error_of(&out), None);
    }
    m.handle(Event::MachinePosition {
        machine: mm([-100.0, -100.0, -5.0]),
        offset: mm([0.0; 3]),
    });
    m.handle(Event::Homed);
    m
}

fn shown(m: &Machine) -> ListEntry {
    match m.job_list() {
        Message::JobList { waiting, .. } => waiting.into_iter().next().unwrap(),
        other => panic!("{other:?}"),
    }
}

fn lines(points: &[EntryPoint]) -> Vec<u32> {
    points.iter().map(|p| p.line).collect()
}

fn names(points: &[EntryPoint]) -> Vec<(String, u32, u32)> {
    points
        .iter()
        .map(|p| {
            (
                p.operation.clone().unwrap(),
                p.pass.unwrap(),
                p.passes.unwrap(),
            )
        })
        .collect()
}

#[test]
fn the_proposal_is_the_start_of_the_running_pass_and_earlier_goes_back_pass_by_pass() {
    let job = job();
    let pocket = &job.map.operations[0].passes;
    // 30 cuts into pass 3: today's restart line lies 15 lines back, still inside pass 3.
    let m = interrupted(&job, pocket[2] + 30, (true, true));
    let e = shown(&m);
    assert_eq!(lines(&e.entry_points), [pocket[2], pocket[1], pocket[0]]);
    assert_eq!(e.restart_line, Some(pocket[2]));
    assert_eq!(e.restart_cause, None);
    assert_eq!(
        names(&e.entry_points),
        [
            ("Pocket 2".into(), 3, 3),
            ("Pocket 2".into(), 2, 3),
            ("Pocket 2".into(), 1, 3)
        ]
    );
    // The marker is the work XY the move to the entry goes to.
    assert_eq!(e.entry_points[0].at, [Millimetres(30.0), Millimetres(10.0)]);
    // Not later than today's restart line.
    assert!(e.entry_points[0].line <= pocket[2] + 30 - 15);
}

#[test]
fn earlier_continues_with_the_first_point_of_each_earlier_operation_of_the_same_tool() {
    let job = job();
    let (pocket, profile) = (&job.map.operations[0].passes, &job.map.operations[1].passes);
    let e = shown(&interrupted(&job, profile[1] + 30, (true, true)));
    assert_eq!(lines(&e.entry_points), [profile[1], profile[0], pocket[0]]);
    assert_eq!(e.entry_points[2].operation.as_deref(), Some("Pocket 2"));
}

#[test]
fn earlier_never_crosses_a_tool_change_and_the_rebuild_after_a_probe_is_released() {
    let job = job();
    let drill = &job.map.operations[2].passes;
    let m = interrupted(&job, drill[1] + 30, (true, true));
    let e = shown(&m);
    assert_eq!(lines(&e.entry_points), [drill[1], drill[0]]);
    assert_eq!(e.restart_cause, None);
    // Earlier ends at the first cut of this tool: a change precedes the earliest point only.
    let after: Vec<bool> = e.entry_points.iter().map(|p| p.after_change).collect();
    assert_eq!(after, [false, true]);
    let first_tool = shown(&interrupted(
        &job,
        job.map.operations[0].passes[2] + 30,
        (true, true),
    ));
    assert!(first_tool.entry_points.iter().all(|p| !p.after_change));
    // Without a map the strict rebuild still refuses the probed change's words.
    let strict = shown(&interrupted(&job, drill[1] + 30, (false, true)));
    assert_eq!(strict.entry_points, []);
    assert!(
        strict
            .restart_cause
            .as_deref()
            .is_some_and(|c| c.contains("G53")),
        "{:?}",
        strict.restart_cause
    );
}

#[test]
fn a_stop_between_the_ceiling_and_the_last_line_at_a_change_names_the_change() {
    let job = job();
    let drill = &job.map.operations[2].passes;
    for acked in [job.hold + 3, drill[0] + 3] {
        let e = shown(&interrupted(&job, acked, (true, true)));
        assert!(e.entry_points.is_empty(), "acked {acked}");
        assert_eq!(
            e.restart_cause.as_deref(),
            Some("Stopped at a tool change"),
            "acked {acked}"
        );
        assert!(e.restart_line.is_some());
    }
    // A stop well inside the run before the change is no stop at a change.
    let before = job.map.operations[1].passes[1] + 30;
    assert_eq!(
        shown(&interrupted(&job, before, (true, true))).restart_cause,
        None
    );
}

#[test]
fn a_job_without_a_map_has_one_entry_and_no_earlier() {
    let job = job();
    let pocket = &job.map.operations[0].passes;
    let acked = pocket[2] + 30;
    let e = shown(&interrupted(&job, acked, (false, false)));
    assert_eq!(e.entry_points.len(), 1);
    assert_eq!(e.entry_points[0].line, acked - 15, "today's rule");
    assert_eq!(e.entry_points[0].operation, None);
    assert_eq!(e.restart_cause, None);
    // A laser job keeps the exact line whatever a map would say, and takes none when waiting.
    let mut stored = entry(&job.text, acked, JobMode::Laser);
    stored.map = Some(job.map.clone());
    let mut laser = Machine::new(Options::default());
    laser.handle(Event::ControllerConnected);
    laser.restore(vec![Item {
        entry: stored,
        text: Arc::from(job.text.as_str()),
    }]);
    assert_eq!(shown(&laser).entry_points.len(), 1);
    let out = send(&mut waiting(&job, JobMode::Laser), submit(job.map.clone()));
    assert_eq!(error_of(&out).map(|e| e.0), Some(ErrorCode::Malformed));
}

fn submit(map: JobMap) -> Message {
    Message::SubmitJobMap { job_id: id(), map }
}

/// A machine with `job` waiting in its list, never started.
fn waiting(job: &Job, mode: JobMode) -> Machine {
    let mut stored = entry(&job.text, 0, mode);
    stored.interrupted_at = None;
    stored.stop = None;
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    m.restore(vec![Item {
        entry: stored,
        text: Arc::from(job.text.as_str()),
    }]);
    m
}

/// X1: a map is taken once, and only for a held or waiting job.
#[test]
fn a_map_is_refused_for_an_interrupted_job_and_when_one_is_stored() {
    let job = job();
    let mut m = waiting(&job, JobMode::Spindle);
    assert_eq!(error_of(&send(&mut m, submit(job.map.clone()))), None);
    let again = send(&mut m, submit(job.map.clone()));
    assert_eq!(error_of(&again).map(|e| e.0), Some(ErrorCode::WrongState));
    let mut m = interrupted(&job, 100, (false, false));
    let out = send(&mut m, submit(job.map.clone()));
    assert_eq!(error_of(&out).map(|e| e.0), Some(ErrorCode::WrongState));
}

#[test]
fn a_map_that_does_not_fit_the_text_is_malformed() {
    let job = job();
    let mut map = job.map.clone();
    map.operations[2].passes = vec![9999];
    let mut m = waiting(&job, JobMode::Spindle);
    let out = send(&mut m, submit(map));
    assert_eq!(error_of(&out).map(|e| e.0), Some(ErrorCode::Malformed));
    let out = send(
        &mut m,
        Message::SubmitJobMap {
            job_id: Uuid::from_u128(1),
            map: job.map,
        },
    );
    assert_eq!(error_of(&out).map(|e| e.0), Some(ErrorCode::WrongState));
}

fn start_at(out: &Output) -> Option<(u32, Vec<String>)> {
    out.commands.iter().find_map(|c| match c {
        ControllerCommand::StartAt {
            from_line, entry, ..
        } => Some((*from_line, entry.clone())),
        _ => None,
    })
}

#[test]
fn continue_job_at_an_earlier_point_sends_the_mill_entry_sequence_there() {
    let job = job();
    let pocket = &job.map.operations[0].passes;
    let mut m = interrupted(&job, pocket[2] + 30, (true, true));
    let out = send(
        &mut m,
        Message::ContinueJob {
            job_id: id(),
            line: pocket[0],
            workpiece: None,
            references: Vec::new(),
            tool: None,
        },
    );
    assert_eq!(error_of(&out), None);
    let (line, entry) = start_at(&out).expect("the entry goes to the controller");
    assert_eq!(line, pocket[0]);
    assert_eq!(entry[..3], ["M5", "M9", "G21 G90 G17 G94"]);
    assert_eq!(entry[3], "G53 G0 Z-5.000", "the plan's safe Z");
    assert_eq!(
        entry[4], "G1 X10.000 Y10.000 F3000 S0",
        "over the pass at the jog feed"
    );
    assert!(entry.contains(&"S9000 M3".to_owned()));
    assert!(entry.contains(&"G4 P2".to_owned()), "the text's own dwell");
    let descent = entry.iter().position(|l| l.starts_with("G1 Z")).unwrap();
    assert_eq!(
        entry[descent], "G1 Z5.000 F3000",
        "no feed before the first pass"
    );
    assert!(out.list_log.iter().any(|l| matches!(
        l,
        ListLog::Continued {
            line,
            kind: EntryKind::Earlier(2),
            ..
        } if *line == pocket[0]
    )));
}

#[test]
fn continue_job_at_the_proposal_is_the_proposed_kind_and_restart_from_line_is_its_alias() {
    let job = job();
    let pocket = &job.map.operations[0].passes;
    let acked = pocket[2] + 30;
    for alias in [false, true] {
        let mut m = interrupted(&job, acked, (true, true));
        let message = if alias {
            Message::RestartFromLine {
                job_id: id(),
                line: pocket[2],
            }
        } else {
            Message::ContinueJob {
                job_id: id(),
                line: pocket[2],
                workpiece: None,
                references: Vec::new(),
                tool: None,
            }
        };
        let out = send(&mut m, message);
        assert_eq!(error_of(&out), None, "alias {alias}");
        assert_eq!(start_at(&out).unwrap().0, pocket[2]);
        assert!(out.list_log.iter().any(|l| matches!(
            l,
            ListLog::Continued {
                kind: EntryKind::Proposed,
                ..
            }
        )));
    }
    // The alias means the proposed entry only: an earlier line is stale for it.
    let mut m = interrupted(&job, acked, (true, true));
    let out = send(
        &mut m,
        Message::RestartFromLine {
            job_id: id(),
            line: pocket[0],
        },
    );
    assert_eq!(error_of(&out).map(|e| e.0), Some(ErrorCode::WrongState));
    assert!(
        out.messages
            .iter()
            .any(|m| matches!(m, Message::JobList { .. }))
    );
}

#[test]
fn continue_job_refuses_with_the_causes_of_a_restart_in_the_same_order() {
    let job = job();
    let pocket = &job.map.operations[0].passes;
    let acked = pocket[2] + 30;
    // A line that is no released point is stale: the app gets the list as it is.
    let mut m = interrupted(&job, acked, (true, true));
    let out = send(
        &mut m,
        Message::ContinueJob {
            job_id: id(),
            line: pocket[2] + 1,
            workpiece: None,
            references: Vec::new(),
            tool: None,
        },
    );
    assert_eq!(error_of(&out).map(|e| e.0), Some(ErrorCode::WrongState));
    assert!(
        out.messages
            .iter()
            .any(|m| matches!(m, Message::JobList { .. }))
    );
    // The line is not a point of this job at all after the owner asked for another job.
    let out = send(
        &mut m,
        Message::ContinueJob {
            job_id: Uuid::from_u128(5),
            line: 1,
            workpiece: None,
            references: Vec::new(),
            tool: None,
        },
    );
    assert_eq!(error_of(&out).map(|e| e.0), Some(ErrorCode::UnknownJob));
    // Work offset changed comes before anything else the machine says.
    m.handle(Event::MachinePosition {
        machine: mm([-100.0, -100.0, -5.0]),
        offset: mm([5.0, 0.0, 0.0]),
    });
    let out = send(
        &mut m,
        Message::ContinueJob {
            job_id: id(),
            line: pocket[1],
            workpiece: None,
            references: Vec::new(),
            tool: None,
        },
    );
    assert_eq!(
        error_of(&out),
        Some((ErrorCode::WrongState, "Work offset changed".into()))
    );
    // Not homed: a mill retracts in machine coordinates.
    let mut cold = Machine::new(Options::default());
    cold.handle(Event::ControllerConnected);
    cold.restore(vec![Item {
        entry: entry(&job.text, acked, JobMode::Spindle),
        text: Arc::from(job.text.as_str()),
    }]);
    let out = send(
        &mut cold,
        Message::ContinueJob {
            job_id: id(),
            line: acked - 15,
            workpiece: None,
            references: Vec::new(),
            tool: None,
        },
    );
    assert_eq!(error_of(&out).map(|e| e.0), Some(ErrorCode::HomeRequired));
}

#[test]
fn the_map_and_the_plan_are_stored_with_the_entry_and_come_back_after_a_restart() {
    let job = job();
    let pocket = &job.map.operations[0].passes;
    let m = interrupted(&job, pocket[2] + 30, (true, true));
    let stored = m.stored();
    let entry = &stored.waiting[0];
    assert_eq!(entry.map.as_ref(), Some(&job.map));
    assert_eq!(entry.change_plan.as_ref(), Some(&job.plan));
    // The file round-trips and a machine rebuilt from it offers the same points.
    let json = serde_json::to_string(&stored).unwrap();
    let back: curvyo_connector_core::StoredList = serde_json::from_str(&json).unwrap();
    let texts: std::collections::HashMap<Uuid, Arc<str>> =
        [(id(), Arc::from(job.text.as_str()))].into_iter().collect();
    let restored = restore(&back, &texts);
    let mut again = Machine::new(Options::default());
    again.handle(Event::ControllerConnected);
    again.restore(restored.items);
    assert_eq!(shown(&again).entry_points, shown(&m).entry_points);
}

#[test]
fn an_entry_stored_before_this_build_still_loads_without_the_new_fields() {
    let job = job();
    let plain = entry(&job.text, 40, JobMode::Spindle);
    let json = serde_json::to_string(&plain).unwrap();
    assert!(
        !json.contains("\"map\"") && !json.contains("change_plan"),
        "{json}"
    );
    let loaded: Entry = serde_json::from_str(&json).unwrap();
    assert_eq!(loaded.map, None);
    assert_eq!(loaded.change_plan, None);
}

#[test]
fn a_map_submitted_with_a_held_job_survives_its_stop_and_is_stored() {
    let job = job();
    let pocket = &job.map.operations[0].passes;
    let mut m = Machine::new(Options::default()).speaking(Dialect::Gcode, Some(JobMode::Spindle));
    m.handle(Event::ControllerConnected);
    let out = send(
        &mut m,
        Message::SubmitJob {
            job_id: id(),
            name: "parts.nc".into(),
            kind: curvyo_connector_core::JobKind::Job,
            dialect: Dialect::Gcode,
            mode: Some(JobMode::Spindle),
            bytes: job.text.len() as u64,
            sha256: sha256_hex(&job.text),
            step_um: None,
            tools: Vec::new(),
            looped: false,
            replaces: None,
        },
    );
    assert_eq!(error_of(&out), None);
    let out = send(
        &mut m,
        Message::JobChunk {
            job_id: id(),
            index: 0,
            text: job.text.clone(),
        },
    );
    assert_eq!(error_of(&out), None);
    m.handle(Event::MachinePosition {
        machine: mm([-100.0, -100.0, -5.0]),
        offset: mm([0.0; 3]),
    });
    m.handle(Event::Homed);
    for message in [
        Message::SubmitJobMap {
            job_id: id(),
            map: job.map.clone(),
        },
        Message::SubmitChangePlan {
            job_id: id(),
            plan: job.plan.clone(),
        },
        Message::Start { job_id: id() },
    ] {
        assert_eq!(error_of(&send(&mut m, message)), None);
    }
    m.handle(Event::Progress {
        line: pocket[2] + 30,
        elapsed_ms: 1000,
    });
    send(&mut m, Message::Stop);
    m.handle(Event::Stopped);
    m.handle(Event::Homed);
    let e = shown(&m);
    assert_eq!(e.interrupted_at, Some(pocket[2] + 30));
    assert_eq!(lines(&e.entry_points), [pocket[2], pocket[1], pocket[0]]);
    let stored = m.stored();
    assert_eq!(stored.waiting[0].map.as_ref(), Some(&job.map));
    assert_eq!(stored.waiting[0].change_plan.as_ref(), Some(&job.plan));
}

/// A one-operation spindle job of `passes` passes, each a plunge and two cuts; the text of a job
/// whose map is thousands of lines long.
fn long_job(passes: u32) -> Job {
    let mut text = String::from("G21\nG90\nG17\nM3 S9000\n");
    let mut starts = Vec::new();
    for k in 0..passes {
        writeln!(text, "G0 X{} Y0", k % 50).unwrap();
        writeln!(text, "G1 Z-{} F300", 1 + k % 5).unwrap();
        starts.push(u32::try_from(text.lines().count()).unwrap());
        text.push_str("G1 X10 Y10 F800\nG1 X20 Y10\nG0 Z5\n");
    }
    Job {
        text,
        map: JobMap {
            references: None,
            marks: None,
            operations: vec![MapOperation {
                name: "Pocket".into(),
                tool: 1,
                passes: starts,
            }],
        },
        plan: ChangePlan {
            safe_z: Millimetres(-5.0),
            changes: Vec::new(),
        },
        hold: 0,
    }
}

#[test]
fn thousands_of_passes_release_only_the_newest_hundred() {
    let job = long_job(2000);
    let last = *job.map.operations[0].passes.last().unwrap();
    let e = shown(&interrupted(&job, last + 3, (true, false)));
    assert_eq!(e.entry_points.len(), 100);
    let lines = lines(&e.entry_points);
    assert!(lines.windows(2).all(|w| w[0] > w[1]), "newest first");
    assert!(lines[0] <= last && lines[99] > last / 2, "the newest ones");
}

/// Criterion 5 from the text alone: a change word between a pass start and the acknowledged line
/// releases that start, whatever the map says about the tool.
#[test]
fn a_change_word_in_the_text_releases_nothing_before_it_whatever_the_map_says() {
    let mut job = long_job(8);
    let passes = job.map.operations[0].passes.clone();
    let mut rows: Vec<String> = job.text.lines().map(str::to_owned).collect();
    // The map calls all passes one tool, but the text changes it before the fourth.
    rows.insert(usize::try_from(passes[3]).unwrap() - 3, "T2 M6".into());
    job.text = rows.join("\n") + "\n";
    for pass in &mut job.map.operations[0].passes[3..] {
        *pass += 1;
    }
    let shifted = job.map.operations[0].passes.clone();
    let e = shown(&interrupted(&job, passes[7] + 5, (true, false)));
    assert_eq!(
        lines(&e.entry_points),
        [shifted[4], shifted[3]],
        "nothing from before the change word"
    );
}

/// A stored map that does not fit the text is dropped at restore, so the entry is today's.
#[test]
fn a_stored_map_that_does_not_fit_is_not_adopted() {
    let job = long_job(8);
    let mut stored = entry(&job.text, 40, JobMode::Spindle);
    let mut map = job.map.clone();
    map.operations[0].passes.push(9999);
    stored.map = Some(map);
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    m.restore(vec![Item {
        entry: stored,
        text: Arc::from(job.text.as_str()),
    }]);
    assert_eq!(shown(&m).entry_points[0].operation, None);
    assert!(m.stored().waiting[0].map.is_none());
}
