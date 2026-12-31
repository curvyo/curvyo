//! `specs/0140` slice 3a at the hub with the fake controller (ADR zc4t decisions 1 to 3): the
//! connector announces the loop in `Welcome`, a looped frame runs lap after lap while its own
//! connection keeps it alive, only that connection keeps, ends or replaces it (even under the
//! same client name), a Stop from a fresh connection ends it, and the close of its connection is
//! the frame stop. Instants are made up: no sleep, no wall time.
#![allow(clippy::unwrap_used, clippy::assert_is_empty)]

use std::time::{Duration, Instant};

use curvyo_connector_core::{ErrorCode, FrameTakes, JobKind, Message, Peer, Role, State};
use curvyo_connector_io::hub::{ControllerChoice, FakeSettings, Hub, HubSettings};
use curvyo_connector_io::spki::SpkiHash;
use sha2::{Digest, Sha256};
use uuid::Uuid;

const FRAME: &str = "G21\nG90\nM5\nM9\nG1 X30.000 Y0.000 F3000 S0\nG1 X30.000 Y20.000 F3000 S0\nG1 X0.000 Y20.000 F3000 S0\nG1 X0.000 Y0.000 F3000 S0\n";
const MOVED: &str = "G21\nG90\nM5\nM9\nG1 X31.000 Y0.000 F3000 S0\nG1 X31.000 Y20.000 F3000 S0\nG1 X0.000 Y20.000 F3000 S0\nG1 X0.000 Y0.000 F3000 S0\n";

/// The loop's connection and another one of the same app.
const MINE: u64 = 7;
const OTHER: u64 = 8;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn hub(dir: &tempfile::TempDir, started: Instant) -> Hub {
    hub_at(dir, started, 20)
}

/// A hub whose fake controller runs `lines_per_second`.
fn hub_at(dir: &tempfile::TempDir, started: Instant, lines_per_second: u32) -> Hub {
    let (hub, _notices) = Hub::new(
        HubSettings {
            state_dir: dir.path().to_owned(),
            controller: ControllerChoice::Fake(FakeSettings {
                lines_per_second,
                alarm_at_line: None,
            }),
            require_local_start: false,
            connector_name: "Test".into(),
            spki: SpkiHash::of_spki_der(b"test"),
        },
        started,
    );
    hub
}

fn sha(text: &str) -> String {
    use std::fmt::Write as _;
    Sha256::digest(text.as_bytes())
        .iter()
        .fold(String::new(), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

/// A frame sent on `connection`; the answers of its submit and its chunk.
fn send(
    hub: &Hub,
    (connection, id): (u64, Uuid),
    text: &str,
    (looped, replaces): (bool, Option<Uuid>),
    now: Instant,
) -> Vec<Message> {
    let peer = Peer::new("Laptop", Role::Owner);
    let submit = Message::SubmitJob {
        job_id: id,
        name: "frame".into(),
        kind: JobKind::Frame,
        dialect: curvyo_connector_core::Dialect::Gcode,
        mode: Some(curvyo_connector_core::JobMode::Laser),
        bytes: text.len() as u64,
        sha256: sha(text),
        step_um: None,
        tools: Vec::new(),
        looped,
        replaces,
    };
    let mut answers = hub.frame_loop_on(connection, submit, &peer, now);
    let chunk = Message::JobChunk {
        job_id: id,
        index: 0,
        text: text.to_owned(),
    };
    answers.extend(hub.handle_message(chunk, &peer, now));
    answers
}

fn keep(hub: &Hub, connection: u64, id: Uuid, now: Instant) -> Vec<Message> {
    let peer = Peer::new("Laptop", Role::Owner);
    hub.frame_loop_on(connection, Message::FrameKeep { job_id: id }, &peer, now)
}

fn frame_id(hub: &Hub) -> Option<Uuid> {
    match hub.status() {
        Message::Status { frame_id, .. } => frame_id,
        _ => None,
    }
}

fn wrong_state(answers: &[Message]) -> bool {
    answers.iter().any(|m| {
        matches!(
            m,
            Message::Error {
                code: ErrorCode::WrongState,
                ..
            }
        )
    })
}

/// Ticks from `from` to `to` in 250 ms steps with a keep-alive on `connection` at each.
fn run_kept(hub: &Hub, connection: u64, id: Uuid, (t0, from, to): (Instant, u64, u64)) {
    for t in (from..=to).step_by(250) {
        hub.tick(t0 + ms(t));
        assert!(keep(hub, connection, id, t0 + ms(t)).is_empty());
    }
}

#[test]
fn c1_c2_the_welcome_announces_the_loop_and_the_frame_power_cap() {
    let dir = tempfile::tempdir().unwrap();
    let hub = hub(&dir, Instant::now());
    assert!(matches!(
        hub.welcome(),
        Message::Welcome {
            frame: Some(FrameTakes {
                looped: true,
                power_cap_permille: 50
            }),
            ..
        }
    ));
}

#[test]
fn c1_c4_a_kept_loop_runs_lap_after_lap_and_takes_its_replacement_at_the_lap_end() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let hub = hub(&dir, t0);
    let id = Uuid::from_u128(1);
    let answers = send(&hub, (MINE, id), FRAME, (true, None), t0);
    assert!(
        answers
            .iter()
            .any(|m| matches!(m, Message::JobAccepted { .. }))
    );
    assert_eq!(hub.state(), State::Framing);
    // 8 lines at 20 lines a second: a lap is 400 ms; 3 s are several laps.
    run_kept(&hub, MINE, id, (t0, 250, 3_000));
    assert_eq!(hub.state(), State::Framing);
    let next = Uuid::from_u128(2);
    let answers = send(&hub, (MINE, next), MOVED, (false, Some(id)), t0 + ms(3_000));
    assert!(
        answers
            .iter()
            .any(|m| matches!(m, Message::JobAccepted { job_id, .. } if *job_id == next)),
        "{answers:?}"
    );
    run_kept(&hub, MINE, id, (t0, 3_250, 4_500));
    assert_eq!(hub.state(), State::Framing);
    assert_eq!(frame_id(&hub), Some(next), "the replacement runs");
    let log = std::fs::read_to_string(dir.path().join("jobs.log")).unwrap();
    assert_eq!(log.matches("Frame: Laptop").count(), 1, "one line per loop");
}

#[test]
fn c3_only_the_loops_connection_holds_it_even_under_the_same_name() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let hub = hub(&dir, t0);
    let id = Uuid::from_u128(1);
    send(&hub, (MINE, id), FRAME, (true, None), t0);
    assert!(wrong_state(&keep(&hub, OTHER, id, t0 + ms(100))));
    let answers = send(
        &hub,
        (OTHER, Uuid::from_u128(3)),
        MOVED,
        (false, Some(id)),
        t0,
    );
    assert!(wrong_state(&answers), "{answers:?}");
    let peer = Peer::new("Laptop", Role::Owner);
    let end = Message::FrameLoopEnd { job_id: id };
    assert!(wrong_state(&hub.frame_loop_on(OTHER, end, &peer, t0)));
    // The other connection's close changes nothing; the keep-alives of the own one count.
    hub.frame_loop_gone(OTHER, t0 + ms(200));
    run_kept(&hub, MINE, id, (t0, 250, 2_000));
    assert_eq!(hub.state(), State::Framing);
    // The own connection's close is the frame stop.
    hub.frame_loop_gone(MINE, t0 + ms(2_100));
    assert_eq!(hub.state(), State::Idle);
}

#[test]
fn c3_without_keep_alives_the_loop_stops_after_the_lease() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let hub = hub(&dir, t0);
    let id = Uuid::from_u128(1);
    send(&hub, (MINE, id), FRAME, (true, None), t0);
    hub.tick(t0 + ms(100));
    hub.tick(t0 + ms(900));
    assert_eq!(hub.state(), State::Framing);
    hub.tick(t0 + ms(1_200));
    assert_eq!(hub.state(), State::Idle, "the lease ran out");
}

#[test]
fn c3_stop_from_a_fresh_connection_ends_the_loop() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let hub = hub(&dir, t0);
    let id = Uuid::from_u128(1);
    send(&hub, (MINE, id), FRAME, (true, None), t0);
    run_kept(&hub, MINE, id, (t0, 250, 1_000));
    let phone = Peer::new("Phone", Role::Member);
    hub.handle_message(Message::Stop, &phone, t0 + ms(1_100));
    assert_eq!(hub.state(), State::Idle);
    hub.tick(t0 + ms(3_000));
    assert_eq!(hub.state(), State::Idle, "nothing restarts");
}

#[test]
fn c1_c3_the_release_finishes_the_lap_under_the_lease_and_then_frees_the_connection() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let hub = hub(&dir, t0);
    let id = Uuid::from_u128(1);
    send(&hub, (MINE, id), FRAME, (true, None), t0);
    run_kept(&hub, MINE, id, (t0, 250, 500));
    let peer = Peer::new("Laptop", Role::Owner);
    let end = Message::FrameLoopEnd { job_id: id };
    assert!(hub.frame_loop_on(MINE, end, &peer, t0 + ms(600)).is_empty());
    // The app keeps the last lap alive until the state leaves Framing, then closes.
    let mut t = 750;
    while hub.state() == State::Framing {
        assert!(t < 5_000, "the last lap ends");
        hub.tick(t0 + ms(t));
        assert!(keep(&hub, MINE, id, t0 + ms(t)).is_empty() || hub.state() != State::Framing);
        t += 250;
    }
    hub.tick(t0 + ms(t + 100));
    assert_eq!(hub.state(), State::Idle, "finished, not stopped");
    hub.frame_loop_gone(MINE, t0 + ms(t + 200));
    assert_eq!(hub.state(), State::Idle);
}

#[test]
fn c3_a_lost_connection_in_the_last_lap_is_the_frame_stop() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let hub = hub(&dir, t0);
    let id = Uuid::from_u128(1);
    send(&hub, (MINE, id), FRAME, (true, None), t0);
    run_kept(&hub, MINE, id, (t0, 250, 500));
    let peer = Peer::new("Laptop", Role::Owner);
    let end = Message::FrameLoopEnd { job_id: id };
    assert!(hub.frame_loop_on(MINE, end, &peer, t0 + ms(600)).is_empty());
    hub.frame_loop_gone(MINE, t0 + ms(650));
    hub.tick(t0 + ms(700));
    hub.tick(t0 + ms(800));
    assert_ne!(hub.state(), State::Framing, "the close stops the last lap");
}

#[test]
fn c3_a_silent_app_in_the_last_lap_is_stopped_by_the_lease() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    // Two lines a second: one lap takes 4 s, the last lap outlives the lease.
    let hub = hub_at(&dir, t0, 2);
    let id = Uuid::from_u128(1);
    send(&hub, (MINE, id), FRAME, (true, None), t0);
    run_kept(&hub, MINE, id, (t0, 250, 500));
    let peer = Peer::new("Laptop", Role::Owner);
    let end = Message::FrameLoopEnd { job_id: id };
    assert!(hub.frame_loop_on(MINE, end, &peer, t0 + ms(510)).is_empty());
    let mut stopped = false;
    for t in (550..=1_600).step_by(50) {
        hub.tick(t0 + ms(t));
        if hub.state() != State::Framing {
            stopped = true;
            break;
        }
    }
    assert!(stopped, "the lease ends the last lap long before its 4 s");
}

#[test]
fn c1_a_controller_that_does_not_loop_announces_no_loop() {
    let dir = tempfile::tempdir().unwrap();
    let (hub, _notices) = Hub::new(
        HubSettings {
            state_dir: dir.path().to_owned(),
            controller: ControllerChoice::None,
            require_local_start: false,
            connector_name: "Test".into(),
            spki: SpkiHash::of_spki_der(b"test"),
        },
        Instant::now(),
    );
    assert!(matches!(
        hub.welcome(),
        Message::Welcome {
            frame: Some(FrameTakes {
                looped: false,
                power_cap_permille: 0
            }),
            ..
        }
    ));
}
