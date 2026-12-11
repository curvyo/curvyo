//! Format 110 (`specs/qg91-machine-heads` criteria 6, 10; `adrs.md` H2): `heads` and
//! `active_head` in the profile copy `mfg_profile`. Picking a head is one step `pick_head` and undo
//! takes it back; the goldens read back and save unchanged, damaged values included. The laser
//! extension's reading of each value is tested in `curvyo-laser-core` (`tests/machine_heads_qg91.rs`).
//! `CURVYO_WRITE_FIXTURES=1` rewrites the goldens.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::io::{Cursor, Read};
use std::path::PathBuf;

use curvyo_document_core::{
    CURRENT_FORMAT_VERSION, Document, DocumentSize, FixtureParams, NewOutputPage, NodeId,
    PageContents, PageCorner, ProfileChange, pack, unpack,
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

fn edit(d: &Document, m: NodeId, profile: &FixtureParams, change: ProfileChange) -> bool {
    d.set_manufacturing_profile(
        m,
        profile,
        DocumentSize::from_mm(400.0, 300.0),
        PageCorner {
            right: false,
            bottom: true,
        },
        change,
        &PageContents::new(),
    )
    .unwrap()
}

fn stored(d: &Document, m: NodeId) -> FixtureParams {
    d.manufacturing(m).unwrap().profile.unwrap()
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

const HEADS: [(&str, &str, f64, Option<u64>); 3] = [
    (
        "c1a00000-0000-4000-8000-000000000001",
        "LU3-40A 40 W",
        40.0,
        Some(18_000),
    ),
    (
        "c1a00000-0000-4000-8000-000000000002",
        "LU3-40A 20 W",
        20.0,
        Some(18_000),
    ),
    (
        "c1a00000-0000-4000-8000-000000000003",
        "Laser 10 W",
        10.0,
        None,
    ),
];

fn heads_value() -> Value {
    Value::Array(
        HEADS
            .iter()
            .map(|(id, name, watts, feed)| {
                let mut head = json!({ "id": id, "name": name, "optical_power_w": watts });
                if let Some(feed) = feed {
                    head["max_feed_mm_per_min"] = json!(feed);
                }
                head
            })
            .collect(),
    )
}

/// Criterion 6: the pick is one step `pick_head`, one undo takes it back.
#[test]
fn c6_picking_a_head_is_one_step_and_undo_takes_it_back() {
    let d = Document::new(1);
    let m = laser(&d, &copy(&json!({ "heads": heads_value() })));
    let before = stored(&d, m);
    let steps = d.own_step_count();
    let mut next = before.clone();
    next.insert("active_head".to_owned(), json!(HEADS[1].0));
    assert!(edit(&d, m, &next, ProfileChange::PickHead));
    assert_eq!(d.own_step_count(), steps + 1);
    assert_eq!(last_label(&d), "pick_head");
    assert_eq!(stored(&d, m)["active_head"], json!(HEADS[1].0));
    let last = d.own_steps().last().unwrap().step;
    d.undo_step(last).unwrap();
    assert_eq!(stored(&d, m), before, "undone");
}

fn golden_bytes() -> Vec<u8> {
    let d = Document::new(1);
    // The second head active, a page of a machine without heads beside it.
    let with = laser(
        &d,
        &copy(&json!({ "heads": heads_value(), "active_head": HEADS[1].0 })),
    );
    d.set_start(with, "head_position").unwrap();
    let without = laser(&d, &copy(&json!({})));
    d.set_start(without, "head_position").unwrap();
    pack(&d, "0.1.0").unwrap()
}

/// Criterion 10: the golden keeps the heads and the pick, and a page without heads stores neither.
#[test]
fn c10_the_golden_keeps_the_heads_the_pick_and_a_page_without_them() {
    let bytes = read_or_write("laser_heads_v110.curvyo", golden_bytes);
    assert_eq!(format_of(&bytes), 110);
    const { assert!(CURRENT_FORMAT_VERSION >= 110) };
    let d = open_unchanged(&bytes);
    let pages = d.manufacturings();
    assert_eq!(pages.len(), 2);
    let first = pages[0].profile.as_ref().unwrap();
    assert_eq!(first["heads"], heads_value());
    assert_eq!(first["active_head"], json!(HEADS[1].0));
    let second = pages[1].profile.as_ref().unwrap();
    assert!(!second.contains_key("heads") && !second.contains_key("active_head"));
}

fn damaged_bytes() -> Vec<u8> {
    let d = Document::new(1);
    let mut heads = heads_value();
    heads[0]["optical_power_w"] = json!("40 W");
    for extra in [
        json!({ "heads": heads, "active_head": HEADS[1].0 }),
        json!({ "heads": heads_value(), "active_head": "gone" }),
        json!({ "heads": "none" }),
    ] {
        let m = laser(&d, &copy(&extra));
        d.set_start(m, "head_position").unwrap();
    }
    pack(&d, "0.1.0").unwrap()
}

/// Criterion 10, damage: unreadable values are kept as stored and saved back unchanged.
#[test]
fn c10_damaged_values_are_kept_as_stored_and_saved_back_unchanged() {
    let bytes = read_or_write("laser_heads_damaged_v110.curvyo", damaged_bytes);
    assert_eq!(format_of(&bytes), 110);
    let d = open_unchanged(&bytes);
    let pages = d.manufacturings();
    let profile = |i: usize| pages[i].profile.clone().unwrap();
    assert_eq!(profile(0)["heads"][0]["optical_power_w"], json!("40 W"));
    assert_eq!(profile(1)["active_head"], json!("gone"));
    assert_eq!(profile(2)["heads"], json!("none"));
}
