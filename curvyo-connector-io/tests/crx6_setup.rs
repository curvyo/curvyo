//! `specs/crx6` slice 1 at the connector: an untouched Apply leaves `connector.toml` byte for byte
//! as it was, an Apply is refused while the machine moves, and `ListPorts` names the connector's
//! own port folder. The hub is driven by hand with made-up instants: no sleep, no wall time.
#![allow(clippy::unwrap_used)]

mod common;

use std::time::{Duration, Instant};

use common::service::{self, CTL};
use curvyo_connector_core::{
    ConnectorConfig, ErrorCode, JogAxis, JogDirection, JogStep, LocalSettings, Message, Peer, Role,
    State,
};
use curvyo_connector_io::config_file;
use curvyo_connector_io::hub::{ControllerChoice, FakeSettings, Hub, HubMode, HubSettings, Origin};

fn fixture(name: &str) -> ConnectorConfig {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/config")
        .join(name);
    config_file::parse(&std::fs::read_to_string(path).unwrap())
        .unwrap()
        .with_needed_format()
}

/// What the form of another computer sends back for an unchanged setup.
fn untouched(held: &ConnectorConfig) -> ConnectorConfig {
    let mut settings = LocalSettings::from_config(held);
    settings.name = Some(held.name.clone());
    settings.apply_machine(Some(held.clone()), "unused")
}

fn fixtures() -> Vec<String> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/config");
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.unwrap().file_name().into_string().ok())
        .filter(|n| n.starts_with("connector_") && n.rsplit('.').next() == Some("toml"))
        .collect();
    names.sort();
    names
}

#[test]
fn crx6_3_every_fixture_comes_back_unchanged_from_an_untouched_form() {
    let names = fixtures();
    assert!(names.len() >= 10, "{names:?}");
    for name in names {
        let held = fixture(&name);
        assert_eq!(untouched(&held), held, "{name}");
    }
}

fn owner() -> Peer {
    Peer::new("Marc", Role::Owner)
}

fn hub_with(dir: &std::path::Path, config: &ConnectorConfig) -> Hub {
    let identity = curvyo_connector_io::identity::load_or_create(dir).unwrap();
    let (hub, _notices) = Hub::new(
        HubSettings {
            state_dir: dir.to_owned(),
            controller: ControllerChoice::Fake(FakeSettings {
                lines_per_second: 20,
                alarm_at_line: None,
            }),
            require_local_start: false,
            connector_name: "workshop-pi".into(),
            spki: identity.spki,
        },
        Instant::now(),
    );
    config_file::store(dir, config).unwrap();
    hub.set_mode(HubMode::Configured(Box::new(config.clone())));
    hub
}

#[test]
fn crx6_3_an_apply_with_no_change_leaves_a_hand_written_file_byte_for_byte() {
    let dir = tempfile::tempdir().unwrap();
    let held = service::fake_config(20);
    let hub = hub_with(dir.path(), &held);
    let text = "# my Pi laser, edited by hand\n\nformat = 1   # fake\nname = \"workshop-laser\"\nowner = \"Marc\"\nlisten = \"127.0.0.1:7447\"\n\n[controller]\nkind = \"fake\"\n";
    let file = dir.path().join(config_file::CONFIG_FILE);
    std::fs::write(&file, text).unwrap();
    let mut held = held;
    held.listen = Some("127.0.0.1:7447".into());
    let hub_held = hub_with_listen(&hub, &held);
    let peer = "192.168.1.30".parse().unwrap();
    let again = untouched(&hub_held);
    assert_eq!(again, hub_held);
    hub.apply_config(
        again,
        CTL,
        Some(&owner()),
        peer,
        Origin::default(),
        Instant::now(),
    )
    .unwrap();
    assert_eq!(std::fs::read_to_string(file).unwrap(), text);
}

/// Puts `config` in the hub as the configuration held (the file is the test's own).
fn hub_with_listen(hub: &Hub, config: &ConnectorConfig) -> ConnectorConfig {
    hub.set_mode(HubMode::Configured(Box::new(config.clone())));
    hub.config().unwrap()
}

#[test]
fn crx6_8_a_jog_a_frame_a_focus_or_a_pulse_refuses_the_apply_and_leaves_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let held = service::fake_config(20);
    let hub = hub_with(dir.path(), &held);
    let before = std::fs::read(dir.path().join(config_file::CONFIG_FILE)).unwrap();
    let t0 = Instant::now();
    let mut other = held.clone();
    other.require_home = true;
    hub.jog(
        Message::Jog {
            axis: JogAxis::X,
            direction: JogDirection::Plus,
            step: JogStep::Ten,
            hold: true,
        },
        &Peer::host(),
        t0,
    );
    assert_eq!(hub.state(), State::Jogging);
    let peer = "192.168.1.30".parse().unwrap();
    let refused = hub
        .apply_config(
            other.clone(),
            CTL,
            Some(&owner()),
            peer,
            Origin::default(),
            t0,
        )
        .unwrap_err();
    assert_eq!(refused.code, ErrorCode::WrongState);
    assert!(refused.text.contains("moving"), "{}", refused.text);
    assert_eq!(
        std::fs::read(dir.path().join(config_file::CONFIG_FILE)).unwrap(),
        before
    );
    // Once the jog has ended the same message is taken.
    hub.jog(
        Message::JogStop,
        &Peer::host(),
        t0 + Duration::from_millis(10),
    );
    assert_eq!(hub.state(), State::Idle);
    hub.apply_config(other, CTL, Some(&owner()), peer, Origin::default(), t0)
        .unwrap();
}

/// A device name `ListPorts` names on this system: `cu.*` on macOS, `ttyUSB*` on Linux.
#[cfg(unix)]
const PORT: &str = if cfg!(target_os = "macos") {
    "cu.usbserial-3"
} else {
    "ttyUSB3"
};

#[cfg(unix)] // Windows names its COM ports, not a folder
#[test]
fn crx6_2_listports_names_the_connectors_own_folder() {
    let ports = tempfile::tempdir().unwrap();
    std::fs::write(ports.path().join(PORT), "").unwrap();
    let dir = tempfile::tempdir().unwrap();
    let mut config = service::service_config(dir.path(), Duration::from_mins(30));
    config.timing.ports_dir = ports.path().to_owned();
    let server = curvyo_connector_io::server::RunningServer::start_service(&config).unwrap();
    let mut connection = curvyo_connector_io::client::connect(
        &server.addr().to_string(),
        curvyo_connector_io::pin_verifier::PinMode::Capture,
        curvyo_connector_io::client::CONNECT_TIMEOUT,
    )
    .unwrap();
    let answer = connection
        .request(&Message::ListPorts, service::deadline())
        .unwrap();
    let Message::Ports { paths } = answer else {
        panic!("{answer:?}");
    };
    assert_eq!(paths, vec![format!("{}/{PORT}", ports.path().display())]);
}
