use super::*;
use crate::launch::{FALLBACK_NAME, local_address};

fn serial() -> LocalSettings {
    LocalSettings {
        port: Some("/dev/ttyUSB0".into()),
        ..LocalSettings::default()
    }
}

#[test]
fn settings_become_the_keys_the_app_owns_and_keep_the_rest() {
    let mut existing = serial().apply(None, "Workshop");
    existing.owner = Some("Marc".into());
    let mut s = serial();
    s.reachable = true;
    s.listen_port = 9000;
    s.require_home = true;
    s.log_level = LogLevel::Debug;
    s.homing_timeout_s = 300;
    let config = s.apply(Some(existing), "ignored");
    assert_eq!(config.name, "Workshop");
    assert_eq!(config.owner.as_deref(), Some("Marc"));
    assert_eq!(config.listen.as_deref(), Some("0.0.0.0:9000"));
    assert!(config.machines[0].require_home);
    assert_eq!(config.log_level, LogLevel::Debug);
    assert_eq!(LocalSettings::from_config(&config), s);
    assert_eq!(config.validate(), Ok(()));
}

fn network() -> LocalSettings {
    LocalSettings {
        network: Some(NetworkMachine {
            host: "192.168.1.50".into(),
            port: 23,
        }),
        ..LocalSettings::default()
    }
}

#[test]
fn c29_a_network_machine_writes_grbl_tcp_in_format_3_and_reads_back() {
    let config = network().apply(None, "Ortur");
    assert_eq!(config.format, 12);
    assert_eq!(
        config.machines[0].controller,
        ControllerConfig::GrblTcp {
            host: "192.168.1.50".into(),
            port: 23,
            spindle: false,
            homing_timeout_s: 120
        }
    );
    assert_eq!(LocalSettings::from_config(&config), network());
    assert_eq!(config.validate(), Ok(()));
}

#[test]
fn c30_the_form_can_switch_a_hand_written_network_machine_back() {
    let tcp = network().apply(None, "x");
    let serial = serial().apply(Some(tcp.clone()), "x");
    assert!(matches!(
        serial.machines[0].controller,
        ControllerConfig::GrblSerial { .. }
    ));
    let fake = LocalSettings::default().apply(Some(tcp), "x");
    assert!(matches!(
        fake.machines[0].controller,
        ControllerConfig::Fake { .. }
    ));
    // Back to serial from a network machine: the file may say format 3 and stays valid.
    assert_eq!(serial.validate(), Ok(()));
}

#[test]
fn c38_announcing_writes_a_key_only_when_off_and_raises_the_format() {
    let on = serial().apply(None, "x");
    assert!(on.advertise);
    assert_eq!(on.format, 12);
    let mut off = serial();
    off.advertise = false;
    let config = off.apply(None, "x");
    assert!(!config.advertise);
    assert_eq!(config.format, 12);
    assert_eq!(LocalSettings::from_config(&config), off);
}

#[test]
fn c31_a_network_machine_names_the_setting_it_refuses() {
    let mut s = network();
    assert_eq!(s.issue(), None);
    s.network.as_mut().unwrap().host = String::new();
    assert_eq!(s.issue(), Some(SettingsIssue::NetworkHost));
    s.network.as_mut().unwrap().host = "fe80::1%eth0".into();
    assert_eq!(s.issue(), Some(SettingsIssue::NetworkHost));
    for port in [0, 65_536] {
        s = network();
        s.network.as_mut().unwrap().port = port;
        assert_eq!(s.issue(), Some(SettingsIssue::NetworkPort), "{port}");
    }
    // Baud rate belongs to a serial port only; the homing timeout counts for a network machine.
    s = network();
    s.baud = 0;
    assert_eq!(s.issue(), None);
    s.homing_timeout_s = 9;
    assert_eq!(s.issue(), Some(SettingsIssue::HomingTimeout));
    assert_eq!(SettingsIssue::SerialPort.start_cause(), "No controller");
    assert_eq!(SettingsIssue::NetworkHost.start_cause(), "No host");
    assert_eq!(SettingsIssue::NetworkPort.start_cause(), "Port is invalid");
}

#[test]
fn a_fake_controller_keeps_its_pace_and_alarm_line() {
    let mut existing = LocalSettings::default().apply(None, "x");
    existing.machines[0].controller = ControllerConfig::Fake {
        lines_per_second: 50,
        alarm_at_line: Some(7),
        spindle: false,
    };
    let config = LocalSettings::default().apply(Some(existing.clone()), "x");
    assert_eq!(
        config.machines[0].controller,
        existing.machines[0].controller
    );
    // Back from a serial port to fake: the defaults.
    let from_serial = LocalSettings::default().apply(Some(serial().apply(None, "x")), "x");
    assert_eq!(
        from_serial.machines[0].controller,
        ControllerConfig::Fake {
            lines_per_second: 20,
            alarm_at_line: None,
            spindle: false,
        }
    );
}

#[test]
fn a_file_without_listen_reads_as_reachable_on_the_default_port() {
    let mut config = serial().apply(None, "x");
    config.listen = None;
    let s = LocalSettings::from_config(&config);
    assert!(s.reachable);
    assert_eq!(s.listen_port, 7447);
    assert_eq!(local_address(Some(&config)).to_string(), "127.0.0.1:7447");
    config.listen = Some("[::1]:8000".into());
    assert!(!LocalSettings::from_config(&config).reachable);
    assert_eq!(local_address(Some(&config)).port(), 8000);
}

#[test]
fn the_name_of_a_fresh_file_follows_the_label_rules() {
    assert_eq!(file_name_for("Diode laser"), "Diode laser");
    assert_eq!(file_name_for("a\tb\n"), "ab");
    assert_eq!(file_name_for(&"x".repeat(100)).chars().count(), 64);
    assert_eq!(file_name_for(" \t"), FALLBACK_NAME);
    assert_eq!(serial().apply(None, "").name, FALLBACK_NAME);
}

#[test]
fn each_refused_setting_names_itself() {
    assert_eq!(LocalSettings::default().issue(), None);
    assert_eq!(serial().issue(), None);
    let mut s = serial();
    s.listen_port = 0;
    assert_eq!(s.issue(), Some(SettingsIssue::ListenPort));
    s.listen_port = 65_536;
    assert_eq!(s.issue(), Some(SettingsIssue::ListenPort));
    s = serial();
    s.baud = 4_000_001;
    assert_eq!(s.issue(), Some(SettingsIssue::Baud));
    s = serial();
    s.homing_timeout_s = 9;
    assert_eq!(s.issue(), Some(SettingsIssue::HomingTimeout));
    s.homing_timeout_s = 0;
    assert_eq!(s.issue(), Some(SettingsIssue::HomingTimeout));
    s = serial();
    s.port = Some(String::new());
    assert_eq!(s.issue(), Some(SettingsIssue::SerialPort));
    // The fake controller has no baud rate and no homing timeout to refuse.
    let fake = LocalSettings {
        baud: 0,
        homing_timeout_s: 0,
        ..LocalSettings::default()
    };
    assert_eq!(fake.issue(), None);
    assert_eq!(
        SettingsIssue::HomingTimeout.range_text(),
        "10 to 3600 seconds"
    );
    assert_eq!(SettingsIssue::Baud.start_cause(), "Baud rate is invalid");
}

fn mill() -> LocalSettings {
    LocalSettings {
        spindle: true,
        ..serial()
    }
}

/// One config of every controller family the form does not edit, as hand-written files hold them.
fn other_kinds() -> Vec<ControllerConfig> {
    vec![
        ControllerConfig::HpglSerial {
            port: "/dev/ttyUSB1".into(),
            baud: 9_600,
            flow_control: crate::config::FlowControl::RtsCts,
        },
        ControllerConfig::GpglUsb {
            device: Some("0b4d:1137".into()),
        },
        ControllerConfig::SmoothieSerial {
            port: "/dev/ttyACM0".into(),
            baud: 115_200,
            config_file: "/sd/config".into(),
        },
        ControllerConfig::SmoothieTcp {
            host: "192.168.1.9".into(),
            port: 23,
            config_file: "/sd/config".into(),
        },
        ControllerConfig::DuetHttp {
            host: "duet.local".into(),
            port: 80,
            config_g: Some("/sys/config.g".into()),
        },
        ControllerConfig::LinuxcncRsh {
            host: "127.0.0.1".into(),
            port: 5007,
            ini: Some("/home/cnc/m.ini".into()),
        },
    ]
}

fn with_controller(controller: ControllerConfig) -> ConnectorConfig {
    let mut config = LocalSettings::default().apply(None, "Hand written");
    config.machines[0].controller = controller;
    config.owner = Some("Marc".into());
    config.listen = Some("[::1]:9100".into());
    config.machines[0].require_home = true;
    config
}

#[test]
fn crx6_4_mill_writes_spindle_on_both_grbl_controllers_and_laser_writes_none() {
    for settings in [
        mill(),
        LocalSettings {
            spindle: true,
            ..network()
        },
    ] {
        for config in [settings.apply(None, "x"), settings.apply_machine(None, "x")] {
            assert!(
                matches!(
                    config.machines[0].controller,
                    ControllerConfig::GrblSerial { spindle: true, .. }
                        | ControllerConfig::GrblTcp { spindle: true, .. }
                ),
                "{:?}",
                config.machines[0].controller
            );
            assert!(LocalSettings::from_config(&config).spindle);
            assert_eq!(config.validate(), Ok(()));
        }
    }
    for config in [serial().apply(None, "x"), network().apply(None, "x")] {
        assert!(!LocalSettings::from_config(&config).spindle);
    }
    // Back from Mill to Laser drops the key.
    let laser = serial().apply(Some(mill().apply(None, "x")), "x");
    assert!(matches!(
        laser.machines[0].controller,
        ControllerConfig::GrblSerial { spindle: false, .. }
    ));
}

#[test]
fn crx6_7_no_carrier_turns_another_controller_family_into_fake() {
    for form in [LocalSettings::default(), serial(), mill(), network()] {
        for controller in other_kinds() {
            let existing = with_controller(controller.clone());
            for carrier in ["apply", "apply_machine"] {
                let config = match carrier {
                    "apply" => form.apply(Some(existing.clone()), "x"),
                    _ => form.apply_machine(Some(existing.clone()), "x"),
                };
                assert_eq!(config.machines[0].controller, controller, "{carrier}");
                assert_eq!(config.validate(), Ok(()), "{carrier}");
            }
        }
    }
}

#[test]
fn crx6_3_the_machine_carrier_leaves_where_the_connector_listens_and_what_it_owns() {
    let mut existing = serial().apply(None, "Pi laser");
    existing.owner = Some("Marc".into());
    existing.listen = Some("127.0.0.1:7447".into());
    existing.advertise = false;
    let mut s = mill();
    s.name = Some("Pi mill".into());
    s.reachable = true;
    s.listen_port = 9999;
    s.advertise = true;
    s.require_home = true;
    let config = s.apply_machine(Some(existing.clone()), "x");
    assert_eq!(config.name, "Pi mill");
    assert_eq!(config.owner, existing.owner);
    assert_eq!(config.listen, existing.listen);
    assert_eq!(config.advertise, existing.advertise);
    assert!(config.machines[0].require_home);
    assert!(matches!(
        config.machines[0].controller,
        ControllerConfig::GrblSerial { spindle: true, .. }
    ));
    // The local carrier writes the launch keys.
    let local = s.apply(Some(existing), "x");
    assert_eq!(local.listen.as_deref(), Some("0.0.0.0:9999"));
    assert!(local.advertise);
}

#[test]
fn crx6_3_settings_read_from_a_config_apply_back_to_the_same_config() {
    let mut configs = vec![
        serial().apply(None, "Pi laser"),
        mill().apply(None, "Pi mill"),
        network().apply(None, "Ortur"),
        LocalSettings::default().apply(None, "Fake"),
    ];
    configs.extend(other_kinds().into_iter().map(with_controller));
    let mut hand = with_controller(ControllerConfig::Fake {
        lines_per_second: 50,
        alarm_at_line: Some(7),
        spindle: false,
    });
    hand.advertise = false;
    configs.push(hand);
    for existing in configs {
        let mut settings = LocalSettings::from_config(&existing);
        settings.name = Some(existing.name.clone());
        assert_eq!(settings.issue(), None);
        let again = settings.apply_machine(Some(existing.clone()), "x");
        assert_eq!(
            again,
            existing,
            "{}",
            existing.machines[0].controller.describe()
        );
    }
}

#[test]
fn crx6_3_a_name_is_checked_with_the_label_rules() {
    let named = |name: &str| LocalSettings {
        name: Some(name.to_owned()),
        ..serial()
    };
    assert_eq!(named("Pi laser").issue(), None);
    for bad in ["", "a\tb", &"x".repeat(65)] {
        assert_eq!(named(bad).issue(), Some(SettingsIssue::Name), "{bad:?}");
    }
    assert_eq!(SettingsIssue::Name.start_cause(), "Name is invalid");
    assert_eq!(SettingsIssue::Name.range_text(), "1 to 64 characters");
    // No name: the file's name stays.
    let existing = serial().apply(None, "Workshop");
    assert_eq!(serial().apply(Some(existing), "x").name, "Workshop");
}

/// The kind the owner chose stays with the fake controller too: written, read back and changed by
/// the form, with its pace kept (`specs/0177`, UX review 6).
#[test]
fn a_fake_controller_keeps_the_kind_the_owner_chose() {
    let mill = LocalSettings {
        spindle: true,
        ..LocalSettings::default()
    };
    let mut config = mill.apply(None, "x");
    assert!(LocalSettings::from_config(&config).spindle);
    let ControllerConfig::Fake {
        lines_per_second, ..
    } = &mut config.machines[0].controller
    else {
        panic!("{config:?}");
    };
    *lines_per_second = 50;
    let laser = LocalSettings::default().apply(Some(config), "x");
    assert_eq!(
        laser.machines[0].controller,
        ControllerConfig::Fake {
            lines_per_second: 50,
            alarm_at_line: None,
            spindle: false,
        }
    );
}
