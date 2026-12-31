//! `specs/0177-connector-multi-machine` criteria 1 to 3: format 12 with a machine list and the
//! older formats read as one machine.

#![allow(clippy::unwrap_used)]

use curvyo_connector_core::{CONFIG_FORMAT, ConnectorConfig, ControllerConfig, MachineId};

const TWO: &str = r#"format = 12
name = "Workshop PC"

[[machines]]
id = "6f1c1c1e-3a53-4b53-9d0b-0c6f2f0e7a11"
name = "Laser"
require_home = true

[machines.controller]
kind = "fake"

[[machines]]
id = "0b9f3a52-7c1d-4a55-8f0e-2f6a1d9c4e22"
name = "Plotter"

[machines.controller]
kind = "fake"
lines_per_second = 5
"#;

fn parse(text: &str) -> ConnectorConfig {
    let config = toml::from_str::<ConnectorConfig>(text).unwrap();
    config.validate().unwrap();
    config
}

#[test]
fn two_machines_parse_and_round_trip() {
    let config = parse(TWO);
    let names: Vec<&str> = config.machines.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["Laser", "Plotter"]);
    assert_ne!(config.machines[0].id, config.machines[1].id);
    assert!(config.machines[0].require_home && !config.machines[1].require_home);
    let text = toml::to_string(&config).unwrap();
    assert!(text.contains("[[machines]]"), "{text}");
    assert_eq!(parse(&text), config);
}

#[test]
fn old_formats_read_as_one_machine() {
    for format in 1..CONFIG_FORMAT {
        let config = parse(&format!(
            "format = {format}\nname = \"Shop\"\nrequire_home = true\nfixed = true\n\
             [controller]\nkind = \"fake\"\n[locks]\n\"$110\" = {{}}\n"
        ));
        assert_eq!(config.format, format);
        let machine = config.sole_machine().unwrap();
        assert_eq!(machine.name, "Shop");
        assert_eq!(machine.id, None);
        assert!(machine.require_home && machine.fixed);
        assert_eq!(machine.locks.len(), 1);
        assert!(matches!(machine.controller, ControllerConfig::Fake { .. }));
    }
    // The shape follows the format: neither takes the other's keys.
    let mixed = "format = 12\nname = \"a\"\n[controller]\nkind = \"fake\"\n";
    assert!(toml::from_str::<ConnectorConfig>(mixed).is_err());
    let mixed = "format = 11\nname = \"a\"\n[[machines]]\nname = \"b\"\n";
    assert!(toml::from_str::<ConnectorConfig>(mixed).is_err());
}

#[test]
fn an_empty_list_is_configured() {
    let config = parse("format = 12\nname = \"a\"\n");
    assert_eq!(config.machines, []);
}

#[test]
fn duplicate_name_or_id_is_refused() {
    let fault = |text: &str| {
        let config = toml::from_str::<ConnectorConfig>(text).unwrap();
        config.validate().unwrap_err().to_string()
    };
    assert_eq!(
        fault(&TWO.replace("\"Plotter\"", "\"LASER\"")),
        "machines: two machines are named LASER"
    );
    let same_id = TWO.replace(
        "0b9f3a52-7c1d-4a55-8f0e-2f6a1d9c4e22",
        "6f1c1c1e-3a53-4b53-9d0b-0c6f2f0e7a11",
    );
    assert_eq!(
        fault(&same_id),
        "machines: two machines have the id 6f1c1c1e-3a53-4b53-9d0b-0c6f2f0e7a11"
    );
    let long = "x".repeat(65);
    assert_eq!(
        fault(&TWO.replace("\"Plotter\"", &format!("\"{long}\""))),
        format!("machines[{long}].name: has more than 64 characters")
    );
    assert_eq!(
        fault(&TWO.replace("\"Plotter\"", "\"\"")),
        "machines[].name: is empty"
    );
    let id = "0b9f3a52-7c1d-4a55-8f0e-2f6a1d9c4e22";
    assert!(MachineId::has_id_form(id));
    assert!(
        fault(&TWO.replace("\"Plotter\"", &format!("\"{id}\""))).contains("form of a machine id")
    );
}

#[test]
fn a_fault_of_one_of_several_machines_names_it() {
    let text = TWO.replace("lines_per_second = 5", "lines_per_second = 0");
    let error = toml::from_str::<ConnectorConfig>(&text).unwrap().validate();
    let error = error.unwrap_err();
    assert_eq!(error.field, "machines[Plotter].controller.lines_per_second");
    assert_eq!(error.key(), "controller.lines_per_second");
}

/// Criterion 15 by names alone: what the connector resolves (symlinks) is passed in.
#[test]
fn two_machines_on_one_device_are_refused_by_name() {
    let of = |a: &str, b: &str| {
        let text = format!(
            "format = 12\nname = \"PC\"\n[[machines]]\nname = \"Laser\"\n[machines.controller]\n{a}\n\
             [[machines]]\nname = \"Router\"\n[machines.controller]\n{b}\n"
        );
        toml::from_str::<ConnectorConfig>(&text).unwrap()
    };
    let serial = "kind = \"grbl-serial\"\nport = \"/dev/ttyUSB0\"";
    let net = |kind: &str, host: &str, port: u32| {
        format!("kind = \"{kind}\"\nhost = \"{host}\"\nport = {port}")
    };
    let usb = "kind = \"gpgl-usb\"";
    let clash = [
        (
            serial.to_owned(),
            "kind = \"hpgl-serial\"\nport = \"/dev/ttyUSB0\"".to_owned(),
        ),
        (
            net("grbl-tcp", "Mill.local", 23),
            net("smoothie-tcp", "mill.LOCAL", 23),
        ),
        (usb.to_owned(), format!("{usb}\ndevice = \"0b4d:1137\"")),
        (
            format!("{usb}\ndevice = \"0B4D:1137\""),
            format!("{usb}\ndevice = \"0b4d:1137\""),
        ),
    ];
    for (a, b) in clash {
        let error = of(&a, &b).validate().unwrap_err().to_string();
        assert_eq!(error, "machines: Laser and Router use the same device");
    }
    let apart = [
        (net("grbl-tcp", "mill", 23), net("grbl-tcp", "mill", 24)),
        ("kind = \"fake\"".to_owned(), "kind = \"fake\"".to_owned()),
        (
            format!("{usb}\ndevice = \"0b4d:1138\""),
            format!("{usb}\ndevice = \"0b4d:1137\""),
        ),
    ];
    for (a, b) in apart {
        assert_eq!(of(&a, &b).validate(), Ok(()));
    }
    let two = of(
        serial,
        "kind = \"grbl-serial\"\nport = \"/dev/serial/by-id/usb-A\"",
    );
    assert_eq!(two.validate(), Ok(()));
    assert!(two.check_devices(|_| "/dev/ttyUSB0".to_owned()).is_err());
}
