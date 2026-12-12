//! Features `laser.air_pump` and `laser.grblhal` (ADR dqvc; `specs/qg91-machine-heads` criterion
//! 37; `adrs.md` H9, H13, H14, H23): the profile copy's `addons` and `output_format` `grblhal`,
//! and an operation's `air_flow_pct`. The goldens read back and save unchanged, and a build that
//! does not know a feature opens them read-only; the laser extension's reading of each value is
//! tested in `curvyo-laser-core` (`tests/machine_addons_qg91.rs`). `CURVYO_WRITE_FIXTURES=1`
//! rewrites them.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;

use curvyo_document_core::{
    Document, DocumentSize, FixtureParams, NewOperation, NewOutputPage, NodeId, SaveError, pack,
    unpack,
};
use serde_json::{Value, json};

#[path = "support/feature_files.rs"]
mod feature_files;
use feature_files::{as_older_build_sees_it, features_of};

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

/// The copy as the laser extension writes it: `addons` only when not empty.
fn copy(format: &str, addons: &Value) -> FixtureParams {
    let mut copy: FixtureParams = serde_json::from_value(json!({
        "id": "6f1c2b0a-5d4e-4f3a-9b2c-1d0e8f7a6b5c",
        "name": "Ortur LM3",
        "origin": "bottom_left",
        "max_feed_mm_per_min": 6000,
        "max_power": 1000,
        "laser_mode": true,
        "motorised_z": false,
        "air_assist": true,
        "output_format": format,
    }))
    .unwrap();
    if addons.as_array().is_none_or(|list| !list.is_empty()) {
        copy.insert("addons".into(), addons.clone());
    }
    copy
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
    let bytes = read_or_write("laser_air_pump_v1.curvyo", air_pump_bytes);
    let features = features_of(&bytes);
    assert_eq!(features["laser.air_pump"]["level"], "readonly");
    assert_eq!(features["laser.grblhal"]["level"], "readonly");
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
    let bytes = read_or_write("laser_air_pump_damaged_v1.curvyo", damaged_bytes);
    assert_eq!(features_of(&bytes)["laser.air_pump"]["level"], "readonly");
    let d = open_unchanged(&bytes);
    let profile = d.manufacturings()[0].profile.clone().unwrap();
    assert_eq!(profile["addons"][0]["default_flow_pct"], json!(101));
    assert_eq!(profile["addons"][0]["drive"], json!("usb"));
}

fn grblhal_bytes() -> Vec<u8> {
    let d = Document::new(1);
    let m = laser(&d, &copy("grblhal", &json!([])));
    add_cut(&d, m, "Cut 1", None);
    d.set_start(m, "head_position").unwrap();
    pack(&d, "0.1.0").unwrap()
}

/// A build that does not know `feature` opens the golden `name`, shows its pages and operations,
/// and does not save it.
fn an_older_build_opens_it_read_only(name: &str, feature: &str) {
    let bytes = std::fs::read(fixture_path(name)).unwrap();
    let d = unpack(3, &as_older_build_sees_it(&bytes, feature)).unwrap();
    assert_eq!(d.read_only_notice().unwrap().feature, feature);
    let known = unpack(4, &bytes).unwrap();
    for (a, b) in d.manufacturings().iter().zip(known.manufacturings()) {
        assert_eq!(a.profile, b.profile, "shown as stored");
        assert_eq!(
            d.operations(a.id).unwrap().len(),
            known.operations(b.id).unwrap().len()
        );
    }
    assert_eq!(
        pack(&d, "0.1.0"),
        Err(SaveError::ReadOnlyNewer {
            feature: feature.into()
        })
    );
}

/// The older reading of `laser.air_pump`: a build that does not know it opens the golden
/// read-only; a copy without `addons` and operations without a flow list no feature.
#[test]
fn h23_air_pump_older_reading() {
    an_older_build_opens_it_read_only("laser_air_pump_v1.curvyo", "laser.air_pump");
    let d = Document::new(1);
    let m = laser(&d, &copy("grbl", &json!([])));
    add_cut(&d, m, "Cut 1", None);
    assert!(features_of(&pack(&d, "0.1.0").unwrap()).is_null());
    add_cut(&d, m, "Cut 2", Some(40));
    assert_eq!(
        features_of(&pack(&d, "0.1.0").unwrap())["laser.air_pump"]["v"],
        1,
        "a flow alone uses it"
    );
}

/// The older reading of `laser.grblhal`: the golden (grblHAL, no add-on) lists only it and a
/// build that does not know it opens it read-only.
#[test]
fn h23_grblhal_older_reading() {
    let bytes = read_or_write("laser_grblhal_v1.curvyo", grblhal_bytes);
    let features = features_of(&bytes);
    assert_eq!(
        features.as_object().unwrap().keys().collect::<Vec<_>>(),
        ["laser.grblhal"]
    );
    open_unchanged(&bytes);
    an_older_build_opens_it_read_only("laser_grblhal_v1.curvyo", "laser.grblhal");
}
