//! `specs/0177` criteria 3, 6 and 15, written from the specification: which message kinds are one
//! machine's and which the connector's, seen on the wire, and what a file of machines may not say.
#![allow(clippy::unwrap_used)]

use std::path::Path;

use curvyo_connector_core::machine_list_controls::apply_cause;
use curvyo_connector_core::{
    ConnectorConfig, ConnectorMachine, ControllerConfig, LocalSettings, LogLevel, MachineId,
    SetupRead, State, decode_envelope,
};

const ID: &str = "33333333-3333-4333-8333-333333333333";

fn fixture(name: &str) -> String {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/messages");
    std::fs::read_to_string(dir.join(format!("{name}.json"))).unwrap()
}

fn naming_a_machine(text: &str) -> String {
    let mut value: serde_json::Value = serde_json::from_str(text).unwrap();
    value["machine"] = ID.into();
    value.to_string()
}

/// Criterion 6, the spec's two sets: one golden message of each topic of the table.
#[test]
fn c06_machine_messages_take_a_machine_and_connector_messages_are_malformed_with_one() {
    let per_machine = [
        "get_status",
        "get_settings_locks",
        "lock_settings",
        "command_read_points",
        "command_jog",
        "command_go_to_point",
        "arm_jog",
        "command_unlock",
        "job_chunk",
        "job_accepted",
        "job_list",
        "machine_config",
        "get_machine_config",
        "get_tool_table",
        "get_addons",
        "get_service_tasks",
        "add_service_task",
        "confirm_change_row",
    ];
    for name in per_machine {
        let envelope = decode_envelope(&naming_a_machine(&fixture(name)))
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(envelope.machine, Some(ID.parse().unwrap()), "{name}");
    }
    let per_connector = [
        "hello",
        "auth",
        "apply_config",
        "get_config",
        "edit_config_add",
        "edit_config_remove",
        "get_machines",
        "machines_controller",
        "issue_code",
        "list_clients",
        "enrol",
        "cancel_enrol",
        "get_cloud",
        "list_ports",
        "keyring_entries",
    ];
    for name in per_connector {
        let text = fixture(name);
        let bare = decode_envelope(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(bare.machine, None, "{name}");
        assert!(
            decode_envelope(&naming_a_machine(&text)).is_err(),
            "{name} is the connector's"
        );
    }
}

/// Criterion 6: the log requests follow the log they name.
#[test]
fn c06_a_log_request_follows_the_log_it_names() {
    let jobs = r#"{"type":"GetLog","log":"Jobs","last":5}"#;
    let admin = r#"{"type":"GetLog","log":"Admin","last":5}"#;
    assert!(decode_envelope(&naming_a_machine(jobs)).is_ok());
    assert!(decode_envelope(admin).is_ok());
    assert!(decode_envelope(&naming_a_machine(admin)).is_err());
}

fn named(name: &str, controller: ControllerConfig, id: u128) -> ConnectorMachine {
    ConnectorMachine {
        id: Some(MachineId::new(curvyo_connector_core::Uuid::from_u128(id))),
        name: name.into(),
        require_home: false,
        fixed: false,
        controller,
        addons: Vec::new(),
        locks: std::collections::BTreeMap::new(),
        inputs: Vec::new(),
    }
}

fn of(machines: Vec<ConnectorMachine>) -> Result<(), String> {
    ConnectorConfig {
        format: 12,
        name: "Shop".into(),
        owner: None,
        listen: None,
        log_level: LogLevel::Info,
        advertise: true,
        machines,
    }
    .validate()
    .map_err(|e| e.to_string())
}

fn fake() -> ControllerConfig {
    ControllerConfig::Fake {
        lines_per_second: 20,
        alarm_at_line: None,
        spindle: false,
    }
}

#[test]
fn c03_names_are_one_to_64_characters_unique_without_case_and_no_id() {
    let one = |name: &str| of(vec![named(name, fake(), 1)]);
    assert!(one("").is_err());
    assert!(one("x").is_ok());
    assert!(one(&"ü".repeat(64)).is_ok(), "64 characters, not bytes");
    assert!(one(&"a".repeat(65)).is_err());
    assert!(one(ID).is_err(), "the form of an id");
    let two = |a: &str, b: &str| of(vec![named(a, fake(), 1), named(b, fake(), 2)]);
    for (a, b) in [("Laser", "laser"), ("Fräse", "FRÄSE")] {
        let error = two(a, b).unwrap_err();
        assert!(error.to_lowercase().contains(&a.to_lowercase()), "{error}");
    }
    let same_id = of(vec![named("A", fake(), 7), named("B", fake(), 7)]);
    assert!(same_id.is_err());
}

#[test]
fn c15_one_device_for_two_machines_is_refused_and_both_are_named() {
    let pair = |a: ControllerConfig, b: ControllerConfig| {
        of(vec![named("Alpha", a, 1), named("Bravo", b, 2)])
    };
    let cutter = |device: Option<&str>| ControllerConfig::GpglUsb {
        device: device.map(str::to_owned),
    };
    let tcp = |host: &str, port: u32| ControllerConfig::GrblTcp {
        host: host.into(),
        port,
        spindle: false,
        homing_timeout_s: 60,
    };
    for (a, b) in [
        (tcp("Laser.local", 23), tcp("laser.LOCAL", 23)),
        (cutter(None), cutter(Some("0b4d:1137"))),
        (cutter(None), cutter(None)),
        (cutter(Some("0b4d:1137")), cutter(Some("0B4D:1137"))),
    ] {
        let error = pair(a, b).unwrap_err();
        assert!(
            error.contains("Alpha") && error.contains("Bravo"),
            "{error}"
        );
    }
    assert_eq!(pair(tcp("laser.local", 23), tcp("laser.local", 24)), Ok(()));
    assert_eq!(pair(fake(), fake()), Ok(()));
    assert_eq!(
        pair(cutter(Some("0b4d:1137")), cutter(Some("0b4d:1138"))),
        Ok(())
    );
}

/// Criteria 42 and 58: in every busy state a change of the machine's rows waits, a change of the
/// connector's rows never does.
#[test]
fn c58_apply_waits_in_every_busy_state_and_only_for_the_machine() {
    let config = ConnectorConfig {
        format: 12,
        name: "Shop".into(),
        owner: None,
        listen: None,
        log_level: LogLevel::Info,
        advertise: true,
        machines: vec![named("A", fake(), 1), named("B", fake(), 2)],
    };
    let from = SetupRead::of(&config, config.machines[1].id);
    let shown = from.settings();
    let connector_rows = LocalSettings {
        listen_port: 7450,
        ..shown.clone()
    };
    let machine_rows = LocalSettings {
        require_home: !shown.require_home,
        ..shown
    };
    let job = "A job is running on this machine";
    let moving = "The machine is moving";
    for (state, cause) in [
        (State::Receiving, job),
        (State::Ready, job),
        (State::AwaitingLocalStart, job),
        (State::Running, job),
        (State::Paused, job),
        (State::Homing, moving),
        (State::Jogging, moving),
        (State::Framing, moving),
        (State::Focusing, moving),
        (State::Pulsing, moving),
    ] {
        assert_eq!(apply_cause(&from, &machine_rows, state, true), Some(cause));
        assert_eq!(apply_cause(&from, &connector_rows, state, true), None);
    }
    for state in [State::Idle, State::Alarm, State::NoController] {
        assert_eq!(apply_cause(&from, &machine_rows, state, true), None);
    }
}
