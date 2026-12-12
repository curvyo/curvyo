//! Format 111, slice 4 (`specs/qg91-machine-heads` criterion 37; `adrs.md` H9, H13, H14): the
//! profile copy's `addons` and `output_format` `grblhal`, and an operation's `air_flow_pct`. The
//! goldens read back and save unchanged; the laser extension's reading of each value is tested in
//! `curvyo-laser-core` (`tests/machine_addons_qg91.rs`). `CURVYO_WRITE_FIXTURES=1` rewrites them.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::{Cursor, Read};
use std::path::PathBuf;

use curvyo_document_core::{
    Document, DocumentSize, FixtureParams, NewOperation, NewOutputPage, NodeId, pack, unpack,
};
use serde_json::{Value, json};

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn read_or_write(name: &str, build: impl Fn() -> Vec<u8>) -> Vec<u8> {
    if std::env::var_os("CURVYO_WRITE_FIXTURES").is_some() {
        std::fs::write(fixture_path(name), build()).unwrap();
    }
    std::fs::read(fixture_path(name)).unwrap()
}

fn format_of(bytes: &[u8]) -> u64 {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut text = String::new();
    archive
        .by_name("manifest.json")
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    serde_json::from_str::<Value>(&text).unwrap()["format_version"]
        .as_u64()
        .unwrap()
}

fn copy(format: &str, addons: &Value) -> FixtureParams {
    serde_json::from_value(json!({
        "id": "6f1c2b0a-5d4e-4f3a-9b2c-1d0e8f7a6b5c",
        "name": "Ortur LM3",
        "origin": "bottom_left",
        "max_feed_mm_per_min": 6000,
        "max_power": 1000,
        "laser_mode": true,
        "motorised_z": false,
        "air_assist": true,
        "output_format": format,
        "addons": addons,
    }))
    .unwrap()
}

fn laser(d: &Document, profile: &FixtureParams) -> NodeId {
    d.add_output_page(NewOutputPage {
        process: "curvyo.laser",
        label: "Laser",
        profile: Some(profile),
        work_area: DocumentSize::from_mm(400.0, 300.0),
    })
    .unwrap()
    .kind
    .manufacturing()
    .unwrap()
}

fn add_cut(d: &Document, m: NodeId, name: &str, flow: Option<u8>) {
    let mut settings = json!({ "main": { "power_pct": 50.0, "speed_mm_min": 3000, "passes": 1 } });
    if let Some(flow) = flow {
        settings["air_flow_pct"] = json!(flow);
    }
    d.add_operation(
        m,
        &NewOperation {
            kind: "cut",
            name,
            settings: Some(settings.as_object().unwrap()),
        },
        usize::MAX,
        &[],
    )
    .unwrap();
}

fn pump(drive: &str, flow: u64) -> Value {
    json!([{ "kind": "air-pump", "default_flow_pct": flow, "drive": drive, "output": 2, "hook_id": "air" }])
}

fn open_unchanged(bytes: &[u8]) -> Document {
    let opened = unpack(2, bytes).unwrap();
    assert_eq!(opened.own_step_count(), 0, "opening writes no step");
    let saved = pack(&opened, "0.1.0").unwrap();
    let again = unpack(2, &saved).unwrap();
    for (a, b) in opened.manufacturings().iter().zip(again.manufacturings()) {
        assert_eq!(a.profile, b.profile, "saved back unchanged");
    }
    opened
}

fn air_pump_bytes() -> Vec<u8> {
    let d = Document::new(1);
    let hal = laser(&d, &copy("grblhal", &pump("controller", 80)));
    add_cut(&d, hal, "Cut 1", Some(40));
    d.set_start(hal, "machine_origin").unwrap();
    add_cut(&d, hal, "Cut 2", None);
    let hook = laser(&d, &copy("grbl", &pump("hook", 100)));
    add_cut(&d, hook, "Cut 1", Some(0));
    d.set_start(hook, "head_position").unwrap();
    pack(&d, "0.1.0").unwrap()
}

fn damaged_bytes() -> Vec<u8> {
    let d = Document::new(1);
    let damaged =
        json!([{ "kind": "air-pump", "default_flow_pct": 101, "drive": "usb", "output": 2 }]);
    let m = laser(&d, &copy("grbl", &damaged));
    add_cut(&d, m, "Cut 1", Some(40));
    d.set_start(m, "head_position").unwrap();
    pack(&d, "0.1.0").unwrap()
}

/// Criterion 37: the golden keeps both drives on two pages and each operation's flow.
#[test]
fn c37_the_air_pump_golden_keeps_both_drives_and_the_flows() {
    let bytes = read_or_write("laser_air_pump_v111.curvyo", air_pump_bytes);
    assert_eq!(format_of(&bytes), 111);
    let d = open_unchanged(&bytes);
    let pages = d.manufacturings();
    let hal = pages[0].profile.clone().unwrap();
    assert_eq!(hal["output_format"], json!("grblhal"));
    assert_eq!(hal["addons"], pump("controller", 80));
    assert_eq!(
        pages[1].profile.clone().unwrap()["addons"][0]["drive"],
        json!("hook")
    );
    let flows: Vec<Option<Value>> = d
        .operations(pages[0].id)
        .unwrap()
        .into_iter()
        .map(|op| op.settings.unwrap().get("air_flow_pct").cloned())
        .collect();
    assert_eq!(flows, [Some(json!(40)), None]);
}

/// Criterion 37: a damaged add-on (flow 101, an unknown drive) is kept as stored, never repaired.
#[test]
fn c37_the_damaged_golden_keeps_the_stored_add_on() {
    let bytes = read_or_write("laser_addon_damaged_v111.curvyo", damaged_bytes);
    assert_eq!(format_of(&bytes), 111);
    let d = open_unchanged(&bytes);
    let profile = d.manufacturings()[0].profile.clone().unwrap();
    assert_eq!(profile["addons"][0]["default_flow_pct"], json!(101));
    assert_eq!(profile["addons"][0]["drive"], json!("usb"));
}
