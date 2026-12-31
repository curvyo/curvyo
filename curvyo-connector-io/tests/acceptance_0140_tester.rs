//! Independent acceptance tests for `specs/0140-laser-positioning` at the connector (criteria
//! 1, 3, 4, 8): the loop is announced for the controllers that run it and refused elsewhere, a
//! looped frame lives on a one second lease, a replacement switches at the lap end, a loop under
//! `--require-local-start` waits once, and every end of a looped frame leaves `M5` as the last
//! spindle word on the GRBL simulator. Written from the specification. Time is made up: no sleep,
//! no wall time.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::float_cmp,
    clippy::assert_is_empty
)]

mod common;

use std::time::{Duration, Instant};

use common::grbl_bench::Bench;
use common::grbl_sim::{SimConfig, Spindle};
use curvyo_connector_core::{
    Dialect, Event, FrameTakes, JobKind, JobMode, Message, Peer, Role, State,
};
use curvyo_connector_io::hub::{ControllerChoice, FakeSettings, Hub, HubSettings};
use curvyo_connector_io::spki::SpkiHash;
use sha2::{Digest, Sha256};
use uuid::Uuid;

const FRAME: &str = "G21\nG90\nM5\nM9\nG1 X30.000 Y0.000 F3000 S0\nG1 X30.000 Y20.000 F3000 S0\nG1 X0.000 Y20.000 F3000 S0\nG1 X0.000 Y0.000 F3000 S0\n";
const MOVED: &str = "G21\nG90\nM5\nM9\nG1 X31.000 Y0.000 F3000 S0\nG1 X31.000 Y20.000 F3000 S0\nG1 X0.000 Y20.000 F3000 S0\nG1 X0.000 Y0.000 F3000 S0\n";
const GRBL_DARK: &str = "; Curvyo frame: a\nG21\nG90\nG17\nM5\nM9\nG1 X-20.000 Y-20.000 F3000 S0\nG1 X-60.000 Y-20.000 F3000 S0\nG1 X-60.000 Y-40.000 F3000 S0\nG1 X-20.000 Y-40.000 F3000 S0\nG1 X-20.000 Y-20.000 F3000 S0\n";
const GRBL_LIT: &str = "; Curvyo frame: a\nG21\nG90\nG17\nM5\nM9\nG1 X-20.000 Y-20.000 F3000 S0\nM4\nG1 X-60.000 Y-20.000 F3000 S50\nG1 X-60.000 Y-40.000 F3000 S50\nG1 X-20.000 Y-40.000 F3000 S50\nG1 X-20.000 Y-20.000 F3000 S50\nM5\n";

const MINE: u64 = 1;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn hub_with(
    dir: &tempfile::TempDir,
    controller: ControllerChoice,
    require_local_start: bool,
    now: Instant,
) -> Hub {
    Hub::new(
        HubSettings {
            state_dir: dir.path().to_owned(),
            controller,
            require_local_start,
            connector_name: "Test".into(),
            spki: SpkiHash::of_spki_der(b"test"),
        },
        now,
    )
    .0
}

fn fake(dir: &tempfile::TempDir, now: Instant) -> Hub {
    hub_with(
        dir,
        ControllerChoice::Fake(FakeSettings {
            lines_per_second: 20,
            alarm_at_line: None,
        }),
        false,
        now,
    )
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

fn submit(
    hub: &Hub,
    id: Uuid,
    text: &str,
    looped: bool,
    replaces: Option<Uuid>,
    now: Instant,
) -> Vec<Message> {
    let peer = Peer::new("Laptop", Role::Owner);
    let message = Message::SubmitJob {
        job_id: id,
        name: "frame".into(),
        kind: JobKind::Frame,
        dialect: Dialect::Gcode,
        mode: Some(JobMode::Laser),
        bytes: text.len() as u64,
        sha256: sha(text),
        step_um: None,
        tools: Vec::new(),
        looped,
        replaces,
    };
    let mut answers = hub.frame_loop_on(MINE, message, &peer, now);
    answers.extend(hub.handle_message(
        Message::JobChunk {
            job_id: id,
            index: 0,
            text: text.to_owned(),
        },
        &peer,
        now,
    ));
    answers
}

fn keep(hub: &Hub, id: Uuid, now: Instant) {
    let peer = Peer::new("Laptop", Role::Owner);
    let answers = hub.frame_loop_on(MINE, Message::FrameKeep { job_id: id }, &peer, now);
    assert!(answers.is_empty(), "{answers:?}");
}

fn frame_id(hub: &Hub) -> Option<Uuid> {
    match hub.status() {
        Message::Status { frame_id, .. } => frame_id,
        _ => None,
    }
}

#[test]
fn c1_the_connector_announces_the_loop_for_its_fake_controller_only_with_the_cap() {
    let dir = tempfile::tempdir().unwrap();
    let hub = fake(&dir, Instant::now());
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
fn c1_a_connector_without_a_loop_announces_none_and_refuses_a_looped_frame() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let hub = hub_with(&dir, ControllerChoice::None, false, t0);
    assert!(matches!(
        hub.welcome(),
        Message::Welcome {
            frame: Some(FrameTakes { looped: false, .. }),
            ..
        }
    ));
    let answers = submit(&hub, Uuid::from_u128(1), FRAME, true, None, t0);
    assert_ne!(hub.state(), State::Framing, "no loop runs: {answers:?}");
    assert!(
        answers
            .iter()
            .any(|m| matches!(m, Message::Error { .. } | Message::JobRejected { .. })),
        "the refusal says so: {answers:?}"
    );
    assert!(frame_id(&hub).is_none());
}

#[test]
fn c3_the_lease_is_one_second_and_every_keep_alive_renews_it() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let hub = fake(&dir, t0);
    let id = Uuid::from_u128(1);
    submit(&hub, id, FRAME, true, None, t0);
    assert_eq!(hub.state(), State::Framing);
    // Kept every 900 ms (inside the lease): it runs on for several seconds.
    for t in (900..=4_500).step_by(900) {
        hub.tick(t0 + ms(t));
        keep(&hub, id, t0 + ms(t));
        assert_eq!(hub.state(), State::Framing, "kept at {t} ms");
    }
    // Then nothing: after more than the lease it is the frame stop.
    hub.tick(t0 + ms(4_500 + 950));
    assert_eq!(hub.state(), State::Framing, "inside the lease still");
    hub.tick(t0 + ms(4_500 + 1_300));
    assert_eq!(hub.state(), State::Idle, "past the lease the laser is off");
}

#[test]
fn c4_a_replacement_waits_for_the_lap_end_and_the_loop_is_never_left() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let hub = fake(&dir, t0);
    let first = Uuid::from_u128(1);
    let next = Uuid::from_u128(2);
    submit(&hub, first, FRAME, true, None, t0);
    for t in (250..=1_000).step_by(250) {
        hub.tick(t0 + ms(t));
        keep(&hub, first, t0 + ms(t));
    }
    let answers = submit(&hub, next, MOVED, false, Some(first), t0 + ms(1_000));
    assert!(
        answers
            .iter()
            .any(|m| matches!(m, Message::JobAccepted { job_id, .. } if *job_id == next)),
        "{answers:?}"
    );
    // Never Idle on the way to the replacement: the loop is not left to switch.
    let mut switched = false;
    for t in (1_050..=4_000).step_by(50) {
        hub.tick(t0 + ms(t));
        if t % 250 == 0 {
            keep(&hub, first, t0 + ms(t));
        }
        assert_eq!(hub.state(), State::Framing, "left the loop at {t} ms");
        switched |= frame_id(&hub) == Some(next);
    }
    assert!(switched, "the replacement runs");
}

#[test]
fn c4_a_replacement_from_a_loop_that_does_not_exist_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let hub = fake(&dir, t0);
    let answers = submit(
        &hub,
        Uuid::from_u128(2),
        MOVED,
        false,
        Some(Uuid::from_u128(9)),
        t0,
    );
    assert_ne!(hub.state(), State::Framing, "{answers:?}");
    assert!(
        !answers
            .iter()
            .any(|m| matches!(m, Message::JobAccepted { .. })),
        "{answers:?}"
    );
    assert!(
        answers
            .iter()
            .any(|m| matches!(m, Message::Error { .. } | Message::JobRejected { .. })),
        "{answers:?}"
    );
}

#[test]
fn c3_stop_and_pause_end_a_loop_at_once_and_nothing_restarts() {
    for pause in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let t0 = Instant::now();
        let hub = fake(&dir, t0);
        let id = Uuid::from_u128(1);
        submit(&hub, id, FRAME, true, None, t0);
        keep(&hub, id, t0 + ms(300));
        let peer = Peer::new("Phone", Role::Member);
        let message = if pause { Message::Pause } else { Message::Stop };
        hub.handle_message(message, &peer, t0 + ms(400));
        assert_eq!(hub.state(), State::Idle, "pause={pause}");
        hub.tick(t0 + ms(5_000));
        assert_eq!(hub.state(), State::Idle, "pause={pause}: no restart");
    }
}

#[test]
fn c3_a_closed_connection_is_the_frame_stop() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let hub = fake(&dir, t0);
    let id = Uuid::from_u128(1);
    submit(&hub, id, FRAME, true, None, t0);
    keep(&hub, id, t0 + ms(300));
    hub.frame_loop_gone(MINE, t0 + ms(400));
    assert_eq!(hub.state(), State::Idle);
}

#[test]
fn c8_a_loop_under_require_local_start_waits_once_and_its_replacement_does_not() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let hub = hub_with(
        &dir,
        ControllerChoice::Fake(FakeSettings {
            lines_per_second: 20,
            alarm_at_line: None,
        }),
        true,
        t0,
    );
    let first = Uuid::from_u128(1);
    submit(&hub, first, FRAME, true, None, t0);
    assert_eq!(
        hub.state(),
        State::AwaitingLocalStart,
        "asks for the confirmation"
    );
    hub.local_start(t0 + ms(100));
    assert_eq!(
        hub.state(),
        State::Framing,
        "the loop runs after the confirmation"
    );
    for t in (350..=800).step_by(250) {
        hub.tick(t0 + ms(t));
        keep(&hub, first, t0 + ms(t));
    }
    let next = Uuid::from_u128(2);
    submit(&hub, next, MOVED, false, Some(first), t0 + ms(800));
    for t in (850..=3_000).step_by(50) {
        hub.tick(t0 + ms(t));
        if t % 250 == 0 {
            keep(&hub, first, t0 + ms(t));
        }
        assert_eq!(
            hub.state(),
            State::Framing,
            "a replaced frame never asks again ({t} ms)"
        );
    }
}

// ---- GRBL simulator ----

fn config() -> SimConfig {
    SimConfig {
        mpos_reports: true,
        steps_per_motion: 30,
        ..SimConfig::default()
    }
}

fn last_spindle_word(lines: &[String]) -> Option<String> {
    lines
        .iter()
        .rev()
        .find(|l| l.contains("M3") || l.contains("M4") || l.contains("M5"))
        .cloned()
}

fn run_kept(bench: &mut Bench, id: Uuid, n: usize) {
    for _ in 0..n {
        bench.step();
        let at = bench.at;
        bench.apply(Event::Clock(at));
        bench.app(Message::FrameKeep { job_id: id });
    }
}

#[test]
fn c3_every_end_of_a_looped_frame_on_grbl_leaves_m5_as_the_last_spindle_word() {
    for text in [GRBL_DARK, GRBL_LIT] {
        for end in 0..3 {
            let mut bench = Bench::connected(config());
            let mark = bench.sim.lines.len();
            let id = bench.frame_with(text, true, None);
            assert_eq!(bench.state(), State::Framing);
            run_kept(&mut bench, id, 400);
            match end {
                0 => bench.app(Message::Stop),
                1 => bench.app(Message::Pause),
                _ => {
                    // The app falls silent: the lease alone ends the loop.
                    for _ in 0..300 {
                        bench.step();
                        let at = bench.at;
                        bench.apply(Event::Clock(at));
                    }
                }
            }
            assert!(
                bench.run_until(|b| b.state() == State::Idle, 3_000),
                "end {end} ends the loop"
            );
            let lines = &bench.sim.lines[mark..];
            assert_eq!(
                last_spindle_word(lines).as_deref(),
                Some("M5"),
                "end {end}: {lines:?}"
            );
            assert_eq!(bench.sim.spindle, Spindle::Off);
            assert!(!bench.sim.laser_lit());
            assert!(bench.alarm().is_none());
        }
    }
}

#[test]
fn c4_a_replacement_on_grbl_runs_without_the_head_stopping_and_the_old_frame_leaves() {
    let moved = GRBL_DARK
        .replace("X-20.000", "X-21.000")
        .replace("X-60.000", "X-61.000");
    let mut bench = Bench::connected(config());
    let id = bench.frame_with(GRBL_DARK, true, None);
    run_kept(&mut bench, id, 300);
    let mark = bench.sim.lines.len();
    bench.frame_with(&moved, false, Some(id));
    run_kept(&mut bench, id, 2_000);
    assert_eq!(bench.state(), State::Framing, "still the same loop");
    let lines = &bench.sim.lines[mark..];
    let first = lines
        .iter()
        .position(|l| l.contains("X-61.000"))
        .expect("the replacement runs");
    assert!(
        !lines[first..].iter().any(|l| l.contains("X-60.000")),
        "no old lap after the switch"
    );
    assert_eq!(bench.sim.faults, Vec::<String>::new());
}
