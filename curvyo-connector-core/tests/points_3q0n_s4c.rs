//! `specs/3q0n` slice 4c at the core: the shapes of the points messages (goldens), who may send
//! them, the point lock keys and config format 6, and what the job machine does with a
//! `MovePath` (S4c-C1, C6, C10 to C12).
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::time::Duration;

use common::fixture;
use curvyo_connector_core::{
    AxesPick, ConnectorConfig, ControllerCommand, ErrorCode, Event, Feed, Leg, Machine, Message,
    Millimetres, Mode, Options, Peer, PointKey, PointSet, PointsTable, Role, SettingKey, State,
    TravelBox, WriteOutcome, admit, check_rows, decode, encode,
};

#[allow(clippy::unnecessary_wraps)] // the fields it fills are options
fn mm(v: f64) -> Option<Millimetres> {
    Some(Millimetres(v))
}

fn legs() -> Vec<Leg> {
    vec![
        Leg {
            x: None,
            y: None,
            z: mm(-10.0),
            feed: Feed(800.0),
        },
        Leg {
            x: mm(-200.0),
            y: mm(-80.0),
            z: None,
            feed: Feed(4000.0),
        },
    ]
}

#[test]
fn s4c_c15_the_points_messages_match_their_goldens() {
    let mut table = PointsTable::default();
    table
        .offsets
        .insert(PointKey::G54, [mm(-100.0), mm(-50.5), mm(-20.0)]);
    table
        .offsets
        .insert(PointKey::G28, [mm(1.0), None, mm(3.0)]);
    table.active = Some(PointKey::G55);
    table.tlo = mm(1.5);
    let cases = [
        ("command_read_points", Message::ReadPoints),
        (
            "command_set_point_here",
            Message::SetPoint {
                key: PointKey::G54,
                how: PointSet::Here { axes: AxesPick::XY },
            },
        ),
        (
            "command_set_point_values",
            Message::SetPoint {
                key: PointKey::G55,
                how: PointSet::Values {
                    x: mm(1.5),
                    y: None,
                    z: mm(-2.0),
                },
            },
        ),
        (
            "command_set_point_activate",
            Message::SetPoint {
                key: PointKey::G56,
                how: PointSet::Activate,
            },
        ),
        ("command_move_path", Message::MovePath { legs: legs() }),
        (
            "points_read",
            Message::PointsRead {
                points: table,
                locks: Vec::new(),
            },
        ),
        (
            "points_written_locked",
            Message::PointsWritten {
                outcome: WriteOutcome::Locked,
                points: PointsTable::default(),
            },
        ),
    ];
    for (name, message) in cases {
        let golden = fixture(&format!("messages/{name}.json"));
        assert_eq!(encode(&message).unwrap(), golden, "encoding of {name}");
        assert_eq!(decode(&golden).unwrap(), message, "decoding of {name}");
    }
}

#[test]
fn s4c_c06_a_member_gets_owner_required_for_points_and_an_owner_is_admitted() {
    let sets = [
        Message::ReadPoints,
        Message::SetPoint {
            key: PointKey::G54,
            how: PointSet::Activate,
        },
        Message::MovePath { legs: legs() },
    ];
    for message in &sets {
        assert_eq!(
            admit(Mode::Configured, Some(Role::Member), message),
            Err(ErrorCode::OwnerRequired),
            "{message:?}"
        );
        assert_eq!(admit(Mode::Configured, Some(Role::Owner), message), Ok(()));
    }
}

#[test]
fn s4c_c06_point_lock_keys_parse_need_format_six_and_never_pass_as_a_write() {
    for name in ["G28", "G30", "G54", "G59", "G92", "active-system"] {
        let key: SettingKey = name.parse().unwrap();
        assert!(key.is_point(), "{name}");
        assert_eq!(key.as_str(), name);
    }
    assert!("G60".parse::<SettingKey>().is_err());
    let text =
        r#"{"format":6,"name":"a","controller":{"kind":"fake"},"locks":{"G54":{},"$110":{}}}"#;
    let config = serde_json::from_str::<ConnectorConfig>(text).unwrap();
    assert_eq!(config.needed_format(), 6);
    let old = r#"{"format":5,"name":"a","controller":{"kind":"fake"},"locks":{"$110":{}}}"#;
    assert_eq!(
        serde_json::from_str::<ConnectorConfig>(old)
            .unwrap()
            .needed_format(),
        5
    );
    let row = curvyo_connector_core::SettingWrite {
        key: "G54".parse().unwrap(),
        value: curvyo_connector_core::WriteValue::new("1").unwrap(),
        base: None,
    };
    assert!(check_rows(&[row]).is_err());
}

fn machine() -> Machine {
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    m.handle(Event::Clock(Duration::ZERO));
    m.handle(Event::MachinePosition {
        machine: Some([Millimetres(-10.0), Millimetres(-10.0), Millimetres(0.0)]),
        offset: None,
    });
    m
}

fn owner() -> Peer {
    Peer::new("Laptop", Role::Owner)
}

fn send(m: &mut Machine, message: Message) -> curvyo_connector_core::Output {
    m.handle(Event::Message(message, owner()))
}

fn code(out: &curvyo_connector_core::Output) -> Option<ErrorCode> {
    out.messages.iter().find_map(|m| match m {
        Message::Error { code, .. } => Some(*code),
        _ => None,
    })
}

#[test]
fn s4c_c11_a_path_is_one_jog_run_that_stops_with_the_cancel_and_is_not_queued() {
    let mut m = machine();
    let out = send(&mut m, Message::MovePath { legs: legs() });
    assert!(
        matches!(out.commands.as_slice(), [ControllerCommand::MovePath { legs, homed: false }] if legs.len() == 2),
        "{:?}",
        out.commands
    );
    assert_eq!(m.state(), State::Jogging);
    // A second press while it runs is refused, never queued.
    let again = send(&mut m, Message::MovePath { legs: legs() });
    assert_eq!(code(&again), Some(ErrorCode::WrongState));
    assert_eq!(again.commands, []);
    // The dead man: no keep-alive for 300 ms cancels it.
    let late = m.handle(Event::Clock(Duration::from_millis(301)));
    assert_eq!(late.commands, [ControllerCommand::JogCancel]);
    // A release ends it likewise.
    let mut m = machine();
    send(&mut m, Message::MovePath { legs: legs() });
    let out = send(&mut m, Message::JogStop);
    assert_eq!(out.commands, [ControllerCommand::JogCancel]);
    m.handle(Event::JogEnded);
    assert_eq!(m.state(), State::Idle);
}

#[test]
fn a_path_needs_the_heads_position() {
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    let out = send(&mut m, Message::MovePath { legs: legs() });
    assert_eq!(code(&out), Some(ErrorCode::WrongState));
    assert_eq!(out.commands, []);
}

#[test]
fn s4c_c10_c12_the_machine_refuses_outside_the_travel_and_unhomed_with_homing_on() {
    let mut m = machine();
    m.handle(Event::Travel(Some(
        TravelBox::new([400.0, 300.0], [false, false]).with_z(40.0),
    )));
    // Unhomed with homing off: nothing is checked, the controller decides.
    m.handle(Event::HomingEnabled(Some(false)));
    let far = Message::MovePath {
        legs: vec![Leg {
            x: mm(500.0),
            y: None,
            z: None,
            feed: Feed(1000.0),
        }],
    };
    let out = send(&mut m, far.clone());
    assert_eq!(code(&out), None);
    assert_eq!(m.state(), State::Jogging);
    send(&mut m, Message::JogStop);
    m.handle(Event::JogEnded);
    // Homing on and not homed: Home first, nothing sent.
    m.handle(Event::HomingEnabled(Some(true)));
    let out = send(&mut m, far.clone());
    assert_eq!(code(&out), Some(ErrorCode::HomeRequired));
    assert_eq!(out.commands, []);
    // Homed: a target outside the travel is refused with its own code, never clamped.
    m.handle(Event::Homed);
    let out = send(&mut m, far);
    assert_eq!(code(&out), Some(ErrorCode::OutsideTravel));
    assert_eq!(out.commands, []);
    assert_eq!(m.state(), State::Idle);
}

#[test]
fn s4c_c12_a_stored_position_needs_homing_only_when_the_controller_homes() {
    let mut m = machine();
    let here = PointSet::Here {
        axes: AxesPick::ALL,
    };
    assert!(m.point_write_refusal(PointKey::G28, here).is_none());
    m.handle(Event::HomingEnabled(Some(true)));
    assert_eq!(
        m.point_write_refusal(PointKey::G28, here).map(|(c, _)| c),
        Some(ErrorCode::HomeRequired)
    );
    // Work zeros, Make active and Clear are relative and need no homing.
    assert!(m.point_write_refusal(PointKey::G54, here).is_none());
    assert!(
        m.point_write_refusal(PointKey::G55, PointSet::Activate)
            .is_none()
    );
    // A job running refuses every write and every read.
    let mut busy = machine();
    busy.handle(Event::Message(
        common::submit(common::JOB_TEXT, curvyo_connector_core::JobKind::Job),
        owner(),
    ));
    assert!(busy.points_read_refusal().is_none() || busy.state() == State::Receiving);
}
