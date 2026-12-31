//! `specs/0177` criteria 11, 38 and 43 with two machines on one connector; all times are passed
//! in.

use std::sync::Arc;
use std::time::{Duration, Instant};

use curvyo_connector_core::{
    Dialect, ErrorCode, IntervalCall, JobKind, JobMode, JobResult, Message, Peer, State,
    legacy_form,
};
use uuid::Uuid;

use super::failed::tests::{Panics, at, detail, fake};
use super::{Hub, HubSettings};
use crate::connector::Connector;
use crate::connector::common::Common;
use crate::machine_dir::MachineDir;
use crate::ports::Devices;
use crate::spki::SpkiHash;

/// A connector with two `fake` machines at one line a second.
fn two(start: Instant) -> (Connector, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let spki = SpkiHash::of_spki_der(b"test");
    let settings = HubSettings {
        state_dir: dir.path().to_owned(),
        controller: fake(),
        require_local_start: false,
        connector_name: "Test".into(),
        spki,
    };
    let (common, _notices) = Common::new(&settings, Devices::default());
    let common = Arc::new(common);
    let hubs = [
        "11111111-1111-4111-8111-111111111111",
        "22222222-2222-4222-8222-222222222222",
    ]
    .map(|id| {
        let folder = MachineDir::of(dir.path(), id.parse().unwrap());
        crate::identity::make_dir(&folder.path).unwrap();
        Arc::new(Hub::in_folder(&common, fake(), folder, start))
    });
    (Connector::of(common, hubs.to_vec(), spki), dir)
}

/// Sends a job of 400 lines; its id.
fn send(hub: &Hub, id: u128, now: Instant) -> Uuid {
    let job_id = Uuid::from_u128(id);
    let text = format!(
        "G21\nG90\nM4 S0\n{}M5\n",
        "G1 X10 Y5 F6000 S500\n".repeat(400)
    );
    let submit = Message::SubmitJob {
        job_id,
        name: "a.gcode".into(),
        kind: JobKind::Job,
        dialect: Dialect::Gcode,
        mode: Some(JobMode::Laser),
        bytes: text.len() as u64,
        step_um: None,
        tools: Vec::new(),
        looped: false,
        replaces: None,
        sha256: {
            use sha2::Digest as _;
            crate::hex::encode(&sha2::Sha256::digest(text.as_bytes()))
        },
    };
    hub.handle_message(submit, &Peer::host(), now);
    let chunk = Message::JobChunk {
        job_id,
        index: 0,
        text,
    };
    hub.handle_message(chunk, &Peer::host(), now);
    job_id
}

fn submit(hub: &Hub, id: u128, now: Instant) -> Uuid {
    let job_id = send(hub, id, now);
    assert_eq!(hub.state(), State::Ready);
    job_id
}

fn run(hub: &Hub, id: u128, now: Instant) {
    let job_id = submit(hub, id, now);
    hub.handle_message(Message::Start { job_id }, &Peer::host(), now);
    assert_eq!(hub.state(), State::Running);
}

fn line(hub: &Hub) -> u32 {
    match hub.status() {
        Message::Status { job: Some(job), .. } => job.line,
        other => panic!("{other:?}"),
    }
}

#[test]
fn c11_b_goes_on_when_the_controller_of_a_panics() {
    let start = Instant::now();
    let (connector, _dir) = two(start);
    let hubs = connector.hubs();
    let [a, b] = &hubs[..] else { panic!() };
    run(a, 1, start);
    run(b, 2, start);
    a.set_test_controller(Box::new(Panics { on_command: false }));
    a.tick(at(start, 2000));
    assert_eq!(a.state(), State::NoController);
    assert_eq!(detail(a).as_deref(), Some("Controller failed"));
    let before = line(b);
    b.tick(at(start, 5000));
    assert_eq!(b.state(), State::Running);
    assert!(line(b) > before);
    let told: Vec<_> = connector.machines(None).iter().map(|m| m.state).collect();
    assert_eq!(told, [State::NoController, State::Running]);
}

#[test]
fn a_machine_that_hangs_holds_up_nothing_of_the_other() {
    let start = Instant::now();
    let (connector, _dir) = two(start);
    let hubs = connector.hubs();
    let [a, b] = &hubs[..] else { panic!() };
    let hangs = a.lock();
    // On this thread: a call that waited for A would never come back.
    run(b, 2, start);
    b.tick(at(start, 5000));
    let told: Vec<_> = connector.machines(None).iter().map(|m| m.state).collect();
    assert_eq!(told, [State::Idle, State::Running], "A as it was last");
    assert_eq!(connector.machine_ids(None).len(), 2);
    drop(hangs);
}

#[test]
fn c43_a_closed_machine_takes_no_start_until_it_is_opened() {
    let start = Instant::now();
    let (connector, _dir) = two(start);
    let hubs = connector.hubs();
    let [a, b] = &hubs[..] else { panic!() };
    let job_id = submit(a, 1, start);
    let closing = connector.close_for_starts();
    let answers = a.handle_message(Message::Start { job_id }, &Peer::host(), start);
    assert!(
        matches!(
            answers[..],
            [Message::Error {
                code: ErrorCode::WrongState,
                ..
            }]
        ),
        "{answers:?}"
    );
    assert!(a.local_start(start).is_none());
    b.handle_message(Message::Home, &Peer::host(), start);
    assert_eq!((a.state(), b.state()), (State::Ready, State::Idle));
    drop(closing);
    a.handle_message(Message::Start { job_id }, &Peer::host(), start);
    assert_eq!(a.state(), State::Running);
}

/// One tick a second from `from` to `to` seconds after `start`.
fn advance(hub: &Hub, start: Instant, from: u64, to: u64) {
    for second in from..=to {
        hub.tick(start + Duration::from_secs(second));
    }
}

#[test]
fn c43_run_next_starts_nothing_on_a_closed_machine_and_goes_on_when_opened() {
    let start = Instant::now();
    let (connector, _dir) = two(start);
    let hubs = connector.hubs();
    let [a, _] = &hubs[..] else { panic!() };
    run(a, 1, start);
    let next = send(a, 2, start);
    let mark = Message::SetRunNext {
        job_id: next,
        on: true,
    };
    a.handle_message(mark, &Peer::host(), start);
    // A `Shutdown` that may stop the job: the job ends by itself before the stop comes.
    let closing = connector.close_for_starts();
    advance(a, start, 1, 500);
    let done = State::Done {
        result: JobResult::Completed,
    };
    assert_eq!(a.state(), done);
    assert_eq!(a.summary().waiting, 1, "the next job waits");
    assert!(!connector.exit_would_stop());
    // The connector stays after all: the chain is not broken.
    drop(closing);
    advance(a, start, 501, 502);
    assert_eq!((a.state(), a.summary().waiting), (State::Running, 0));
}

#[test]
fn service_tasks_count_per_machine() {
    let start = Instant::now();
    let (connector, _dir) = two(start);
    let hubs = connector.hubs();
    let [a, b] = &hubs[..] else { panic!() };
    for hub in [a, b] {
        let task = Message::AddServiceTask {
            name: "Clean lens".into(),
            interval: IntervalCall::Tenths(1),
            units: false,
        };
        hub.service_call(task, &Peer::host(), start);
    }
    run(a, 1, start);
    // Six minutes are a tenth of an hour.
    advance(a, start, 1, 370);
    advance(b, start, 1, 370);
    let due = |hub: &Hub| match legacy_form(hub.subscribe_service().0) {
        Message::ServiceTasks { tasks, .. } => tasks[0].due,
        other => panic!("{other:?}"),
    };
    assert!(due(a));
    assert!(!due(b));
}
