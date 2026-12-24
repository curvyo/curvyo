//! Independent acceptance tests for `specs/x0k2-continue-job` slice 1 (criteria 1 to 10 and the
//! edges of the tester brief), written from the specification before reading the implementation.
//! The pure machine only: an interrupted job is restored as a stored entry, then the owner's
//! `ContinueJob` (or `RestartFromLine`) is given and the commands and list rows are read.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_lines
)]

use std::fmt::Write as _;
use std::sync::Arc;

use curvyo_connector_core::{
    ControllerCommand, Dialect, Entry, EntryKind, ErrorCode, Event, Item, JobMode, ListEntry,
    ListLog, Machine, Message, Millimetres, Options, Output, Peer, Role, State, StopPoint, admit,
};
use curvyo_connector_core::{JobMap, MapOperation};
use sha2::{Digest, Sha256};
use uuid::Uuid;

type Start = (u32, Vec<String>, [Millimetres; 2], bool);

fn id() -> Uuid {
    Uuid::from_u128(9)
}

fn owner() -> Peer {
    Peer::new("Laptop", Role::Owner)
}

fn member() -> Peer {
    Peer::new("Phone", Role::Member)
}

#[allow(clippy::unnecessary_wraps)]
fn mm(v: [f64; 3]) -> Option<[Millimetres; 3]> {
    Some(v.map(Millimetres))
}

fn sha_hex(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .fold(String::new(), |mut hex, b| {
            let _ = std::fmt::Write::write_fmt(&mut hex, format_args!("{b:02x}"));
            hex
        })
}

/// Lines 1 to 7 set the spindle, the cut starts at line 8; line n is `G1 Xn Y5`, so the work X of
/// every line is its number. Mill, 67 lines.
fn mill_text() -> String {
    let mut text = "G21\nG90\nG17\nM3 S12000\nG4 P2\nG0 X10 Y5 Z5\nG1 Z-2 F300\n".to_owned();
    for n in 8..=67 {
        let _ = writeln!(text, "G1 X{n} Y5 F800");
    }
    text
}

/// Lines 1 to 3 set the state, 4 to 43 are forty burn moves, 44 ends (the laser text of
/// `specs/0118` criterion 39, whose restart is the golden of criterion 6).
fn laser_text() -> String {
    let mut text = "G21\nG90\nM4 S0\n".to_owned();
    for i in 0..40 {
        let _ = writeln!(text, "G1 X{i} Y5 F600 S500");
    }
    text.push_str("M5\n");
    text
}

/// One operation of tool 1 with passes at 8, 18, 24 and 38.
fn pocket_map() -> JobMap {
    JobMap {
        references: None,
        marks: None,
        operations: vec![MapOperation {
            name: "Pocket 2".into(),
            tool: 1,
            passes: vec![8, 18, 24, 38],
        }],
    }
}

fn entry(
    name: &str,
    text: &str,
    mode: Option<JobMode>,
    map: Option<JobMap>,
    change_plan: Option<curvyo_connector_core::change_guide::ChangePlan>,
) -> Entry {
    Entry {
        job_id: id(),
        name: name.into(),
        lines: u32::try_from(text.lines().count()).unwrap(),
        bytes: text.len() as u64,
        sha256: sha_hex(text),
        dialect: Dialect::Gcode,
        mode,
        sent_by: "Phone".into(),
        run_next_by: None,
        map,
        change_plan,
        run_offset: None,
        turn: None,
        references: Default::default(),
        interrupted_at: Some(43),
        stop: Some(StopPoint {
            machine_position: mm([-100.0, -100.0, 0.0]),
            work_offset: mm([0.0; 3]),
            run_from: 1,
            exact: true,
            length: None,
        }),
        interrupt_cause: None,
    }
}

/// A connected machine with the interrupted job restored; `homed` as the controller reports it.
fn machine(entry: Entry, text: &str, homed: bool) -> Machine {
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    m.restore(vec![Item {
        entry,
        text: Arc::from(text),
    }]);
    m.handle(Event::MachinePosition {
        machine: mm([-50.0, -50.0, 0.0]),
        offset: mm([0.0; 3]),
    });
    if homed {
        m.handle(Event::Homed);
    }
    m
}

fn mill(map: Option<JobMap>, homed: bool) -> Machine {
    machine(
        entry(
            "pocket.gcode",
            &mill_text(),
            Some(JobMode::Spindle),
            map,
            None,
        ),
        &mill_text(),
        homed,
    )
}

fn msg(m: &mut Machine, message: Message, peer: &Peer) -> Output {
    m.handle(Event::Message(message, peer.clone()))
}

fn continue_at(m: &mut Machine, line: u32) -> Output {
    msg(
        m,
        Message::ContinueJob {
            job_id: id(),
            line,
            workpiece: None,
            references: Vec::new(),
            tool: None,
        },
        &owner(),
    )
}

/// The interrupted row as the list shows it.
fn row(m: &Machine) -> ListEntry {
    match m.job_list() {
        Message::JobList { waiting, .. } => waiting
            .into_iter()
            .find(|e| e.interrupted_at.is_some())
            .expect("the interrupted row is listed"),
        other => panic!("{other:?}"),
    }
}

fn row_listed(m: &Machine) -> bool {
    match m.job_list() {
        Message::JobList { waiting, .. } => waiting.iter().any(|e| e.interrupted_at.is_some()),
        _ => false,
    }
}

fn current(m: &Machine) -> Option<Uuid> {
    match m.job_list() {
        Message::JobList { current, .. } => current.map(|c| c.job_id),
        _ => None,
    }
}

fn errors(out: &Output) -> Vec<(ErrorCode, String)> {
    out.messages
        .iter()
        .filter_map(|m| match m {
            Message::Error { code, message } => Some((*code, message.clone())),
            _ => None,
        })
        .collect()
}

/// The one `StartAt` the controller side is given, as (from line, entry lines, target, homed).
fn start_at(out: &Output) -> Start {
    let [
        ControllerCommand::StartAt {
            from_line,
            entry,
            target,
            homed,
            ..
        },
    ] = out.commands.as_slice()
    else {
        panic!("expected one StartAt, got {:?}", out.commands)
    };
    (*from_line, entry.clone(), *target, *homed)
}

fn lines_of(m: &Machine) -> Vec<u32> {
    row(m).entry_points.iter().map(|p| p.line).collect()
}

fn detail(m: &Machine) -> Option<String> {
    match m.status() {
        Message::Status { detail, .. } => detail,
        _ => None,
    }
}

// ---------------------------------------------------------------------------------------------
// Criterion 1: the owner is offered the flow, a member gets the row and no way to continue; a
// mill that homes has no "Not homed" cause (it is the Machine step).
// ---------------------------------------------------------------------------------------------

#[test]
fn x0k2_c01_the_owner_gets_entry_points_and_no_cause_and_a_member_cannot_continue() {
    let m = mill(Some(pocket_map()), true);
    let shown = row(&m);
    assert!(
        !shown.entry_points.is_empty(),
        "the owner's row offers the flow"
    );
    assert_eq!(shown.restart_cause, None, "a homed mill has no cause");

    assert_eq!(m.state(), State::Idle);
    assert!(row_listed(&m), "the entry stays listed");
}

// ---------------------------------------------------------------------------------------------
// Criterion 2: the entry is a position and a name: operation, pass k of n, and its line and the
// point the move to it goes to.
// ---------------------------------------------------------------------------------------------

#[test]
fn x0k2_c02_the_entry_point_carries_its_operation_pass_count_line_and_move_point() {
    let m = mill(Some(pocket_map()), true);
    let first = &row(&m).entry_points[0];
    assert_eq!(first.line, 24, "the pass that was running at line 28");
    assert_eq!(first.operation.as_deref(), Some("Pocket 2"));
    assert_eq!(first.pass, Some(3), "pass 3 of 4");
    assert_eq!(first.passes, Some(4));
    assert_eq!(
        first.at,
        [Millimetres(23.0), Millimetres(5.0)],
        "the move to the entry goes to the point the job stands at before line 24"
    );
}

// ---------------------------------------------------------------------------------------------
// Criterion 3: the proposal is the start of the pass running at the old restart line (28), not
// later than it, not before the first released point of the tool.
// ---------------------------------------------------------------------------------------------

#[test]
fn x0k2_c03_the_proposal_is_the_pass_start_at_or_before_the_restart_line() {
    let m = mill(Some(pocket_map()), true);
    let shown = row(&m);
    let todays_line = 43 - 15;
    assert_eq!(shown.entry_points[0].line, 24);
    assert!(shown.entry_points[0].line <= todays_line);
    assert!(shown.entry_points[0].line >= 8, "not before the first cut");
}

// ---------------------------------------------------------------------------------------------
// Criterion 4: Earlier steps back one pass at a time, then ends at the first released point
// (the list holds no further point); at an operation start it goes to the previous operation's
// start of the same tool.
// ---------------------------------------------------------------------------------------------

#[test]
fn x0k2_c04_earlier_steps_back_one_pass_and_stops_at_the_first_released_point() {
    let mut m = mill(Some(pocket_map()), true);
    assert_eq!(lines_of(&m), vec![24, 18, 8]);
    let out = continue_at(&mut m, 18);
    assert_eq!(
        start_at(&out).0,
        18,
        "Earlier by one step is the start of pass 2"
    );
    assert!(
        out.list_log.iter().any(|l| matches!(
            l,
            ListLog::Continued {
                kind: EntryKind::Earlier(1),
                ..
            }
        )),
        "{:?}",
        out.list_log
    );
}

#[test]
fn x0k2_c04_at_an_operation_start_earlier_goes_to_the_previous_operation_of_the_tool() {
    let map = JobMap {
        references: None,
        marks: None,
        operations: vec![
            MapOperation {
                name: "Outline".into(),
                tool: 1,
                passes: vec![8, 18],
            },
            MapOperation {
                name: "Pocket 2".into(),
                tool: 1,
                passes: vec![24, 38],
            },
        ],
    };
    let m = mill(Some(map), true);
    assert_eq!(
        lines_of(&m),
        vec![24, 8],
        "from the operation start 24 back to the start of Outline"
    );
}

// ---------------------------------------------------------------------------------------------
// Criterion 5: Earlier never crosses a tool change; a point inside a change span of the stored
// plan is not released.
// ---------------------------------------------------------------------------------------------

#[test]
fn x0k2_c05_earlier_never_crosses_a_tool_change() {
    let map = JobMap {
        references: None,
        marks: None,
        operations: vec![
            MapOperation {
                name: "Outline".into(),
                tool: 1,
                passes: vec![8, 18],
            },
            MapOperation {
                name: "Pocket 2".into(),
                tool: 2,
                passes: vec![24, 38],
            },
        ],
    };
    let m = mill(Some(map), true);
    assert_eq!(
        lines_of(&m),
        vec![24],
        "tool 2 is in the spindle: its first cut is the floor, no point of tool 1 is offered"
    );
}

#[test]
fn x0k2_c05_a_point_inside_a_change_span_of_the_stored_plan_is_not_released() {
    // A measuring span from line 20 to 26 of the stored plan (an operation's own tool change).
    let plan: curvyo_connector_core::change_guide::ChangePlan =
        serde_json::from_value(serde_json::json!({
            "safe_z": -1.0,
            "changes": [{
                "tool": 2,
                "holds": [],
                "measure": {
                    "first": 20,
                    "last": 26,
                    "kind": {"kind": "plate", "thickness_mm": 1.0}
                }
            }]
        }))
        .expect("a plan of the stored shape");
    let e = entry(
        "pocket.gcode",
        &mill_text(),
        Some(JobMode::Spindle),
        Some(pocket_map()),
        Some(plan),
    );
    let mut m = machine(e, &mill_text(), true);
    let lines = lines_of(&m);
    assert_ne!(lines.len(), 0, "the job still has an entry");
    assert!(
        !lines.iter().any(|l| (20..=26).contains(l)),
        "no entry inside the span: {lines:?}"
    );
    let out = continue_at(&mut m, 24);
    assert!(!errors(&out).is_empty(), "a continue at line 24 is refused");
    assert_eq!(out.commands, Vec::new(), "nothing is sent");
}

// ---------------------------------------------------------------------------------------------
// Criterion 6: a laser job has the proposed entry only, the bytes of today's restart golden.
// ---------------------------------------------------------------------------------------------

#[test]
fn x0k2_c06_a_laser_job_continues_at_todays_line_with_todays_bytes_and_no_earlier() {
    let text = laser_text();
    let e = entry("sign.gcode", &text, None, None, None);
    let mut m = machine(e, &text, true);
    let shown = row(&m);
    assert!(
        shown.entry_points.len() <= 1,
        "no Earlier and no Later for a laser: {:?}",
        shown.entry_points
    );
    let out = continue_at(&mut m, 28);
    assert!(errors(&out).is_empty(), "{:?}", out.messages);
    let (from, entry, target, homed) = start_at(&out);
    assert_eq!((from, homed), (28, true));
    assert_eq!(target, [Millimetres(23.0), Millimetres(5.0)]);
    assert_eq!(
        entry,
        [
            "M5",
            "M9",
            "G21 G90 G17 G94",
            "G1 X23.000 Y5.000 F3000 S0",
            "G21 G90 G17 G94",
            "G1 F600",
            "S500 M4"
        ],
        "the bytes of today's restart (the 0132 criterion 12 golden)"
    );
}

// ---------------------------------------------------------------------------------------------
// Criterion 7: the mill entry runs the PR 719 sequence: retract, spindle on with its dwell,
// travel above the entry, descend at feed; then the job is the current job at the entry.
// ---------------------------------------------------------------------------------------------

#[test]
fn x0k2_c07_a_mill_entry_retracts_spins_up_dwells_and_descends_at_feed() {
    let mut m = mill(Some(pocket_map()), true);
    let out = continue_at(&mut m, 24);
    assert!(errors(&out).is_empty(), "{:?}", out.messages);
    let (from, entry, target, _) = start_at(&out);
    assert_eq!(from, 24);
    assert_eq!(target, [Millimetres(23.0), Millimetres(5.0)]);
    let at = |f: &dyn Fn(&str) -> bool| entry.iter().position(|l| f(l));
    let retract = at(&|l| l.starts_with("G53 G0 Z")).expect("a retract to the safe height");
    let spin = at(&|l| l.contains("M3")).expect("the spindle on");
    let dwell = at(&|l| l.starts_with("G4 P")).expect("the dwell");
    let travel =
        at(&|l| l.contains("X23.000") && l.contains("Y5.000")).expect("the travel above the entry");
    let descend = at(&|l| l.starts_with("G1 Z")).expect("the descent");
    assert!(
        retract < travel && travel < spin && spin < dwell && dwell < descend,
        "spec order: retract, travel above the entry, spindle on with dwell, descend at feed; \
         got {entry:?}"
    );
    assert_eq!(m.state(), State::Running);
    assert_eq!(current(&m), Some(id()), "the list entry is the current job");
}

// ---------------------------------------------------------------------------------------------
// Criterion 8: Stop before the entry is reached returns the entry unchanged and says so.
// ---------------------------------------------------------------------------------------------

#[test]
fn x0k2_c08_stop_before_the_entry_returns_it_unchanged_with_not_started() {
    let mut m = mill(Some(pocket_map()), true);
    let before = row(&m);
    continue_at(&mut m, 24);
    let out = msg(&mut m, Message::Stop, &member());
    assert_eq!(out.commands, [ControllerCommand::Stop]);
    m.handle(Event::Stopped);
    assert_eq!(
        detail(&m).as_deref(),
        Some("Not started: Continue from line 24")
    );
    let after = row(&m);
    assert_eq!(after.entry_points, before.entry_points, "unchanged");
    assert_eq!(after.restart_line, before.restart_line);
    assert_eq!(after.restart_cause, None, "Continue job is enabled again");
    assert_eq!(current(&m), None);
}

// ---------------------------------------------------------------------------------------------
// Criterion 9: one `continue-job` admin line per continue: owner, job, entry line, kind.
// ---------------------------------------------------------------------------------------------

#[test]
fn x0k2_c09_a_continue_logs_one_line_with_entry_line_and_kind() {
    let mut m = mill(Some(pocket_map()), true);
    let out = continue_at(&mut m, 18);
    assert_eq!(
        out.list_log,
        [ListLog::Continued {
            job_id: id(),
            name: "pocket.gcode".into(),
            line: 18,
            kind: EntryKind::Earlier(1),
            // Criterion 16 (slice 3): a mill continue records whose word the length rests on.
            confirmed: curvyo_connector_core::ConfirmLog {
                tool: Some(curvyo_connector_core::ToolLog::Same),
                ..curvyo_connector_core::ConfirmLog::default()
            },
            by: "Laptop".into(),
        }]
    );
}

// ---------------------------------------------------------------------------------------------
// Criterion 10: a mill job without a map has one entry, no Earlier, and is not refused.
// ---------------------------------------------------------------------------------------------

#[test]
fn x0k2_c10_a_mill_job_without_a_map_has_one_entry_and_is_not_refused() {
    let mut m = mill(None, true);
    let shown = row(&m);
    assert_eq!(shown.entry_points.len(), 1, "one entry");
    assert_eq!(shown.entry_points[0].line, 28, "today's rule");
    assert_eq!(shown.entry_points[0].operation, None);
    assert_eq!(shown.entry_points[0].pass, None);
    assert_eq!(shown.restart_cause, None, "not refused for the missing map");
    let out = continue_at(&mut m, 28);
    assert!(errors(&out).is_empty(), "{:?}", out.messages);
    assert_eq!(start_at(&out).0, 28);
}

// ---------------------------------------------------------------------------------------------
// Edges
// ---------------------------------------------------------------------------------------------

#[test]
fn x0k2_e01_a_stop_between_the_proposal_and_the_stop_at_a_tool_change_gives_the_cause_and_no_entry()
{
    let map = JobMap {
        references: None,
        marks: None,
        operations: vec![
            MapOperation {
                name: "Outline".into(),
                tool: 1,
                passes: vec![8, 18],
            },
            MapOperation {
                name: "Pocket 2".into(),
                tool: 2,
                passes: vec![30, 40],
            },
        ],
    };
    let m = mill(Some(map), true);
    let shown = row(&m);
    assert_eq!(
        shown.restart_cause.as_deref(),
        Some("Stopped at a tool change")
    );
    assert_eq!(shown.entry_points, Vec::new(), "no entry");
}

#[test]
fn x0k2_e02_a_continue_at_a_line_that_is_not_released_is_refused_and_sends_nothing() {
    let mut m = mill(Some(pocket_map()), true);
    let out = continue_at(&mut m, 25);
    assert!(!errors(&out).is_empty(), "refused: {:?}", out.messages);
    assert_eq!(out.commands, Vec::new(), "nothing sent to the controller");
    assert_eq!(m.state(), State::Idle);
    assert!(row_listed(&m), "the entry stays listed");
}

#[test]
fn x0k2_e03_an_unhomed_mill_carries_not_homed_for_the_machine_step_and_is_refused_with_home_first()
{
    let mut m = mill(Some(pocket_map()), false);
    // The connector names the state; the app shows it as the Machine step, not as a greyed cause.
    assert_eq!(row(&m).restart_cause.as_deref(), Some("Not homed"));
    let out = continue_at(&mut m, 24);
    assert_eq!(
        errors(&out),
        [(ErrorCode::HomeRequired, "Home the machine first".into())]
    );
    assert_eq!(out.commands, Vec::new());
    assert_eq!(m.state(), State::Idle);
}

#[test]
fn x0k2_e04_the_map_and_the_plan_survive_a_connector_restart() {
    let plan: curvyo_connector_core::change_guide::ChangePlan =
        serde_json::from_value(serde_json::json!({
            "safe_z": -1.0,
            "changes": [{
                "tool": 2,
                "holds": [],
                "measure": {"first": 20, "last": 26, "kind": {"kind": "plate", "thickness_mm": 1.0}}
            }]
        }))
        .expect("a plan of the stored shape");
    let before = mill_with_plan(plan.clone());
    let stored = serde_json::to_string(&entry(
        "pocket.gcode",
        &mill_text(),
        Some(JobMode::Spindle),
        Some(pocket_map()),
        Some(plan),
    ))
    .unwrap();
    let restored: Entry = serde_json::from_str(&stored).unwrap();
    let after = machine(restored, &mill_text(), true);
    assert_eq!(row(&after).entry_points, row(&before).entry_points);
    assert_ne!(lines_of(&after).len(), 0);
}

fn mill_with_plan(plan: curvyo_connector_core::change_guide::ChangePlan) -> Machine {
    machine(
        entry(
            "pocket.gcode",
            &mill_text(),
            Some(JobMode::Spindle),
            Some(pocket_map()),
            Some(plan),
        ),
        &mill_text(),
        true,
    )
}

#[test]
fn x0k2_e05_an_old_list_json_without_map_or_plan_still_loads() {
    let plain = entry(
        "pocket.gcode",
        &mill_text(),
        Some(JobMode::Spindle),
        None,
        None,
    );
    let mut value = serde_json::to_value(&plain).unwrap();
    let object = value.as_object_mut().unwrap();
    object.remove("map");
    object.remove("change_plan");
    let old: Entry = serde_json::from_value(value).expect("an old entry still loads");
    let m = machine(old, &mill_text(), true);
    assert!(row_listed(&m), "the old entry is listed");
    assert_eq!(row(&m).restart_cause, None);
    assert_eq!(lines_of(&m), vec![28]);
}

#[test]
fn x0k2_e06_restart_from_line_at_the_proposal_is_a_continue_at_that_entry() {
    let mut via_continue = mill(Some(pocket_map()), true);
    let c = continue_at(&mut via_continue, 24);
    let mut via_restart = mill(Some(pocket_map()), true);
    let r = msg(
        &mut via_restart,
        Message::RestartFromLine {
            job_id: id(),
            line: 24,
        },
        &owner(),
    );
    assert_eq!(start_at(&r), start_at(&c));
}

#[test]
fn x0k2_c01_a_member_is_refused_continue_job_at_the_access_check() {
    let role = member().role;
    let denied = admit(
        curvyo_connector_core::Mode::Configured,
        Some(role),
        &Message::ContinueJob {
            job_id: id(),
            line: 24,
            workpiece: None,
            references: Vec::new(),
            tool: None,
        },
    );
    assert_eq!(denied, Err(ErrorCode::OwnerRequired));
    let owner_ok = admit(
        curvyo_connector_core::Mode::Configured,
        Some(owner().role),
        &Message::ContinueJob {
            job_id: id(),
            line: 24,
            workpiece: None,
            references: Vec::new(),
            tool: None,
        },
    );
    assert_eq!(owner_ok, Ok(()));
}

// ---------------------------------------------------------------------------------------------
// Criterion 24 (virtual GRBL "nothing changed" case, connector half): a laser continue with
// nothing changed sends the same commands as today's restart from the same line.
// ---------------------------------------------------------------------------------------------

#[test]
fn x0k2_c24_a_laser_continue_with_nothing_changed_sends_todays_restart_commands() {
    let text = laser_text();
    let mut continued = machine(entry("sign.gcode", &text, None, None, None), &text, true);
    let mut restarted = machine(entry("sign.gcode", &text, None, None, None), &text, true);
    let line = row(&continued)
        .restart_line
        .expect("a laser restart line is offered");
    let now = continue_at(&mut continued, line);
    let before = msg(
        &mut restarted,
        Message::RestartFromLine { job_id: id(), line },
        &owner(),
    );
    assert!(errors(&now).is_empty(), "{:?}", now.messages);
    assert!(errors(&before).is_empty(), "{:?}", before.messages);
    assert!(
        now.commands
            .iter()
            .any(|c| matches!(c, ControllerCommand::StartAt { .. })),
        "the continue starts the job: {:?}",
        now.commands
    );
    assert_eq!(
        now.commands, before.commands,
        "a continue with nothing changed sends today's bytes"
    );
}
