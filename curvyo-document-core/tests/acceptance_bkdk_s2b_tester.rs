//! Tester for `specs/bkdk-canonical-machine-interface` S2b-C2 at the document: the feature
//! `machine.operation_output` is listed at level `readonly` version 1 only while an operation holds
//! the key, and a file with no key is the same bytes whether or not the feature exists.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_document_core::{Document, DocumentSize, NewOperation, NewOutputPage, pack};
use serde_json::json;

#[path = "support/feature_files.rs"]
#[allow(dead_code)]
mod feature_files;
use feature_files::features_of;

fn build(output: Option<serde_json::Value>) -> Vec<u8> {
    let d = Document::new(1);
    let page = d
        .add_output_page(NewOutputPage {
            process: "curvyo.cnc",
            label: "Mill",
            profile: None,
            work_area: DocumentSize::from_mm(400.0, 300.0),
        })
        .unwrap()
        .kind
        .manufacturing()
        .unwrap();
    let mut settings = json!({ "main": { "power_pct": 50.0, "speed_mm_min": 3000, "passes": 1 } });
    if let Some(o) = output {
        settings["output"] = o;
    }
    d.add_operation(
        page,
        &NewOperation {
            kind: "profile",
            name: "Profile 1",
            settings: Some(settings.as_object().unwrap()),
        },
        usize::MAX,
        &[],
    )
    .unwrap();
    pack(&d, "0.1.0").unwrap()
}

#[test]
fn s2b_c2_the_feature_is_listed_exactly_while_the_key_is_stored() {
    let without = build(None);
    assert!(features_of(&without).is_null(), "no key, no feature");
    let with = build(Some(json!({ "n": 2 })));
    assert_eq!(
        features_of(&with),
        json!({ "machine.operation_output": { "level": "readonly", "since": "0.1.0", "v": 1 } })
    );
    let analog = build(Some(json!({ "n": 4, "pct": 40 })));
    assert_eq!(features_of(&analog), features_of(&with));
}
