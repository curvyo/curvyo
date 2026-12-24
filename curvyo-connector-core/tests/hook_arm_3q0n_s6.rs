//! `specs/3q0n` slice 6 (ADR 2sak), core part: the arm messages, the new error codes and the
//! input hook's arm at the job machine (a recording controller is the list of `commands`; "zero
//! bytes" is an empty list), with an injected clock.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::time::Duration;

use common::{Rig, fixture};
use curvyo_connector_core::{
    ConnectorConfig, ControllerCommand, ErrorCode, Event, HookDisarmCause, InputConfig, JogAxis,
    JogDirection, JogStep, Message, Mode, Options, Output, Peer, Role, State, admit, decode,
    encode,
};

fn hook() -> Peer {
    Peer::input_hook("hook-dial", Role::Owner)
}

fn jog(hold: bool) -> Message {
    Message::Jog {
        axis: JogAxis::X,
        direction: JogDirection::Plus,
        step: JogStep::One,
        hold,
    }
}

fn at(rig: &mut Rig, secs: u64) -> Output {
    rig.send(Event::Clock(Duration::from_secs(secs)))
}

fn arm(rig: &mut Rig) -> Output {
    rig.send(Event::HookArm {
        by: "curvyoctl@bench".into(),
    })
}

fn as_hook(rig: &mut Rig, message: Message) -> Output {
    rig.send(Event::Message(message, hook()))
}

fn code(out: &Output) -> Option<ErrorCode> {
    out.messages.iter().find_map(|m| match m {
        Message::Error { code, .. } => Some(*code),
        _ => None,
    })
}

fn armed(rig: &Rig) -> bool {
    matches!(
        rig.machine.status(),
        Message::Status {
            hook_armed: true,
            stopped_at: None,
            wait: None,
            ..
        }
    )
}

/// S6-C3 (shapes): the arm messages, the answer and the status flag match their goldens.
#[test]
fn s6_c03_the_arm_messages_match_their_goldens() {
    let status = |hook_armed| Message::Status {
        state: State::Idle,
        job: None,
        position: None,
        alarm: None,
        detail: None,
        pause_pending: false,
        requested_by: None,
        job_name: None,
        sent_by: None,
        homed: false,
        machine_position: None,
        work_offset: None,
        frame_id: None,
        target: None,
        tool_change: None,
        addon_failure: None,
        hook_armed,
        change: None,
        stopped_at: None,
        exit_after_job: false,
        stopped_by: None,
        wait: None,
    };
    let cases = [
        ("arm_jog", Message::ArmJog),
        ("disarm_jog", Message::DisarmJog),
        ("get_jog_arm", Message::GetJogArm),
        (
            "jog_arm_armed",
            Message::JogArm {
                armed: true,
                remaining_s: Some(540),
                by: Some("curvyoctl@bench".into()),
            },
        ),
        (
            "jog_arm_off",
            Message::JogArm {
                armed: false,
                remaining_s: None,
                by: None,
            },
        ),
        ("status_hook_armed", status(true)),
    ];
    for (name, message) in cases {
        let golden = fixture(&format!("messages/{name}.json"));
        assert_eq!(encode(&message).unwrap(), golden, "encoding of {name}");
        assert_eq!(decode(&golden).unwrap(), message, "decoding of {name}");
    }
    // A status without the flag stays byte-identical to the older goldens.
    assert!(!encode(&status(false)).unwrap().contains("hook_armed"));
    assert_eq!(
        serde_json::to_string(&[ErrorCode::ArmLocalOnly, ErrorCode::NotArmed]).unwrap(),
        fixture("errors/codes_3q0n_s6.json")
    );
}

/// S6-C2 (access): a member's arm calls get `OwnerRequired`, an owner's pass.
#[test]
fn s6_c02_c07_a_member_gets_owner_required_for_the_arm_calls() {
    for message in [Message::ArmJog, Message::DisarmJog, Message::GetJogArm] {
        assert_eq!(
            admit(Mode::Configured, Some(Role::Member), &message),
            Err(ErrorCode::OwnerRequired)
        );
        assert_eq!(admit(Mode::Configured, Some(Role::Owner), &message), Ok(()));
    }
}

/// S6-C1: `[[inputs]]` is read from a configuration, needs format 7 and at most one.
#[test]
fn s6_c01_inputs_need_config_format_seven() {
    let text = r#"{"format":6,"name":"a","controller":{"kind":"fake"},"inputs":[{"id":"dial","hook":"jog-input","args":[2]}]}"#;
    let mut config: ConnectorConfig = serde_json::from_str(text).unwrap();
    assert_eq!(config.validate(), Ok(()));
    assert_eq!(config.needed_format(), 7);
    assert_eq!(config.clone().with_needed_format().format, 7);
    config.inputs.push(InputConfig {
        id: "two".into(),
        hook: "jog-input".into(),
        args: vec![],
    });
    assert_eq!(config.validate().unwrap_err().field, "inputs[1]");
}

/// S6-C3: no arm, no event moves the head: zero commands and `NotArmed`; with the arm the move
/// goes out; `JogStop` is taken either way; the app's own client is not affected by the arm.
#[test]
fn s6_c03_an_unarmed_hook_moves_nothing_and_an_armed_one_does() {
    let mut rig = Rig::plugged();
    at(&mut rig, 0);
    for message in [jog(false), Message::JogKeep] {
        let out = as_hook(&mut rig, message);
        assert_eq!(code(&out), Some(ErrorCode::NotArmed));
        assert_eq!(out.commands, Vec::<ControllerCommand>::new());
    }
    assert_eq!(rig.machine.state(), State::Idle);
    let out = rig.send(Event::Message(jog(false), Peer::new("Laptop", Role::Owner)));
    assert!(matches!(
        out.commands.as_slice(),
        [ControllerCommand::Jog { .. }]
    ));
    rig.send(Event::JogEnded);

    arm(&mut rig);
    assert!(armed(&rig));
    let out = as_hook(&mut rig, jog(false));
    assert!(matches!(
        out.commands.as_slice(),
        [ControllerCommand::Jog { .. }]
    ));
    assert_eq!(code(&out), None);
    rig.send(Event::JogEnded);
    let out = as_hook(&mut rig, Message::JogStop);
    assert_eq!(code(&out), None);
}

/// S6-C4: the arm expires after 10 minutes without a jog and any jog renews it.
#[test]
fn s6_c04_the_arm_expires_after_ten_idle_minutes_and_a_jog_renews_it() {
    let mut rig = Rig::plugged();
    at(&mut rig, 100);
    arm(&mut rig);
    at(&mut rig, 699);
    assert!(armed(&rig));
    let out = as_hook(&mut rig, jog(false));
    assert!(matches!(
        out.commands.as_slice(),
        [ControllerCommand::Jog { .. }]
    ));
    rig.send(Event::JogEnded);
    // The jog at 699 s renewed the clock: 1298 s is 599 s later, 1299 s is 600 s later.
    let out = at(&mut rig, 1298);
    assert_eq!(out.disarmed, None);
    assert!(armed(&rig));
    let out = at(&mut rig, 1299);
    assert_eq!(out.disarmed, Some(HookDisarmCause::Expired));
    assert!(!armed(&rig));
    let out = as_hook(&mut rig, jog(false));
    assert_eq!(code(&out), Some(ErrorCode::NotArmed));
    assert_eq!(out.commands, Vec::<ControllerCommand>::new());
    // `GetJogArm`'s answer counts down with the clock.
    arm(&mut rig);
    at(&mut rig, 1299 + 60);
    assert_eq!(
        rig.machine.jog_arm(),
        Message::JogArm {
            armed: true,
            remaining_s: Some(540),
            by: Some("curvyoctl@bench".into())
        }
    );
}

/// S6-C5, S6-C6: ending the hook's connection or `disarm` cancels a running jog (held or a step)
/// with `0x85` and disarms; a held jog of an app client is not touched.
#[test]
fn s6_c05_c06_a_disarm_cancels_the_jog_the_hook_runs() {
    for hold in [true, false] {
        let mut rig = Rig::plugged();
        at(&mut rig, 0);
        arm(&mut rig);
        as_hook(&mut rig, jog(hold));
        assert_eq!(rig.machine.state(), State::Jogging);
        let out = rig.send(Event::HookDisarm(HookDisarmCause::DeviceGone));
        assert!(
            out.commands.contains(&ControllerCommand::JogCancel),
            "hold {hold}"
        );
        assert_eq!(out.disarmed, Some(HookDisarmCause::DeviceGone));
        assert!(!armed(&rig));
    }
    let mut rig = Rig::plugged();
    at(&mut rig, 0);
    arm(&mut rig);
    rig.send(Event::Message(jog(true), Peer::new("Laptop", Role::Owner)));
    let out = rig.send(Event::HookDisarm(HookDisarmCause::Command));
    assert_eq!(out.commands, Vec::<ControllerCommand>::new());
    assert_eq!(rig.machine.state(), State::Jogging);
    // Disarming what is not armed says nothing.
    assert_eq!(
        rig.send(Event::HookDisarm(HookDisarmCause::Command))
            .disarmed,
        None
    );
}

/// S6-C6: a job start, Hold, an alarm, a door and a lost controller disarm; a restart has no arm
/// to restore (a new machine is unarmed).
#[test]
fn s6_c06_state_changes_disarm() {
    let events: Vec<(&str, Event)> = vec![
        ("hold", Event::ControllerWord(Some("Hold:0".into()))),
        ("door", Event::ControllerWord(Some("Door:0".into()))),
        (
            "alarm",
            Event::Alarm {
                text: "Hard limit".into(),
            },
        ),
        ("lost", Event::ControllerLost),
    ];
    for (name, event) in events {
        let mut rig = Rig::plugged();
        at(&mut rig, 0);
        arm(&mut rig);
        let out = rig.send(event);
        assert_eq!(out.disarmed, Some(HookDisarmCause::State), "{name}");
        assert!(!armed(&rig), "{name}");
    }
    let mut rig = Rig::ready(Options::default());
    at(&mut rig, 0);
    arm(&mut rig);
    assert!(armed(&rig));
    let out = rig.app(Message::Start {
        job_id: common::job_id(),
    });
    assert_eq!(out.disarmed, Some(HookDisarmCause::State));
    assert!(!armed(&rig));
    let restarted = Rig::plugged();
    assert!(!armed(&restarted));
}

/// S6-C2: the held jog belongs to its peer and a running job refuses the hook like the app.
#[test]
fn s6_c02_the_hook_follows_the_app_rules() {
    let mut rig = Rig::plugged();
    at(&mut rig, 0);
    arm(&mut rig);
    as_hook(&mut rig, jog(true));
    // Another client cannot take or release the hook's held jog.
    let other = Peer::new("Laptop", Role::Owner);
    let out = rig.send(Event::Message(jog(false), other));
    assert_eq!(code(&out), Some(ErrorCode::WrongState));
    // The hook's own keep-alive and release work.
    assert_eq!(code(&as_hook(&mut rig, Message::JogKeep)), None);
    let out = as_hook(&mut rig, Message::JogStop);
    assert!(out.commands.contains(&ControllerCommand::JogCancel));
}

/// S6-C2, S6-C6: at a tool change's hold the app's devices jog again and again, so an armed hook
/// does too; an ordinary Hold disarms it.
#[test]
fn s6_c02_c06_the_tool_change_hold_keeps_the_arm_and_an_ordinary_hold_ends_it() {
    let hold = |event: Event| {
        let mut rig = Rig::ready(Options::default());
        at(&mut rig, 0);
        rig.app(Message::Start {
            job_id: common::job_id(),
        });
        rig.send(Event::Progress {
            line: 3,
            elapsed_ms: 10,
        });
        arm(&mut rig);
        assert!(armed(&rig), "armed while the job runs, before the hold");
        rig.send(event);
        rig
    };
    // The job ran, so the arm made while it ran ended at once; arm again inside the hold.
    let mut rig = hold(Event::ChangeHeld);
    assert_eq!(rig.machine.state(), State::Paused);
    arm(&mut rig);
    assert!(armed(&rig));
    for _ in 0..2 {
        let out = as_hook(&mut rig, jog(false));
        assert!(
            matches!(out.commands.as_slice(), [ControllerCommand::Jog { .. }]),
            "{out:?}"
        );
        rig.send(Event::JogEnded);
        assert_eq!(rig.machine.state(), State::Paused);
        assert!(armed(&rig), "a jog in the tool change's hold keeps the arm");
    }
    let plain = hold(Event::Held);
    assert_eq!(plain.machine.state(), State::Paused);
    assert!(!armed(&plain), "an ordinary Hold ends the arm");
}
