//! `specs/bkdk-canonical-machine-interface` S2-C1 and S2-C2 (ADR 57jb decision 1): config format 2
//! adds the `outputs` list and the air choice `output`; every rule of the list is refused with its
//! dotted path; a config that uses neither is written at format 1; goldens of format 2 round trip.
//! `CURVYO_BLESS=1` rewrites the goldens.
#![allow(clippy::unwrap_used)]

use machine_formats_core::gcode::{
    AirChoice, AirFlow, ConfigHeader, FORMAT_NEWEST, HookId, LaserSection, MachineConfig,
    OutputEntry, OutputKind, OutputName, OutputNo, OutputTarget, PinNo,
};
use machine_formats_core::laser::Dialect;

fn entry(output: u32, kind: OutputKind, target: OutputTarget) -> OutputEntry {
    OutputEntry {
        output: OutputNo::new(output).unwrap(),
        name: None,
        kind,
        target,
    }
}

fn pin(number: u32) -> OutputTarget {
    OutputTarget::Pin {
        number: PinNo::new(number).unwrap(),
    }
}

fn hook(id: &str, safe: u8) -> OutputTarget {
    OutputTarget::Hook {
        id: HookId::new(id).unwrap(),
        safe: AirFlow::new(safe).unwrap(),
    }
}

/// A laser whose air is output 4, with a digital pin, a named digital hook with a safe value, an
/// analog hook and the air's analog pin.
fn full() -> MachineConfig {
    let mut section = LaserSection::new(Dialect::GrblHal);
    section.air = AirChoice::Output {
        output: OutputNo::new(4).unwrap(),
        default_flow_pct: AirFlow::new(60).unwrap(),
    };
    let mut relay = entry(2, OutputKind::Digital, hook("relay", 100));
    relay.name = Some(OutputName::new("Extractor relay").unwrap());
    MachineConfig {
        spindle: None,
        laser: Some(section),
        outputs: vec![
            entry(1, OutputKind::Digital, pin(3)),
            relay,
            entry(3, OutputKind::Analog, hook("light", 0)),
            entry(4, OutputKind::Analog, pin(0)),
        ],
    }
}

fn outputs_only() -> MachineConfig {
    MachineConfig {
        spindle: None,
        laser: None,
        outputs: vec![entry(7, OutputKind::Digital, hook("vacuum", 0))],
    }
}

fn bytes(config: &MachineConfig) -> String {
    let mut text = serde_json::to_string_pretty(config).unwrap();
    text.push('\n');
    text
}

fn path(name: &str) -> String {
    format!(
        "{}/tests/fixtures/config/{name}",
        env!("CARGO_MANIFEST_DIR")
    )
}

fn refusal(text: &str) -> String {
    serde_json::from_str::<MachineConfig>(text)
        .unwrap_err()
        .to_string()
}

#[test]
fn s2_c01_a_golden_of_format_2_reads_and_writes_back_the_same_bytes() {
    for (name, config) in [
        ("config_v2.json", full()),
        ("config_v2_outputs_only.json", outputs_only()),
    ] {
        if std::env::var_os("CURVYO_BLESS").is_some() {
            std::fs::write(path(name), bytes(&config)).unwrap();
        }
        let stored = std::fs::read_to_string(path(name)).unwrap();
        let read: MachineConfig = serde_json::from_str(&stored).unwrap();
        assert_eq!(
            read, config,
            "{name} reads as the config it was blessed from"
        );
        assert_eq!(bytes(&read), stored, "{name} writes back the same bytes");
        assert_eq!(read.format(), 2, "{name}");
    }
}

#[test]
fn s2_c01_the_stored_form_names_the_entry_fields_and_leaves_a_zero_safe_value_out() {
    let json = serde_json::to_value(full()).unwrap();
    assert_eq!(json["format"], 2);
    assert_eq!(json["laser"]["air"]["output"]["output"], 4);
    let list = json["outputs"].as_array().unwrap();
    assert_eq!(list[0]["target"]["pin"]["number"], 3);
    assert_eq!(list[1]["name"], "Extractor relay");
    assert_eq!(list[1]["target"]["hook"]["safe"], 100);
    assert!(list[2]["target"]["hook"].get("safe").is_none());
    assert!(list[0].get("name").is_none());
}

#[test]
fn s2_c01_a_config_that_uses_neither_is_written_at_format_1_and_a_newer_file_is_refused() {
    assert_eq!(FORMAT_NEWEST, 2);
    assert_eq!(MachineConfig::default().format(), 1);
    assert_eq!(bytes(&MachineConfig::default()), "{\n  \"format\": 1\n}\n");
    let marker: MachineConfig = serde_json::from_str(
        r#"{"format":1,"laser":{"dialect":"laser-grbl","air":{"marker":{"hook":"air-pump","default_flow_pct":100}}}}"#,
    )
    .unwrap();
    assert_eq!(marker.format(), 1);
    // A reader of format 1 only refuses the format by its header, before any field.
    let header: ConfigHeader = serde_json::from_str(r#"{"format":2,"outputs":[]}"#).unwrap();
    assert!(header.check().is_ok());
    assert!(
        machine_formats_core::gcode::check_format(3)
            .unwrap_err()
            .to_string()
            .starts_with("format: 3 was written by a newer version")
    );
}

#[test]
fn s2_c01_the_numbers_and_names_of_an_entry_have_their_ranges() {
    assert!(OutputNo::new(0).is_none() && OutputNo::new(1).is_some());
    assert!(OutputNo::new(999).is_some() && OutputNo::new(1000).is_none());
    assert!(PinNo::new(15).is_some() && PinNo::new(16).is_none());
    assert!(OutputName::new("").is_none() && OutputName::new("a").is_some());
    assert!(OutputName::new(&"x".repeat(24)).is_some());
    assert!(OutputName::new(&"x".repeat(25)).is_none());
    assert!(OutputName::new("tab\there").is_none() && OutputName::new("caf\u{e9}").is_none());
}

fn with(outputs: &str) -> String {
    format!(r#"{{"format":2,"outputs":{outputs}}}"#)
}

fn digital_pin(output: u32, number: u32) -> String {
    format!(r#"{{"output":{output},"kind":"digital","target":{{"pin":{{"number":{number}}}}}}}"#)
}

fn digital_hook(output: u32, id: &str) -> String {
    format!(r#"{{"output":{output},"kind":"digital","target":{{"hook":{{"id":"{id}"}}}}}}"#)
}

#[test]
fn s2_c02_every_rule_of_the_list_is_refused_with_its_dotted_path() {
    let cases: Vec<(String, String)> = vec![
        (
            with(&format!("[{},{}]", digital_pin(3, 1), digital_pin(3, 2))),
            "outputs[1].output: 3 is also outputs[0]".to_owned(),
        ),
        (
            with(&format!("[{}]", digital_pin(1, 16))),
            "outputs[0].target.pin.number: 16 is outside 0 to 15".to_owned(),
        ),
        (
            with(&format!("[{}]", digital_pin(0, 1))),
            "outputs[0].output: 0 is outside 1 to 999".to_owned(),
        ),
        (
            with(&format!("[{}]", digital_pin(1000, 1))),
            "outputs[0].output: 1000 is outside 1 to 999".to_owned(),
        ),
        (
            with(&format!("[{}]", digital_hook(1, "Air Pump"))),
            "outputs[0].target.hook.id: Air Pump is not 1 to 32 of a-z, 0-9 and -".to_owned(),
        ),
        (
            with(&format!(
                "[{},{},{}]",
                digital_hook(1, "air"),
                digital_pin(2, 1),
                digital_hook(3, "air")
            )),
            "outputs[2].target.hook: air is already driven by outputs[0]".to_owned(),
        ),
        (
            with(&format!("[{},{}]", digital_pin(1, 3), digital_pin(2, 3))),
            "outputs[1].target.pin: 3 is already driven by outputs[0]".to_owned(),
        ),
        (
            with(
                r#"[{"output":1,"kind":"digital","target":{"pin":{"number":3,"safe":0}}}]"#,
            ),
            "outputs[0].target.pin.safe: a pin has no safe value".to_owned(),
        ),
        (
            with(
                r#"[{"output":1,"kind":"digital","target":{"hook":{"id":"a","safe":101}}}]"#,
            ),
            "outputs[0].target.hook.safe: 101 is outside 0 to 100".to_owned(),
        ),
        (
            with(r#"[{"output":1,"name":"","kind":"digital","target":{"pin":{"number":1}}}]"#),
            "outputs[0].name: is not 1 to 24 printable ASCII characters".to_owned(),
        ),
        (
            with(&format!(
                "[{}]",
                (1..=17)
                    .map(|n| digital_pin(n, 0))
                    .collect::<Vec<_>>()
                    .join(",")
            )),
            "outputs[16]: at most 16 outputs".to_owned(),
        ),
        (
            r#"{"format":2,"laser":{"dialect":"laser-grblhal","air":{"output":{"output":4,"default_flow_pct":50}}}}"#
                .to_owned(),
            "laser.air.output: 4 is no output".to_owned(),
        ),
        (
            format!(
                r#"{{"format":2,"laser":{{"dialect":"laser-grblhal","air":{{"output":{{"output":2,"default_flow_pct":50}}}}}},"outputs":[{}]}}"#,
                digital_pin(2, 1)
            ),
            "laser.air.output: 2 is digital".to_owned(),
        ),
        (
            format!(
                r#"{{"format":2,"laser":{{"dialect":"laser-grbl","air":{{"marker":{{"hook":"air","default_flow_pct":50}}}}}},"outputs":[{}]}}"#,
                digital_hook(1, "air")
            ),
            "outputs[0].target.hook: air is the laser's air pump".to_owned(),
        ),
        (
            r#"{"format":2,"laser":{"dialect":"laser-grblhal","air":{"analog":{"output":3,"default_flow_pct":50}}},"outputs":[{"output":1,"kind":"analog","target":{"pin":{"number":3}}}]}"#
                .to_owned(),
            "outputs[0].target.pin: 3 is the laser's air pump".to_owned(),
        ),
    ];
    for (text, expected) in cases {
        let error = refusal(&text);
        assert!(error.contains(&expected), "{expected}\n  got: {error}");
    }
}

#[test]
fn s2_c02_sixteen_entries_a_digital_and_an_analog_pin_of_one_number_and_an_unannounced_hook_are_read()
 {
    let sixteen: Vec<String> = (1..=16).map(|n| digital_pin(n, n - 1)).collect();
    let config: MachineConfig =
        serde_json::from_str(&with(&format!("[{}]", sixteen.join(",")))).unwrap();
    assert_eq!(config.outputs.len(), 16);
    let both = with(&format!(
        r#"[{},{{"output":2,"kind":"analog","target":{{"pin":{{"number":3}}}}}},{}]"#,
        digital_pin(1, 3),
        digital_hook(3, "never-announced")
    ));
    assert_eq!(
        serde_json::from_str::<MachineConfig>(&both)
            .unwrap()
            .outputs
            .len(),
        3
    );
}

#[test]
fn s2_c02_an_unknown_field_of_an_entry_is_refused_by_name() {
    let error = refusal(&with(
        r#"[{"output":1,"kind":"digital","colour":"red","target":{"pin":{"number":1}}}]"#,
    ));
    assert!(
        error.contains("unknown field") && error.contains("colour"),
        "{error}"
    );
}
