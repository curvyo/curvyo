//! `specs/crx6` slice 2 at the connector, criteria 11, 13, 15 and 16: what a fixed connector
//! refuses, who sets and lifts the mark, what stays editable, and the file with and without it. The
//! connector is driven by hand with made-up instants: no sleep, no wall time.
#![allow(clippy::unwrap_used)]

mod common;

use std::time::{Duration, Instant};

use common::service::CTL;
use curvyo_connector_core::{
    ClientKind, ConnectorConfig, ControllerConfig, ErrorCode, LogLevel, Peer, Role,
};
use curvyo_connector_io::config_file;
use curvyo_connector_io::connector::Connector;
use curvyo_connector_io::hub::{ControllerChoice, FakeSettings, HubMode, HubSettings, Origin};
use curvyo_connector_io::maintenance::MaintenanceWindow;

fn mill() -> ConnectorConfig {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/config/connector_fixed.toml");
    config_file::parse(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn new_hub(dir: &std::path::Path) -> Connector {
    let identity = curvyo_connector_io::identity::load_or_create(dir).unwrap();
    Connector::new(
        HubSettings {
            state_dir: dir.to_owned(),
            controller: ControllerChoice::Fake(FakeSettings {
                lines_per_second: 20,
                alarm_at_line: None,
                spindle: false,
            }),
            require_local_start: false,
            connector_name: "mill-pi".into(),
            spki: identity.spki,
        },
        Instant::now(),
    )
    .0
}

fn hub_with(dir: &std::path::Path, config: &ConnectorConfig) -> Connector {
    let connector = new_hub(dir);
    config_file::store(dir, config).unwrap();
    connector.set_mode(HubMode::Configured(Box::new(config.clone())));
    connector
}

type Edit = dyn Fn(&mut ConnectorConfig);

const APP_HERE: Origin = Origin {
    kind: ClientKind::App,
    local: true,
};
const APP_THERE: Origin = Origin {
    kind: ClientKind::App,
    local: false,
};
const CTL_HERE: Origin = Origin {
    kind: ClientKind::Ctl,
    local: true,
};
const CTL_THERE: Origin = Origin {
    kind: ClientKind::Ctl,
    local: false,
};

fn apply(
    connector: &Connector,
    config: ConnectorConfig,
    role: Role,
    origin: Origin,
) -> Result<(), (ErrorCode, String)> {
    let peer = "192.168.1.30".parse().unwrap();
    connector
        .apply_config(
            config,
            CTL,
            Some(&Peer::new("Marc", role)),
            peer,
            origin,
            Instant::now(),
        )
        .map(|_| ())
        .map_err(|e| (e.code, e.text))
}

fn serial(
    config: &mut ConnectorConfig,
    f: impl FnOnce(&mut String, &mut u32, &mut bool, &mut u32),
) {
    let ControllerConfig::GrblSerial {
        port,
        baud,
        spindle,
        homing_timeout_s,
    } = &mut config.machines[0].controller
    else {
        panic!("the fixture is a serial GRBL");
    };
    f(port, baud, spindle, homing_timeout_s);
}

#[test]
fn crx6_11_a_fixed_connector_refuses_a_change_of_what_it_is_and_the_whole_message() {
    let dir = tempfile::tempdir().unwrap();
    let held = mill();
    let connector = hub_with(dir.path(), &held);
    // With the id the connector gave the machine of a file without one.
    let held = connector.config().unwrap();
    let file = dir.path().join(config_file::CONFIG_FILE);
    let before = std::fs::read(&file).unwrap();
    let edits: [(&str, &Edit); 5] = [
        ("name", &|c| c.machines[0].name = "Mill 2".into()),
        ("controller.port", &|c| {
            serial(c, |p, _, _, _| *p = "/dev/ttyUSB1".into());
        }),
        ("controller.baud", &|c| serial(c, |_, b, _, _| *b = 115_200)),
        ("controller.spindle", &|c| {
            serial(c, |_, _, s, _| *s = false);
        }),
        ("controller.kind", &|c| {
            c.machines[0].controller = ControllerConfig::GrblTcp {
                host: "10.0.0.2".into(),
                port: 23,
                spindle: true,
                homing_timeout_s: 120,
            }
        }),
    ];
    for (field, edit) in edits {
        let mut wanted = held.clone();
        // Half the message is fine, half is not: nothing of it is done.
        wanted.machines[0].require_home = true;
        edit(&mut wanted);
        let (code, text) = apply(&connector, wanted, Role::Owner, CTL_HERE).unwrap_err();
        assert_eq!(code, ErrorCode::InvalidConfig, "{field}");
        assert_eq!(
            text,
            format!("{field}: fixed to this machine at the connector"),
            "{field}"
        );
        assert_eq!(connector.config().unwrap(), held, "{field}");
        assert_eq!(std::fs::read(&file).unwrap(), before, "{field}");
    }
}

#[test]
fn crx6_15_a_non_identity_row_applies_and_holds_after_a_restart_with_the_mark_still_set() {
    let dir = tempfile::tempdir().unwrap();
    let held = mill();
    let connector = hub_with(dir.path(), &held);
    // With the id the connector gave the machine of a file without one.
    let held = connector.config().unwrap();
    let mut wanted = held.clone();
    serial(&mut wanted, |_, _, _, t| *t = 600);
    wanted.machines[0].require_home = true;
    wanted.log_level = LogLevel::Debug;
    apply(&connector, wanted.clone(), Role::Owner, APP_THERE).unwrap();
    let reloaded = config_file::load(dir.path()).unwrap().unwrap();
    assert_eq!(reloaded, wanted);
    assert!(reloaded.machines[0].fixed);
    assert_eq!(reloaded.format, 12, "only format 12 is written");
    // The baud rate is refused for the same owner, in the same connector.
    let mut baud = reloaded.clone();
    serial(&mut baud, |_, b, _, _| *b = 9_600);
    let (code, text) = apply(&connector, baud, Role::Owner, APP_THERE).unwrap_err();
    assert_eq!(
        (code, text.as_str()),
        (
            ErrorCode::InvalidConfig,
            "controller.baud: fixed to this machine at the connector"
        )
    );
}

#[test]
fn crx6_13_the_mark_is_set_and_lifted_only_by_curvyoctl_on_the_host() {
    let mut off = mill();
    off.machines[0].fixed = false;
    let on = mill();
    // (from, to): setting and lifting alike.
    for (from, to, what) in [(&off, &on, "set"), (&on, &off, "lift")] {
        let table = [
            (Role::Owner, APP_HERE, Err(ErrorCode::LockedAtConnector)),
            (Role::Owner, APP_THERE, Err(ErrorCode::LockedAtConnector)),
            (Role::Owner, CTL_THERE, Err(ErrorCode::UnlockLocalOnly)),
            (Role::Member, CTL_HERE, Err(ErrorCode::OwnerRequired)),
            (Role::Owner, CTL_HERE, Ok(())),
        ];
        for (role, origin, want) in table {
            let dir = tempfile::tempdir().unwrap();
            let connector = hub_with(dir.path(), from);
            let got = apply(&connector, to.clone(), role, origin).map_err(|(code, _)| code);
            assert_eq!(got, want, "{what} {role:?} {origin:?}");
            let held = connector.config().unwrap();
            assert_eq!(
                held.machines[0].fixed,
                if want.is_ok() {
                    to.machines[0].fixed
                } else {
                    from.machines[0].fixed
                }
            );
            if want.is_ok() {
                let admin = std::fs::read_to_string(dir.path().join("admin.log"))
                    .map(|t| curvyo_connector_core::log_chain::entries(&t))
                    .unwrap();
                let lines: Vec<&str> = admin
                    .lines()
                    .filter(|l| l.contains("config-changed"))
                    .collect();
                assert_eq!(lines.len(), 1, "{admin}");
                assert!(lines[0].ends_with("\tfixed"), "{admin}");
            }
        }
    }
}

#[test]
fn crx6_13_a_first_configuration_follows_the_same_rule_in_maintenance_mode() {
    for (origin, want) in [
        (APP_HERE, Err(ErrorCode::LockedAtConnector)),
        (CTL_THERE, Err(ErrorCode::UnlockLocalOnly)),
        (CTL_HERE, Ok(())),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let connector = new_hub(dir.path());
        let t0 = Instant::now();
        connector.set_mode(HubMode::Maintenance(MaintenanceWindow {
            opened: t0,
            length: Duration::from_mins(30),
        }));
        let got = connector
            .apply_config(
                mill(),
                CTL,
                None,
                "192.168.1.30".parse().unwrap(),
                origin,
                t0,
            )
            .map(|_| ())
            .map_err(|e| e.code);
        assert_eq!(got, want, "{origin:?}");
        let on_disk = config_file::load(dir.path()).unwrap();
        assert_eq!(
            on_disk.is_some_and(|c| c.machines[0].fixed),
            want.is_ok(),
            "{origin:?}"
        );
    }
}

#[test]
fn crx6_16_the_file_has_the_mark_only_when_it_is_set_and_older_files_load_unchanged() {
    let fixed = mill();
    let golden = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/config/v12/connector_fixed.toml");
    assert_eq!(
        config_file::to_text(&fixed),
        std::fs::read_to_string(golden).unwrap()
    );
    let mut plain = fixed.clone();
    plain.machines[0].fixed = false;
    plain.format = 1;
    let plain = plain;
    assert!(!config_file::to_text(&plain).contains("fixed"));
    // Every older golden loads as before, with no mark.
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/config");
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let name = entry.file_name().into_string().unwrap();
        let is_toml = entry.path().extension().is_some_and(|e| e == "toml");
        if name.starts_with("connector_") && is_toml && name != "connector_fixed.toml" {
            let config =
                config_file::parse(&std::fs::read_to_string(entry.path()).unwrap()).unwrap();
            assert!(!config.machines[0].fixed && config.format < 10, "{name}");
        }
    }
    // A connector that does not know format 10 reads a newer number as "written by a newer version".
    let newer = "format = 13\nname = \"a\"\n[controller]\nkind = \"fake\"\n";
    let error = config_file::parse(newer).unwrap_err().to_string();
    assert!(error.contains("newer version"), "{error}");
}
