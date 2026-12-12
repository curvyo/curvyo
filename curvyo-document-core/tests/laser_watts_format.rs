//! Format 111 (`specs/qg91-machine-heads` criteria 19, 20, 24, 31; `adrs.md` H9 to H12):
//! `set_for_w` in a laser operation's `op_settings` and `spot_mm` on a head of the profile copy's
//! `heads`. Scale power and Scale all write `op_settings` and `op_options` in one step; the goldens
//! read back and save unchanged. The laser extension's reading of each value is tested in
//! `curvyo-laser-core` (`tests/machine_heads_watts_qg91.rs`). `CURVYO_WRITE_FIXTURES=1` rewrites
//! the goldens.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::io::{Cursor, Read};
use std::path::PathBuf;

use curvyo_document_core::{
    CURRENT_FORMAT_VERSION, Document, DocumentSize, FixtureParams, NewOperation, NewOutputPage,
    NodeId, SettingsStep, SettingsWrite, pack, unpack,
};
use loro::{LoroDoc, LoroValue, TreeParentId};
use serde_json::{Value, json};

const DIODE: &str = "6f1c2b0a-5d4e-4f3a-9b2c-1d0e8f7a6b5c";

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn copy(extra: &Value) -> FixtureParams {
    let mut map: FixtureParams = serde_json::from_value(json!({
        "id": DIODE,
        "name": "Ortur LM3",
        "origin": "bottom_left",
        "max_feed_mm_per_min": 6000,
        "max_power": 1000,
        "laser_mode": true,
        "motorised_z": false,
        "air_assist": false,
        "output_format": "grbl",
    }))
    .unwrap();
    for (key, value) in extra.as_object().unwrap() {
        map.insert(key.clone(), value.clone());
    }
    map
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

fn last_label(d: &Document) -> String {
    d.own_steps().last().unwrap().label.clone()
}

fn members(bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    (0..archive.len())
        .map(|i| {
            let mut file = archive.by_index(i).unwrap();
            let mut content = Vec::new();
            file.read_to_end(&mut content).unwrap();
            (file.name().unwrap().to_string(), content)
        })
        .collect()
}

fn format_of(bytes: &[u8]) -> u64 {
    let json: Value = serde_json::from_slice(&members(bytes)["manifest.json"]).unwrap();
    json["format_version"].as_u64().unwrap()
}

fn read_or_write(name: &str, build: impl Fn() -> Vec<u8>) -> Vec<u8> {
    if std::env::var_os("CURVYO_WRITE_FIXTURES").is_some() {
        std::fs::write(fixture_path(name), build()).unwrap();
    }
    std::fs::read(fixture_path(name)).unwrap()
}

type Registers = BTreeMap<String, LoroValue>;

fn raw_nodes(bytes: &[u8]) -> Vec<Registers> {
    let loro = LoroDoc::new();
    loro.import(&members(bytes)["document.loro"]).unwrap();
    let tree = loro.get_tree("paths");
    tree.children(TreeParentId::Root)
        .unwrap()
        .into_iter()
        .map(|node| {
            let mut registers = Registers::new();
            tree.get_meta(node).unwrap().for_each(|key, value| {
                registers.insert(key.to_owned(), value.into_value().unwrap());
            });
            registers
        })
        .collect()
}

fn open_unchanged(bytes: &[u8]) -> Document {
    let opened = unpack(2, bytes).unwrap();
    assert_eq!(opened.own_step_count(), 0, "opening writes no step");
    let saved = pack(&opened, "0.1.0").unwrap();
    assert_eq!(raw_nodes(&saved), raw_nodes(bytes), "saved back unchanged");
    opened
}

fn settings(power: f64, set_for_w: Option<f64>) -> serde_json::Map<String, Value> {
    let mut value = json!({ "main": { "power_pct": power, "speed_mm_min": 3000, "passes": 1 } });
    if let Some(watts) = set_for_w {
        value["set_for_w"] = json!(watts);
    }
    value.as_object().unwrap().clone()
}

fn add_cut(
    d: &Document,
    m: NodeId,
    name: &str,
    settings: &serde_json::Map<String, Value>,
) -> NodeId {
    d.add_operation(
        m,
        &NewOperation {
            kind: "cut",
            name,
            settings: Some(settings),
        },
        usize::MAX,
        &[],
    )
    .unwrap()
}

fn head(id: &str, name: &str, watts: f64, spot: Option<f64>) -> Value {
    let mut head = json!({ "id": id, "name": name, "optical_power_w": watts });
    if let Some(spot) = spot {
        head["spot_mm"] = json!(spot);
    }
    head
}

fn heads() -> Value {
    json!([
        head(
            "c1a00000-0000-4000-8000-000000000001",
            "LU3-40A 40 W",
            40.0,
            Some(0.15)
        ),
        head(
            "c1a00000-0000-4000-8000-000000000003",
            "Laser 10 W",
            10.0,
            Some(0.08)
        ),
    ])
}

fn settings_of(d: &Document, m: NodeId) -> Vec<Option<Value>> {
    d.operations(m)
        .unwrap()
        .into_iter()
        .map(|op| op.settings)
        .collect()
}

/// Criteria 19, 20: Scale power writes `op_settings` and `op_options` of several operations in
/// one step `scale_power` (`scale_all`), undone in one.
#[test]
fn c19_c20_scaling_writes_settings_and_options_in_one_step() {
    let d = Document::new(1);
    let m = laser(&d, &copy(&json!({ "heads": heads() })));
    let a = add_cut(&d, m, "Cut 1", &settings(10.0, Some(10.0)));
    let b = add_cut(&d, m, "Cut 2", &settings(20.0, Some(10.0)));
    let before = settings_of(&d, m);
    let writes = [
        SettingsWrite {
            operation: a,
            value: Some(settings(2.5, Some(40.0))),
        },
        SettingsWrite {
            operation: b,
            value: Some(settings(5.0, Some(40.0))),
        },
    ];
    let options = [(
        a,
        json!({ "z_offset_mm": 0.0 }).as_object().unwrap().clone(),
    )];
    for (step, label) in [
        (SettingsStep::ScalePower, "scale_power"),
        (SettingsStep::ScaleAll, "scale_all"),
    ] {
        let steps = d.own_step_count();
        assert!(
            d.write_operation_settings_and_options(step, &writes, &options)
                .unwrap()
        );
        assert_eq!(d.own_step_count(), steps + 1);
        assert_eq!(last_label(&d), label);
        assert_eq!(
            settings_of(&d, m)[1].as_ref().unwrap()["set_for_w"],
            json!(40.0)
        );
        assert!(
            !d.write_operation_settings_and_options(step, &writes, &options)
                .unwrap(),
            "nothing differs, no step"
        );
        let last = d.own_steps().last().unwrap().step;
        d.undo_step(last).unwrap();
        assert_eq!(settings_of(&d, m), before, "undone in one");
    }
}

fn watts_bytes() -> Vec<u8> {
    let d = Document::new(1);
    let m = laser(
        &d,
        &copy(&json!({ "heads": heads(), "active_head": "c1a00000-0000-4000-8000-000000000001" })),
    );
    // A step between the adds, so no two History rows carry the same label side by side.
    add_cut(&d, m, "Cut 1", &settings(10.0, Some(10.0)));
    d.set_start(m, "machine_origin").unwrap();
    add_cut(&d, m, "Cut 2", &settings(40.0, Some(40.0)));
    d.set_start(m, "home_then_origin").unwrap();
    add_cut(&d, m, "Cut 3", &settings(60.0, None));
    d.set_start(m, "head_position").unwrap();
    pack(&d, "0.1.0").unwrap()
}

/// Criterion 24: the golden keeps each operation's remembered watts, one remembering none.
#[test]
fn c24_the_watts_golden_keeps_what_each_operation_remembers() {
    let bytes = read_or_write("laser_watts_v111.curvyo", watts_bytes);
    assert_eq!(format_of(&bytes), 111);
    const { assert!(CURRENT_FORMAT_VERSION >= 111) };
    let d = open_unchanged(&bytes);
    let m = d.manufacturings()[0].id;
    let stored = settings_of(&d, m);
    assert_eq!(stored[0].as_ref().unwrap()["set_for_w"], json!(10.0));
    assert_eq!(stored[1].as_ref().unwrap()["set_for_w"], json!(40.0));
    assert!(stored[2].as_ref().unwrap().get("set_for_w").is_none());
}

fn spot_bytes() -> Vec<u8> {
    let d = Document::new(1);
    let m = laser(
        &d,
        &copy(&json!({ "heads": heads(), "active_head": "c1a00000-0000-4000-8000-000000000003" })),
    );
    d.set_start(m, "head_position").unwrap();
    pack(&d, "0.1.0").unwrap()
}

/// Criterion 31: the golden keeps each head's spot in the copy.
#[test]
fn c31_the_spot_golden_keeps_the_heads_spots() {
    let bytes = read_or_write("laser_spot_v111.curvyo", spot_bytes);
    assert_eq!(format_of(&bytes), 111);
    let d = open_unchanged(&bytes);
    let profile = d.manufacturings()[0].profile.clone().unwrap();
    assert_eq!(profile["heads"], heads());
    assert_eq!(profile["heads"][1]["spot_mm"], json!(0.08));
}
