//! `specs/bkdk-canonical-machine-interface` S2-C8, S2-C15, S2-C17 (ADR 57jb decision 3): the air
//! pump written as a logical output and read back, beside rows the profile has no field for. The
//! translated bytes of an air output equal today's goldens in `tests/support/round_trip.rs`.
#![allow(clippy::unwrap_used)]

use curvyo_laser_core::{
    Addon, AirPump, AnalogOutput, Drive, FlowPercent, HookAddonId, ProfileValues, air_word,
    config_from_profile, config_with_air_output, profile_with_config,
};
use machine_formats_core::gcode::{AirChoice, AirFlow, HookId, PinNo};
use machine_formats_core::gcode::{MachineConfig, OutputEntry, OutputKind, OutputNo, OutputTarget};
use machine_formats_core::laser::AirWord;

fn values(drive: Drive, output: u64, flow: u64, hook: Option<&str>) -> ProfileValues {
    ProfileValues {
        addons: vec![Addon::AirPump(AirPump {
            default_flow: FlowPercent::new(flow).unwrap(),
            drive,
            output: AnalogOutput::new(output).unwrap(),
            hook: hook.map(|h| HookAddonId::parse(h).unwrap()),
        })],
        ..ProfileValues::default()
    }
}

fn through_json(config: &MachineConfig) -> MachineConfig {
    serde_json::from_value(serde_json::to_value(config).unwrap()).unwrap()
}

/// A foreign row: output `n` is a digital relay on the hook `relay` that the profile has no field for.
fn relay(n: u32) -> OutputEntry {
    relay_on(n, "relay")
}

fn relay_on(n: u32, id: &str) -> OutputEntry {
    OutputEntry {
        output: OutputNo::new(n).unwrap(),
        name: None,
        kind: OutputKind::Digital,
        target: OutputTarget::Hook {
            id: HookId::new(id).unwrap(),
            safe: AirFlow::new(0).unwrap(),
        },
    }
}

fn air_of(config: &MachineConfig) -> AirChoice {
    config.laser.as_ref().unwrap().air.clone()
}

#[test]
fn s2_c15_a_hook_pump_written_to_a_format_1_config_becomes_output_1_in_format_2() {
    let v = values(Drive::Hook, 0, 40, Some("air"));
    let config = config_with_air_output(&v, &MachineConfig::default());
    assert_eq!(config.format(), 2);
    assert_eq!(
        air_of(&config),
        AirChoice::Output {
            output: OutputNo::new(1).unwrap(),
            default_flow_pct: AirFlow::new(40).unwrap()
        }
    );
    assert_eq!(config.outputs.len(), 1);
    assert_eq!(config.outputs[0].kind, OutputKind::Analog);
    assert!(
        matches!(&config.outputs[0].target, OutputTarget::Hook { id, .. } if id.as_str() == "air")
    );
    let config = through_json(&config);
    assert_eq!(
        profile_with_config(&ProfileValues::default(), &config).addons,
        v.addons
    );
    assert_eq!(
        air_word(&config),
        Some(AirWord::Output {
            output: OutputNo::new(1).unwrap(),
            on_hook: true
        })
    );
}

#[test]
fn s2_c15_a_controller_pump_is_an_analog_pin_row_and_m67() {
    let v = values(Drive::Controller, 0, 100, None);
    let config = through_json(&config_with_air_output(&v, &MachineConfig::default()));
    assert!(matches!(
        &config.outputs[0].target,
        OutputTarget::Pin { number } if *number == PinNo::new(0).unwrap()
    ));
    assert_eq!(
        profile_with_config(&ProfileValues::default(), &config).addons,
        v.addons
    );
    assert!(matches!(
        air_word(&config),
        Some(AirWord::Output { on_hook: false, .. })
    ));
}

#[test]
fn s2_c15_the_number_is_the_lowest_unused_and_kept_once_written() {
    let current = MachineConfig {
        outputs: vec![relay(1), relay_on(3, "light")],
        ..MachineConfig::default()
    };
    // a second hook (the relay's) is on `relay`, so the air is on `air`
    let v = values(Drive::Hook, 0, 40, Some("air"));
    let first = config_with_air_output(&v, &current);
    assert_eq!(
        air_of(&first),
        AirChoice::Output {
            output: OutputNo::new(2).unwrap(),
            default_flow_pct: AirFlow::new(40).unwrap()
        }
    );
    // the foreign rows are untouched, the air's row is added
    assert_eq!(&first.outputs[..2], &[relay(1), relay_on(3, "light")]);
    // edited again: the number stays 2 although 4 is lower than nothing, and the entry follows the drive
    let w = values(Drive::Controller, 5, 70, Some("air"));
    let second = config_with_air_output(&w, &first);
    assert_eq!(
        air_of(&second),
        AirChoice::Output {
            output: OutputNo::new(2).unwrap(),
            default_flow_pct: AirFlow::new(70).unwrap()
        }
    );
    assert_eq!(second.outputs.len(), 3);
    assert_eq!(&second.outputs[..2], &[relay(1), relay_on(3, "light")]);
    assert!(matches!(&second.outputs[2].target, OutputTarget::Pin { number } if number.get() == 5));
    // a foreign row survives the way back
    let back = profile_with_config(&v, &through_json(&second));
    assert_eq!(back.addons, w.addons);
}

#[test]
fn s2_c15_an_owners_safe_value_and_name_of_the_air_row_are_kept() {
    let v = values(Drive::Hook, 0, 40, Some("air"));
    let mut written = config_with_air_output(&v, &MachineConfig::default());
    written.outputs[0].name = machine_formats_core::gcode::OutputName::new("Air pump");
    written.outputs[0].target = OutputTarget::Hook {
        id: HookId::new("air").unwrap(),
        safe: AirFlow::new(30).unwrap(),
    };
    let w = values(Drive::Hook, 0, 80, Some("air"));
    let again = config_with_air_output(&w, &written);
    assert_eq!(again.outputs[0].name, written.outputs[0].name);
    assert_eq!(again.outputs[0].target, written.outputs[0].target);
}

#[test]
fn s2_c15_nothing_changed_stays_at_format_1() {
    // no pump, no rows
    let none = ProfileValues::default();
    assert_eq!(
        config_with_air_output(&none, &MachineConfig::default()).format(),
        1
    );
    // a pump the format-1 config already holds
    let v = values(Drive::Hook, 0, 40, Some("air"));
    let current = config_from_profile(&v);
    let same = config_with_air_output(&v, &current);
    assert_eq!(same, current);
    assert_eq!(same.format(), 1);
    // the values of the other lines still follow the profile
    let mut edited = v.clone();
    edited.program.header = vec!["M8".to_owned()];
    let moved = config_with_air_output(&edited, &current);
    assert_eq!(moved.format(), 1);
    assert_eq!(moved.laser.unwrap().header, ["M8"]);
}

#[test]
fn s2_c15_a_pump_the_output_config_already_holds_is_left_alone() {
    let v = values(Drive::Hook, 0, 40, Some("air"));
    let held = config_with_air_output(&v, &MachineConfig::default());
    assert_eq!(config_with_air_output(&v, &held), held);
}

#[test]
fn s2_c15_removing_the_pump_drops_only_the_air_row() {
    let v = values(Drive::Hook, 0, 40, Some("air"));
    let current = MachineConfig {
        outputs: vec![relay(1)],
        ..MachineConfig::default()
    };
    let with = config_with_air_output(&v, &current);
    let without = config_with_air_output(&ProfileValues::default(), &with);
    assert_eq!(without.outputs, vec![relay(1)]);
    assert_eq!(air_of(&without), AirChoice::None);
    // with nothing else left it is format 1 again
    let lone = config_with_air_output(
        &ProfileValues::default(),
        &config_with_air_output(&v, &MachineConfig::default()),
    );
    assert_eq!(lone.format(), 1);
}

#[test]
fn s2_c15_a_format_1_choice_has_the_marker_word_and_no_air_none() {
    let v = values(Drive::Hook, 0, 40, Some("air"));
    assert_eq!(air_word(&config_from_profile(&v)), Some(AirWord::Marker));
    assert_eq!(
        air_word(&config_from_profile(&ProfileValues::default())),
        Some(AirWord::None)
    );
}

#[test]
fn s2_c8_an_air_output_without_an_entry_has_no_word() {
    let v = values(Drive::Hook, 0, 40, Some("air"));
    let mut config = config_with_air_output(&v, &MachineConfig::default());
    assert!(air_word(&config).is_some());
    config.outputs.clear();
    assert_eq!(air_word(&config), None);
}
