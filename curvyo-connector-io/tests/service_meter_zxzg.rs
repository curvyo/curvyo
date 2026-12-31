//! `specs/zxzg-machine-maintenance` slice 3 at the hub (criteria 31 to 34): Spindle hours from a
//! CNC job on the fake controller with a pause, Cut metres from a `CutcutGo` square on the fake
//! controller and from the HPGL square through the HPGL controller, and a frame counting
//! nothing. Made-up instants only (no sleep, no wall time).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use curvyo_connector_core::{
    Dialect, FlowControl, IntervalCall, JobKind, JobMode, JobResult, Message, Peer, Role,
    ServiceUnit, State, UnitEntry,
};
use curvyo_connector_io::grbl::Timing;
use curvyo_connector_io::hub::{ControllerChoice, FakeSettings, Hub, HubSettings, SerialSettings};
use curvyo_connector_io::spki::SpkiHash;
use sha2::{Digest, Sha256};
use uuid::Uuid;

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

fn hub(choice: ControllerChoice) -> (Hub, Instant, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let started = Instant::now();
    let (hub, _notices) = Hub::new(
        HubSettings {
            state_dir: dir.path().to_owned(),
            controller: choice,
            require_local_start: false,
            connector_name: "Test".into(),
            spki: SpkiHash::of_spki_der(b"test"),
        },
        started,
    );
    (hub, started, dir)
}

/// One line a second: a job of n lines runs for about n seconds of passed time.
fn fake() -> ControllerChoice {
    ControllerChoice::Fake(FakeSettings {
        lines_per_second: 1,
        alarm_at_line: None,
        spindle: false,
    })
}

fn owner() -> Peer {
    Peer::new("Laptop", Role::Owner)
}

fn sha(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .fold(String::new(), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

/// Sends and starts `text` as job `id` of `dialect` with the plotter step `step_um`.
fn run(hub: &Hub, id: u128, job: (Dialect, Option<u32>, &str), now: Instant) {
    let (dialect, step_um, text) = job;
    let job_id = Uuid::from_u128(id);
    let mode = (dialect == Dialect::Gcode).then_some(JobMode::Laser);
    let submit = Message::SubmitJob {
        job_id,
        name: "job".into(),
        kind: JobKind::Job,
        dialect,
        mode,
        bytes: text.len() as u64,
        sha256: sha(text),
        step_um,
        tools: Vec::new(),
        looped: false,
        replaces: None,
    };
    hub.handle_message(submit, &Peer::host(), now);
    let chunk = Message::JobChunk {
        job_id,
        index: 0,
        text: text.to_owned(),
    };
    hub.handle_message(chunk, &Peer::host(), now);
    hub.handle_message(Message::Start { job_id }, &Peer::host(), now);
}

fn add(hub: &Hub, name: &str, unit: ServiceUnit, interval: u32, now: Instant) {
    let call = Message::AddServiceTask {
        name: name.into(),
        interval: IntervalCall::Unit { unit, interval },
        units: true,
    };
    hub.service_call(call, &owner(), now);
}

fn tasks(hub: &Hub) -> Vec<UnitEntry> {
    match hub.subscribe_service().0 {
        Message::ServiceTasks { unit_tasks, .. } => unit_tasks,
        other => panic!("{other:?}"),
    }
}

fn ticks(hub: &Hub, t0: Instant, from: u64, to: u64) {
    for s in from..=to {
        hub.tick(t0 + secs(s));
    }
}

/// A CNC job: the spindle on at line 3, `lines` moves below Z0, off again.
fn cnc_job(lines: usize) -> String {
    let mut text = "G21\nG90\nM3 S12000\nG0 Z5\nG1 Z-1 F100\n".to_owned();
    for n in 0..lines {
        let _ = writeln!(text, "G1 X{} Y0 F600", n % 2);
    }
    text + "M5\nG0 Z5\n"
}

#[test]
fn ac31_spindle_hours_count_the_turning_spindle_and_not_the_pause() {
    let (hub, t0, _dir) = hub(fake());
    add(
        &hub,
        "Check collet and spindle",
        ServiceUnit::SpindleHours,
        1,
        t0,
    );
    add(&hub, "Lubricate rails", ServiceUnit::JobHours, 1_000, t0);
    run(&hub, 1, (Dialect::Gcode, None, &cnc_job(360)), t0);
    ticks(&hub, t0, 1, 120);
    hub.handle_message(Message::Pause, &owner(), t0 + secs(120));
    ticks(&hub, t0, 121, 720);
    hub.handle_message(
        Message::Resume { skip_addons: false },
        &owner(),
        t0 + secs(720),
    );
    ticks(&hub, t0, 721, 1_200);
    assert_eq!(
        hub.state(),
        State::Done {
            result: JobResult::Completed
        }
    );
    let tasks = tasks(&hub);
    // Line 3 to line 366 at one a second: about 6 minutes; the 10-minute pause is not counted.
    assert!((355..=368).contains(&tasks[0].counted), "{tasks:?}");
    assert!(tasks[0].due, "0.1 spindle hours");
    // Job hours count the whole run, the pause excluded.
    assert!((365..=375).contains(&tasks[1].counted), "{tasks:?}");
}

#[test]
fn ac31_a_job_without_a_turning_spindle_counts_no_spindle_time() {
    let (hub, t0, _dir) = hub(fake());
    add(
        &hub,
        "Check collet and spindle",
        ServiceUnit::SpindleHours,
        1,
        t0,
    );
    let job = cnc_job(30).replace("M3 S12000", "M3 S0");
    run(&hub, 1, (Dialect::Gcode, None, &job), t0);
    ticks(&hub, t0, 1, 100);
    assert_eq!(tasks(&hub)[0].counted, 0);
}

const CUTCUTGO_SQUARE: &str = "G21 G90\nG1 Z0 F10\nG0 X10 Y-10\nG1 Z-10 F10\nG1 X110 Y-10 F1500\n\
G1 X110 Y-110\nG1 X10 Y-110\nG1 X10 Y-10\nG1 Z0 F10\nG0 X0 Y0\nM30\n";

#[test]
fn ac33_cut_metres_count_a_cutcutgo_square_and_three_make_a_metre_due() {
    let (hub, t0, _dir) = hub(fake());
    add(&hub, "Replace the blade", ServiceUnit::CutMetres, 1, t0);
    for n in 0..3_u64 {
        run(
            &hub,
            u128::from(n) + 1,
            (Dialect::Gcode, None, CUTCUTGO_SQUARE),
            t0 + secs(n * 100),
        );
        ticks(&hub, t0, n * 100 + 1, n * 100 + 60);
        let task = &tasks(&hub)[0];
        assert_eq!(task.counted, 400 * (n + 1), "{task:?}");
        assert_eq!(task.due, n == 2, "1.2 of 1 m after the third");
    }
}

#[test]
fn ac34_a_job_that_cannot_be_read_marks_the_cut_task_and_counts_nothing() {
    let (hub, t0, _dir) = hub(fake());
    add(&hub, "Replace the blade", ServiceUnit::CutMetres, 1, t0);
    // G-code without a Z move: the cut cannot be told from the travel.
    run(&hub, 1, (Dialect::Gcode, None, "G21\nG1 X100 F600\n"), t0);
    ticks(&hub, t0, 1, 30);
    let task = &tasks(&hub)[0];
    assert!(task.unmeasured, "{task:?}");
    assert_eq!(task.counted, 0);
    run(
        &hub,
        2,
        (Dialect::Gcode, None, CUTCUTGO_SQUARE),
        t0 + secs(40),
    );
    ticks(&hub, t0, 41, 100);
    let task = &tasks(&hub)[0];
    assert!(!task.unmeasured, "the next measured job clears it");
    assert_eq!(task.counted, 400);
}

#[test]
fn ac32_a_frame_changes_no_spindle_or_cut_counter() {
    let (hub, t0, _dir) = hub(fake());
    add(
        &hub,
        "Check collet and spindle",
        ServiceUnit::SpindleHours,
        1,
        t0,
    );
    add(&hub, "Replace the blade", ServiceUnit::CutMetres, 1, t0);
    let frame = "G21\nG90\nM5\nM9\nG1 X30.000 Y0.000 F3000 S0\nG1 X0.000 Y0.000 F3000 S0\n";
    let job_id = Uuid::from_u128(9);
    let submit = Message::SubmitJob {
        job_id,
        name: "frame".into(),
        kind: JobKind::Frame,
        dialect: Dialect::Gcode,
        mode: Some(JobMode::Laser),
        bytes: frame.len() as u64,
        sha256: sha(frame),
        step_um: None,
        tools: Vec::new(),
        looped: false,
        replaces: None,
    };
    hub.handle_message(submit, &owner(), t0);
    hub.handle_message(
        Message::JobChunk {
            job_id,
            index: 0,
            text: frame.into(),
        },
        &owner(),
        t0,
    );
    let mut framed = false;
    for s in 1..=60 {
        hub.tick(t0 + secs(s));
        framed |= hub.state() == State::Framing;
    }
    assert!(framed, "the frame ran");
    for task in tasks(&hub) {
        assert_eq!((task.counted, task.unmeasured), (0, false), "{task:?}");
    }
}

/// An HPGL cutter that takes every byte and never holds.
fn hpgl_until_done(hub: &Hub, started: Instant) {
    let mut at = Duration::ZERO;
    for _ in 0..10_000 {
        at += Duration::from_millis(10);
        hub.exchange(&[], started + at);
        if matches!(hub.state(), State::Done { .. }) {
            return;
        }
    }
    panic!("the job did not end: {:?}", hub.state());
}

const HPGL_SQUARE: &str =
    "IN;\nVS20;\nFS32;\nPU0,4000;\nPD4000,4000,4000,0,0,0,0,4000;\nPU;\nSP0;\n";

#[test]
fn ac33_34_an_hpgl_square_through_the_cutter_reads_400_mm() {
    let serial = SerialSettings {
        port: "/dev/ttyCutter".into(),
        baud: 9_600,
        spindle: false,
        timing: Timing::default(),
        cutter: Some(FlowControl::XonXoff),
    };
    let (hub, started, _dir) = hub(ControllerChoice::Serial(serial.clone()));
    hub.attach_serial(&serial, started);
    hub.exchange(&[], started);
    add(
        &hub,
        "Clean the blade holder",
        ServiceUnit::CutMetres,
        1,
        started,
    );
    run(&hub, 1, (Dialect::Hpgl, Some(25), HPGL_SQUARE), started);
    hpgl_until_done(&hub, started);
    assert_eq!(tasks(&hub)[0].counted, 400);
}
