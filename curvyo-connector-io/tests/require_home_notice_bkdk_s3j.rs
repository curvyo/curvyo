//! `specs/bkdk-canonical-machine-interface` slice 3 (S3j-C1): a configured `require_home` is named
//! at link-up when the controller reports no homed state, and is silent where it can be met.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::time::Instant;

use curvyo_connector_core::{ConnectorConfig, ConnectorMachine, ControllerConfig, LogLevel};
use curvyo_connector_io::grbl::Timing;
use curvyo_connector_io::hub::{
    ControllerChoice, DuetSettings, Hub, HubMode, HubSettings, SmoothieLink, SmoothieSettings,
    TcpSettings,
};
use curvyo_connector_io::spki::SpkiHash;

fn tcp() -> TcpSettings {
    TcpSettings {
        host: "127.0.0.1".into(),
        port: 5009,
        spindle: false,
        timing: Timing::default(),
    }
}

fn config(require_home: bool) -> ConnectorConfig {
    ConnectorConfig {
        machines: vec![ConnectorMachine {
            id: None,
            name: "mill".into(),
            require_home,
            fixed: false,
            controller: ControllerConfig::Fake {
                lines_per_second: 20,
                alarm_at_line: None,
                spindle: false,
            },
            addons: Vec::new(),
            locks: std::collections::BTreeMap::new(),
            inputs: Vec::new(),
        }],
        format: 1,
        name: "mill".into(),
        owner: Some("Marc".into()),
        listen: None,
        log_level: LogLevel::Info,
        advertise: false,
    }
}

/// The notices of a hub set to a configured mode with `require_home`.
fn notices(controller: ControllerChoice, require_home: bool) -> Vec<String> {
    let dir = tempfile::tempdir().unwrap();
    let (hub, rx) = Hub::new(
        HubSettings {
            state_dir: dir.path().to_owned(),
            controller,
            require_local_start: false,
            connector_name: "mill".into(),
            spki: SpkiHash::of_spki_der(b"test"),
        },
        Instant::now(),
    );
    hub.set_mode(HubMode::Configured(Box::new(config(require_home))));
    drop(hub);
    rx.try_iter().collect()
}

fn smoothie() -> ControllerChoice {
    ControllerChoice::Smoothie(SmoothieSettings {
        link: SmoothieLink::Tcp(tcp()),
        config_file: "/sd/config".into(),
    })
}

#[test]
fn s3j_c1_require_home_on_smoothieware_is_named_once_at_link_up() {
    let got = notices(smoothie(), true);
    assert_eq!(
        got,
        ["require_home: Smoothieware reports no homed state, so the rule is not applied"]
    );
}

#[test]
fn s3j_c1_require_home_is_silent_when_off_or_when_the_controller_reports_homing() {
    assert_eq!(notices(smoothie(), false), Vec::<String>::new());
    let duet = ControllerChoice::Duet(DuetSettings {
        tcp: tcp(),
        config_g: None,
    });
    assert_eq!(notices(duet, true), Vec::<String>::new());
}
