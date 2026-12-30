//! `specs/bkdk` slice 1 step 6 in the job machine: the `LinuxCNC` family's words and the
//! controller's own wait (S1-C28, S1-C30, S1-C31, S1-C34 wire).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::too_many_lines)]

mod common;

use common::{JOB_TEXT, chunk, fixture, job_id, sha256_hex};
use curvyo_connector_core::canonical::Family;
use curvyo_connector_core::{
    ControllerCommand, Dialect, ErrorCode, Event, JobKind, JobMode, JobResult, Machine, Message,
    Options, Peer, RejectReason, State, Wait, decode, encode,
};

fn mill() -> Machine {
    let mut m = Machine::confirming(Options::default())
        .speaking(Dialect::Gcode, Some(JobMode::Spindle))
        .of_family(Family::LinuxCnc);
    m.handle(Event::ControllerConnected);
    m
}

fn submit(mode: JobMode, text: &str) -> Message {
    Message::SubmitJob {
        job_id: job_id(),
        name: "part.ngc".to_owned(),
        kind: JobKind::Job,
        dialect: Dialect::Gcode,
        mode: Some(mode),
        bytes: text.len() as u64,
        sha256: sha256_hex(text),
        step_um: None,
        tools: Vec::new(),
        looped: false,
        replaces: None,
    }
}

fn running() -> Machine {
    let mut m = mill();
    m.handle(Event::Message(
        submit(JobMode::Spindle, JOB_TEXT),
        Peer::host(),
    ));
    m.handle(Event::Message(chunk(0, JOB_TEXT), Peer::host()));
    let out = m.handle(Event::Message(
        Message::Start { job_id: job_id() },
        Peer::host(),
    ));
    assert_eq!(
        out.commands,
        [ControllerCommand::Start { job_id: job_id() }]
    );
    m
}

fn status_detail(m: &Machine) -> Option<String> {
    match m.status() {
        Message::Status { detail, .. } => detail,
        _ => None,
    }
}

fn wait_of(m: &Machine) -> Option<Wait> {
    match m.status() {
        Message::Status { wait, .. } => wait,
        _ => None,
    }
}

#[test]
fn s1_c28_a_laser_job_is_refused_with_the_words_and_a_spindle_job_is_taken() {
    let mut m = mill();
    let out = m.handle(Event::Message(
        submit(JobMode::Laser, JOB_TEXT),
        Peer::host(),
    ));
    let Message::JobRejected { reason, detail, .. } = &out.messages[0] else {
        panic!("{:?}", out.messages)
    };
    assert_eq!(*reason, RejectReason::ModeMismatch);
    assert_eq!(
        detail.as_ref().unwrap().text,
        "LinuxCNC takes spindle jobs only for now"
    );
    assert_eq!(m.state(), State::Idle);
    let out = m.handle(Event::Message(
        submit(JobMode::Spindle, JOB_TEXT),
        Peer::host(),
    ));
    assert!(matches!(out.messages[0], Message::Status { .. }));
    assert_eq!(m.state(), State::Receiving);
}

#[test]
fn s1_c28_a_grbl_machine_says_nothing_more_than_today() {
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    let out = m.handle(Event::Message(
        submit(JobMode::Spindle, JOB_TEXT),
        Peer::host(),
    ));
    assert!(matches!(
        &out.messages[0],
        Message::JobRejected {
            reason: RejectReason::ModeMismatch,
            detail: None,
            ..
        }
    ));
}

#[test]
fn s1_c31_the_controllers_wait_pauses_the_job_and_only_the_changer_ends_it() {
    let mut m = running();
    m.handle(Event::Progress {
        line: 3,
        elapsed_ms: 900,
    });
    let out = m.handle(Event::ToolWait(true));
    assert_eq!(m.state(), State::Paused);
    assert_eq!(wait_of(&m), Some(Wait::ToolChange));
    assert!(
        out.messages
            .iter()
            .any(|m| matches!(m, Message::Status { wait: Some(_), .. }))
    );
    // Curvyo's Resume does not end it, and no `set resume` is written.
    let out = m.handle(Event::Message(
        Message::Resume { skip_addons: false },
        Peer::host(),
    ));
    assert_eq!(out.commands, []);
    assert!(matches!(
        &out.messages[0],
        Message::Error { code: ErrorCode::WrongState, message } if message == "Confirm the tool change at the controller"
    ));
    // A `Resumed` from a controller that reads RUNNING does not end it either.
    m.handle(Event::Resumed);
    assert_eq!(m.state(), State::Paused);
    // Pause is a no-op, Stop works.
    let out = m.handle(Event::Message(Message::Pause, Peer::host()));
    assert_eq!(out.commands, []);
    // The pin falls: Running again, the field gone.
    m.handle(Event::ToolWait(false));
    assert_eq!(m.state(), State::Running);
    assert_eq!(wait_of(&m), None);
    // A second wait, then Stop.
    m.handle(Event::ToolWait(true));
    let out = m.handle(Event::Message(Message::Stop, Peer::host()));
    assert_eq!(out.commands, [ControllerCommand::Stop]);
}

#[test]
fn s1_c31_a_wait_outside_a_run_is_ignored() {
    let mut m = mill();
    m.handle(Event::ToolWait(true));
    assert_eq!(m.state(), State::Idle);
    assert_eq!(wait_of(&m), None);
}

#[test]
fn s1_c42_a_refused_start_puts_the_job_back_to_ready_with_the_words() {
    let mut m = running();
    assert_eq!(m.state(), State::Running);
    m.handle(Event::StartRefused {
        text: "No control of LinuxCNC".into(),
    });
    assert_eq!(m.state(), State::Ready);
    assert_eq!(
        status_detail(&m).as_deref(),
        Some("Not started: No control of LinuxCNC")
    );
    // The job is still held: Start can be pressed again.
    let out = m.handle(Event::Message(
        Message::Start { job_id: job_id() },
        Peer::host(),
    ));
    assert_eq!(out.commands.len(), 1);
    assert_eq!(m.state(), State::Running);
}

#[test]
fn s1_c30_a_run_ended_by_the_controller_is_interrupted_with_its_words() {
    let mut m = running();
    m.handle(Event::Progress {
        line: 4,
        elapsed_ms: 1500,
    });
    m.handle(Event::JobInterrupted {
        elapsed_ms: 1600,
        detail: "Cannot do g1 with zero feed rate".into(),
    });
    assert_eq!(
        m.state(),
        State::Done {
            result: JobResult::Failed
        }
    );
    assert_eq!(
        status_detail(&m).as_deref(),
        Some("Cannot do g1 with zero feed rate")
    );
    let Message::JobList { waiting, .. } = m.job_list() else {
        panic!()
    };
    assert_eq!(
        waiting.len(),
        1,
        "the job is an interrupted entry of the list"
    );
    assert_eq!(waiting[0].interrupted_at, Some(4));
}

#[test]
fn s1_c31_the_status_with_the_wait_matches_its_golden_file() {
    let m = {
        let mut m = running();
        m.handle(Event::Progress {
            line: 3,
            elapsed_ms: 900,
        });
        m.handle(Event::ToolWait(true));
        m
    };
    let encoded = encode(&m.status()).unwrap();
    let path = format!(
        "{}/tests/fixtures/messages/status_paused_tool_wait.json",
        env!("CARGO_MANIFEST_DIR")
    );
    if std::env::var_os("CURVYO_WRITE_GOLDEN").is_some() {
        std::fs::write(&path, &encoded).unwrap();
    }
    assert_eq!(encoded, fixture("messages/status_paused_tool_wait.json"));
    assert_eq!(decode(&encoded).unwrap(), m.status());
    // An older app's status has no field and reads as none.
    let Message::Status { wait, .. } = decode(&fixture("messages/status_failed.json")).unwrap()
    else {
        panic!()
    };
    assert_eq!(wait, None);
}

/// A job stopped at a line (S1-C34): the machine lost it as interrupted, and knows where the head is.
fn interrupted_at(text: &str, line: u32) -> Machine {
    interrupted_with(text, line, true)
}

/// The job stopped at `line`; `z_known` is whether the INI's Z limits were told.
fn interrupted_with(text: &str, line: u32, z_known: bool) -> Machine {
    interrupted_mapped(text, line, z_known, None)
}

/// [`interrupted_with`] with the job map the app sends with a CNC job.
fn interrupted_mapped(
    text: &str,
    line: u32,
    z_known: bool,
    map: Option<curvyo_connector_core::JobMap>,
) -> Machine {
    let mut m = mill();
    if z_known {
        // The INI's limits, told by the controller when its link came up.
        m.handle(Event::Travel(Some(curvyo_connector_core::TravelBox {
            min: [-1.0, -1.0],
            max: [300.0, 200.0],
            z: Some([-80.0, 0.0]),
        })));
    }
    // The controller reports the head while the program runs, so the stop knows its work offset.
    m.handle(Event::MachinePosition {
        machine: Some([-50.0, -50.0, -5.0].map(curvyo_connector_core::Millimetres)),
        offset: Some([0.0; 3].map(curvyo_connector_core::Millimetres)),
    });
    m.handle(Event::Homed);
    // `get tool`: what a controller that ran `T1 M6` says.
    m.handle(Event::ControllerTool(Some(1)));
    m.handle(Event::Message(submit(JobMode::Spindle, text), Peer::host()));
    m.handle(Event::Message(chunk(0, text), Peer::host()));
    if let Some(map) = map {
        m.handle(Event::Message(
            Message::SubmitJobMap {
                job_id: job_id(),
                map,
            },
            Peer::host(),
        ));
    }
    m.handle(Event::Message(
        Message::Start { job_id: job_id() },
        Peer::host(),
    ));
    m.handle(Event::Planner { blocks: 1 });
    m.handle(Event::Progress {
        line,
        elapsed_ms: 100,
    });
    m.handle(Event::JobInterrupted {
        elapsed_ms: 200,
        detail: "Lost the link to LinuxCNC".to_owned(),
    });
    m.handle(Event::MachinePosition {
        machine: Some([-50.0, -50.0, -5.0].map(curvyo_connector_core::Millimetres)),
        offset: Some([0.0; 3].map(curvyo_connector_core::Millimetres)),
    });
    m
}

fn continue_entry(m: &mut Machine) -> (u32, Vec<String>) {
    let Message::JobList { waiting, .. } = m.job_list() else {
        panic!()
    };
    let line = waiting[0].restart_line.expect("an entry is offered");
    let out = m.handle(Event::Message(
        Message::ContinueJob {
            job_id: job_id(),
            line,
            workpiece: None,
            references: vec![],
            tool: None,
        },
        Peer::host(),
    ));
    let entry = out.commands.iter().find_map(|c| match c {
        ControllerCommand::StartAt { entry, .. } => Some(entry.clone()),
        _ => None,
    });
    (
        line,
        entry.unwrap_or_else(|| panic!("no StartAt: {:?}", out.messages)),
    )
}

#[test]
fn s1_c34_continue_writes_the_entry_in_linuxcnc_words_line_by_line() {
    let text = fixture("linuxcnc_jobs/cnc_linuxcnc_two_parts.ngc");
    let mut m = interrupted_at(&text, 24);
    let (line, entry) = continue_entry(&mut m);
    assert!(line <= 24 && line > 10, "{line}");
    // `G43` is on in the job: it stands again after the fixed modes, before anything moves.
    // The job's own `G64 P0.01` stands again right after it.
    assert_eq!(
        entry[..5],
        ["M5", "M9", "G21 G90 G17 G94", "G43", "G64 P0.01"],
        "{entry:?}"
    );
    let retract = entry
        .iter()
        .position(|l| l.starts_with("G53 G0 Z"))
        .expect("retract");
    let travel = entry
        .iter()
        .position(|l| l.starts_with("G1 X"))
        .expect("travel");
    let spindle = entry
        .iter()
        .position(|l| l == "S12000 M3")
        .expect("spindle on");
    let dwell = entry
        .iter()
        .position(|l| l.starts_with("G4 P"))
        .expect("dwell");
    let descent = entry
        .iter()
        .position(|l| l.starts_with("G1 Z"))
        .expect("descent");
    assert!(
        retract < travel && travel < spindle && spindle < dwell && dwell < descent,
        "{entry:?}"
    );
    assert!(
        entry.iter().all(|l| !l.contains("M6")),
        "no tool change in the entry: {entry:?}"
    );
    assert!(entry[descent].contains('F'), "descent at feed: {entry:?}");
}

#[test]
fn s1_c34_continue_maps_progress_back_by_the_entry_and_reaches_the_line() {
    let text = fixture("linuxcnc_jobs/cnc_linuxcnc_two_parts.ngc");
    let mut m = interrupted_at(&text, 24);
    let (_, entry) = continue_entry(&mut m);
    assert_eq!(m.state(), State::Running);
    assert!(entry.len() > 5);
    // The controller reports the first job line after the entry: the entry is over.
    m.handle(Event::EntryReached);
    assert_eq!(m.state(), State::Running);
}

#[test]
fn s1_c34_a_stop_inside_a_canned_cycle_is_refused_with_the_word() {
    let text = fixture("linuxcnc_jobs/cnc_linuxcnc_drill_peck.ngc");
    let lines: Vec<&str> = text.lines().collect();
    let g83 = u32::try_from(lines.iter().position(|l| l.contains("G83")).unwrap()).unwrap() + 1;
    let mut m = interrupted_at(&text, g83 + 3);
    let Message::JobList { waiting, .. } = m.job_list() else {
        panic!()
    };
    let row = &waiting[0];
    let cause = row.restart_cause.clone().unwrap_or_default();
    assert_eq!(
        cause, "Cannot rebuild the state before line 14: G83",
        "{row:?}"
    );
    assert!(row.entry_points.is_empty(), "{row:?}");
    let _ = &mut m;
}

#[test]
fn s1_c34_without_the_inis_z_limits_the_retract_height_is_unknown_and_no_entry_is_written() {
    let text = fixture("linuxcnc_jobs/cnc_linuxcnc_two_parts.ngc");
    let m = interrupted_with(&text, 24, false);
    let Message::JobList { waiting, .. } = m.job_list() else {
        panic!()
    };
    assert_eq!(
        waiting[0].restart_cause.as_deref(),
        Some("Retract height unknown"),
        "{:?}",
        waiting[0]
    );
}

#[test]
fn s1_c34_the_retract_height_is_the_inis_z_top_less_the_clearance() {
    let text = fixture("linuxcnc_jobs/cnc_linuxcnc_two_parts.ngc");
    let mut m = interrupted_at(&text, 24);
    m.handle(Event::Travel(Some(curvyo_connector_core::TravelBox {
        min: [-1.0, -1.0],
        max: [300.0, 200.0],
        z: Some([-80.0, 10.0]),
    })));
    let (_, entry) = continue_entry(&mut m);
    assert!(
        entry.iter().any(|l| l == "G53 G0 Z8.000"),
        "the retract is below the top of 10: {entry:?}"
    );
}

#[test]
fn s1_c34_another_tool_in_the_spindle_than_the_jobs_refuses_the_continue() {
    let text = fixture("linuxcnc_jobs/cnc_linuxcnc_two_parts.ngc");
    let mut m = interrupted_at(&text, 24);
    m.handle(Event::ControllerTool(Some(2)));
    let Message::JobList { waiting, .. } = m.job_list() else {
        panic!()
    };
    let line = waiting[0].restart_line.expect("an entry is offered");
    let out = m.handle(Event::Message(
        Message::ContinueJob {
            job_id: job_id(),
            line,
            workpiece: None,
            references: vec![],
            tool: None,
        },
        Peer::host(),
    ));
    assert!(
        !out.commands
            .iter()
            .any(|c| matches!(c, ControllerCommand::StartAt { .. })),
        "{out:?}"
    );
    assert_eq!(m.state(), State::Idle);
    assert!(
        format!("{:?}", out.messages).contains("Tool 2 is in the spindle, the job is at tool 1"),
        "{:?}",
        out.messages
    );
}

#[test]
fn s1_c34_a_refused_start_of_the_entry_gives_the_job_back_with_the_cause() {
    let text = fixture("linuxcnc_jobs/cnc_linuxcnc_two_parts.ngc");
    let mut m = interrupted_at(&text, 24);
    continue_entry(&mut m);
    assert_eq!(m.state(), State::Running);
    let out = m.handle(Event::StartRefused {
        text: "No control of LinuxCNC".to_owned(),
    });
    assert_eq!(m.state(), State::Idle, "{out:?}");
    assert!(
        format!("{:?}", out.messages).contains("Not started: No control of LinuxCNC"),
        "{:?}",
        out.messages
    );
    let Message::JobList { waiting, .. } = m.job_list() else {
        panic!()
    };
    assert_eq!(waiting.len(), 1, "the entry waits in the list again");
}

#[test]
fn s1_c34_an_interruption_before_the_entry_line_gives_the_job_back() {
    let text = fixture("linuxcnc_jobs/cnc_linuxcnc_two_parts.ngc");
    let mut m = interrupted_at(&text, 24);
    continue_entry(&mut m);
    m.handle(Event::JobInterrupted {
        elapsed_ms: 10,
        detail: "Lost the link to LinuxCNC".to_owned(),
    });
    assert_eq!(m.state(), State::Idle);
}

#[test]
fn s1_c42_a_nak_to_pause_shows_its_cause_and_the_state_stays() {
    let mut m = running();
    let out = m.handle(Event::CommandRefused {
        text: "No control of LinuxCNC".to_owned(),
    });
    assert_eq!(m.state(), State::Running);
    assert!(
        format!("{:?}", out.messages).contains("No control of LinuxCNC"),
        "{:?}",
        out.messages
    );
}

fn continue_answer(m: &mut Machine) -> (ErrorCode, String) {
    let Message::JobList { waiting, .. } = m.job_list() else {
        panic!()
    };
    let line = waiting[0].restart_line.unwrap_or(1);
    let out = m.handle(Event::Message(
        Message::ContinueJob {
            job_id: job_id(),
            line,
            workpiece: None,
            references: vec![],
            tool: None,
        },
        Peer::host(),
    ));
    out.messages
        .iter()
        .find_map(|msg| match msg {
            Message::Error { code, message } => Some((*code, message.clone())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no refusal: {:?} {:?}", out.messages, out.commands))
}

#[test]
fn s1_c34_a_continue_while_the_joints_are_not_homed_is_wrong_state_never_home_required() {
    let text = fixture("linuxcnc_jobs/cnc_linuxcnc_two_parts.ngc");
    let mut m = interrupted_at(&text, 24);
    m.handle(Event::NotHomed);
    let (code, words) = continue_answer(&mut m);
    assert_eq!(code, ErrorCode::WrongState);
    assert_eq!(words, "LinuxCNC is not homed");
}

#[test]
fn s1_c34_homed_again_at_the_controller_lets_the_continue_through() {
    let text = fixture("linuxcnc_jobs/cnc_linuxcnc_two_parts.ngc");
    let mut m = interrupted_at(&text, 24);
    m.handle(Event::NotHomed);
    m.handle(Event::Homed);
    let (_, entry) = continue_entry(&mut m);
    assert!(entry.iter().any(|l| l.starts_with("G53 G0 Z")), "{entry:?}");
}

#[test]
fn s1_c34_a_controller_that_names_no_tool_refuses_the_continue_with_the_words() {
    let text = fixture("linuxcnc_jobs/cnc_linuxcnc_two_parts.ngc");
    let mut m = interrupted_at(&text, 24);
    m.handle(Event::ControllerTool(None));
    let Message::JobList { waiting, .. } = m.job_list() else {
        panic!()
    };
    let line = waiting[0].restart_line.expect("an entry is offered");
    let out = m.handle(Event::Message(
        Message::ContinueJob {
            job_id: job_id(),
            line,
            workpiece: None,
            references: vec![],
            tool: None,
        },
        Peer::host(),
    ));
    assert!(
        !out.commands
            .iter()
            .any(|c| matches!(c, ControllerCommand::StartAt { .. })),
        "{out:?}"
    );
    assert_eq!(m.state(), State::Idle);
    assert_eq!(
        status_detail(&m).as_deref(),
        Some("LinuxCNC did not report the tool in the spindle")
    );
}

#[test]
fn s1_c31_a_wait_this_app_does_not_know_decodes_as_other_and_the_status_still_reads() {
    let Message::Status { state, wait, .. } =
        decode(&fixture("decode_only/status_paused_unknown_wait.json")).expect("a status decodes")
    else {
        panic!()
    };
    assert_eq!(wait, Some(Wait::Other));
    assert_eq!(state, State::Paused);
}

#[test]
fn s1_c34_a_stop_inside_a_tool_change_greys_the_continue_with_the_words_never_a_step_nobody_leaves()
{
    use curvyo_connector_core::{JobMap, MapOperation};
    let text = fixture("linuxcnc_jobs/cnc_linuxcnc_tool_change.ngc");
    let map = JobMap {
        operations: vec![
            MapOperation {
                name: "Drill".into(),
                tool: 1,
                passes: vec![13],
            },
            MapOperation {
                name: "Pocket".into(),
                tool: 2,
                passes: vec![25, 35, 45],
            },
        ],
        references: None,
        marks: None,
    };
    // Line 20 is the `G43` after `T2 M6`: the job stopped inside the change.
    let m = interrupted_mapped(&text, 20, true, Some(map));
    let Message::JobList { waiting, .. } = m.job_list() else {
        panic!()
    };
    assert!(waiting[0].entry_points.is_empty(), "{:?}", waiting[0]);
    assert_eq!(
        waiting[0].restart_cause.as_deref(),
        Some("Not for LinuxCNC yet")
    );
}
