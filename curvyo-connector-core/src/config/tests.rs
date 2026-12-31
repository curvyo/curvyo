//! Tests of the configuration rules.

use super::*;

fn fake() -> ConnectorConfig {
    ConnectorConfig {
        machines: vec![ConnectorMachine {
            id: None,
            name: "workshop-laser".to_owned(),
            require_home: false,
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
        name: "workshop-laser".to_owned(),
        owner: Some("Marc".to_owned()),
        listen: None,
        log_level: LogLevel::Info,
        advertise: true,
    }
}

fn tcp(host: &str, port: u32) -> ControllerConfig {
    ControllerConfig::GrblTcp {
        host: host.to_owned(),
        port,
        spindle: false,
        homing_timeout_s: 120,
    }
}

#[test]
fn c7_grbl_tcp_rules_name_the_key() {
    let check = |controller| {
        let mut c = fake();
        c.machines[0].controller = controller;
        c.validate()
    };
    assert_eq!(check(tcp("192.168.1.50", 23)), Ok(()));
    assert_eq!(check(tcp("ortur.local", 8080)), Ok(()));
    assert_eq!(check(tcp("fe80::1", 23)), Ok(()));
    for (controller, text) in [
        (tcp("", 23), "controller.host: is empty"),
        (
            tcp("a b", 23),
            "controller.host: has a space or a control character",
        ),
        (tcp("fe80::1%eth0", 23), "controller.host: has a zone id"),
        (
            tcp("host:23", 23),
            "controller.host: is not a host name or address (the port is its own key)",
        ),
        (tcp("h", 0), "controller.port: 0 is not from 1 to 65,535"),
        (
            tcp("h", 65_536),
            "controller.port: 65,536 is not from 1 to 65,535",
        ),
    ] {
        assert_eq!(check(controller).unwrap_err().to_string(), text);
    }
    assert!(check(tcp(&"h".repeat(254), 23)).is_err());
    // `baud` on grbl-tcp and `host` on grbl-serial are refused by name.
    let a = r#"{"format":3,"name":"a","controller":{"kind":"grbl-tcp","host":"h","port":1,"baud":9600}}"#;
    assert!(
        serde_json::from_str::<ConnectorConfig>(a)
            .unwrap_err()
            .to_string()
            .contains("baud")
    );
    let b =
        r#"{"format":3,"name":"a","controller":{"kind":"grbl-serial","port":"/dev/x","host":"h"}}"#;
    assert!(
        serde_json::from_str::<ConnectorConfig>(b)
            .unwrap_err()
            .to_string()
            .contains("host")
    );
}

#[test]
fn c21_advertise_is_written_only_when_off() {
    let mut c = fake();
    assert!(c.advertise);
    assert!(!serde_json::to_string(&c).unwrap().contains("advertise"));
    let text = r#"{"format":1,"name":"a","controller":{"kind":"fake"}}"#;
    assert!(
        serde_json::from_str::<ConnectorConfig>(text)
            .unwrap()
            .advertise
    );
    c.advertise = false;
    assert!(
        serde_json::to_string(&c)
            .unwrap()
            .contains(r#""advertise":false"#)
    );
}

#[test]
fn serde_refuses_an_unknown_field_inside_a_tagged_variant() {
    let text = r#"{"format":1,"name":"a","controller":{"kind":"fake","pace":3}}"#;
    assert!(serde_json::from_str::<ConnectorConfig>(text).is_err());
    let text = r#"{"format":1,"name":"a","colour":"red","controller":{"kind":"fake"}}"#;
    assert!(serde_json::from_str::<ConnectorConfig>(text).is_err());
    let text = r#"{"format":1,"name":"a","controller":{"kind":"fake"}}"#;
    let config: ConnectorConfig = serde_json::from_str(text).unwrap();
    assert_eq!(
        config.machines[0].controller,
        ControllerConfig::Fake {
            lines_per_second: 20,
            alarm_at_line: None,
            spindle: false,
        }
    );
}

#[test]
fn the_rules_name_the_field_and_the_value() {
    assert_eq!(fake().validate(), Ok(()));
    let mut c = fake();
    c.machines[0].controller = ControllerConfig::GrblSerial {
        port: "/dev/ttyUSB0".into(),
        baud: 0,
        spindle: false,
        homing_timeout_s: 120,
    };
    assert_eq!(
        c.validate().unwrap_err().to_string(),
        "controller.baud: 0 is not from 1 to 4,000,000"
    );
    let mut c = fake();
    c.name = "x".repeat(65);
    assert_eq!(
        c.validate().unwrap_err().to_string(),
        "name: has more than 64 characters"
    );
    c.name = "x".repeat(64);
    assert_eq!(c.validate(), Ok(()));
    let mut c = fake();
    c.listen = Some("nowhere".into());
    assert_eq!(c.validate().unwrap_err().field, "listen");
    c.listen = Some("[::]:7447".into());
    assert_eq!(c.validate(), Ok(()));
    assert_eq!(c.listen_addr().unwrap().port(), 7447);
}

#[test]
fn format_two_adds_the_cutter_kinds_and_format_one_reads_unchanged() {
    let one = r#"{"format":1,"name":"a","controller":{"kind":"grbl-serial","port":"/dev/x"}}"#;
    let config: ConnectorConfig = serde_json::from_str(one).unwrap();
    assert_eq!(config.validate(), Ok(()));
    let hpgl = r#"{"format":2,"name":"a","controller":{"kind":"hpgl-serial","port":"/dev/x"}}"#;
    let config: ConnectorConfig = serde_json::from_str(hpgl).unwrap();
    assert_eq!(
        config.machines[0].controller,
        ControllerConfig::HpglSerial {
            port: "/dev/x".into(),
            baud: 9_600,
            flow_control: FlowControl::XonXoff,
        }
    );
    let rts = r#"{"kind":"hpgl-serial","port":"/dev/x","flow_control":"rts-cts"}"#;
    assert!(matches!(
        serde_json::from_str::<ControllerConfig>(rts).unwrap(),
        ControllerConfig::HpglSerial {
            flow_control: FlowControl::RtsCts,
            ..
        }
    ));
    let usb = r#"{"format":2,"name":"a","controller":{"kind":"gpgl-usb","device":"0b4d:1137"}}"#;
    let config: ConnectorConfig = serde_json::from_str(usb).unwrap();
    assert_eq!(config.validate(), Ok(()));
    assert_eq!(usb_ids("0b4d:1137"), Some((0x0b4d, 0x1137)));
    assert_eq!(usb_ids("0b4d-1137"), None);
    let mut newer = config;
    newer.format = 13;
    assert_eq!(
        newer.validate().unwrap_err().to_string(),
        "format: 13 was written by a newer version (this one reads 1 to 12)"
    );
}

#[test]
fn client_names_are_one_to_thirty_two_characters_without_control_characters() {
    assert!(check_client_name("Phone").is_ok());
    assert!(check_client_name(&"ä".repeat(32)).is_ok());
    assert!(check_client_name(&"a".repeat(33)).is_err());
    assert!(check_client_name("").is_err());
    assert!(check_client_name("a\tb").is_err());
}

#[test]
fn the_controller_in_words() {
    let grbl = ControllerConfig::GrblSerial {
        port: "/dev/ttyUSB0".into(),
        baud: 115_200,
        spindle: false,
        homing_timeout_s: 120,
    };
    assert_eq!(grbl.describe(), "GRBL on /dev/ttyUSB0, 115200 baud");
    assert_eq!(
        fake().machines[0].controller.describe(),
        "Fake controller: nothing moves"
    );
}
