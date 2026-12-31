//! `specs/0140` slice 3b at the hub with the fake controller (architect review of 3a, must-fix 3;
//! ADR zc4t decision 3): a frame that lights the laser runs under the lease of the connection
//! that sent it, even when it runs once, so its close or a silent app is the frame stop; a dark
//! frame that runs once is unchanged and outlives its client (`0118` adrs F4). Instants are made
//! up: no sleep, no wall time.
#![allow(clippy::unwrap_used)]

use std::time::{Duration, Instant};

use curvyo_connector_core::{JobKind, Message, Peer, RejectReason, Role, State};
use curvyo_connector_io::hub::{ControllerChoice, FakeSettings, Hub, HubSettings};
use curvyo_connector_io::spki::SpkiHash;
use sha2::{Digest, Sha256};
use uuid::Uuid;

/// `S50` is 5 % of the fake's `$30=1000`; at 2 lines a second the frame runs 4 s.
const LIT: &str = "G21\nG90\nM5\nG1 X10.000 Y0.000 F3000 S0\nM4\nG1 X30.000 Y0.000 F3000 S50\nG1 X30.000 Y20.000 F3000 S50\nM5\n";
const HOT: &str = "G21\nG90\nM5\nG1 X10.000 Y0.000 F3000 S0\nM4\nG1 X30.000 Y0.000 F3000 S51\nM5\n";
const DARK: &str = "G21\nG90\nM5\nG1 X10.000 Y0.000 F3000 S0\nG1 X30.000 Y0.000 F3000 S0\nG1 X30.000 Y20.000 F3000 S0\nG1 X0.000 Y0.000 F3000 S0\n";

const MINE: u64 = 7;
const OTHER: u64 = 8;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn hub(dir: &tempfile::TempDir, started: Instant) -> Hub {
    let (hub, _notices) = Hub::new(
        HubSettings {
            state_dir: dir.path().to_owned(),
            controller: ControllerChoice::Fake(FakeSettings {
                lines_per_second: 2,
                alarm_at_line: None,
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

fn sha(text: &str) -> String {
    use std::fmt::Write as _;
    Sha256::digest(text.as_bytes())
        .iter()
        .fold(String::new(), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

fn peer() -> Peer {
    Peer::new("Laptop", Role::Owner)
}

/// A frame to run once sent on `connection` as the session sends it.
fn send_once(hub: &Hub, connection: u64, id: Uuid, text: &str, now: Instant) -> Vec<Message> {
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
        looped: false,
        replaces: None,
    };
    let mut answers = hub.handle_message_on(connection, submit, &peer(), now);
    let chunk = Message::JobChunk {
        job_id: id,
        index: 0,
        text: text.to_owned(),
    };
    answers.extend(hub.handle_message_on(connection, chunk, &peer(), now));
    answers
}

fn keep(hub: &Hub, connection: u64, id: Uuid, now: Instant) -> Vec<Message> {
    hub.frame_loop_on(connection, Message::FrameKeep { job_id: id }, &peer(), now)
}

fn rejected(answers: &[Message]) -> Option<RejectReason> {
    answers.iter().find_map(|m| match m {
        Message::JobRejected { reason, .. } => Some(*reason),
        _ => None,
    })
}

#[test]
fn c3_a_powered_frame_that_runs_once_stops_when_its_connection_closes() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let hub = hub(&dir, t0);
    let id = Uuid::from_u128(1);
    assert_eq!(rejected(&send_once(&hub, MINE, id, LIT, t0)), None);
    assert_eq!(hub.state(), State::Framing);
    hub.tick(t0 + ms(250));
    assert!(
        keep(&hub, MINE, id, t0 + ms(250)).is_empty(),
        "kept by its sender"
    );
    // Another connection, under the same client name, neither keeps it nor ends it.
    assert_ne!(keep(&hub, OTHER, id, t0 + ms(300)), Vec::new());
    hub.frame_loop_gone(OTHER, t0 + ms(320));
    assert_eq!(hub.state(), State::Framing);
    hub.frame_loop_gone(MINE, t0 + ms(400));
    hub.tick(t0 + ms(500));
    assert_ne!(hub.state(), State::Framing, "the close is the frame stop");
}

#[test]
fn c3_a_powered_frame_whose_app_falls_silent_stops_after_the_lease() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let hub = hub(&dir, t0);
    let id = Uuid::from_u128(1);
    send_once(&hub, MINE, id, LIT, t0);
    // A sender that closes right after `JobAccepted` (an app before 3b's held connection) is
    // stopped too: the frame never outlives its lease.
    for t in (50..=900).step_by(50) {
        hub.tick(t0 + ms(t));
        assert_eq!(hub.state(), State::Framing, "{t} ms");
    }
    hub.tick(t0 + ms(1_100));
    assert_ne!(hub.state(), State::Framing, "no keep-alive for a second");
}

#[test]
fn c2_a_frame_above_the_cap_is_refused_at_the_hub() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let hub = hub(&dir, t0);
    let answers = send_once(&hub, MINE, Uuid::from_u128(1), HOT, t0);
    assert_eq!(rejected(&answers), Some(RejectReason::FramePower));
    assert_eq!(hub.state(), State::Idle);
}

#[test]
fn c3_a_dark_frame_that_runs_once_outlives_its_client_as_before() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let hub = hub(&dir, t0);
    let id = Uuid::from_u128(1);
    send_once(&hub, MINE, id, DARK, t0);
    hub.frame_loop_gone(MINE, t0 + ms(100));
    for t in (200..=1_600).step_by(200) {
        hub.tick(t0 + ms(t));
    }
    assert_eq!(
        hub.state(),
        State::Framing,
        "no lease, a closing client does not end it"
    );
}

#[test]
fn c3_another_connections_refused_frame_leaves_the_holder_and_the_close_stops_the_frame() {
    // Architect review of 0140, must-fix 2a.
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let hub = hub(&dir, t0);
    let mine = Uuid::from_u128(1);
    assert_eq!(rejected(&send_once(&hub, MINE, mine, LIT, t0)), None);
    let theirs = send_once(&hub, OTHER, Uuid::from_u128(2), LIT, t0 + ms(50));
    assert_eq!(rejected(&theirs), Some(RejectReason::Busy));
    assert_ne!(
        keep(&hub, OTHER, mine, t0 + ms(100)),
        Vec::new(),
        "not the holder"
    );
    assert_eq!(
        keep(&hub, MINE, mine, t0 + ms(150)),
        Vec::new(),
        "kept by its holder"
    );
    hub.frame_loop_gone(MINE, t0 + ms(200));
    hub.tick(t0 + ms(250));
    assert_ne!(
        hub.state(),
        State::Framing,
        "the holder's close is the frame stop, well before the lease"
    );
}

#[test]
fn c3_a_holder_whose_frame_ended_holds_nothing_of_the_next_one() {
    // Architect review of 0140, must-fix 2b.
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let hub = hub(&dir, t0);
    let first = Uuid::from_u128(1);
    send_once(&hub, MINE, first, LIT, t0);
    let mut t = 0;
    while hub.state() == State::Framing {
        t += 250;
        assert!(t < 10_000, "the first frame ends");
        // Kept at the instant of the tick, so the frame ends on the tick (a controller event)
        // and no keep-alive sees it end.
        hub.tick(t0 + ms(t));
        if hub.state() == State::Framing {
            assert_eq!(keep(&hub, MINE, first, t0 + ms(t)), Vec::new(), "{t} ms");
        }
    }
    let next = Uuid::from_u128(2);
    t += 250;
    assert_eq!(
        rejected(&send_once(&hub, OTHER, next, LIT, t0 + ms(t))),
        None
    );
    assert_eq!(hub.state(), State::Framing);
    assert!(
        keep(&hub, OTHER, next, t0 + ms(t + 50)).is_empty(),
        "kept by its own sender"
    );
    hub.frame_loop_gone(MINE, t0 + ms(t + 100));
    hub.tick(t0 + ms(t + 150));
    assert_eq!(
        hub.state(),
        State::Framing,
        "the old holder's close stops nothing"
    );
    hub.frame_loop_gone(OTHER, t0 + ms(t + 200));
    hub.tick(t0 + ms(t + 250));
    assert_ne!(
        hub.state(),
        State::Framing,
        "its own close is the frame stop"
    );
}
