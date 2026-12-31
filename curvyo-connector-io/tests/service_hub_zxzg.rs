//! `specs/zxzg-machine-maintenance` criteria 4 to 6, 10 and 17 at the hub with the fake
//! controller: the counters grow by the time a job ran, in made-up instants (no sleep, no wall
//! time), and the tasks and counters come back after a restart.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use curvyo_connector_core::{
    IntervalCall, JobKind, JobMode, Message, Peer, Role, ServiceEntry, State, legacy_form,
};
use curvyo_connector_io::hub::{ControllerChoice, FakeSettings, Hub, HubSettings};
use curvyo_connector_io::spki::SpkiHash;
use sha2::{Digest, Sha256};
use uuid::Uuid;

const FRAME: &str = "G21\nG90\nM5\nM9\nG1 X30.000 Y0.000 F3000 S0\nG1 X0.000 Y0.000 F3000 S0\n";

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

fn hub(dir: &tempfile::TempDir, started: Instant, alarm_at_line: Option<u32>) -> Hub {
    let (hub, _notices) = Hub::new(
        HubSettings {
            state_dir: dir.path().to_owned(),
            // One line a second: a 400-line job runs for about 400 seconds of passed time.
            controller: ControllerChoice::Fake(FakeSettings {
                lines_per_second: 1,
                alarm_at_line,
                spindle: false,
            }),
            require_local_start: false,
            connector_name: "Test".into(),
            spki: SpkiHash::of_spki_der(b"test"),
        },
        started,
    );
    hub
}

/// Ticks the hub every second of passed time from `from` to `to`, as the serial thread would.
fn advance(hub: &Hub, t0: Instant, from: u64, to: u64) {
    for s in from..=to {
        hub.tick(t0 + secs(s));
    }
}

fn owner() -> Peer {
    Peer::new("Laptop", Role::Owner)
}

fn long_job() -> String {
    let mut text = "G21\nG90\nM4 S0\n".to_owned();
    // The head stays where it is, so the fake's pace is only its lines a second.
    for _ in 0..400 {
        text.push_str("G1 X10 Y5 F6000 S500\n");
    }
    text + "M5\n"
}

fn sha(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .fold(String::new(), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

fn submit(hub: &Hub, id: u128, kind: JobKind, text: &str, now: Instant) {
    let id = Uuid::from_u128(id);
    let message = Message::SubmitJob {
        job_id: id,
        name: "sign.gcode".into(),
        kind,
        dialect: curvyo_connector_core::Dialect::Gcode,
        mode: Some(JobMode::Laser),
        bytes: text.len() as u64,
        sha256: sha(text),
        step_um: None,
        tools: Vec::new(),
        looped: false,
        replaces: None,
    };
    hub.handle_message(message, &owner(), now);
    let chunk = Message::JobChunk {
        job_id: id,
        index: 0,
        text: text.to_owned(),
    };
    hub.handle_message(chunk, &owner(), now);
}

fn start(hub: &Hub, id: u128, now: Instant) {
    hub.handle_message(
        Message::Start {
            job_id: Uuid::from_u128(id),
        },
        &owner(),
        now,
    );
}

fn add_task(hub: &Hub, name: &str, tenths: u32, now: Instant) -> Uuid {
    let answer = hub.service_call(
        Message::AddServiceTask {
            name: name.into(),
            interval: IntervalCall::Tenths(tenths),
            units: false,
        },
        &owner(),
        now,
    );
    tasks_of(&answer).last().unwrap().task_id
}

/// The Job hours tasks, as a client of slice 1 reads the hub's units form.
fn tasks_of(message: &Message) -> Vec<ServiceEntry> {
    match legacy_form(message.clone()) {
        Message::ServiceTasks { tasks, .. } => tasks,
        other => panic!("{other:?}"),
    }
}

fn tasks(hub: &Hub) -> Vec<ServiceEntry> {
    tasks_of(&hub.subscribe_service().0)
}

#[test]
fn a_new_task_reads_zero_and_is_not_due() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let hub = hub(&dir, t0, None);
    add_task(&hub, "Clean lens", 100, t0);
    let entry = &tasks(&hub)[0];
    assert_eq!((entry.counted_s, entry.due), (0, false));
    assert_eq!(entry.interval_tenths, 100);
}

#[test]
fn ac4_a_job_that_ran_six_minutes_and_completed_reads_a_tenth_of_an_hour() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let hub = hub(&dir, t0, None);
    add_task(&hub, "Clean lens", 1, t0);
    submit(&hub, 1, JobKind::Job, &long_job(), t0);
    start(&hub, 1, t0);
    assert_eq!(hub.state(), State::Running);
    advance(&hub, t0, 1, 1_000);
    assert!(
        matches!(hub.state(), State::Done { .. }),
        "{:?}",
        hub.state()
    );
    let entry = &tasks(&hub)[0];
    // 403 lines at one a second: about 6 minutes.
    assert!(
        (395..=410).contains(&entry.counted_s),
        "{}",
        entry.counted_s
    );
    assert!(entry.due, "a 0.1 h task is due after six minutes");
}

#[test]
fn ac5_a_stopped_job_counts_the_time_it_ran() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let hub = hub(&dir, t0, None);
    add_task(&hub, "Clean lens", 100, t0);
    submit(&hub, 1, JobKind::Job, &long_job(), t0);
    start(&hub, 1, t0);
    advance(&hub, t0, 1, 180);
    hub.handle_message(Message::Stop, &owner(), t0 + secs(180));
    hub.tick(t0 + secs(900));
    let counted = tasks(&hub)[0].counted_s;
    assert!((179..=181).contains(&counted), "{counted}");
}

#[test]
fn ac5_a_job_that_ends_in_an_alarm_counts_the_time_it_ran() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let hub = hub(&dir, t0, Some(61));
    add_task(&hub, "Clean lens", 100, t0);
    submit(&hub, 1, JobKind::Job, &long_job(), t0);
    start(&hub, 1, t0);
    advance(&hub, t0, 1, 300);
    assert_eq!(hub.state(), State::Alarm);
    let counted = tasks(&hub)[0].counted_s;
    assert!((55..=65).contains(&counted), "{counted}");
}

#[test]
fn ac5_a_job_that_was_rejected_before_it_started_counts_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let hub = hub(&dir, t0, None);
    add_task(&hub, "Clean lens", 100, t0);
    // A wrong checksum is refused at the end of the transfer.
    let id = Uuid::from_u128(1);
    let text = long_job();
    let message = Message::SubmitJob {
        job_id: id,
        name: "bad.gcode".into(),
        kind: JobKind::Job,
        dialect: curvyo_connector_core::Dialect::Gcode,
        mode: Some(JobMode::Laser),
        bytes: text.len() as u64,
        sha256: sha("something else"),
        step_um: None,
        tools: Vec::new(),
        looped: false,
        replaces: None,
    };
    hub.handle_message(message, &owner(), t0);
    let chunk = Message::JobChunk {
        job_id: id,
        index: 0,
        text,
    };
    hub.handle_message(chunk, &owner(), t0);
    hub.tick(t0 + secs(600));
    assert_eq!(tasks(&hub)[0].counted_s, 0);
}

#[test]
fn ac6_paused_time_is_not_counted() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let hub = hub(&dir, t0, None);
    add_task(&hub, "Clean lens", 100, t0);
    submit(&hub, 1, JobKind::Job, &long_job(), t0);
    start(&hub, 1, t0);
    advance(&hub, t0, 1, 120);
    hub.handle_message(Message::Pause, &owner(), t0 + secs(120));
    assert_eq!(hub.state(), State::Paused);
    hub.tick(t0 + secs(720));
    hub.handle_message(
        Message::Resume { skip_addons: false },
        &owner(),
        t0 + secs(720),
    );
    advance(&hub, t0, 721, 780);
    hub.handle_message(Message::Stop, &owner(), t0 + secs(780));
    let counted = tasks(&hub)[0].counted_s;
    assert!((177..=183).contains(&counted), "{counted}");
}

#[test]
fn ac17_home_jog_and_frame_do_not_change_the_counters() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let hub = hub(&dir, t0, None);
    add_task(&hub, "Clean lens", 100, t0);
    hub.home(&owner(), t0);
    hub.tick(t0 + secs(30));
    let hold = Message::Jog {
        axis: curvyo_connector_core::JogAxis::X,
        direction: curvyo_connector_core::JogDirection::Plus,
        step: curvyo_connector_core::JogStep::Ten,
        hold: true,
    };
    hub.jog(hold, &owner(), t0 + secs(30));
    hub.tick(t0 + secs(33));
    hub.jog(Message::JogStop, &owner(), t0 + secs(33));
    submit(&hub, 1, JobKind::Job, &long_job(), t0 + secs(40));
    submit(&hub, 2, JobKind::Frame, FRAME, t0 + secs(40));
    assert_eq!(hub.state(), State::Framing);
    hub.tick(t0 + secs(400));
    assert_eq!(hub.state(), State::Ready);
    assert_eq!(tasks(&hub)[0].counted_s, 0);
}

#[test]
fn ac10_tasks_and_counters_survive_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    {
        let hub = hub(&dir, t0, None);
        add_task(&hub, "Clean lens", 100, t0);
        add_task(&hub, "Clean mirrors", 500, t0);
        submit(&hub, 1, JobKind::Job, &long_job(), t0);
        start(&hub, 1, t0);
        advance(&hub, t0, 1, 100);
        hub.handle_message(Message::Stop, &owner(), t0 + secs(100));
    }
    let hub = hub(&dir, t0, None);
    let back = tasks(&hub);
    assert_eq!(back.len(), 2);
    assert_eq!(back[0].name, "Clean lens");
    assert!(
        (99..=101).contains(&back[0].counted_s),
        "{}",
        back[0].counted_s
    );
    assert_eq!(back[1].name, "Clean mirrors");
    let file = std::fs::read_to_string(curvyo_connector_io::machine_dir::path_of(
        dir.path(),
        "service.json",
    ))
    .unwrap();
    assert!(file.contains("\"format\": 1"), "{file}");
}

#[test]
fn ac10_a_damaged_service_file_is_kept_aside_and_logged() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        curvyo_connector_io::machine_dir::path_of(dir.path(), "service.json"),
        "{broken",
    )
    .unwrap();
    let hub = hub(&dir, Instant::now(), None);
    assert_eq!(tasks(&hub).len(), 0);
    assert!(curvyo_connector_io::machine_dir::path_of(dir.path(), "service.json.damaged").exists());
    let admin = std::fs::read_to_string(dir.path().join("admin.log"))
        .map(|t| curvyo_connector_core::log_chain::entries(&t))
        .unwrap();
    assert!(admin.contains("\tservice-dropped\t"), "{admin}");
}

#[test]
fn ac9_mark_done_resets_the_counter_and_a_second_press_logs_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let hub = hub(&dir, t0, None);
    let id = add_task(&hub, "Clean lens", 1, t0);
    submit(&hub, 1, JobKind::Job, &long_job(), t0);
    start(&hub, 1, t0);
    advance(&hub, t0, 1, 1_000);
    assert!(tasks(&hub)[0].due);
    let done = Message::MarkServiceDone {
        task_id: id,
        units: false,
    };
    let after = tasks_of(&hub.service_call(done.clone(), &owner(), t0 + secs(1_000)));
    assert_eq!((after[0].counted_s, after[0].due), (0, false));
    assert!(after[0].last_done.is_some());
    hub.service_call(done, &owner(), t0 + secs(1_001));
    let admin = std::fs::read_to_string(dir.path().join("admin.log"))
        .map(|t| curvyo_connector_core::log_chain::entries(&t))
        .unwrap();
    assert_eq!(admin.matches("\tservice-done\t").count(), 1, "{admin}");
}

#[test]
fn an_unknown_task_is_named_and_the_followers_get_every_change() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let hub = hub(&dir, t0, None);
    let (_, follower) = hub.subscribe_service();
    let gone = Message::RemoveServiceTask {
        task_id: Uuid::from_u128(9),
        units: false,
    };
    assert!(matches!(
        hub.service_call(gone, &owner(), t0),
        Message::Error {
            code: curvyo_connector_core::ErrorCode::UnknownTask,
            ..
        }
    ));
    assert!(follower.try_recv().is_err(), "a refusal changes nothing");
    add_task(&hub, "Clean lens", 100, t0);
    assert_eq!(tasks_of(&follower.try_recv().unwrap()).len(), 1);
}

#[test]
fn a_run_in_progress_is_written_once_a_minute() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let hub = hub(&dir, t0, None);
    add_task(&hub, "Clean lens", 100, t0);
    submit(&hub, 1, JobKind::Job, &long_job(), t0);
    start(&hub, 1, t0);
    advance(&hub, t0, 1, 130);
    hub.freeze_store();
    let file = std::fs::read_to_string(curvyo_connector_io::machine_dir::path_of(
        dir.path(),
        "service.json",
    ))
    .unwrap();
    let stored: serde_json::Value = serde_json::from_str(&file).unwrap();
    let counted = stored["tasks"][0]["counted"].as_u64().unwrap();
    assert!((115..=125).contains(&counted), "two checkpoints: {counted}");
}

#[test]
fn a_stop_for_exit_writes_the_run_so_far() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let hub = hub(&dir, t0, None);
    add_task(&hub, "Clean lens", 100, t0);
    submit(&hub, 1, JobKind::Job, &long_job(), t0);
    start(&hub, 1, t0);
    advance(&hub, t0, 1, 50);
    assert!(hub.stop_for_exit(t0 + secs(50)).is_some());
    let file = std::fs::read_to_string(curvyo_connector_io::machine_dir::path_of(
        dir.path(),
        "service.json",
    ))
    .unwrap();
    let stored: serde_json::Value = serde_json::from_str(&file).unwrap();
    let counted = stored["tasks"][0]["counted"].as_u64().unwrap();
    assert!(
        (49..=51).contains(&counted),
        "the 50 s before the exit: {counted}"
    );
}
