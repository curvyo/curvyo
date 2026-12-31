//! `specs/crx6` slice 1 criteria 1 to 3 and 5 to 8 for the app's side, against an in-process
//! connector whose port folder is the test's own: what a form reads, what an Apply sends and what
//! comes back, the first setup in maintenance mode, a member, another family of controller.
//! Nothing waits by the clock.

use std::path::PathBuf;
use std::time::Instant;

use curvyo_connector_core::{
    ConnectorConfig, ControllerConfig, LocalSettings, Message, NetworkMachine, OWNER_NEEDED,
    ReadOnlyCause, Role, with_commas,
};
use curvyo_connector_io::client::{
    CONNECT_TIMEOUT, ClientError, Connection, connect, connect_on, open_paired_on,
};
use curvyo_connector_io::pin_verifier::PinMode;
use curvyo_connector_io::record::PairingRecord;
use curvyo_connector_io::server::{RunningServer, ServerTiming, ServiceConfig};

use super::*;
use crate::connector_setup_view::row;

/// A device name `ListPorts` names on this system: `cu.*` on macOS, `ttyUSB*` on Linux.
const PORT: &str = if cfg!(target_os = "macos") {
    "cu.usbserial-3"
} else {
    "ttyUSB3"
};

struct Rig {
    server: RunningServer,
    dir: tempfile::TempDir,
    ports: tempfile::TempDir,
}

impl Rig {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let ports = tempfile::tempdir().unwrap();
        std::fs::write(ports.path().join(PORT), "").unwrap();
        let server = RunningServer::start_service(&ServiceConfig {
            listen: "127.0.0.1:0".parse().unwrap(),
            state_dir: dir.path().to_owned(),
            host_name: "workshop-pi".into(),
            timing: ServerTiming {
                ports_dir: ports.path().to_owned(),
                ..ServerTiming::default()
            },
            hooks: None,
        })
        .unwrap();
        Self { server, dir, ports }
    }

    fn address(&self) -> String {
        self.server.addr().to_string()
    }

    fn port_path(&self) -> String {
        format!("{}/{PORT}", self.ports.path().display())
    }

    fn file(&self) -> PathBuf {
        self.dir.path().join("connector.toml")
    }

    fn admin_lines(&self, event: &str) -> usize {
        std::fs::read_to_string(self.dir.path().join("admin.log"))
            .unwrap_or_default()
            .lines()
            .filter(|line| line.split('\t').nth(1) == Some(event))
            .count()
    }

    /// The first setup as the app does it, pinned to the key the server shows.
    fn first_setup(&self, settings: &LocalSettings) -> PairingRecord {
        let mut connection = connect_on(
            &self.address(),
            DEFAULT_PORT,
            PinMode::Expect(self.server.spki()),
            CONNECT_TIMEOUT,
        )
        .unwrap();
        let made = first(&mut connection, settings, "Pi laser").unwrap_or_else(|a| panic!("{a:?}"));
        made.record
    }

    fn owner(&self, record: &PairingRecord) -> Connection {
        open_paired_on(
            &self.address(),
            DEFAULT_PORT,
            record.spki,
            &record.token,
            CONNECT_TIMEOUT,
        )
        .unwrap()
        .0
    }
}

fn serial(rig: &Rig) -> LocalSettings {
    LocalSettings {
        name: Some("Pi laser".into()),
        port: Some(rig.port_path()),
        ..LocalSettings::default()
    }
}

/// An Apply as the page does it: `from` is what the form reads just before.
fn apply(connection: &mut Connection, settings: &LocalSettings) -> SetupAnswer {
    let config = config_of(connection).unwrap();
    let from = SetupRead::of(&config, config.machines[0].id);
    super::apply(connection, &from, settings)
}

fn form_of(answer: SetupAnswer) -> (LocalSettings, Vec<String>) {
    match answer {
        SetupAnswer::Shown {
            view: SetupView::Form {
                settings, devices, ..
            },
        } => (*settings, devices.ports),
        other => panic!("{other:?}"),
    }
}

fn deadline() -> Instant {
    Instant::now() + CONNECT_TIMEOUT
}

/// The ports the form shows are the connector's own: its folder on Linux and macOS, not `/dev`;
/// on Windows the system's COM ports, where no folder is read.
fn assert_ports(rig: &Rig, ports: &[String]) {
    if cfg!(windows) {
        assert!(ports.iter().all(|p| p.starts_with("COM")), "{ports:?}");
    } else {
        assert_eq!(ports, [rig.port_path()], "the connector's folder, not /dev");
    }
}

#[test]
fn crx6_6_a_first_setup_makes_the_app_the_owner_and_closes_the_window() {
    let rig = Rig::new();
    let record = rig.first_setup(&serial(&rig));
    assert_eq!(record.connector_name, "Pi laser");
    assert!(rig.file().exists());
    assert_eq!(rig.admin_lines("configured"), 1);
    let mut owner = rig.owner(&record);
    let (settings, _) = form_of(read(&mut owner, None));
    assert_eq!(settings.name.as_deref(), Some("Pi laser"));
    assert_eq!(settings.port, Some(rig.port_path()));
    // The window is gone: a second first setup is refused, nothing else changes.
    let mut late = connect_on(
        &rig.address(),
        DEFAULT_PORT,
        PinMode::Expect(rig.server.spki()),
        CONNECT_TIMEOUT,
    )
    .unwrap();
    let answer = first(&mut late, &serial(&rig), "x").err().unwrap();
    assert_eq!(answer, SetupAnswer::OwnerRequired);
    assert_eq!(rig.admin_lines("configured"), 1);
}

#[test]
fn crx6_6_a_key_that_differs_from_the_one_tested_is_refused_before_anything_is_sent() {
    let rig = Rig::new();
    let other = curvyo_connector_io::spki::SpkiHash::of_spki_der(b"another connector");
    let refused = connect_on(
        &rig.address(),
        DEFAULT_PORT,
        PinMode::Expect(other),
        CONNECT_TIMEOUT,
    );
    assert!(matches!(refused, Err(ClientError::KeyChanged { .. })));
    assert!(!rig.file().exists());
    assert_eq!(rig.admin_lines("configured"), 0);
}

#[test]
fn crx6_1_2_the_form_reads_the_setup_and_the_ports_of_the_connectors_computer() {
    let rig = Rig::new();
    let record = rig.first_setup(&LocalSettings {
        spindle: true,
        baud: 250_000,
        require_home: true,
        ..serial(&rig)
    });
    let before = std::fs::read(rig.file()).unwrap();
    let mut owner = rig.owner(&record);
    let (settings, ports) = form_of(read(&mut owner, None));
    assert_ports(&rig, &ports);
    assert!(settings.spindle);
    assert_eq!(settings.baud, 250_000);
    assert!(settings.require_home);
    assert_eq!(
        std::fs::read(rig.file()).unwrap(),
        before,
        "reading writes nothing"
    );
    assert_eq!(rig.admin_lines("config-changed"), 0);
}

#[test]
fn crx6_3_an_apply_sends_one_config_and_shows_the_connectors_answer() {
    let rig = Rig::new();
    let record = rig.first_setup(&serial(&rig));
    let mut owner = rig.owner(&record);
    let (mut settings, _) = form_of(read(&mut owner, None));
    settings.baud = 57_600;
    settings.spindle = true;
    settings.name = Some("Pi mill".into());
    let (answer, _) = form_of(apply(&mut owner, &settings));
    assert_eq!(answer.baud, 57_600);
    assert!(answer.spindle);
    assert_eq!(answer.name.as_deref(), Some("Pi mill"));
    assert_eq!(
        rig.admin_lines("config-changed"),
        1,
        "exactly one ApplyConfig took effect"
    );
    let config = curvyo_connector_io::config_file::load(rig.dir.path())
        .unwrap()
        .unwrap();
    assert!(matches!(
        config.machines[0].controller,
        ControllerConfig::GrblSerial {
            baud: 57_600,
            spindle: true,
            ..
        }
    ));
}

#[test]
fn crx6_3_an_apply_with_no_change_leaves_the_file_byte_for_byte() {
    let rig = Rig::new();
    let record = rig.first_setup(&serial(&rig));
    let mut owner = rig.owner(&record);
    // The file as a person edited it: comments and an own `listen` stay.
    let text = std::fs::read_to_string(rig.file()).unwrap();
    std::fs::write(rig.file(), format!("# kept\n{text}")).unwrap();
    let before = std::fs::read(rig.file()).unwrap();
    let (settings, _) = form_of(read(&mut owner, None));
    let _ = form_of(apply(&mut owner, &settings));
    assert_eq!(std::fs::read(rig.file()).unwrap(), before);
    assert_eq!(rig.admin_lines("config-changed"), 0);
}

#[test]
fn crx6_3_a_refusal_names_the_field_and_nothing_else_changes() {
    let rig = Rig::new();
    let record = rig.first_setup(&serial(&rig));
    let mut owner = rig.owner(&record);
    let before = std::fs::read(rig.file()).unwrap();
    let (mut settings, _) = form_of(read(&mut owner, None));
    settings.port = Some("x".repeat(300));
    let SetupAnswer::Refused { field, text } = apply(&mut owner, &settings) else {
        panic!("refused");
    };
    assert_eq!(field.as_deref(), Some("controller.port"));
    assert!(text.starts_with("controller.port: "), "{text}");
    assert_eq!(std::fs::read(rig.file()).unwrap(), before);
    assert_eq!(rig.admin_lines("config-changed"), 0);
}

#[test]
fn crx6_8_a_held_job_refuses_the_apply_with_the_connectors_words() {
    // The moving states (jog, frame, focus, pulse) are the connector's own test; a held job never
    // times out, so this one cannot race the clock.
    let rig = Rig::new();
    let record = rig.first_setup(&LocalSettings {
        name: Some("Pi laser".into()),
        ..LocalSettings::default()
    });
    let mut owner = rig.owner(&record);
    owner
        .send_job("job.gcode", "G0 X1\n", deadline())
        .unwrap_or_else(|e| panic!("{e:?}"));
    let (mut settings, _) = form_of(read(&mut owner, None));
    settings.require_home = true;
    let SetupAnswer::Busy { text } = apply(&mut owner, &settings) else {
        panic!("busy");
    };
    assert!(text.contains("held or running"), "{text}");
    assert_eq!(rig.admin_lines("config-changed"), 0);
}

#[test]
fn crx6_5_a_member_reads_the_welcome_and_no_form() {
    let rig = Rig::new();
    let record = rig.first_setup(&serial(&rig));
    let mut owner = rig.owner(&record);
    let issued = owner
        .request(
            &Message::IssueCode {
                client_name: "phone".into(),
                role: Role::Member,
            },
            deadline(),
        )
        .unwrap();
    let Message::CodeIssued { code, .. } = issued else {
        panic!("{issued:?}");
    };
    let member = connect(
        &rig.address(),
        PinMode::Expect(rig.server.spki()),
        CONNECT_TIMEOUT,
    )
    .unwrap()
    .pair(code.expose(), "phone", deadline())
    .unwrap();
    let mut connection = open_paired_on(
        &rig.address(),
        DEFAULT_PORT,
        member.spki,
        &member.token,
        CONNECT_TIMEOUT,
    )
    .unwrap()
    .0;
    // The port of the test's folder is no serial device, so no controller is attached: the
    // member reads the name and nothing else, and the owner-only `GetConfig` is never needed.
    let SetupAnswer::Shown {
        view: SetupView::Text { cause, line, rows },
    } = read(&mut connection, None)
    else {
        panic!("text");
    };
    assert_eq!(cause, ReadOnlyCause::OwnerNeeded);
    assert_eq!(line, "Only an owner changes the connector setup.");
    assert_eq!(rows, vec![row("Name", "Pi laser")]);
}

#[test]
fn c52_a_member_reads_kind_and_baud_as_the_list_has_them_and_no_port() {
    let info = |mode, port: Option<&str>, baud| curvyo_connector_core::ControllerInfo {
        dialect_keys: None,
        name: "GRBL".into(),
        firmware: "1.1h".into(),
        dialect: curvyo_connector_core::Dialect::Gcode,
        mode,
        port: port.map(str::to_owned),
        baud,
        settings: None,
    };
    let SetupView::Text { rows, .. } = member_view(
        "Pi mill",
        Some(&info(
            Some(curvyo_connector_core::JobMode::Spindle),
            Some("/dev/ttyUSB0"),
            Some(250_000),
        )),
    ) else {
        panic!("text");
    };
    assert_eq!(
        rows,
        vec![
            row("Name", "Pi mill"),
            row("Machine kind", "Mill"),
            row("Baud rate", "250,000"),
        ]
    );
    let SetupView::Text { rows, .. } = member_view(
        "Pi laser",
        Some(&info(
            Some(curvyo_connector_core::JobMode::Laser),
            None,
            None,
        )),
    ) else {
        panic!("text");
    };
    assert_eq!(
        rows,
        vec![row("Name", "Pi laser"), row("Machine kind", "Laser")]
    );
}

#[test]
fn crx6_5_without_a_controller_a_member_sees_the_name_only() {
    let view = member_view("Pi", None);
    let SetupView::Text { rows, .. } = view else {
        panic!("text");
    };
    assert_eq!(rows, vec![row("Name", "Pi")]);
    assert_eq!(with_commas(1_000_000), "1,000,000");
    assert_eq!(with_commas(999), "999");
}

#[test]
fn crx6_7_another_family_is_read_as_text_and_an_apply_changes_nothing() {
    let rig = Rig::new();
    let record = rig.first_setup(&serial(&rig));
    let mut owner = rig.owner(&record);
    let mut config: ConnectorConfig = curvyo_connector_io::config_file::load(rig.dir.path())
        .unwrap()
        .unwrap();
    config.machines[0].controller = ControllerConfig::HpglSerial {
        port: "/dev/ttyUSB1".into(),
        baud: 9_600,
        flow_control: curvyo_connector_core::FlowControl::XonXoff,
    };
    let config = config;
    let applied = owner
        .request(
            &Message::ApplyConfig {
                config,
                client_name: "curvyoctl@test".into(),
            },
            deadline(),
        )
        .unwrap();
    assert!(
        matches!(applied, Message::ConfigApplied { .. }),
        "{applied:?}"
    );
    let SetupAnswer::Shown {
        view: SetupView::Text { cause, line, rows },
    } = read(&mut owner, None)
    else {
        panic!("text");
    };
    assert_eq!(cause, ReadOnlyCause::OtherKind);
    assert_eq!(line, "Set with curvyoctl on this connector");
    assert!(rows.contains(&row("Controller", "HPGL cutter")), "{rows:?}");
    let before = std::fs::read(rig.file()).unwrap();
    let changes = rig.admin_lines("config-changed");
    let network = LocalSettings {
        network: Some(NetworkMachine {
            host: "10.0.0.2".into(),
            port: 23,
        }),
        ..LocalSettings::default()
    };
    assert!(matches!(
        apply(&mut owner, &network),
        SetupAnswer::Refused { .. }
    ));
    assert_eq!(std::fs::read(rig.file()).unwrap(), before);
    assert_eq!(rig.admin_lines("config-changed"), changes);
}

fn no_store() -> Result<(), SetupAnswer> {
    Err(SetupAnswer::Failed {
        error: LinkError::NoCredentialStore,
    })
}

#[test]
fn crx6_6_without_a_credential_store_nothing_is_sent() {
    let rig = Rig::new();
    let saved = std::cell::RefCell::new(Vec::new());
    let save = |record: &PairingRecord| {
        saved.borrow_mut().push(record.connector_name.clone());
        Ok(())
    };
    let deps = FirstDeps {
        store_ready: &no_store,
        captured: Some(rig.server.spki()),
        save: &save,
    };
    let answer = first_setup(&deps, &rig.address(), &serial(&rig), "x");
    assert_eq!(
        answer,
        SetupAnswer::Failed {
            error: LinkError::NoCredentialStore
        }
    );
    assert!(!rig.file().exists());
    assert_eq!(rig.admin_lines("configured"), 0);
    assert!(saved.borrow().is_empty());
}

#[test]
fn crx6_6_without_a_captured_key_nothing_is_sent() {
    let rig = Rig::new();
    let ready = || Ok(());
    let save = |_: &PairingRecord| Ok(());
    let deps = FirstDeps {
        store_ready: &ready,
        captured: None,
        save: &save,
    };
    assert!(matches!(
        first_setup(&deps, &rig.address(), &serial(&rig), "x"),
        SetupAnswer::Failed { .. }
    ));
    assert!(!rig.file().exists());
    assert_eq!(rig.admin_lines("configured"), 0);
}

#[test]
fn crx6_6_the_whole_first_setup_stores_the_owner_and_shows_the_connectors_form() {
    let rig = Rig::new();
    let ready = || Ok(());
    let saved = std::cell::RefCell::new(None);
    let save = |record: &PairingRecord| {
        *saved.borrow_mut() = Some((record.spki, record.connector_name.clone()));
        Ok(())
    };
    let deps = FirstDeps {
        store_ready: &ready,
        captured: Some(rig.server.spki()),
        save: &save,
    };
    let answer = first_setup(&deps, &rig.address(), &serial(&rig), "x");
    let (settings, ports) = form_of(answer);
    assert_eq!(settings.name.as_deref(), Some("Pi laser"));
    assert_ports(&rig, &ports);
    assert_eq!(
        saved.borrow().clone(),
        Some((rig.server.spki(), "Pi laser".to_owned()))
    );
    assert_eq!(rig.admin_lines("configured"), 1);
}

/// `specs/0177` criterion 51: the first setup makes one machine named after the profile and gives
/// the id the profile is bound to.
#[test]
fn c51_a_first_setup_makes_one_machine_with_the_profiles_name() {
    let rig = Rig::new();
    let ready = || Ok(());
    let save = |_: &PairingRecord| Ok(());
    let deps = FirstDeps {
        store_ready: &ready,
        captured: Some(rig.server.spki()),
        save: &save,
    };
    let answer = first_setup(&deps, &rig.address(), &serial(&rig), "Ortur LM3");
    let SetupAnswer::Shown {
        view: SetupView::Form { from, .. },
    } = answer
    else {
        panic!("{answer:?}");
    };
    let config = curvyo_connector_io::config_file::load(rig.dir.path())
        .unwrap()
        .unwrap();
    let names: Vec<_> = config.machines.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["Ortur LM3"]);
    assert_eq!(config.machines[0].id, from.machine.map(|m| m.id));
}

#[test]
fn crx6_6_a_key_that_changed_since_test_is_refused_before_anything_is_sent() {
    let rig = Rig::new();
    let ready = || Ok(());
    let save = |_: &PairingRecord| Ok(());
    let deps = FirstDeps {
        store_ready: &ready,
        captured: Some(curvyo_connector_io::spki::SpkiHash::of_spki_der(b"another")),
        save: &save,
    };
    let answer = first_setup(&deps, &rig.address(), &serial(&rig), "x");
    assert!(matches!(
        answer,
        SetupAnswer::Failed {
            error: LinkError::KeyChanged { .. }
        }
    ));
    assert!(!rig.file().exists());
}

#[test]
fn crx6_a_token_that_cannot_be_stored_tells_the_connector_is_set_up_and_where_to_reset() {
    let rig = Rig::new();
    let ready = || Ok(());
    let save = |_: &PairingRecord| {
        Err(SetupAnswer::Failed {
            error: LinkError::other(&"disk full"),
        })
    };
    let deps = FirstDeps {
        store_ready: &ready,
        captured: Some(rig.server.spki()),
        save: &save,
    };
    let answer = first_setup(&deps, &rig.address(), &serial(&rig), "x");
    let SetupAnswer::Failed {
        error: LinkError::Other { message },
    } = answer
    else {
        panic!("expected a failure line");
    };
    assert!(
        message.contains("Set up") && message.contains("reset"),
        "{message}"
    );
    assert_eq!(rig.admin_lines("configured"), 1);
}

#[test]
fn crx6_the_name_read_back_is_the_one_the_record_follows() {
    let form = SetupView::Form {
        settings: Box::new(LocalSettings {
            name: Some("Pi laser".to_owned()),
            ..LocalSettings::default()
        }),
        from: Box::new(SetupRead::of(
            &LocalSettings::default().apply(None, "x"),
            None,
        )),
        devices: DeviceOffer::default(),
    };
    let text = SetupView::Text {
        cause: ReadOnlyCause::OwnerNeeded,
        line: OWNER_NEEDED,
        rows: vec![row("Name", "Bench"), row("Port", "/dev/x")],
    };
    assert_eq!(form.name(), Some("Pi laser"));
    assert_eq!(text.name(), Some("Bench"));
    assert_eq!(SetupView::Absent.name(), None);
}

/// A server over the directory of a set-up connector whose file now carries the mark: the mark is
/// set at the host, never by the app, so the test writes the file and starts the connector again.
fn restarted_fixed(rig: Rig) -> Rig {
    let Rig { server, dir, ports } = rig;
    drop(server);
    let mut config = curvyo_connector_io::config_file::load(dir.path())
        .unwrap()
        .unwrap();
    config.machines[0].fixed = true;
    curvyo_connector_io::config_file::store(dir.path(), &config).unwrap();
    let server = RunningServer::start_service(&ServiceConfig {
        listen: "127.0.0.1:0".parse().unwrap(),
        state_dir: dir.path().to_owned(),
        host_name: "workshop-pi".into(),
        timing: ServerTiming {
            ports_dir: ports.path().to_owned(),
            ..ServerTiming::default()
        },
        hooks: None,
    })
    .unwrap();
    Rig { server, dir, ports }
}

#[test]
fn crx6_12_a_fixed_machine_reads_its_identity_as_text_and_applies_the_other_rows() {
    let rig = Rig::new();
    let record = rig.first_setup(&serial(&rig));
    let rig = restarted_fixed(rig);
    let mut owner = rig.owner(&record);
    let SetupAnswer::Shown {
        view:
            SetupView::Fixed {
                settings,
                rows,
                line,
                ..
            },
    } = read(&mut owner, None)
    else {
        panic!("a fixed machine reads as the fixed view");
    };
    let labels: Vec<(&str, &str)> = rows
        .iter()
        .map(|r| (r.label.as_str(), r.value.as_str()))
        .collect();
    assert_eq!(
        labels,
        vec![
            ("Name", "Pi laser"),
            ("Machine kind", "Laser"),
            ("Controller", rig.port_path().as_str()),
            ("Baud rate", "115,200"),
        ]
    );
    assert_eq!(
        line,
        "Fixed to this machine at the connector Pi laser · curvyoctl fixed off"
    );
    // The other rows apply as before; the mark stays.
    let mut wanted = *settings;
    wanted.require_home = true;
    wanted.homing_timeout_s = 300;
    let SetupAnswer::Shown {
        view: SetupView::Fixed { settings, .. },
    } = apply(&mut owner, &wanted)
    else {
        panic!("applied");
    };
    assert!(settings.require_home && settings.homing_timeout_s == 300);
    assert!(
        std::fs::read_to_string(rig.file())
            .unwrap()
            .contains("fixed = true")
    );
    // The baud rate is refused with the field named, and the file keeps the old one.
    let mut baud = *settings;
    baud.baud = 9_600;
    let SetupAnswer::Refused { field, text } = apply(&mut owner, &baud) else {
        panic!("refused");
    };
    assert_eq!(field.as_deref(), Some("controller.baud"));
    assert!(
        text.contains("fixed to this machine at the connector"),
        "{text}"
    );
    assert!(
        !std::fs::read_to_string(rig.file())
            .unwrap()
            .contains("9600")
    );
}

/// `specs/yccg-cloud` criterion 78 for the maintenance setup form: the page stays open longer
/// than the connector's 10 s cut of a silent connection, then Apply works. The form holds no
/// connection between calls; the Test connection, kept here on purpose, is the one the cut ends,
/// and the wait is for that cut, not for a clock (nightly: it lasts 10 s).
#[test]
fn d1_nightly_the_setup_form_survives_an_idle_page_longer_than_the_cut() {
    let rig = Rig::new();
    let started = Instant::now();
    let mut tested = connect_on(
        &rig.address(),
        DEFAULT_PORT,
        PinMode::Capture,
        CONNECT_TIMEOUT,
    )
    .unwrap();
    let captured = tested.spki;
    let until = Instant::now() + std::time::Duration::from_secs(60);
    let cut = loop {
        match tested.recv_message(until) {
            Ok(_) => {}
            Err(e) => break e,
        }
    };
    assert!(!matches!(cut, ClientError::TimedOut), "{cut:?}");
    assert!(
        started.elapsed() >= std::time::Duration::from_secs(10),
        "cut only after 10 s of silence"
    );
    let ready = || Ok(());
    let save = |_: &PairingRecord| Ok(());
    let deps = FirstDeps {
        store_ready: &ready,
        captured: Some(captured),
        save: &save,
    };
    let (settings, _) = form_of(first_setup(&deps, &rig.address(), &serial(&rig), "x"));
    assert_eq!(settings.name.as_deref(), Some("Pi laser"));
}

/// `specs/0177` MM19: the key of a machine whose name holds spaces reaches the form.
#[test]
fn c50_a_refusal_names_the_key_inside_its_machine() {
    let field = |text: &str| field_of(text);
    assert_eq!(
        field("machines[Old router: 2].controller.baud: 0 is not from 1 to 4,000,000").as_deref(),
        Some("controller.baud")
    );
    assert_eq!(
        field("controller.port: is empty").as_deref(),
        Some("controller.port")
    );
    assert_eq!(field("Router: A job is held"), Some("Router".to_owned()));
    assert_eq!(field("The machine is moving: wait"), None);
}

/// `specs/0177` criterion 50: a value somebody else changed since the form was read refuses the
/// whole Apply; a change elsewhere in the file does not.
#[test]
fn c50_an_apply_on_a_form_that_is_no_longer_current_changes_nothing() {
    let rig = Rig::new();
    let record = rig.first_setup(&serial(&rig));
    let mut owner = rig.owner(&record);
    let config = config_of(&mut owner).unwrap();
    let whole = SetupRead::of(&config, config.machines[0].id);

    let other = LocalSettings {
        require_home: true,
        ..whole.settings()
    };
    let _ = form_of(super::apply(&mut owner, &whole, &other));
    let mine = LocalSettings {
        baud: 9_600,
        name: Some("Mine".into()),
        ..whole.settings()
    };
    let before = std::fs::read(rig.file()).unwrap();
    let answer = super::apply(&mut owner, &whole, &mine);
    assert_eq!(answer, SetupAnswer::Changed);
    assert_eq!(std::fs::read(rig.file()).unwrap(), before);

    // Only the connector's part is touched: the machine's change does not matter to it.
    let named = LocalSettings {
        name: Some("Mine".into()),
        ..whole.settings()
    };
    let (settings, _) = form_of(super::apply(&mut owner, &whole, &named));
    assert_eq!(settings.name.as_deref(), Some("Mine"));
    assert!(settings.require_home);
}
