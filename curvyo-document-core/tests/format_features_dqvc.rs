//! Acceptance tests of ADR dqvc: an older build opens a newer file by the level of each feature
//! the file lists, and a save writes back what the build does not know. The "newer file" is a
//! packed file with content of a build that does not exist yet injected: unknown Loro keys,
//! manifest fields, features and zip members.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::{Cursor, Read, Write};

use curvyo_document_core::{
    Document, Length, OpenError, Point, REGISTRY, RectBounds, SaveError, Vec2, pack, pack_recovery,
    pack_snapshot, unpack,
};
use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

type Members = Vec<(String, Vec<u8>)>;

fn members(bytes: &[u8]) -> Members {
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

fn member<'a>(ms: &'a Members, name: &str) -> Option<&'a Vec<u8>> {
    ms.iter().find(|(n, _)| n == name).map(|(_, b)| b)
}

fn manifest_of(ms: &Members) -> Value {
    serde_json::from_slice(member(ms, "manifest.json").unwrap()).unwrap()
}

/// A file with two rectangles as this build writes it, then the content of a newer build with
/// the given `features` in its manifest.
fn newer_file(features: &Value) -> Vec<u8> {
    let d = Document::new(1);
    for x in [0.0, 30.0] {
        let _ = d.create_rect(RectBounds {
            origin: Point::new(x, 0.0),
            width: Length::from_mm(10.0),
            height: Length::from_mm(10.0),
        });
    }
    let mut ms = members(&pack(&d, "9.9.9").unwrap());
    let loro = loro::LoroDoc::new();
    loro.import(member(&ms, "document.loro").unwrap()).unwrap();
    loro.get_map("root")
        .insert("future_root_key", "kept")
        .unwrap();
    loro.get_map("future_top_map").insert("k", 7).unwrap();
    let tree = loro.get_tree("paths");
    for id in tree.nodes() {
        tree.get_meta(id)
            .unwrap()
            .insert("future_node_key", "kept")
            .unwrap();
    }
    loro.commit();
    let snap = loro.export(loro::ExportMode::Snapshot).unwrap();
    for m in &mut ms {
        if m.0 == "document.loro" {
            m.1.clone_from(&snap);
        }
        if m.0 == "manifest.json" {
            let mut v: Value = serde_json::from_slice(&m.1).unwrap();
            v["features"] = features.clone();
            v["future_field"] = json!({"a": [1, 2]});
            m.1 = serde_json::to_vec(&v).unwrap();
        }
    }
    ms.push(("future/extra.bin".into(), b"future bytes".to_vec()));
    zip_of(&ms)
}

fn optional() -> Value {
    json!({"future.thing": {"v": 2, "level": "optional", "since": "1.4"}})
}

/// Opens, edits what this build knows (moves one rectangle, deletes the other) and saves.
fn resaved(file: &[u8]) -> Members {
    let d = unpack(2, file).unwrap();
    let ids = d.object_ids();
    d.translate_objects(&ids[..1], Vec2::new(5.0, 5.0)).unwrap();
    d.delete_objects(&ids[1..]).unwrap();
    members(&pack(&d, "1.0.0").unwrap())
}

fn loro_text(ms: &Members) -> String {
    let l = loro::LoroDoc::new();
    l.import(member(ms, "document.loro").unwrap()).unwrap();
    format!("{:?}", l.get_deep_value())
}

#[test]
fn unknown_loro_keys_survive_an_edit_and_a_save() {
    let text = loro_text(&resaved(&newer_file(&optional())));
    for key in ["future_root_key", "future_top_map", "future_node_key"] {
        assert!(text.contains(key), "{key} lost");
    }
}

#[test]
fn unknown_manifest_fields_and_optional_features_survive() {
    let m = manifest_of(&resaved(&newer_file(&optional())));
    assert_eq!(m["future_field"], json!({"a": [1, 2]}));
    assert_eq!(
        m["features"]["future.thing"],
        json!({"v": 2, "level": "optional", "since": "1.4"})
    );
}

#[test]
fn unknown_zip_members_survive_byte_for_byte() {
    let ms = resaved(&newer_file(&optional()));
    assert_eq!(member(&ms, "future/extra.bin").unwrap(), b"future bytes");
}

#[test]
fn the_saving_build_is_added_to_written_by_and_the_earlier_ones_stay() {
    let once = pack(&unpack(2, &newer_file(&optional())).unwrap(), "1.0.0").unwrap();
    let twice = pack(&unpack(3, &once).unwrap(), "1.1.0").unwrap();
    let m = manifest_of(&members(&twice));
    assert_eq!(m["written_by"], json!(["1.1.0", "1.0.0", "9.9.9"]));
    assert_eq!(m["app_version"], "1.1.0");
}

#[test]
fn an_unknown_optional_feature_leaves_the_file_saveable_and_without_a_notice() {
    let d = unpack(2, &newer_file(&optional())).unwrap();
    assert_eq!(d.read_only_notice(), None);
    assert!(pack(&d, "1.0.0").is_ok());
}

#[test]
fn an_unknown_readonly_feature_opens_and_exports_but_does_not_save() {
    let features = json!({"future.shape": {"v": 1, "level": "readonly", "since": "1.5"}});
    let d = unpack(2, &newer_file(&features)).unwrap();
    let notice = d.read_only_notice().unwrap();
    assert_eq!(
        (notice.feature.as_str(), notice.since.as_deref()),
        ("future.shape", Some("1.5"))
    );
    assert_eq!(d.object_ids().len(), 2, "the content is shown");
    assert_eq!(
        pack(&d, "1.0.0"),
        Err(SaveError::ReadOnlyNewer {
            feature: "future.shape".into()
        })
    );
    // Autosave, recovery and the relay copy still carry everything, so nothing is lost either.
    for bytes in [
        pack_snapshot(&d, "1.0.0").unwrap(),
        pack_recovery(&d, "1.0.0").unwrap(),
    ] {
        let m = manifest_of(&members(&bytes));
        assert_eq!(m["features"]["future.shape"]["level"], "readonly");
        assert_eq!(m["future_field"], json!({"a": [1, 2]}));
    }
}

#[test]
fn an_unknown_required_feature_refuses_the_file_and_names_it() {
    let features = json!({"future.engine": {"v": 1, "level": "required", "since": "2.0"}});
    let result = unpack(2, &newer_file(&features));
    assert!(matches!(
        result,
        Err(OpenError::FeatureRequired { feature, since })
            if feature == "future.engine" && since.as_deref() == Some("2.0")
    ));
}

#[test]
fn a_recovery_copy_with_a_required_feature_is_refused_too() {
    let features = json!({"future.engine": {"v": 1, "level": "required"}});
    let bytes = newer_file(&features);
    assert!(matches!(
        curvyo_document_core::check_recovery_copy(&bytes),
        Err(OpenError::FeatureRequired { .. })
    ));
}

#[test]
fn a_file_without_features_writes_none() {
    let m = manifest_of(&members(&pack(&Document::new(1), "1.0.0").unwrap()));
    assert!(m.get("features").is_none(), "{m}");
}

/// The release freezes the registry (ADR dqvc decision 6): every feature in
/// `features.released.json` is still there, at the same or a higher version.
#[test]
fn the_registry_keeps_every_released_feature() {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/features.released.json"
    ))
    .unwrap();
    let released: std::collections::BTreeMap<String, u32> = serde_json::from_str(&text).unwrap();
    for (name, v) in released {
        let now = REGISTRY.iter().find(|f| f.name == name);
        assert!(
            now.is_some_and(|f| f.v >= v),
            "released feature {name} v{v} is gone or lower"
        );
    }
}
