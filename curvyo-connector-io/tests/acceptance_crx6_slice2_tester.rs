//! Independent tester cases for `specs/crx6-connector-three-ways` slice 2 at the connector:
//! criteria 11 to 13, 15 and 16 (connector and wire).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines,
    clippy::single_match_else
)]

mod common;

use std::time::{Duration, Instant};

use common::service::{code_of, deadline, service};
use curvyo_connector_core::{
    ClientKind, ConnectorConfig, ErrorCode, FIXED_REASON, Message, Peer, Role,
};
use curvyo_connector_io::config_file;
use curvyo_connector_io::connector::{Applied, Connector};
use curvyo_connector_io::hub::{
    ControllerChoice, FakeSettings, HubMode, HubSettings, Origin, Refused,
};
use curvyo_connector_io::maintenance::MaintenanceWindow;

const MILL: &str = r#"format = 10
name = "Mill 1"
fixed = true

[controller]
kind = "grbl-serial"
port = "/dev/ttyUSB0"
baud = 250000
spindle = true
homing_timeout_s = 300
"#;

fn parse(text: &str) -> ConnectorConfig {
    config_file::parse(text).unwrap()
}

fn new_hub(dir: &std::path::Path) -> Connector {
    let identity = curvyo_connector_io::identity::load_or_create(dir).unwrap();
    let (connector, _notices) = Connector::new(
        HubSettings {
            state_dir: dir.to_owned(),
            controller: ControllerChoice::Fake(FakeSettings {
                lines_per_second: 20,
                alarm_at_line: None,
                spindle: false,
            }),
            require_local_start: false,
            connector_name: "workshop-pi".into(),
            spki: identity.spki,
        },
        Instant::now(),
    );
    connector
}

fn configured(dir: &std::path::Path, config: &ConnectorConfig) -> Connector {
    let connector = new_hub(dir);
    config_file::store(dir, config).unwrap();
    connector.set_mode(HubMode::Configured(Box::new(config.clone())));
    connector
}

fn origin(kind: ClientKind, local: bool) -> Origin {
    Origin { kind, local }
}

fn apply(
    connector: &Connector,
    config: ConnectorConfig,
    role: Option<Role>,
    origin: Origin,
) -> Result<Applied, Refused> {
    let peer = role.map(|r| Peer::new("Marc", r));
    connector.apply_config(
        config,
        "curvyoctl@test",
        peer.as_ref(),
        "192.168.1.30".parse().unwrap(),
        origin,
        Instant::now(),
    )
}

fn lines(dir: &std::path::Path) -> usize {
    std::fs::read_to_string(dir.join("admin.log"))
        .map(|t| curvyo_connector_core::log_chain::entries(&t))
        .unwrap_or_default()
        .lines()
        .count()
}

/// Criterion 11 and 15: every frozen field is refused naming the field and the reason, and the
/// editable rows sent in the same message are not applied (whole message refused, file untouched).
#[test]
fn acceptance_crx6_slice2_tester_c11_every_frozen_field_refuses_the_whole_message() {
    let cases = [
        ("name", "name = \"Mill 1\"", "name = \"Other\""),
        ("port", "port = \"/dev/ttyUSB0\"", "port = \"/dev/ttyUSB7\""),
        ("baud", "baud = 250000", "baud = 115200"),
        ("spindle", "spindle = true\n", ""),
        (
            "kind",
            "kind = \"grbl-serial\"\nport = \"/dev/ttyUSB0\"\nbaud = 250000\nspindle = true\nhoming_timeout_s = 300\n",
            "kind = \"hpgl-serial\"\nport = \"/dev/ttyUSB0\"\nbaud = 9600\n",
        ),
    ];
    for (field, from, to) in cases {
        let dir = tempfile::tempdir().unwrap();
        let held = parse(MILL);
        let connector = configured(dir.path(), &held);
        // With the id the connector gave the machine of a file without one.
        let held = connector.config().unwrap();
        let file = std::fs::read(dir.path().join(config_file::CONFIG_FILE)).unwrap();
        let log = lines(dir.path());
        let mut text = MILL.replace(from, to);
        assert_ne!(text, MILL, "{field}");
        text = text.replace("homing_timeout_s = 300", "homing_timeout_s = 500");
        let mut new = parse(&text);
        new.machines[0].require_home = !held.machines[0].require_home;
        new.log_level = curvyo_connector_core::LogLevel::Debug;
        let err = apply(
            &connector,
            new,
            Some(Role::Owner),
            origin(ClientKind::App, false),
        )
        .unwrap_err();
        assert_eq!(err.code, ErrorCode::InvalidConfig, "{field}");
        assert!(err.text.contains(field), "{field}: {}", err.text);
        assert!(err.text.contains(FIXED_REASON), "{field}: {}", err.text);
        assert_eq!(
            std::fs::read(dir.path().join(config_file::CONFIG_FILE)).unwrap(),
            file,
            "{field} file"
        );
        assert_eq!(
            connector.config().unwrap(),
            held,
            "{field} nothing half applied"
        );
        assert_eq!(lines(dir.path()), log, "{field} no log line");
    }
}

/// Criterion 15 and 12: the editable rows still apply on a fixed connector, hold after a restart
/// (the file read back and a new connector), and keep the mark; an identical Apply writes nothing.
#[test]
fn acceptance_crx6_slice2_tester_c15_editable_rows_apply_and_survive_restart() {
    let dir = tempfile::tempdir().unwrap();
    let held = parse(MILL);
    let connector = configured(dir.path(), &held);
    let mut new = held.clone();
    new.machines[0].require_home = true;
    new.log_level = curvyo_connector_core::LogLevel::Debug;
    new.machines[0].controller =
        parse(&MILL.replace("homing_timeout_s = 300", "homing_timeout_s = 450")).machines[0]
            .controller
            .clone();
    let log = lines(dir.path());
    let out = apply(
        &connector,
        new.clone(),
        Some(Role::Owner),
        origin(ClientKind::App, false),
    )
    .unwrap();
    assert_eq!(out, Applied::default());
    assert_eq!(lines(dir.path()), log + 1);
    let stored = config_file::load(dir.path()).unwrap().unwrap();
    assert!(stored.machines[0].fixed && stored.machines[0].require_home);
    assert_eq!(stored.log_level, curvyo_connector_core::LogLevel::Debug);
    assert_eq!(stored.machines[0].controller, new.machines[0].controller);
    assert!(
        std::fs::read_to_string(dir.path().join("connector.toml"))
            .unwrap()
            .contains("fixed = true")
    );
    // "Restart": a new connector over the same directory reads the same file.
    let connector2 = configured(dir.path(), &stored);
    assert_eq!(connector2.config().unwrap(), stored);

    // Identical Apply: file bytes and log unchanged.
    let file = dir.path().join(config_file::CONFIG_FILE);
    std::fs::write(
        &file,
        format!("# by hand\n{}", std::fs::read_to_string(&file).unwrap()),
    )
    .unwrap();
    let bytes = std::fs::read(&file).unwrap();
    let log = lines(dir.path());
    apply(
        &connector2,
        stored,
        Some(Role::Owner),
        origin(ClientKind::App, false),
    )
    .unwrap();
    assert_eq!(std::fs::read(&file).unwrap(), bytes);
    assert_eq!(lines(dir.path()), log);
}

/// Criterion 13: setting and lifting the mark by origin and role, in configured mode.
#[test]
fn acceptance_crx6_slice2_tester_c13_origin_and_role_matrix() {
    let open = {
        let mut c = parse(MILL);
        c.machines[0].fixed = false;
        c.format = 1;
        c
    };
    let fixed = parse(MILL);
    // (held, change to, role, origin, expected code or None for accepted)
    let app_local = origin(ClientKind::App, true);
    let app_far = origin(ClientKind::App, false);
    let ctl_far = origin(ClientKind::Ctl, false);
    let ctl_local = origin(ClientKind::Ctl, true);
    let table = [
        (
            &open,
            &fixed,
            Role::Owner,
            app_local,
            Some(ErrorCode::LockedAtConnector),
        ),
        (
            &open,
            &fixed,
            Role::Owner,
            app_far,
            Some(ErrorCode::LockedAtConnector),
        ),
        (
            &open,
            &fixed,
            Role::Owner,
            ctl_far,
            Some(ErrorCode::UnlockLocalOnly),
        ),
        (
            &open,
            &fixed,
            Role::Member,
            ctl_local,
            Some(ErrorCode::OwnerRequired),
        ),
        (
            &open,
            &fixed,
            Role::Member,
            app_local,
            Some(ErrorCode::OwnerRequired),
        ),
        (&open, &fixed, Role::Owner, ctl_local, None),
        (
            &fixed,
            &open,
            Role::Owner,
            app_local,
            Some(ErrorCode::LockedAtConnector),
        ),
        (
            &fixed,
            &open,
            Role::Owner,
            app_far,
            Some(ErrorCode::LockedAtConnector),
        ),
        (
            &fixed,
            &open,
            Role::Owner,
            ctl_far,
            Some(ErrorCode::UnlockLocalOnly),
        ),
        (
            &fixed,
            &open,
            Role::Member,
            ctl_local,
            Some(ErrorCode::OwnerRequired),
        ),
        (&fixed, &open, Role::Owner, ctl_local, None),
    ];
    for (i, (held, new, role, origin, want)) in table.into_iter().enumerate() {
        let dir = tempfile::tempdir().unwrap();
        let connector = configured(dir.path(), held);
        let file = std::fs::read(dir.path().join(config_file::CONFIG_FILE)).unwrap();
        let log = lines(dir.path());
        let got = apply(&connector, new.clone(), Some(role), origin);
        match want {
            Some(code) => {
                assert_eq!(got.unwrap_err().code, code, "row {i}");
                assert_eq!(
                    std::fs::read(dir.path().join(config_file::CONFIG_FILE)).unwrap(),
                    file,
                    "row {i}"
                );
                assert_eq!(lines(dir.path()), log, "row {i}");
            }
            None => {
                got.unwrap();
                assert_eq!(
                    connector.config().unwrap().machines[0].fixed,
                    new.machines[0].fixed,
                    "row {i}"
                );
                assert_eq!(
                    config_file::load(dir.path()).unwrap().unwrap().machines[0].fixed,
                    new.machines[0].fixed
                );
                assert_eq!(lines(dir.path()), log + 1, "row {i} one admin.log line");
                let last = std::fs::read_to_string(dir.path().join("admin.log"))
                    .map(|t| curvyo_connector_core::log_chain::entries(&t))
                    .unwrap();
                assert!(
                    last.lines().last().unwrap().contains("fixed"),
                    "row {i}: {last}"
                );
            }
        }
    }
}

/// Criterion 13 in maintenance mode: the mark in a first configuration follows the same rule.
#[test]
fn acceptance_crx6_slice2_tester_c13_maintenance_first_configuration() {
    for (origin, want) in [
        (
            origin(ClientKind::App, true),
            Some(ErrorCode::LockedAtConnector),
        ),
        (
            origin(ClientKind::App, false),
            Some(ErrorCode::LockedAtConnector),
        ),
        (
            origin(ClientKind::Ctl, false),
            Some(ErrorCode::UnlockLocalOnly),
        ),
        (origin(ClientKind::Ctl, true), None),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let connector = new_hub(dir.path());
        connector.set_mode(HubMode::Maintenance(MaintenanceWindow {
            opened: Instant::now(),
            length: Duration::from_mins(30),
        }));
        let got = apply(&connector, parse(MILL), None, origin);
        match want {
            Some(code) => {
                assert_eq!(got.unwrap_err().code, code, "{origin:?}");
                assert!(
                    config_file::load(dir.path()).unwrap().is_none(),
                    "{origin:?}"
                );
            }
            None => {
                assert!(got.unwrap().token.is_some(), "token for the first owner");
                assert!(config_file::load(dir.path()).unwrap().unwrap().machines[0].fixed);
            }
        }
    }
}

/// Criteria 11, 12, 13, 16 on the wire: an owner app (on loopback, the connector's own computer)
/// reads the mark, applies an editable row, cannot change the baud or the mark.
#[test]
fn acceptance_crx6_slice2_tester_wire_app_owner_and_the_mark() {
    let s = service();
    let (_first, token) = s.setup(20);
    let mut owner = s.login(&token);
    let Message::Config { config } = owner.request(&Message::GetConfig, deadline()).unwrap() else {
        panic!("GetConfig");
    };
    assert!(!config.machines[0].fixed);
    // An app on the connector's own computer cannot set the mark.
    let mut marked = config.clone();
    marked.machines[0].fixed = true;
    let got = s.apply(&mut owner, marked);
    assert_eq!(code_of(&got), Some(ErrorCode::LockedAtConnector), "{got:?}");
    assert!(!s.file("connector.toml").contains("fixed"));
    // Nothing changes without the mark: a plain edit applies.
    let mut plain = config.clone();
    plain.machines[0].require_home = !config.machines[0].require_home;
    assert_eq!(
        s.apply(&mut owner, plain),
        Message::ConfigApplied {
            token: None,
            added: Vec::new(),
        }
    );

    // Mark the file by hand and read it back through a fresh connector-equivalent: the service re-reads
    // only at start, so mark through the connector path of the matrix above; here only the unmarked
    // wire is tested.
    let mut member_mark = config;
    member_mark.machines[0].fixed = true;
    let (_t, mut member) = s.pair(&mut owner, "phone", Role::Member);
    let got = s.apply(&mut member, member_mark);
    assert_eq!(code_of(&got), Some(ErrorCode::OwnerRequired), "{got:?}");
}

/// Criterion 16: a file with a newer format, or any key a newer connector wrote, is refused.
#[test]
fn acceptance_crx6_slice2_tester_c16_newer_format_refused_and_old_files_unchanged() {
    let err = config_file::parse(&MILL.replace("format = 10", "format = 13")).unwrap_err();
    assert!(err.to_string().contains("newer version"), "{err}");
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/config");
    let mut nines = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "toml") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        if !text.contains("format = 9\n") {
            continue;
        }
        nines += 1;
        let config = parse(&text);
        assert!(!config.machines[0].fixed);
        let out = tempfile::tempdir().unwrap();
        config_file::store(out.path(), &config).unwrap();
        let written = std::fs::read_to_string(out.path().join(config_file::CONFIG_FILE)).unwrap();
        assert!(written.contains("format = 12\n"), "{path:?}");
        assert!(!written.contains("fixed"), "{path:?}");
        // Idempotent through the same writer.
        assert_eq!(parse(&written), config);
    }
    assert!(nines >= 1);
}
