//! Format 89 of `specs/0160-embroidery` (slice 9, criterion 116, `adrs.md` EM32):
//! `embroidery_page_v89.curvyo` is the v86 page with its first Running stitch's first item
//! Reversed with a start point at 25 % of its outline, its first Tatami's first item with a Start
//! and an End marker, that Tatami at Order Right to left, Travel on, Trim after Always and Ties
//! off, and the page's Trim over at 10 mm. Its damaged variant holds a start fraction of 1.5, an
//! unknown Order and a Trim over of 0, each read as its default with a notice and not rewritten.
//! `CURVYO_WRITE_FIXTURES=1` rewrites the two v89 goldens.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::path::PathBuf;

use curvyo_document_core::{
    CURRENT_FORMAT_VERSION, Document, ItemRecord, NodeId, SettingsStep, SettingsWrite,
    member_key_text, pack, unpack,
};
use curvyo_editor_wasm::Session;
use serde_json::{Value, json};

const EMBROIDERY: &str = "curvyo.embroidery";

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

fn read_manifest(bytes: &[u8]) -> Value {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    serde_json::from_reader(zip.by_name("manifest.json").unwrap()).unwrap()
}

fn embroidery_id(d: &Document) -> NodeId {
    d.manufacturings()
        .into_iter()
        .find(|m| m.process == EMBROIDERY)
        .unwrap()
        .id
}

fn opened(bytes: &[u8]) -> (Session, Value) {
    let mut s = Session::open(5, bytes).unwrap();
    let d = unpack(6, bytes).unwrap();
    let page = d
        .manufacturings()
        .into_iter()
        .find(|m| m.process == EMBROIDERY)
        .and_then(|m| m.page)
        .unwrap();
    assert!(s.activate_page(&page.id));
    let view: Value = serde_json::from_str(&s.embroidery_view_json()).unwrap();
    (s, view)
}

/// The first operation of `kind` and its first item's key text.
fn first_of(d: &Document, kind: &str) -> (NodeId, String) {
    let op = d
        .operations(embroidery_id(d))
        .unwrap()
        .into_iter()
        .find(|o| o.kind.as_deref() == Some(kind))
        .unwrap();
    let key = member_key_text(&op.members[0]);
    (op.id, key)
}

/// Writes `fields` into operation `op`'s stored settings.
fn set_settings(d: &Document, op: NodeId, fields: &[(&str, Value)]) {
    let snapshot = d
        .operations(embroidery_id(d))
        .unwrap()
        .into_iter()
        .find(|o| o.id == op)
        .unwrap();
    let mut value = snapshot.settings.unwrap().as_object().unwrap().clone();
    for (key, v) in fields {
        value.insert((*key).to_owned(), v.clone());
    }
    let write = SettingsWrite {
        operation: op,
        value: Some(value),
    };
    assert!(
        d.write_operation_settings(SettingsStep::EditSettings, &[write])
            .unwrap()
    );
}

fn build_v89() -> Vec<u8> {
    let d = unpack(
        60,
        &std::fs::read(fixture_path("embroidery_page_v86.curvyo")).unwrap(),
    )
    .unwrap();
    let (running, line) = first_of(&d, "running");
    let entry = json!({ "0": { "start": 250_000_000, "direction": "reversed" } });
    assert!(
        d.write_operation_records(
            running,
            &[(ItemRecord::Entry, line, entry.as_object().cloned())],
            "direction",
        )
        .unwrap()
    );
    let (tatami, area) = first_of(&d, "tatami");
    let ends = json!({ "start": { "u": 0.0, "v": 1.0 }, "end": { "u": 1.0, "v": 0.0 } });
    assert!(
        d.write_operation_records(
            tatami,
            &[(ItemRecord::FillEnds, area, ends.as_object().cloned())],
            "move_start_point",
        )
        .unwrap()
    );
    set_settings(
        &d,
        tatami,
        &[
            ("order", json!("right_to_left")),
            ("travel", json!(true)),
            ("trim_after", json!("always")),
            ("ties", json!(false)),
        ],
    );
    assert!(
        d.set_process_register(
            embroidery_id(&d),
            "trim_over_mm",
            Some(&json!(10.0)),
            "edit_operation_settings"
        )
        .unwrap()
    );
    pack(&d, "0.1.0").unwrap()
}

/// The v89 golden with a start fraction of 1.5, an unknown Order and Trim over 0.
fn build_v89_damaged() -> Vec<u8> {
    let d = unpack(61, &read_or_write("embroidery_page_v89.curvyo", build_v89)).unwrap();
    let (running, line) = first_of(&d, "running");
    let entry = json!({ "0": { "start": 1_500_000_000 } });
    assert!(
        d.write_operation_records(
            running,
            &[(ItemRecord::Entry, line, entry.as_object().cloned())],
            "direction",
        )
        .unwrap()
    );
    let (tatami, _) = first_of(&d, "tatami");
    set_settings(&d, tatami, &[("order", json!("sideways"))]);
    assert!(
        d.set_process_register(
            embroidery_id(&d),
            "trim_over_mm",
            Some(&json!(0)),
            "edit_operation_settings"
        )
        .unwrap()
    );
    pack(&d, "0.1.0").unwrap()
}

fn row<'a>(view: &'a Value, kind: &str) -> &'a Value {
    view["operations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["kind"] == kind)
        .unwrap()
}

#[test]
fn c116_the_v89_golden_reads_back_its_order_settings_and_records() {
    const { assert!(CURRENT_FORMAT_VERSION >= 95) };
    let bytes = read_or_write("embroidery_page_v89.curvyo", build_v89);
    assert_eq!(read_manifest(&bytes)["format_version"], 89);
    let (s, view) = opened(&bytes);
    assert_eq!(view["trimOver"], 10.0);
    let tatami = row(&view, "tatami");
    assert_eq!(
        tatami["sewing"],
        json!({ "order": "right_to_left", "travel": true, "trimAfter": "always", "ties": false })
    );
    assert_eq!(row(&view, "running")["sewing"]["travel"], Value::Null);
    assert_eq!(view["notice"], Value::Null);
    let d = unpack(62, &bytes).unwrap();
    let (running, line) = first_of(&d, "running");
    let entries = d.operation_records(running, ItemRecord::Entry).unwrap();
    assert_eq!(entries[&line]["0"]["direction"], "reversed");
    let again = unpack(63, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(again.manufacturings(), d.manufacturings());
}

#[test]
fn c116_the_damaged_v89_golden_reads_defaults_with_a_notice_and_is_not_rewritten() {
    let bytes = read_or_write("embroidery_page_damaged_v89.curvyo", build_v89_damaged);
    let (s, view) = opened(&bytes);
    assert_eq!(
        view["notice"],
        "Some stored values could not be read and show their defaults."
    );
    assert_eq!(view["trimOver"], 5.0);
    assert_eq!(row(&view, "tatami")["sewing"]["order"], "nearest");
    let again = unpack(64, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        again.manufacturings(),
        unpack(65, &bytes).unwrap().manufacturings(),
        "nothing rewritten on read"
    );
}

#[test]
fn a_build_of_format_88_refuses_the_v89_goldens() {
    for name in [
        "embroidery_page_v89.curvyo",
        "embroidery_page_damaged_v89.curvyo",
    ] {
        let bytes = std::fs::read(fixture_path(name)).unwrap();
        assert_eq!(read_manifest(&bytes)["format_version"], 89, "{name}");
    }
}
