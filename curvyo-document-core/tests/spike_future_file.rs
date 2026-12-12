//! SPIKE (ADR dqvc, not for merge as is): what of a newer file survives open, edit and save in the
//! current build? Each test injects "future" content into a packed file, opens it, edits the
//! known content, saves, and looks for the future content in the result. A test that fails
//! here names a gap the ADR's preserve-on-save rule has to close.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::{Cursor, Read, Write};

use curvyo_document_core::{Document, Length, Point, RectBounds, Vec2, pack, unpack};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

fn members(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut a = ZipArchive::new(Cursor::new(bytes)).unwrap();
    (0..a.len())
        .map(|i| {
            let mut f = a.by_index(i).unwrap();
            let name = f.name().unwrap().to_string();
            let mut b = Vec::new();
            f.read_to_end(&mut b).unwrap();
            (name, b)
        })
        .collect()
}

fn zip_of(ms: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut w = ZipWriter::new(Cursor::new(Vec::new()));
    for (n, b) in ms {
        w.start_file(n.as_str(), SimpleFileOptions::default())
            .unwrap();
        w.write_all(b).unwrap();
    }
    w.finish().unwrap().into_inner()
}

fn member<'a>(ms: &'a [(String, Vec<u8>)], name: &str) -> Option<&'a Vec<u8>> {
    ms.iter().find(|(n, _)| n == name).map(|(_, b)| b)
}

/// A file with two rectangles, as a build of today writes it, plus the future content.
fn future_file() -> Vec<u8> {
    let d = Document::new(1);
    for x in [0.0, 30.0] {
        let _ = d.create_rect(RectBounds {
            origin: Point::new(x, 0.0),
            width: Length::from_mm(10.0),
            height: Length::from_mm(10.0),
        });
    }
    let mut ms = members(&pack(&d, "9.9.9").unwrap());
    // 1. Unknown keys in the Loro document: on the root map, on an object's meta, a whole new map.
    let loro = loro::LoroDoc::new();
    loro.import(member(&ms, "document.loro").unwrap()).unwrap();
    loro.get_map("root")
        .insert("future_root_key", "kept?")
        .unwrap();
    loro.get_map("future_top_map").insert("k", 7).unwrap();
    let tree = loro.get_tree("paths");
    for id in tree.nodes() {
        tree.get_meta(id)
            .unwrap()
            .insert("future_node_key", "kept?")
            .unwrap();
    }
    loro.commit();
    let snap = loro.export(loro::ExportMode::Snapshot).unwrap();
    for m in &mut ms {
        if m.0 == "document.loro" {
            m.1.clone_from(&snap);
        }
        // 2. An unknown field and a feature list in the manifest.
        if m.0 == "manifest.json" {
            let mut v: serde_json::Value = serde_json::from_slice(&m.1).unwrap();
            v["features"] = serde_json::json!({"future.thing": {"v": 2, "level": "optional"}});
            m.1 = serde_json::to_vec(&v).unwrap();
        }
    }
    // 3. An unknown member of the zip.
    ms.push(("future/extra.bin".into(), b"future bytes".to_vec()));
    zip_of(&ms)
}

/// Open, edit what this build knows (move one rectangle, delete the other), save.
fn resaved() -> Vec<(String, Vec<u8>)> {
    let d = unpack(2, &future_file()).unwrap();
    let ids = d.object_ids();
    d.translate_objects(&ids[..1], Vec2::new(5.0, 5.0)).unwrap();
    d.delete_objects(&ids[1..]).unwrap();
    members(&pack(&d, "1.0.0").unwrap())
}

fn loro_of(ms: &[(String, Vec<u8>)]) -> loro::LoroDoc {
    let l = loro::LoroDoc::new();
    l.import(member(ms, "document.loro").unwrap()).unwrap();
    l
}

#[test]
fn spike_1_unknown_root_key_and_map_survive() {
    let l = loro_of(&resaved());
    let v = format!("{:?}", l.get_deep_value());
    assert!(v.contains("future_root_key"), "root key lost: {v}");
    assert!(v.contains("future_top_map"), "top-level map lost: {v}");
}

#[test]
fn spike_2_unknown_object_key_survives_an_edit_of_that_object() {
    let l = loro_of(&resaved());
    let v = format!("{:?}", l.get_deep_value());
    assert!(v.contains("future_node_key"), "node key lost: {v}");
}

#[test]
#[ignore = "known gap, ADR dqvc decision 9"]
fn spike_3_manifest_keeps_unknown_fields() {
    let ms = resaved();
    let m: serde_json::Value =
        serde_json::from_slice(member(&ms, "manifest.json").unwrap()).unwrap();
    assert!(m.get("features").is_some(), "manifest features lost: {m}");
}

#[test]
#[ignore = "known gap, ADR dqvc decision 9"]
fn spike_4_unknown_zip_member_survives() {
    let ms = resaved();
    assert!(
        member(&ms, "future/extra.bin").is_some(),
        "unknown member lost"
    );
}

#[test]
#[ignore = "known gap, ADR dqvc decision 9"]
fn spike_5_the_manifest_version_is_not_lowered_by_an_old_build() {
    // The saving build stamps its own app_version and format_version over the file's, so a newer
    // file would claim to be older than it is (and a build that trusts the stamp would migrate it).
    let ms = resaved();
    let m: serde_json::Value =
        serde_json::from_slice(member(&ms, "manifest.json").unwrap()).unwrap();
    assert!(
        m["app_version"] != "1.0.0",
        "the app_version is overwritten by the saving build: {m}"
    );
}
