//! `specs/0140` slice 3a, core: the looped frame at frame power 0 % (criteria 1, 3, 4, 8; ADR
//! zc4t decisions 1 to 3 and 5): its wire, laps without a pause, the replacement at the lap end
//! (newest wins), the lease, the end after the lap, and that only the loop's sender holds it.
#![allow(clippy::unwrap_used, clippy::too_many_lines, clippy::assert_is_empty)]

mod common;

use std::time::Duration;

use common::{fixture, job_id, sha256_hex};
use curvyo_connector_core::{
    ControllerCommand, ErrorCode, Event, FRAME_LOOP_LEASE, FrameTakes, JobKind, Machine, Message,
    Options, Output, Peer, RejectReason, Role, StartRule, State, decode, encode,
};
use uuid::Uuid;

const FRAME: &str = "G21\nG90\nM5\nM9\nG1 X10.000 Y10.000 F3000 S0\nG1 X60.000 Y10.000 F3000 S0\nG1 X10.000 Y10.000 F3000 S0\n";
const MOVED: &str = "G21\nG90\nM5\nM9\nG1 X11.000 Y10.000 F3000 S0\nG1 X61.000 Y10.000 F3000 S0\nG1 X11.000 Y10.000 F3000 S0\n";
const HASH: &str = "afdfb1bfea4a611e31fc3372a8960825bb26d849ab5c4de252388c182ac1b7cd";

fn loop_id() -> Uuid {
    Uuid::from_u128(1)
}

fn owner() -> Peer {
    Peer::new("Marc", Role::Owner)
}

fn other() -> Peer {
    Peer::new("Phone", Role::Member)
}

fn submit(job_id: Uuid, text: &str, looped: bool, replaces: Option<Uuid>) -> Message {
    Message::SubmitJob {
        job_id,
        name: "frame".to_owned(),
        kind: JobKind::Frame,
        dialect: curvyo_connector_core::Dialect::Gcode,
        mode: Some(curvyo_connector_core::JobMode::Laser),
        bytes: text.len() as u64,
        sha256: sha256_hex(text),
        step_um: None,
        tools: Vec::new(),
        looped,
        replaces,
    }
}

fn from(m: &mut Machine, peer: &Peer, message: Message) -> Output {
    m.handle(Event::Message(message, peer.clone()))
}

/// A frame of `job_id` sent whole by `peer`: the outputs of the submit and its one chunk.
fn send(
    m: &mut Machine,
    peer: &Peer,
    (job_id, text): (Uuid, &str),
    looped: bool,
    replaces: Option<Uuid>,
) -> Output {
    let mut all = from(m, peer, submit(job_id, text, looped, replaces));
    let chunk = Message::JobChunk {
        job_id,
        index: 0,
        text: text.to_owned(),
    };
    let last = from(m, peer, chunk);
    all.messages.extend(last.messages);
    all.commands.extend(last.commands);
    all
}

fn idle(mut m: Machine) -> Machine {
    m.handle(Event::ControllerConnected);
    m
}

fn looping(options: Options) -> Machine {
    let mut m = idle(Machine::new(options));
    let out = send(&mut m, &owner(), (loop_id(), FRAME), true, None);
    assert!(accepted(&out, loop_id()), "{out:?}");
    m
}

fn accepted(out: &Output, id: Uuid) -> bool {
    out.messages
        .iter()
        .any(|m| matches!(m, Message::JobAccepted { job_id, .. } if *job_id == id))
}

fn rejected(out: &Output) -> Option<RejectReason> {
    out.messages.iter().find_map(|m| match m {
        Message::JobRejected { reason, .. } => Some(*reason),
        _ => None,
    })
}

fn error(out: &Output) -> Option<(ErrorCode, String)> {
    out.messages.iter().find_map(|m| match m {
        Message::Error { code, message } => Some((*code, message.clone())),
        _ => None,
    })
}

fn frame_id(m: &Machine) -> Option<Uuid> {
    match m.status() {
        Message::Status { frame_id, .. } => frame_id,
        _ => None,
    }
}

fn detail(m: &Machine) -> Option<String> {
    match m.status() {
        Message::Status { detail, .. } => detail,
        _ => None,
    }
}

fn at(ms: u64) -> Event {
    Event::Clock(Duration::from_millis(ms))
}

// ---- Wire (zc4t decision 1) ---------------------------------------------------------------------

#[test]
fn c1_the_loop_messages_match_their_golden_files_and_round_trip() {
    let mut looped = submit(job_id(), FRAME, true, None);
    let mut replaces = submit(Uuid::from_u128(2), FRAME, false, Some(job_id()));
    for message in [&mut looped, &mut replaces] {
        if let Message::SubmitJob {
            name,
            bytes,
            sha256,
            ..
        } = message
        {
            "coaster frame".clone_into(name);
            *bytes = 52;
            HASH.clone_into(sha256);
        }
    }
    let machines = Message::Machines {
        machines: vec![curvyo_connector_core::MachineSummary {
            id: curvyo_connector_core::MachineId::new(Uuid::from_u128(
                0x1111_1111_1111_4111_8111_1111_1111_1111,
            )),
            name: "Laser".into(),
            kind: "grbl-serial".into(),
            spindle: false,
            fixed: false,
            controller: Some(curvyo_connector_core::ControllerInfo {
                name: "/dev/ttyUSB0".into(),
                firmware: "Grbl 1.1h".into(),
                dialect: curvyo_connector_core::Dialect::Gcode,
                mode: Some(curvyo_connector_core::JobMode::Laser),
                port: None,
                baud: None,
                settings: None,
                dialect_keys: None,
            }),
            formats: None,
            frame: Some(FrameTakes::of(true)),
            jobs_head: None,
            state: State::Idle,
            alarm: None,
            detail: None,
            job: None,
            job_name: None,
            waiting: 0,
        }],
    };
    let goldens = [
        ("submit_job_frame_looped", looped),
        ("submit_job_frame_replaces", replaces),
        ("frame_keep", Message::FrameKeep { job_id: job_id() }),
        ("frame_loop_end", Message::FrameLoopEnd { job_id: job_id() }),
        ("machines_frame", machines),
    ];
    for (name, message) in goldens {
        let golden = fixture(&format!("messages/{name}.json"));
        assert_eq!(encode(&message).unwrap(), golden, "encoding of {name}");
        assert_eq!(decode(&golden).unwrap(), message, "decoding of {name}");
    }
}

#[test]
fn c1_an_old_frame_and_an_old_machine_decode_as_a_frame_once_and_no_loop() {
    // The goldens of the connector before 0140 keep their bytes and read as before.
    let old = decode(&fixture("messages/submit_job_frame.json")).unwrap();
    assert!(matches!(
        old,
        Message::SubmitJob {
            looped: false,
            replaces: None,
            ..
        }
    ));
    let list = decode(&fixture("messages/machines_grbl.json")).unwrap();
    assert!(matches!(list, Message::Machines { machines } if machines[0].frame.is_none()));
    // A looping controller loops and takes frame power up to 5 % (slice 3b); any other takes
    // laser-off frames only.
    assert_eq!(
        FrameTakes::of(true),
        FrameTakes {
            looped: true,
            power_cap_permille: 50
        }
    );
    assert_eq!(
        FrameTakes::of(false),
        FrameTakes {
            looped: false,
            power_cap_permille: 0
        }
    );
}

#[test]
fn c1_a_job_that_loops_or_replaces_is_malformed_and_nothing_is_held() {
    for (looped, replaces) in [(true, None), (false, Some(loop_id()))] {
        let mut m = idle(Machine::new(Options::default()));
        let mut message = submit(job_id(), common::JOB_TEXT, looped, replaces);
        if let Message::SubmitJob { kind, .. } = &mut message {
            *kind = JobKind::Job;
        }
        let out = from(&mut m, &owner(), message);
        assert_eq!(error(&out).map(|e| e.0), Some(ErrorCode::Malformed));
        assert_eq!(m.state(), State::Idle);
    }
}

// ---- Laps (zc4t decision 5) ---------------------------------------------------------------------

#[test]
fn c1_a_looped_frame_asks_for_the_next_lap_each_time_a_lap_is_written() {
    for make in [Machine::new, Machine::confirming] {
        let mut m = idle(make(Options::default()));
        let out = send(&mut m, &owner(), (loop_id(), FRAME), true, None);
        assert_eq!(
            out.commands,
            [ControllerCommand::Frame {
                job_id: loop_id(),
                homed: false,
                looped: true
            }]
        );
        assert_eq!(m.state(), State::Framing);
        for _ in 0..3 {
            let out = m.handle(Event::LapWritten);
            assert_eq!(
                out.commands,
                [ControllerCommand::FrameLap { job_id: loop_id() }]
            );
            assert_eq!(m.state(), State::Framing);
        }
        assert_eq!(m.frame_job().unwrap().text.as_ref(), FRAME);
    }
}

#[test]
fn c1_a_frame_that_runs_once_asks_for_no_lap() {
    let mut m = idle(Machine::new(Options::default()));
    let out = send(&mut m, &owner(), (loop_id(), FRAME), false, None);
    assert!(matches!(
        out.commands.as_slice(),
        [ControllerCommand::Frame { looped: false, .. }]
    ));
    assert!(m.handle(Event::LapWritten).commands.is_empty());
}

// ---- Replacement (criterion 4; zc4t decisions 1, 5) ---------------------------------------------

#[test]
fn c4_the_newest_replacement_runs_from_the_next_lap_and_the_head_never_stops() {
    let mut m = looping(Options::default());
    let first = Uuid::from_u128(2);
    let newest = Uuid::from_u128(3);
    let out = send(&mut m, &owner(), (first, MOVED), false, Some(loop_id()));
    assert!(accepted(&out, first), "{out:?}");
    assert!(out.commands.is_empty(), "nothing stops or resets the head");
    let out = send(&mut m, &owner(), (newest, FRAME), false, Some(loop_id()));
    assert!(accepted(&out, newest));
    assert_eq!(frame_id(&m), Some(loop_id()), "the lap that runs is kept");
    let out = m.handle(Event::LapWritten);
    assert_eq!(
        out.commands,
        [ControllerCommand::FrameLap { job_id: newest }],
        "the newest wins; the older replacement never runs"
    );
    assert_eq!(frame_id(&m), Some(newest));
    assert_eq!(m.state(), State::Framing);
    // A replacement may name the loop's first id or the frame that runs.
    let later = Uuid::from_u128(4);
    let out = send(&mut m, &owner(), (later, MOVED), false, Some(newest));
    assert!(accepted(&out, later));
    let out = m.handle(Event::LapWritten);
    assert_eq!(
        out.commands,
        [ControllerCommand::FrameLap { job_id: later }]
    );
    assert_eq!(m.frame_job().unwrap().text.as_ref(), MOVED);
}

#[test]
fn c4_a_replacement_that_misses_the_travel_keeps_the_last_good_frame_and_says_why() {
    let mut m = looping(Options::default());
    let next = Uuid::from_u128(2);
    send(&mut m, &owner(), (next, MOVED), false, Some(loop_id()));
    m.handle(Event::LapWritten);
    let out = m.handle(Event::LapRefused {
        detail: "Outside the travel by 12 mm".into(),
    });
    assert!(out.commands.is_empty());
    assert_eq!(m.state(), State::Framing);
    assert_eq!(frame_id(&m), Some(loop_id()));
    assert_eq!(detail(&m).as_deref(), Some("Outside the travel by 12 mm"));
    assert_eq!(m.frame_job().unwrap().text.as_ref(), FRAME);
    let out = m.handle(Event::LapWritten);
    assert_eq!(
        out.commands,
        [ControllerCommand::FrameLap { job_id: loop_id() }]
    );
}

#[test]
fn c4_a_replacement_with_words_a_frame_may_not_hold_is_refused_and_the_loop_goes_on() {
    let mut m = looping(Options::default());
    let bad = "G21\nG90\nM3 S1000\nG1 X5 Y0 F3000 S0\n";
    let out = send(
        &mut m,
        &owner(),
        (Uuid::from_u128(2), bad),
        false,
        Some(loop_id()),
    );
    assert_eq!(rejected(&out), Some(RejectReason::NotAFrame));
    assert_eq!(m.state(), State::Framing);
    assert_eq!(
        m.handle(Event::LapWritten).commands,
        [ControllerCommand::FrameLap { job_id: loop_id() }]
    );
}

#[test]
fn c4_only_the_loops_sender_replaces_it_and_never_without_a_running_loop() {
    let mut m = looping(Options::default());
    let out = send(
        &mut m,
        &other(),
        (Uuid::from_u128(2), MOVED),
        false,
        Some(loop_id()),
    );
    assert_eq!(rejected(&out), Some(RejectReason::Busy));
    let out = send(
        &mut m,
        &owner(),
        (Uuid::from_u128(3), MOVED),
        false,
        Some(Uuid::from_u128(9)),
    );
    assert_eq!(
        rejected(&out),
        Some(RejectReason::Busy),
        "another loop's id"
    );
    assert_eq!(
        m.handle(Event::LapWritten).commands,
        [ControllerCommand::FrameLap { job_id: loop_id() }]
    );
    // No loop runs: a replacement is Busy and starts nothing.
    let mut m = idle(Machine::new(Options::default()));
    let out = send(
        &mut m,
        &owner(),
        (Uuid::from_u128(2), MOVED),
        false,
        Some(loop_id()),
    );
    assert_eq!(rejected(&out), Some(RejectReason::Busy));
    assert!(out.commands.is_empty());
    assert_eq!(m.state(), State::Idle);
}

// ---- Lease and stops (criterion 3; zc4t decision 3) ---------------------------------------------

#[test]
fn c3_a_loop_kept_alive_runs_on_and_a_late_keep_alive_is_the_frame_stop() {
    for make in [Machine::new, Machine::confirming] {
        let mut m = idle(make(Options::default()));
        m.handle(at(0));
        send(&mut m, &owner(), (loop_id(), FRAME), true, None);
        m.handle(at(10));
        for t in (260..3_000).step_by(250) {
            m.handle(at(t));
            let out = from(&mut m, &owner(), Message::FrameKeep { job_id: loop_id() });
            assert!(error(&out).is_none(), "{out:?}");
        }
        assert_eq!(m.state(), State::Framing);
        let last = 2_760;
        let lease = u64::try_from(FRAME_LOOP_LEASE.as_millis()).unwrap();
        let out = m.handle(at(last + lease - 1));
        assert!(out.commands.is_empty());
        let out = m.handle(at(last + lease));
        assert_eq!(out.commands, [ControllerCommand::Stop], "the frame stop");
        m.handle(Event::Stopped);
        assert_eq!(m.state(), State::Idle);
    }
}

#[test]
fn c3_a_keep_alive_from_anyone_but_the_sender_changes_nothing() {
    let mut m = looping(Options::default());
    m.handle(at(0));
    let out = from(&mut m, &other(), Message::FrameKeep { job_id: loop_id() });
    assert_eq!(
        error(&out),
        Some((
            ErrorCode::WrongState,
            "Another client holds the frame.".into()
        ))
    );
    let out = m.handle(at(1_000));
    assert_eq!(out.commands, [ControllerCommand::Stop]);
    assert_eq!(m.state(), State::Idle);
}

#[test]
fn c3_stop_from_a_fresh_connection_pause_and_a_closed_connection_end_the_loop_at_once() {
    let stops: [&dyn Fn(&mut Machine) -> Output; 3] = [
        &|m| from(m, &other(), Message::Stop),
        &|m| from(m, &owner(), Message::Pause),
        &|m| m.handle(Event::FrameLoopGone),
    ];
    for stop in stops {
        let mut m = looping(Options::default());
        let out = stop(&mut m);
        assert_eq!(out.commands, [ControllerCommand::Stop]);
        assert_eq!(m.state(), State::Idle);
        assert!(m.handle(Event::LapWritten).commands.is_empty());
    }
    // With confirmation the stop waits for the controller and asks for no further lap.
    let mut m = idle(Machine::confirming(Options::default()));
    send(&mut m, &owner(), (loop_id(), FRAME), true, None);
    from(&mut m, &owner(), Message::Pause);
    assert!(m.handle(Event::LapWritten).commands.is_empty());
    m.handle(Event::Stopped);
    assert_eq!(m.state(), State::Idle);
}

#[test]
fn c1_the_loop_ends_after_the_lap_that_runs_once_the_toggle_is_released() {
    let mut m = looping(Options::default());
    send(
        &mut m,
        &owner(),
        (Uuid::from_u128(2), MOVED),
        false,
        Some(loop_id()),
    );
    let out = from(
        &mut m,
        &other(),
        Message::FrameLoopEnd { job_id: loop_id() },
    );
    assert_eq!(error(&out).map(|e| e.0), Some(ErrorCode::WrongState));
    let out = from(
        &mut m,
        &owner(),
        Message::FrameLoopEnd { job_id: loop_id() },
    );
    assert!(out.commands.is_empty(), "the lap is finished, not stopped");
    assert_eq!(m.state(), State::Framing);
    assert!(
        m.handle(Event::LapWritten).commands.is_empty(),
        "no next lap, not even the waiting replacement"
    );
    // The last lap stays under the lease: its sender keeps it, then it finishes.
    let out = from(&mut m, &owner(), Message::FrameKeep { job_id: loop_id() });
    assert!(error(&out).is_none(), "the last lap is kept");
    m.handle(Event::JobFinished { elapsed_ms: 900 });
    assert_eq!(m.state(), State::Idle);
}

#[test]
fn c3_the_last_lap_stops_on_a_late_keep_alive_or_a_closed_connection() {
    for gone in [false, true] {
        let mut m = looping(Options::default());
        m.handle(at(0));
        let out = from(
            &mut m,
            &owner(),
            Message::FrameLoopEnd { job_id: loop_id() },
        );
        assert!(out.commands.is_empty());
        let out = if gone {
            m.handle(Event::FrameLoopGone)
        } else {
            m.handle(at(5_000))
        };
        assert!(
            out.commands
                .iter()
                .any(|c| matches!(c, ControllerCommand::Stop)),
            "the frame stop, gone: {gone}"
        );
    }
}

#[test]
fn c3_pause_during_a_frame_that_runs_once_is_the_frame_stop() {
    let mut m = idle(Machine::new(Options::default()));
    send(&mut m, &owner(), (loop_id(), FRAME), false, None);
    assert_eq!(m.state(), State::Framing);
    let out = from(&mut m, &other(), Message::Pause);
    assert_eq!(
        out.commands,
        [ControllerCommand::Stop],
        "Pause stops the frame"
    );
    assert_eq!(m.state(), State::Idle);
}

// ---- Confirmation once (criterion 8) ------------------------------------------------------------

#[test]
fn c8_a_loop_waits_for_its_confirmation_once_and_its_replacements_never_wait() {
    let options = Options {
        start_rule: StartRule::LocalPress,
    };
    let mut m = idle(Machine::new(options));
    let out = send(&mut m, &owner(), (loop_id(), FRAME), true, None);
    assert!(out.commands.is_empty());
    assert_eq!(m.state(), State::AwaitingLocalStart);
    // Nothing runs, so nothing is replaced, and the lease has not started.
    let out = send(
        &mut m,
        &owner(),
        (Uuid::from_u128(2), MOVED),
        false,
        Some(loop_id()),
    );
    assert_eq!(rejected(&out), Some(RejectReason::Busy));
    m.handle(at(5_000));
    assert_eq!(m.state(), State::AwaitingLocalStart);
    let out = m.handle(Event::LocalStartPressed);
    assert!(matches!(
        out.commands.as_slice(),
        [ControllerCommand::Frame { looped: true, .. }]
    ));
    let out = send(
        &mut m,
        &owner(),
        (Uuid::from_u128(3), MOVED),
        false,
        Some(loop_id()),
    );
    assert!(accepted(&out, Uuid::from_u128(3)));
    assert_eq!(m.state(), State::Framing, "no second wait");
    assert_eq!(
        m.handle(Event::LapWritten).commands,
        [ControllerCommand::FrameLap {
            job_id: Uuid::from_u128(3)
        }]
    );
}

#[test]
fn c8_a_waiting_loop_whose_connection_closes_is_discarded() {
    let options = Options {
        start_rule: StartRule::LocalPress,
    };
    let mut m = idle(Machine::new(options));
    send(&mut m, &owner(), (loop_id(), FRAME), true, None);
    assert_eq!(m.state(), State::AwaitingLocalStart);
    m.handle(Event::FrameLoopGone);
    assert_eq!(m.state(), State::Idle);
    assert!(m.handle(Event::LocalStartPressed).commands.is_empty());
}
