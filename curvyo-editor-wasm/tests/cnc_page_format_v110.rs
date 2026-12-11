//! Format 110 of `specs/0161-cnc-output` slice 15 (criterion 156, `adrs.md` CN56, CN57), the
//! number `specs/qg91-machine-heads` took on the same branch: `cnc_page_v110.curvyo` is the v109
//! golden and one CNC page with a 40 x 40 mm Pocket 10 mm deep in three passes (Rough on the
//! flat mill with Offset -0.5 mm and Leave 0.3 mm, Floor, Edge radius on the built-in 3.175 mm ball end mill).
//! Its damaged variant holds a pass entry with an unknown kind, an empty name and a step-down
//! that does not read: each reads as the pass it copies, with a notice, and is not rewritten. A
//! v109 file opens with one pass per Pocket and writes no new key on open.
//! `CURVYO_WRITE_FIXTURES=1` rewrites the goldens.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::path::PathBuf;

use curvyo_document_core::{CURRENT_FORMAT_VERSION, Document, Point, unpack};
use curvyo_editor_wasm::{Session, Tool};
use serde_json::{Value, json};

const CNC: &str = "curvyo.cnc";
/// The page of the three-pass Pocket: after the thirteen pages of the v109 golden.
const PASS_PAGE: usize = 13;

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

fn cnc_pages(d: &Document) -> Vec<curvyo_document_core::ManufacturingSnapshot> {
    d.manufacturings()
        .into_iter()
        .filter(|m| m.process == CNC)
        .collect()
}

/// The v109 golden and a page with a three-pass Pocket.
fn build_v110() -> Vec<u8> {
    let bytes = std::fs::read(fixture_path("cnc_page_v109.curvyo")).unwrap();
    let mut s = Session::open(310, &bytes).unwrap();
    s.resize_viewport(1600.0, 1000.0);
    s.add_page_of_kind(CNC, None).unwrap();
    let d = unpack(311, &s.pack("0.1.0").unwrap()).unwrap();
    let o = cnc_pages(&d)[PASS_PAGE].page.as_ref().unwrap().origin;
    s.set_tool(Tool::Rectangle);
    s.pointer_down(Point::new(o.x + 20.0, o.y + 20.0), false);
    s.pointer_up(Point::new(o.x + 60.0, o.y + 60.0), false, false);
    let id = s.press_cnc_profile("pocket", true).unwrap();
    for (field, text) in [
        ("depth_mm", "10"),
        ("offset_mm", "-0.5"),
        ("leave_mm", "0.3"),
        ("pass_add", ""),
        ("pass.1.offset_mm", "0"),
        ("pass.1.leave_mm", "0"),
        ("pass_add", ""),
        // Switched to Edge radius the pass takes the page's first ball end mill, the built-in
        // one (a library tool is no part of the file).
        ("pass.2.kind", "edge"),
    ] {
        assert_eq!(s.edit_cnc_setting(id, field, text), Ok(true), "{field}");
    }
    s.pack("0.1.0").unwrap()
}

/// The v110 golden with the Floor entry damaged.
fn build_v110_damaged() -> Vec<u8> {
    let d = unpack(312, &read_or_write("cnc_page_v110.curvyo", build_v110)).unwrap();
    let m = cnc_pages(&d)[PASS_PAGE].id;
    let op = &d.operations(m).unwrap()[0];
    let mut options = op.options.clone().unwrap().as_object().unwrap().clone();
    let mut passes = options["passes"].as_array().unwrap().clone();
    let floor = passes[0].as_object_mut().unwrap();
    floor.insert("kind".into(), json!("spiral"));
    floor.insert("name".into(), json!(""));
    floor.insert("step_down_mm".into(), json!("deep"));
    options.insert("passes".into(), Value::Array(passes));
    d.write_operation_options(op.id, &options).unwrap();
    curvyo_document_core::pack(&d, "0.1.0").unwrap()
}

fn opened(bytes: &[u8]) -> (Session, Value) {
    let mut s = Session::open(313, bytes).unwrap();
    let d = unpack(314, bytes).unwrap();
    let page = cnc_pages(&d)[PASS_PAGE].page.clone().unwrap();
    assert!(s.activate_page(&page.id));
    let view: Value = serde_json::from_str(&s.cnc_view_json()).unwrap();
    (s, view)
}

fn names(view: &Value) -> Vec<String> {
    view["operations"][0]["numbers"]["passList"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn c156_the_v110_golden_reads_back_its_three_passes() {
    const { assert!(CURRENT_FORMAT_VERSION >= 110) };
    let bytes = read_or_write("cnc_page_v110.curvyo", build_v110);
    assert_eq!(read_manifest(&bytes)["format_version"], 110);
    let (s, view) = opened(&bytes);
    assert_eq!(
        view["operations"][0]["line3"],
        "3 passes, 2 tools, 10 mm deep"
    );
    assert_eq!(names(&view), ["Rough", "Floor", "Edge"]);
    assert_eq!(view["notice"], Value::Null);
    let d = unpack(315, &bytes).unwrap();
    let m = cnc_pages(&d)[PASS_PAGE].id;
    let options = d.operations(m).unwrap()[0].options.clone().unwrap();
    let passes = options["passes"].as_array().unwrap();
    assert_eq!(passes.len(), 2);
    // An Edge radius entry has no depth, radius or steps key (criterion 156).
    assert!(passes[1].get("depth_mm").is_none());
    assert!(passes[1].get("radius_mm").is_none() && passes[1].get("steps").is_none());
    assert_eq!(passes[0]["depth_mm"], 10.0);
    let text = String::from_utf8(s.cnc_export().unwrap().bytes).unwrap();
    assert_eq!(text.matches("\nM0\n").count(), 1);
    let again = unpack(316, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(again.operations(m).unwrap(), d.operations(m).unwrap());
}

#[test]
fn c156_the_damaged_v110_golden_reads_the_copied_pass_with_a_notice() {
    let bytes = read_or_write("cnc_page_damaged_v110.curvyo", build_v110_damaged);
    let (s, view) = opened(&bytes);
    assert_eq!(
        view["notice"],
        "Some stored values could not be read and show their defaults."
    );
    let list = view["operations"][0]["numbers"]["passList"].clone();
    assert_eq!(list[1]["name"], "Floor");
    assert_eq!(list[1]["kind"], "clear");
    let d = unpack(317, &bytes).unwrap();
    let m = cnc_pages(&d)[PASS_PAGE].id;
    let again = unpack(318, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        again.operations(m).unwrap(),
        d.operations(m).unwrap(),
        "nothing rewritten on read"
    );
}

#[test]
fn c151_a_v109_file_opens_with_one_pass_per_pocket_and_writes_no_new_key() {
    let bytes = std::fs::read(fixture_path("cnc_page_v109.curvyo")).unwrap();
    let d = unpack(319, &bytes).unwrap();
    let mut s = Session::open(320, &bytes).unwrap();
    for m in cnc_pages(&d) {
        for op in d.operations(m.id).unwrap() {
            let stored = op.options.clone().unwrap_or_default();
            assert!(stored.get("passes").is_none(), "{stored:?}");
        }
    }
    let pockets = cnc_pages(&d)[11].page.clone().unwrap();
    assert!(s.activate_page(&pockets.id));
    let view: Value = serde_json::from_str(&s.cnc_view_json()).unwrap();
    for row in view["operations"].as_array().unwrap() {
        assert_eq!(row["numbers"]["passList"].as_array().unwrap().len(), 1);
    }
    let again = unpack(321, &s.pack("0.1.0").unwrap()).unwrap();
    for m in cnc_pages(&d) {
        assert_eq!(again.operations(m.id).unwrap(), d.operations(m.id).unwrap());
    }
}

#[test]
fn a_build_of_format_109_refuses_the_v110_goldens() {
    for name in ["cnc_page_v110.curvyo", "cnc_page_damaged_v110.curvyo"] {
        let bytes = std::fs::read(fixture_path(name)).unwrap();
        let version = read_manifest(&bytes)["format_version"].as_u64().unwrap();
        assert!(version > 109, "{name}: {version}");
    }
}
