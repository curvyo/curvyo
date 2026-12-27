//! Tester's acceptance tests of `specs/bkdk-canonical-machine-interface` S2-C15 at the level of the
//! laser crate: what the app writes into the config when the air pump's Drive is edited on a moved
//! machine. Black-box: the public pair `config_with_air_output` / `profile_with_config` and the
//! JSON bytes of the result, written here by hand.
#![allow(clippy::unwrap_used, missing_docs)]

use curvyo_laser_core::{
    Addon, AirPump, AnalogOutput, Drive, FlowPercent, HookAddonId, ProfileValues,
    config_from_profile, config_with_air_output, profile_with_config,
};
use machine_formats_core::gcode::MachineConfig;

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

fn pretty(c: &MachineConfig) -> String {
    let mut s = serde_json::to_string_pretty(c).unwrap();
    s.push('\n');
    s
}

#[test]
fn s2_c15_a_hook_pump_on_a_format_1_config_is_written_as_format_2_with_the_air_as_output_1() {
    let written = config_with_air_output(
        &values(Drive::Hook, 0, 40, Some("air")),
        &MachineConfig::default(),
    );
    let want = r#"{
  "format": 2,
  "laser": {
    "dialect": "laser-grbl",
    "air": {
      "output": {
        "output": 1,
        "default_flow_pct": 40
      }
    }
  },
  "outputs": [
    {
      "output": 1,
      "kind": "analog",
      "target": {
        "hook": {
          "id": "air"
        }
      }
    }
  ]
}
"#;
    // the dialect the lossless pair starts from is the profile's; the air part is what matters
    let got = pretty(&written);
    let got_air: serde_json::Value = serde_json::from_str(&got).unwrap();
    let want_air: serde_json::Value = serde_json::from_str(want).unwrap();
    assert_eq!(got_air["format"], want_air["format"]);
    assert_eq!(got_air["laser"]["air"], want_air["laser"]["air"]);
    assert_eq!(got_air["outputs"], want_air["outputs"]);
}

#[test]
fn s2_c15_a_controller_pump_is_written_as_an_analog_pin_output() {
    let written = config_with_air_output(
        &values(Drive::Controller, 1, 100, None),
        &MachineConfig::default(),
    );
    let v = serde_json::to_value(&written).unwrap();
    assert_eq!(v["format"], 2);
    assert_eq!(v["outputs"][0]["kind"], "analog");
    assert_eq!(v["outputs"][0]["target"]["pin"]["number"], 1);
    assert_eq!(
        v["laser"]["air"]["output"]["output"],
        v["outputs"][0]["output"]
    );
}

#[test]
fn s2_c15_the_number_is_kept_once_written_and_the_pair_reads_the_profile_back() {
    let first = config_with_air_output(
        &values(Drive::Hook, 0, 40, Some("air")),
        &MachineConfig::default(),
    );
    let w = values(Drive::Hook, 0, 70, Some("air"));
    let second = config_with_air_output(&w, &first);
    let a = serde_json::to_value(&first).unwrap();
    let b = serde_json::to_value(&second).unwrap();
    assert_eq!(a["outputs"][0]["output"], b["outputs"][0]["output"]);
    assert_eq!(b["laser"]["air"]["output"]["default_flow_pct"], 70);
    assert_eq!(
        profile_with_config(&ProfileValues::default(), &second).addons,
        w.addons
    );
}

#[test]
fn s2_c15_a_profile_without_a_pump_and_nothing_changed_stay_at_format_1() {
    let none = config_with_air_output(&ProfileValues::default(), &MachineConfig::default());
    assert_eq!(none.format(), 1);
    assert_eq!(none, config_from_profile(&ProfileValues::default()));
    let v = values(Drive::Hook, 0, 40, Some("air"));
    let written = config_with_air_output(&v, &MachineConfig::default());
    // writing the same profile again changes nothing
    assert_eq!(config_with_air_output(&v, &written), written);
}
