//! `specs/bkdk-canonical-machine-interface` S1b-C1 (ADR x7wr decision 7): the laser profile's fields and the
//! `laser` section of the machine config go both ways without loss: the dialect, the program lines
//! and today's air choice; the values of the drive not in use and a Hook drive with no add-on
//! survive, and Max power and `air_assist` stay the profile's.
#![allow(clippy::unwrap_used)]

use curvyo_laser_core::{
    Addon, AirPump, AnalogOutput, Drive, FlowPercent, HookAddonId, OutputFormat, ProfileValues,
    config_from_profile, profile_with_config,
};
use machine_formats_core::gcode::{AirChoice, MachineConfig};

fn pump(drive: Drive, output: u64, flow: u64, hook: Option<&str>) -> Vec<Addon> {
    vec![Addon::AirPump(AirPump {
        default_flow: FlowPercent::new(flow).unwrap(),
        drive,
        output: AnalogOutput::new(output).unwrap(),
        hook: hook.map(|h| HookAddonId::parse(h).unwrap()),
    })]
}

/// Every air situation of a profile: none, each drive with and without the other drive's values,
/// and a Hook drive with no add-on.
fn profiles() -> Vec<ProfileValues> {
    let addons = [
        Vec::new(),
        pump(Drive::Controller, 0, 100, None),
        pump(Drive::Controller, 3, 40, Some("air-pump")),
        pump(Drive::Hook, 0, 100, Some("air-pump")),
        pump(Drive::Hook, 7, 55, Some("blower-2")),
        pump(Drive::Hook, 5, 30, None),
    ];
    let mut out = Vec::new();
    for format in OutputFormat::ALL {
        for addons in &addons {
            let mut v = ProfileValues {
                output_format: *format,
                addons: addons.clone(),
                ..ProfileValues::default()
            };
            v.program.header = vec!["M8".to_owned()];
            v.program.footer = vec!["M9".to_owned(), "G0 X0 Y0".to_owned()];
            out.push(v);
        }
    }
    out
}

#[test]
fn s1b_c01_profile_to_config_and_back_is_lossless_for_every_air_situation() {
    for v in profiles() {
        let config = config_from_profile(&v);
        assert_eq!(profile_with_config(&v, &config), v, "{:?}", v.addons);
    }
}

#[test]
fn s1b_c01_config_to_profile_and_back_is_lossless() {
    for v in profiles() {
        let config = config_from_profile(&v);
        for blank in [ProfileValues::default(), profiles().remove(4)] {
            let written = profile_with_config(&blank, &config);
            assert_eq!(config_from_profile(&written), config);
        }
        let text = serde_json::to_string_pretty(&config).unwrap();
        let read: MachineConfig = serde_json::from_str(&text).unwrap();
        assert_eq!(read, config);
    }
}

#[test]
fn s1b_c01_the_air_choice_is_none_analog_or_marker() {
    let choice = |v: &ProfileValues| config_from_profile(v).laser.unwrap().air;
    let all = profiles();
    assert_eq!(choice(&all[0]), AirChoice::None);
    let analog = choice(&all[1]);
    assert!(
        matches!(&analog, AirChoice::Analog { output, default_flow_pct } if output.get() == 0 && default_flow_pct.get() == 100)
    );
    let analog = choice(&all[2]);
    assert!(
        matches!(&analog, AirChoice::Analog { output, default_flow_pct } if output.get() == 3 && default_flow_pct.get() == 40)
    );
    let marker = choice(&all[3]);
    assert!(
        matches!(&marker, AirChoice::Marker { hook, default_flow_pct } if hook.as_str() == "air-pump" && default_flow_pct.get() == 100)
    );
    // A Hook drive with no add-on chosen writes nothing today: it is the choice `none` (Proposal).
    assert_eq!(choice(&all[5]), AirChoice::None);
}

#[test]
fn s1b_c01_a_controller_drive_stays_analog_on_the_dialect_without_analog_outputs() {
    let v = ProfileValues {
        output_format: OutputFormat::Grbl,
        addons: pump(Drive::Controller, 2, 60, None),
        ..ProfileValues::default()
    };
    let config = config_from_profile(&v);
    assert!(matches!(
        config.laser.as_ref().unwrap().air,
        AirChoice::Analog { .. }
    ));
    assert_eq!(
        profile_with_config(&ProfileValues::default(), &config).addons,
        v.addons
    );
}

#[test]
fn s1b_c01_changing_the_choice_keeps_the_other_drives_values() {
    let v = ProfileValues {
        addons: pump(Drive::Hook, 9, 55, Some("blower-2")),
        ..ProfileValues::default()
    };
    // The config says analog output 4 at 70 %: the drive switches, the add-on id stays.
    let config: MachineConfig = serde_json::from_str(
        r#"{"format":1,"laser":{"dialect":"laser-grbl","air":{"analog":{"output":4,"default_flow_pct":70}}}}"#,
    )
    .unwrap();
    let written = profile_with_config(&v, &config);
    assert_eq!(
        written.addons,
        pump(Drive::Controller, 4, 70, Some("blower-2"))
    );
    // Back to the marker: the output the Controller drive had stays.
    let back = config_from_profile(&v);
    let restored = profile_with_config(&written, &back);
    assert_eq!(restored.addons, pump(Drive::Hook, 4, 55, Some("blower-2")));
    // `none` removes the pump.
    let none: MachineConfig =
        serde_json::from_str(r#"{"format":1,"laser":{"dialect":"laser-grbl","air":"none"}}"#)
            .unwrap();
    assert_eq!(profile_with_config(&v, &none).addons, Vec::new());
}

#[test]
fn s1b_c01_a_laser_profile_fills_only_the_laser_section_and_keeps_max_power_and_air_assist() {
    let v = ProfileValues {
        air_assist: true,
        ..ProfileValues::default()
    };
    let config = config_from_profile(&v);
    assert!(config.spindle.is_none() && config.laser.is_some());
    let other = ProfileValues::default();
    let written = profile_with_config(&other, &config);
    assert!(
        !written.air_assist,
        "air_assist (M8/M9) is the profile's, not the config's"
    );
    assert_eq!(written.max_power, other.max_power);
    let mill_only: MachineConfig =
        serde_json::from_str(r#"{"format":1,"spindle":{"dialect":"mill-grbl"}}"#).unwrap();
    assert_eq!(profile_with_config(&v, &mill_only), v);
}

#[test]
fn s1b_c01_choosing_no_air_removes_the_pump() {
    let v = ProfileValues {
        addons: pump(Drive::Controller, 3, 40, None),
        ..ProfileValues::default()
    };
    let mut config = config_from_profile(&v);
    config.laser.as_mut().unwrap().air = AirChoice::None;
    assert_eq!(profile_with_config(&v, &config).addons, Vec::new());
}

/// S1b-C24: a laser made from a database entry starts its config at the controller kind's default
/// key of `curvyo-connector-core`, for every embedded entry the app can pick.
#[test]
fn s1b_c24_a_database_laser_starts_at_the_controllers_default_key() {
    use curvyo_connector_core::machine_db::{self, Kind, default_key};
    let mut picked = 0;
    for entry in machine_db::loaded().iter().flatten() {
        if entry.kind() != Some(Kind::Laser) {
            continue;
        }
        for combination in entry.combinations() {
            let controller = combination.controller().unwrap_or_default();
            let Ok(profile) = curvyo_laser_core::profile_from(&combination) else {
                // A controller the app writes no job for has no key in the table either; any
                // other reason (no work area) says nothing about the key.
                if curvyo_laser_core::output_format_of(controller).is_none() {
                    assert_eq!(default_key(Kind::Laser, controller), None, "{}", entry.id);
                }
                continue;
            };
            let config = config_from_profile(&profile.values);
            let key = config.laser.unwrap().dialect.key();
            assert_eq!(
                default_key(Kind::Laser, controller),
                Some(key),
                "{} on {controller}",
                entry.id
            );
            picked += 1;
        }
    }
    assert!(picked > 0, "the release holds a pickable laser");
}
