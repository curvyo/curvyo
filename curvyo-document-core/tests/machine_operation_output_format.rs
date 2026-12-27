//! Feature `machine.operation_output` (ADR dqvc; `specs/bkdk-canonical-machine-interface` S2b-C2,
//! ADR 0hq1 decision 1): an operation's `output` key in `op_settings` on a laser and a CNC page.
//! The golden reads back and saves unchanged, a build that does not know the feature opens it view
//! only, and a document without the key lists no feature. `CURVYO_WRITE_FIXTURES=1` rewrites it.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;

use curvyo_document_core::{
    Document, DocumentSize, FixtureParams, NewOperation, NewOutputPage, NodeId, SaveError,
    SettingsStep, SettingsWrite, pack, unpack,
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

fn copy(format: &str) -> FixtureParams {
    serde_json::from_value(json!({
        "id": "6f1c2b0a-5d4e-4f3a-9b2c-1d0e8f7a6b5e", "name": "Machine", "origin": "bottom_left",
        "output_format": format,
    }))
    .unwrap()
}

fn page(d: &Document, process: &'static str, format: &str) -> NodeId {
    d.add_output_page(NewOutputPage {
        process,
        label: "Page",
        profile: Some(&copy(format)),
        work_area: DocumentSize::from_mm(400.0, 300.0),
    })
    .unwrap()
    .kind
    .manufacturing()
    .unwrap()
}

fn add(d: &Document, page: NodeId, kind: &str, name: &str, output: Option<Value>) -> NodeId {
    let mut settings = json!({ "main": { "power_pct": 50.0, "speed_mm_min": 3000, "passes": 1 } });
    if let Some(output) = output {
        settings["output"] = output;
    }
    d.add_operation(
        page,
        &NewOperation {
            kind,
            name,
            settings: Some(settings.as_object().unwrap()),
        },
        usize::MAX,
        &[],
    )
    .unwrap()
}

fn golden_bytes() -> Vec<u8> {
    let d = Document::new(1);
    let laser = page(&d, "curvyo.laser", "grbl");
    add(&d, laser, "cut", "Cut 1", Some(json!({ "n": 2 })));
    add(
        &d,
        laser,
        "cut",
        "Cut 2",
        Some(json!({ "n": 3, "pct": 40 })),
    );
    add(&d, laser, "cut", "Cut 3", None);
    d.set_start(laser, "head_position").unwrap();
    let cnc = page(&d, "curvyo.cnc", "grblhal");
    add(&d, cnc, "profile", "Profile 1", Some(json!({ "n": 1 })));
    pack(&d, "0.1.0").unwrap()
}

fn outputs(d: &Document) -> Vec<Vec<Option<Value>>> {
    d.manufacturings()
        .iter()
        .map(|m| {
            d.operations(m.id)
                .unwrap()
                .into_iter()
                .map(|op| op.settings.unwrap().get("output").cloned())
                .collect()
        })
        .collect()
}

/// S2b-C2: the golden lists the feature at level readonly, keeps each key as stored (`pct` only on
/// the analog one, none on an operation without) and saves unchanged.
#[test]
fn s2b_c2_the_golden_lists_the_feature_and_keeps_the_keys() {
    let bytes = read_or_write("machine_operation_output_v1.curvyo", golden_bytes);
    let features = features_of(&bytes);
    assert_eq!(
        features.as_object().unwrap().keys().collect::<Vec<_>>(),
        ["machine.operation_output"]
    );
    assert_eq!(features["machine.operation_output"]["level"], "readonly");
    assert_eq!(features["machine.operation_output"]["v"], 1);
    let opened = unpack(2, &bytes).unwrap();
    assert_eq!(opened.own_step_count(), 0, "opening writes no step");
    let expected = vec![
        vec![
            Some(json!({ "n": 2 })),
            Some(json!({ "n": 3, "pct": 40 })),
            None,
        ],
        vec![Some(json!({ "n": 1 }))],
    ];
    assert_eq!(outputs(&opened), expected);
    let saved = unpack(3, &pack(&opened, "0.1.0").unwrap()).unwrap();
    assert_eq!(outputs(&saved), expected, "saved back unchanged");
}

/// S2b-C2: a build that does not know the feature opens the golden, shows every page and
/// operation as stored, and does not save it.
#[test]
fn s2b_c2_an_older_build_opens_it_read_only() {
    let bytes = read_or_write("machine_operation_output_v1.curvyo", golden_bytes);
    let older = unpack(
        3,
        &as_older_build_sees_it(&bytes, "machine.operation_output"),
    )
    .unwrap();
    assert_eq!(
        older.read_only_notice().unwrap().feature,
        "machine.operation_output"
    );
    assert_eq!(outputs(&older), outputs(&unpack(4, &bytes).unwrap()));
    assert_eq!(
        pack(&older, "0.1.0"),
        Err(SaveError::ReadOnlyNewer {
            feature: "machine.operation_output".into()
        })
    );
}

/// S2b-C2: no key on any operation lists no feature; a key on one lists it again; removing it
/// (the row's None) lists none again; Undo of the write brings the old value back.
#[test]
fn s2b_c2_the_feature_follows_the_key_and_an_edit_is_one_undoable_step() {
    let d = Document::new(1);
    let cnc = page(&d, "curvyo.cnc", "grbl");
    let op = add(&d, cnc, "profile", "Profile 1", None);
    assert!(features_of(&pack(&d, "0.1.0").unwrap()).is_null());
    let write = |value: Option<Value>| {
        d.write_operation_settings(
            SettingsStep::EditSettings,
            &[SettingsWrite {
                operation: op,
                value: value.map(|v| v.as_object().unwrap().clone()),
            }],
        )
        .unwrap()
    };
    let with = json!({ "main": { "power_pct": 50.0, "speed_mm_min": 3000, "passes": 1 }, "output": { "n": 4 } });
    assert!(write(Some(with.clone())));
    assert_eq!(
        features_of(&pack(&d, "0.1.0").unwrap())["machine.operation_output"]["v"],
        1
    );
    assert!(!write(Some(with.clone())), "the same value is no step");
    let step = d.own_steps().last().unwrap().step;
    d.undo_step(step).unwrap();
    assert!(features_of(&pack(&d, "0.1.0").unwrap()).is_null());
    d.redo_step(step).unwrap();
    assert_eq!(outputs(&d)[0], vec![Some(json!({ "n": 4 }))]);
}
