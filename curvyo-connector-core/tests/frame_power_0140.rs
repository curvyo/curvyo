//! `specs/0140` slice 3b, core: frame power (criteria 2, 3, 8; ADR zc4t decisions 1, 3, 4). A
//! frame sets `S` above 0 only with laser mode known on and `$30` known, never above
//! `floor($30 × 50 / 1000)`, with `M4` only after the approach move and `M5` last; a powered frame
//! that runs once lives under the lease, so a lost app stops it; a 0 % frame is unchanged.
#![allow(clippy::unwrap_used, clippy::assert_is_empty)]

mod common;

use std::time::Duration;

use common::{fixture, sha256_hex};
use curvyo_connector_core::canonical::{CanonicalFacts, Family};
use curvyo_connector_core::{
    ControllerCommand, Event, JobKind, Machine, Message, Options, Output, Peer, RejectReason, Role,
    State, decode, encode,
};
use uuid::Uuid;

/// A powered frame at `S` 50 (5 % of `$30=1000`), its approach dark.
const LIT: &str = "G21\nG90\nM5\nM9\nG1 X10.000 Y10.000 F3000 S0\nM4\nG1 X60.000 Y10.000 F3000 S50\nG1 X10.000 Y10.000 F3000 S50\nM5\n";
/// One `S` above the cap.
const HOT: &str =
    "G21\nG90\nM5\nM9\nG1 X10.000 Y10.000 F3000 S0\nM4\nG1 X60.000 Y10.000 F3000 S51\nM5\n";
const DARK: &str = "G21\nG90\nM5\nM9\nG1 X10.000 Y10.000 F3000 S0\nG1 X60.000 Y10.000 F3000 S0\n";

fn owner() -> Peer {
    Peer::new("Marc", Role::Owner)
}

fn send(m: &mut Machine, id: Uuid, text: &str, looped: bool) -> Output {
    let submit = Message::SubmitJob {
        job_id: id,
        name: "frame".to_owned(),
        kind: JobKind::Frame,
        dialect: curvyo_connector_core::Dialect::Gcode,
        mode: Some(curvyo_connector_core::JobMode::Laser),
        bytes: text.len() as u64,
        sha256: sha256_hex(text),
        step_um: None,
        tools: Vec::new(),
        looped,
        replaces: None,
    };
    let mut out = m.handle(Event::Message(submit, owner()));
    let chunk = Message::JobChunk {
        job_id: id,
        index: 0,
        text: text.to_owned(),
    };
    let last = m.handle(Event::Message(chunk, owner()));
    out.messages.extend(last.messages);
    out.commands.extend(last.commands);
    out
}

/// A controller that reported laser mode `laser` (`None`: never reported) and `$30`.
fn machine(laser: Option<bool>, s_max: Option<u32>) -> Machine {
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerFacts(CanonicalFacts {
        family: Family::Grbl,
        s_max,
    }));
    if let Some(on) = laser {
        m.handle(Event::LaserModeOff(!on));
        m.handle(Event::LaserModeUnknown(false));
    }
    m.handle(Event::ControllerConnected);
    m
}

fn rejected(out: &Output) -> Option<RejectReason> {
    out.messages.iter().find_map(|m| match m {
        Message::JobRejected { reason, .. } => Some(*reason),
        _ => None,
    })
}

fn at(ms: u64) -> Event {
    Event::Clock(Duration::from_millis(ms))
}

fn id() -> Uuid {
    Uuid::from_u128(7)
}

#[test]
fn c2_the_frame_power_refusal_matches_its_golden_file() {
    let golden = fixture("messages/reject_frame_power.json");
    let message = Message::JobRejected {
        job_id: common::job_id(),
        reason: RejectReason::FramePower,
        detail: None,
    };
    assert_eq!(encode(&message).unwrap(), golden);
    assert_eq!(decode(&golden).unwrap(), message);
}

#[test]
fn c2_a_frame_at_the_cap_runs_with_laser_mode_on_and_one_above_it_is_refused() {
    let mut m = machine(Some(true), Some(1_000));
    let out = send(&mut m, id(), LIT, false);
    assert_eq!(rejected(&out), None, "{out:?}");
    assert_eq!(m.state(), State::Framing);
    assert!(
        out.commands
            .iter()
            .any(|c| matches!(c, ControllerCommand::Frame { looped: false, .. }))
    );
    let mut m = machine(Some(true), Some(1_000));
    let out = send(&mut m, id(), HOT, false);
    assert_eq!(rejected(&out), Some(RejectReason::FramePower));
    assert_eq!(m.state(), State::Idle);
    assert!(out.commands.is_empty());
}

#[test]
fn c2_power_is_refused_unless_laser_mode_is_known_on_and_s_max_known() {
    for (laser, s_max) in [
        (Some(false), Some(1_000)),
        (None, Some(1_000)),
        (Some(true), None),
    ] {
        let mut m = machine(laser, s_max);
        let out = send(&mut m, id(), LIT, false);
        assert_eq!(
            rejected(&out),
            Some(RejectReason::FramePower),
            "{laser:?} {s_max:?}"
        );
        // A dark frame is today's frame on every controller.
        let mut m = machine(laser, s_max);
        assert_eq!(rejected(&send(&mut m, id(), DARK, false)), None);
    }
    // A lost controller forgets `$30` and laser mode until it reports them again.
    let mut m = machine(Some(true), Some(1_000));
    m.handle(Event::ControllerLost);
    m.handle(Event::ControllerConnected);
    let out = send(&mut m, id(), LIT, false);
    assert_eq!(rejected(&out), Some(RejectReason::FramePower));
}

#[test]
fn c2_the_cap_follows_s_max() {
    let mut m = machine(Some(true), Some(255));
    // floor(255 × 50 / 1000) = 12.
    let twelve = LIT.replace("S50", "S12");
    assert_eq!(rejected(&send(&mut m, id(), &twelve, false)), None);
    let mut m = machine(Some(true), Some(255));
    let thirteen = LIT.replace("S50", "S13");
    assert_eq!(
        rejected(&send(&mut m, id(), &thirteen, false)),
        Some(RejectReason::FramePower)
    );
}

#[test]
fn c3_a_powered_frame_that_runs_once_stops_on_a_late_keep_alive_or_a_closed_connection() {
    for gone in [false, true] {
        let mut m = machine(Some(true), Some(1_000));
        send(&mut m, id(), LIT, false);
        m.handle(at(0));
        assert_eq!(m.frame_loop_id(), Some(id()), "the frame is held");
        let keep = Message::FrameKeep { job_id: id() };
        assert!(
            m.handle(Event::Message(keep, owner()))
                .messages
                .iter()
                .all(|m| !matches!(m, Message::Error { .. })),
            "its sender keeps it"
        );
        let out = if gone {
            m.handle(Event::FrameLoopGone)
        } else {
            m.handle(at(1_000))
        };
        assert_eq!(out.commands, [ControllerCommand::Stop], "gone: {gone}");
        assert_eq!(m.state(), State::Idle);
    }
}

#[test]
fn c3_a_powered_frame_gets_no_lap_and_a_dark_one_no_lease() {
    let mut m = machine(Some(true), Some(1_000));
    send(&mut m, id(), LIT, false);
    assert!(m.handle(Event::LapWritten).commands.is_empty());
    m.handle(Event::JobFinished { elapsed_ms: 400 });
    assert_eq!(m.state(), State::Idle);
    // The dark frame that runs once is today's: no lease, a closing client does not end it.
    let mut m = machine(Some(true), Some(1_000));
    send(&mut m, id(), DARK, false);
    assert_eq!(m.frame_loop_id(), None);
    m.handle(at(0));
    assert!(m.handle(at(5_000)).commands.is_empty());
    assert!(m.handle(Event::FrameLoopGone).commands.is_empty());
    assert_eq!(m.state(), State::Framing);
}

#[test]
fn c2_c4_a_looped_powered_frame_laps_and_a_replacement_above_the_cap_is_refused() {
    let mut m = machine(Some(true), Some(1_000));
    let out = send(&mut m, id(), LIT, true);
    assert!(
        out.commands
            .iter()
            .any(|c| matches!(c, ControllerCommand::Frame { looped: true, .. }))
    );
    let replace = Message::SubmitJob {
        job_id: Uuid::from_u128(8),
        name: "frame".to_owned(),
        kind: JobKind::Frame,
        dialect: curvyo_connector_core::Dialect::Gcode,
        mode: Some(curvyo_connector_core::JobMode::Laser),
        bytes: HOT.len() as u64,
        sha256: sha256_hex(HOT),
        step_um: None,
        tools: Vec::new(),
        looped: false,
        replaces: Some(id()),
    };
    m.handle(Event::Message(replace, owner()));
    let chunk = Message::JobChunk {
        job_id: Uuid::from_u128(8),
        index: 0,
        text: HOT.to_owned(),
    };
    let out = m.handle(Event::Message(chunk, owner()));
    assert_eq!(rejected(&out), Some(RejectReason::FramePower));
    assert_eq!(
        m.handle(Event::LapWritten).commands,
        [ControllerCommand::FrameLap { job_id: id() }],
        "the loop keeps its frame"
    );
}
