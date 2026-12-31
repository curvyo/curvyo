//! Independent tester cases for `specs/crx6-connector-three-ways` slice 1 at the connector:
//! criteria 1 to 5, 7 and 8 (the wire and the file), 4 (goldens) and 6 (first setup). The form's
//! carrier of another computer is `LocalSettings::apply_machine`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::time::Instant;

use common::service::{CTL, code_of, deadline, service};
use common::{JOB, wait_state};
use curvyo_connector_core::{
    ConnectorConfig, ConnectorMode, ControllerConfig, ErrorCode, JogAxis, JogDirection, JogStep,
    LocalSettings, Message, Peer, Role, State,
};
use curvyo_connector_io::config_file;
use curvyo_connector_io::connector::Connector;
use curvyo_connector_io::hub::{ControllerChoice, FakeSettings, HubMode, HubSettings, Origin};

fn config_fixture(name: &str) -> ConnectorConfig {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/config")
        .join(name);
    config_file::parse(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn launch_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/config/launch_0169")
}

fn hub_with(dir: &std::path::Path, config: &ConnectorConfig) -> Connector {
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
    config_file::store(dir, config).unwrap();
    connector.set_mode(HubMode::Configured(Box::new(config.clone())));
    connector
}

fn owner() -> Peer {
    Peer::new("Marc", Role::Owner)
}

/// Criterion 4: every golden's settings write exactly the golden file; Mill has `spindle = true`
/// and Laser has no spindle key, on grbl-serial and grbl-tcp.
#[test]
fn acceptance_crx6_slice1_tester_c4_goldens_and_spindle_key() {
    let mut mills = 0;
    for entry in std::fs::read_dir(launch_dir()).unwrap() {
        let path = entry.unwrap().path();
        let Some(stem) = path
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.strip_suffix(".settings.json"))
            .map(str::to_owned)
        else {
            continue;
        };
        let toml = launch_dir().join(format!("{stem}.toml"));
        if !toml.exists() {
            continue;
        }
        let settings: LocalSettings =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let config = settings.apply(None, "Diode laser");
        assert_eq!(
            config_file::to_text(&config),
            std::fs::read_to_string(&toml).unwrap(),
            "{stem}"
        );
        let text = config_file::to_text(&config);
        let on_grbl = matches!(
            config.machines[0].controller,
            ControllerConfig::GrblSerial { .. } | ControllerConfig::GrblTcp { .. }
        );
        assert_eq!(
            text.contains("spindle = true"),
            settings.spindle && on_grbl,
            "{stem}"
        );
        if stem.starts_with("mill_") {
            mills += 1;
            assert!(text.contains("spindle = true"), "{stem}");
        }
    }
    assert!(mills >= 2, "serial and network Mill goldens");
    // Laser: no key at all.
    let laser = LocalSettings {
        port: Some("/dev/ttyUSB0".into()),
        ..LocalSettings::default()
    };
    assert!(!config_file::to_text(&laser.apply_machine(None, "x")).contains("spindle"));
    // The other carrier (ApplyConfig content) reads Mill back from the controller.
    let mill = LocalSettings {
        spindle: true,
        ..laser
    };
    let config = mill.apply_machine(None, "x");
    assert!(LocalSettings::from_config(&config).spindle);
}

/// Criteria 3 and 7: an untouched form hands back every fixture unchanged, whichever family.
/// Every form field changed still keeps `listen`, owner, locks, add-ons, inputs and the foreign
/// controller's keys.
#[test]
fn acceptance_crx6_slice1_tester_c3_c7_remote_apply_keeps_what_the_form_does_not_own() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/config");
    let mut count = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        if !(name.starts_with("connector_") && name.rsplit('.').next() == Some("toml")) {
            continue;
        }
        count += 1;
        let mut held = config_fixture(&name);
        held.listen = Some("10.1.2.3:7447".into());
        held.owner = Some("Marc".into());
        let settings = LocalSettings::from_config(&held);
        assert_eq!(
            settings.apply_machine(Some(held.clone()), "x"),
            held,
            "{name}"
        );
        // Every row of the form changed.
        let wild = LocalSettings {
            name: Some("renamed".into()),
            spindle: true,
            port: Some("/dev/ttyACM9".into()),
            network: None,
            advertise: false,
            baud: 9600,
            listen_port: 9999,
            reachable: true,
            require_home: !held.machines[0].require_home,
            log_level: curvyo_connector_core::LogLevel::Debug,
            homing_timeout_s: 77,
        };
        let after = wild.apply_machine(Some(held.clone()), "x");
        assert_eq!(after.listen, held.listen, "{name} listen");
        assert_eq!(after.owner, held.owner, "{name} owner");
        assert_eq!(
            after.machines[0].locks, held.machines[0].locks,
            "{name} locks"
        );
        assert_eq!(
            after.machines[0].addons, held.machines[0].addons,
            "{name} addons"
        );
        assert_eq!(
            after.machines[0].inputs, held.machines[0].inputs,
            "{name} inputs"
        );
        assert_eq!(after.advertise, held.advertise, "{name} advertise");
        let foreign = !matches!(
            held.machines[0].controller,
            ControllerConfig::GrblSerial { .. }
                | ControllerConfig::GrblTcp { .. }
                | ControllerConfig::Fake { .. }
        );
        if foreign {
            assert_eq!(
                after.machines[0].controller, held.machines[0].controller,
                "{name} foreign controller"
            );
        }
        if let ControllerConfig::Fake { .. } = held.machines[0].controller {
            let none = LocalSettings {
                port: None,
                // The kind is a key of the fake controller too (`specs/0177` UX review 6).
                spindle: false,
                ..wild.clone()
            };
            let kept = none.apply_machine(Some(held.clone()), "x");
            assert_eq!(
                kept.machines[0].controller, held.machines[0].controller,
                "{name} fake pace kept"
            );
        }
    }
    assert!(count >= 10);
}

/// Criterion 3: an identical Apply leaves a file with locks (and a hand-written layout)
/// byte-identical, through the connector as the wire reaches it.
#[test]
fn acceptance_crx6_slice1_tester_c3_identical_apply_keeps_a_file_with_locks_byte_identical() {
    let dir = tempfile::tempdir().unwrap();
    let held = config_fixture("connector_locks.toml");
    let connector = hub_with(dir.path(), &held);
    let text = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/config/connector_locks.toml"),
    )
    .unwrap();
    let file = dir.path().join(config_file::CONFIG_FILE);
    std::fs::write(&file, format!("# kept by hand\n{text}")).unwrap();
    let held = connector.config().unwrap();
    let again = LocalSettings::from_config(&held).apply_machine(Some(held.clone()), "x");
    assert_eq!(again, held);
    connector
        .apply_config(
            again,
            CTL,
            Some(&owner()),
            "192.168.1.30".parse().unwrap(),
            Origin::default(),
            Instant::now(),
        )
        .unwrap();
    assert_eq!(
        std::fs::read_to_string(file).unwrap(),
        format!("# kept by hand\n{text}")
    );
}

/// Criterion 8: refused while jogging; the file stays; then taken.
#[test]
fn acceptance_crx6_slice1_tester_c8_jogging_refuses_apply() {
    let dir = tempfile::tempdir().unwrap();
    let held = common::service::fake_config(20);
    let connector = hub_with(dir.path(), &held);
    let before = std::fs::read(dir.path().join(config_file::CONFIG_FILE)).unwrap();
    let t0 = Instant::now();
    connector.first().jog(
        Message::Jog {
            axis: JogAxis::Y,
            direction: JogDirection::Minus,
            step: JogStep::One,
            hold: true,
        },
        &Peer::host(),
        t0,
    );
    let mut changed = held.clone();
    // The connector's own keys no longer wait for a machine (`specs/0177` criterion 42).
    changed.machines[0].require_home = true;
    let err = connector
        .apply_config(
            changed,
            CTL,
            Some(&owner()),
            "192.168.1.30".parse().unwrap(),
            Origin::default(),
            t0,
        )
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::WrongState);
    assert_ne!(err.text, "");
    assert_eq!(
        std::fs::read(dir.path().join(config_file::CONFIG_FILE)).unwrap(),
        before
    );
}

/// Criteria 1, 3, 5, 8 on the wire: an owner reads the config, a held job refuses the Apply with
/// `WrongState`, a member may not read it, a taken Apply is read back.
#[test]
fn acceptance_crx6_slice1_tester_wire_owner_member_and_held_job() {
    let s = service();
    let (_first, token) = s.setup(20);
    let mut owner = s.login(&token);
    let Message::Config { config } = owner.request(&Message::GetConfig, deadline()).unwrap() else {
        panic!("GetConfig");
    };
    let file_before = s.file("connector.toml");
    // Untouched apply: byte-identical file, no new token.
    let answer = s.apply(&mut owner, config.clone());
    assert_eq!(
        answer,
        Message::ConfigApplied {
            token: None,
            added: Vec::new(),
        }
    );
    assert_eq!(s.file("connector.toml"), file_before);

    // Member: the setup is not readable or writable.
    let (_t, mut member) = s.pair(&mut owner, "phone", Role::Member);
    let got = member.request(&Message::GetConfig, deadline()).unwrap();
    assert_eq!(code_of(&got), Some(ErrorCode::OwnerRequired), "{got:?}");
    let got = s.apply(&mut member, config.clone());
    assert_eq!(code_of(&got), Some(ErrorCode::OwnerRequired), "{got:?}");
    assert_eq!(s.file("connector.toml"), file_before);

    // A held job refuses an Apply, with a reason, and writes nothing.
    owner.send_job("held.gcode", JOB, deadline()).unwrap();
    wait_state(&mut owner, State::Ready);
    let mut changed = config.clone();
    changed.machines[0].require_home = !config.machines[0].require_home;
    let got = s.apply(&mut owner, changed.clone());
    assert_eq!(code_of(&got), Some(ErrorCode::WrongState), "{got:?}");
    assert_eq!(s.file("connector.toml"), file_before);
    owner.send(&Message::Stop).unwrap();
    wait_state(&mut owner, State::Idle);
    assert_eq!(
        s.apply(&mut owner, changed.clone()),
        Message::ConfigApplied {
            token: None,
            added: Vec::new(),
        }
    );
    let Message::Config { config: back } = owner.request(&Message::GetConfig, deadline()).unwrap()
    else {
        panic!("GetConfig");
    };
    assert_eq!(
        back.machines[0].require_home,
        changed.machines[0].require_home
    );
    assert_eq!(back.listen, config.listen);
    assert_eq!(back.owner, config.owner);
}

/// Criterion 6: first setup of a fresh connector over the wire with the form's carrier: the
/// maintenance greeting shows the window, the Apply configures, the window is gone.
#[test]
fn acceptance_crx6_slice1_tester_c6_first_setup_closes_the_window() {
    let s = service();
    let mut fresh = s.insecure();
    assert!(matches!(
        fresh.greeting.mode,
        Some(ConnectorMode::Maintenance { .. })
    ));
    let settings = LocalSettings {
        name: Some("Workshop mill".into()),
        spindle: true,
        ..LocalSettings::default()
    };
    let config = settings.apply_machine(None, "Workshop mill");
    let answer = s.apply(&mut fresh, config);
    assert!(matches!(
        answer,
        Message::ConfigApplied { token: Some(_), .. }
    ));
    assert!(s.file("connector.toml").contains("Workshop mill"));
    assert!(!matches!(
        s.insecure().greeting.mode,
        Some(ConnectorMode::Maintenance { .. })
    ));
    // A second app cannot walk in.
    let mut late = s.insecure();
    let again = s.apply(&mut late, common::service::fake_config(20));
    assert!(matches!(
        code_of(&again),
        Some(ErrorCode::OwnerRequired | ErrorCode::MaintenanceClosed)
    ));
}

/// Criterion 2: `ListPorts` lists the connector's own folder (empty: no entries).
#[cfg(unix)] // Windows names its COM ports, not a folder
#[test]
fn acceptance_crx6_slice1_tester_c2_ports_of_the_connectors_folder() {
    // Device names `ListPorts` names on this system: `cu.*` on macOS, `ttyUSB*`/`ttyACM*` on Linux.
    let listed = if cfg!(target_os = "macos") {
        vec!["cu.usbserial-1", "cu.usbmodem0"]
    } else {
        vec!["ttyUSB1", "ttyACM0"]
    };
    for names in [vec![], listed] {
        let ports = tempfile::tempdir().unwrap();
        for n in &names {
            std::fs::write(ports.path().join(n), "").unwrap();
        }
        let dir = tempfile::tempdir().unwrap();
        let mut config =
            common::service::service_config(dir.path(), std::time::Duration::from_secs(60));
        config.timing.ports_dir = ports.path().to_owned();
        let server = curvyo_connector_io::server::RunningServer::start_service(&config).unwrap();
        let mut c = curvyo_connector_io::client::connect(
            &server.addr().to_string(),
            curvyo_connector_io::pin_verifier::PinMode::Capture,
            curvyo_connector_io::client::CONNECT_TIMEOUT,
        )
        .unwrap();
        let Message::Ports { mut paths } = c.request(&Message::ListPorts, deadline()).unwrap()
        else {
            panic!("ListPorts");
        };
        paths.sort();
        let mut want: Vec<String> = names
            .iter()
            .map(|n| format!("{}/{n}", ports.path().display()))
            .collect();
        want.sort();
        assert_eq!(paths, want);
    }
}
