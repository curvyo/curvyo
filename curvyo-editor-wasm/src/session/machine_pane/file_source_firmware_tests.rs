//! `specs/3q0n` slices 10b and 10c at the session (UX 19): the Settings tab on a Smoothieware
//! `config` (the review is key, old, new, the state line says "after a reset") and on a Duet's
//! `config.g` (an override named under its row, a held row says why, "after a restart").
#![allow(clippy::unwrap_used)]

use serde_json::Value;

use super::super::Session;

const OWNER: &str = r#"{"owner":true,"state":"Idle","connector":"laser"}"#;
const CONFIG: &str = "# board\nalpha_steps_per_mm 80 # x\nacceleration 3000\nalpha_step_pin 2.0\nbeta_steps_per_mm 80\n";
const CONFIG_G: &str = "M92 X80.00 Y80.00 Z400.00 ; steps\nM203 X6000 Y6000 Z600*12\nM208 X0 Y0 Z0 S1\nM208 X300 Y200 Z100 S0\n";

fn answer(source: &str, text: &str, notes: &Value) -> String {
    let kind = if source == "smoothie_config" {
        curvyo_connector_core::SettingsSource::SmoothieConfig
    } else {
        curvyo_connector_core::SettingsSource::DuetConfigG
    };
    let table = curvyo_connector_core::rows_for(kind, text);
    serde_json::json!({
        "settings": curvyo_connector_core::ControllerSettings::from_table(&table),
        "table": table,
        "locks": [],
        "source": source,
        "file": { "path": "/sd/config", "text": text, "hash": "a".repeat(64) },
        "cause": null,
        "notes": notes
    })
    .to_string()
}

fn rig(source: &str, text: &str, notes: &Value) -> (Session, String) {
    let mut s = Session::new(98_305);
    let id = s
        .duplicate_machine("generic-grbl-router", [4; 16], 1)
        .unwrap();
    assert!(s.machine_settings_take_read(&id, &answer(source, text, notes), 1));
    (s, id)
}

fn view(s: &Session, id: &str) -> Value {
    serde_json::from_str(&s.machine_settings_view_json(id, OWNER)).unwrap()
}

fn row(view: &Value, key: &str) -> Value {
    view["groups"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|g| g["rows"].as_array().unwrap())
        .find(|r| r["key"] == key)
        .unwrap_or_else(|| panic!("no row {key}"))
        .clone()
}

#[test]
fn s10b_c01_rows_are_named_in_words_with_the_key_as_secondary_text_and_pins_are_read_only() {
    let (s, id) = rig("smoothie_config", CONFIG, &serde_json::json!([]));
    let v = view(&s, &id);
    let steps = row(&v, "smoothie:alpha_steps_per_mm");
    assert_eq!(steps["name"], "X steps per mm");
    assert_eq!(steps["code"], "alpha_steps_per_mm");
    assert_eq!(steps["unit"], "steps/mm");
    assert_eq!(steps["editable"], true);
    let pin = row(&v, "smoothie:alpha_step_pin");
    assert_eq!(
        (pin["editable"].as_bool(), pin["kind"].as_str()),
        (Some(false), Some("text"))
    );
    let names: Vec<&str> = v["groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["name"].as_str().unwrap())
        .collect();
    assert_eq!(names.last(), Some(&"Other keys"));
    assert_eq!(v["source"], "smoothie_config");
}

#[test]
fn s10b_c02_the_review_is_a_key_table_and_the_state_line_after_a_write_says_reset() {
    let (mut s, id) = rig("smoothie_config", CONFIG, &serde_json::json!([]));
    assert_eq!(
        s.machine_settings_edit(&id, "smoothie:acceleration", "2500"),
        "{}"
    );
    assert!(s.machine_settings_review_open(&id));
    let v = view(&s, &id);
    let keys = v["review"]["keys"].as_array().unwrap();
    assert_eq!(keys.len(), 1);
    assert_eq!(
        (
            keys[0]["key"].as_str(),
            keys[0]["from"].as_str(),
            keys[0]["to"].as_str()
        ),
        (Some("smoothie:acceleration"), Some("3000"), Some("2500"))
    );
    assert!(
        v["review"]["backup"]
            .as_str()
            .unwrap()
            .starts_with("Backup first: the whole config")
    );
    let request: Value = serde_json::from_str(&s.machine_settings_write_request(&id)).unwrap();
    assert_eq!(request["file_base"], "a".repeat(64));
    let new_text = CONFIG.replace("3000", "2500");
    let written = serde_json::json!({
        "results": [{ "key": "smoothie:acceleration", "result": "written" }],
        "table": curvyo_connector_core::rows_for(curvyo_connector_core::SettingsSource::SmoothieConfig, &new_text),
        "file": { "path": "/sd/config", "text": new_text, "hash": "b".repeat(64) }
    })
    .to_string();
    assert!(s.machine_settings_take_written(&id, &written, 2));
    let v = view(&s, &id);
    assert_eq!(row(&v, "smoothie:acceleration")["note"], "after reset");
    assert_eq!(v["restart_line"], "Takes effect after a reset");
}

#[test]
fn s10c_c01_rows_are_the_parameters_of_the_lines_and_a_held_row_says_why() {
    let (s, id) = rig("duet_config_g", CONFIG_G, &serde_json::json!([]));
    let v = view(&s, &id);
    let x = row(&v, "duet:M92.X");
    assert_eq!(x["name"], "X steps per mm");
    assert_eq!(x["code"], "M92 X");
    assert_eq!(x["editable"], true);
    // The `M203` line has a checksum: shown, never written.
    let held = row(&v, "duet:M203.X");
    assert_eq!(held["editable"], false);
    assert_eq!(held["note"], "has a checksum");
    // The two `M208` lines are two sets of rows.
    assert_eq!(row(&v, "duet:M208S1.X")["code"], "M208 S1 X");
    assert_eq!(row(&v, "duet:M208.X")["value"], "300");
}

#[test]
fn s10c_c02_an_override_is_named_under_its_row_and_the_write_stays_in_config_g() {
    let notes = serde_json::json!([{
        "key": "duet:M92.X",
        "text": "config-override.g sets this again (100.000). A change in config.g may not be the one that runs."
    }]);
    let (mut s, id) = rig("duet_config_g", CONFIG_G, &notes);
    let v = view(&s, &id);
    assert_eq!(
        row(&v, "duet:M92.X")["detail"],
        "config-override.g sets this again (100.000). A change in config.g may not be the one that runs."
    );
    assert!(row(&v, "duet:M92.Y")["detail"].is_null());
    // The row stays editable and the review names config.g only.
    assert_eq!(s.machine_settings_edit(&id, "duet:M92.X", "90"), "{}");
    assert!(s.machine_settings_review_open(&id));
    let v = view(&s, &id);
    let diff = v["review"]["diff"].as_str().unwrap();
    assert!(
        diff.contains("-M92 X80.00") && diff.contains("+M92 X90"),
        "{diff}"
    );
    assert_eq!(v["review"]["keys"].as_array().unwrap().len(), 0);
    assert!(!diff.contains("override"));
    // After a write the state line says restart.
    let new_text = CONFIG_G.replace("X80.00", "X90");
    let written = serde_json::json!({
        "results": [{ "key": "duet:M92.X", "result": "written" }],
        "table": curvyo_connector_core::rows_for(curvyo_connector_core::SettingsSource::DuetConfigG, &new_text),
        "file": { "path": "/sys/config.g", "text": new_text, "hash": "b".repeat(64) }
    })
    .to_string();
    assert!(s.machine_settings_take_written(&id, &written, 2));
    let v = view(&s, &id);
    assert_eq!(v["restart_line"], "Takes effect after a restart");
    assert_eq!(row(&v, "duet:M92.X")["note"], "after restart");
}
