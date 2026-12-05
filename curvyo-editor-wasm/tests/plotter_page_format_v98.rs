//! Format 98 (`specs/0159-cutting-plotter` criterion 112, slice 10, `adrs.md` PL36): the goldens
//! `plotter_page_v98.curvyo` and `plotter_page_damaged_v98.curvyo`. The first is the v95 golden
//! with a fifth plotter page on the Generic HPGL cutter: two squares in one Cut with Box, weed
//! lines and Cut through at Through pressure 90 %. The damaged one stores Spacing 0 and Depth
//! `deep`, read as their defaults with a notice and not rewritten.
//! `CURVYO_WRITE_FIXTURES=1` rewrites them (run with `--test all plotter_page_format_v98` only).

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::path::PathBuf;

use curvyo_document_core::{CURRENT_FORMAT_VERSION, Document, NodeId, Page, Point, unpack};
use curvyo_editor_wasm::{Session, Tool};
use serde_json::Value;

const PLOTTER: &str = "curvyo.cutter";
const HPGL: &str = "Generic HPGL cutter";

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
    let reader = std::io::Cursor::new(bytes);
    let mut zip = zip::ZipArchive::new(reader).unwrap();
    let file = zip.by_name("manifest.json").unwrap();
    serde_json::from_reader(file).unwrap()
}

/// The manufacturing and page of the last Generic HPGL page.
fn hpgl(d: &Document) -> (NodeId, Page) {
    d.manufacturings()
        .into_iter()
        .rev()
        .find(|m| m.process == PLOTTER && m.profile.as_ref().is_some_and(|p| p["name"] == HPGL))
        .map(|m| (m.id, m.page.unwrap()))
        .unwrap()
}

/// The v95 golden and a Generic HPGL page with a weeding Cut at Cut through.
fn build_v98() -> Vec<u8> {
    let bytes = std::fs::read(fixture_path("plotter_page_v95.curvyo")).unwrap();
    let mut s = Session::open(98, &bytes).unwrap();
    s.resize_viewport(1600.0, 1000.0);
    s.add_page_of_kind(PLOTTER, None).unwrap();
    assert!(s.pick_plotter_profile(curvyo_cutter_core::GENERIC_HPGL_CUTTER.id));
    let (_, page) = hpgl(&unpack(98, &s.pack("0.1.0").unwrap()).unwrap());
    let o = page.origin;
    let mut cut = None;
    for x in [20.0, 80.0] {
        s.set_tool(Tool::Rectangle);
        s.pointer_down(Point::new(o.x + x, o.y + 20.0), false);
        s.pointer_up(Point::new(o.x + x + 40.0, o.y + 60.0), false, false);
        cut = s.press_plotter_kind("cut", false);
    }
    let cut = cut.unwrap();
    for (field, text) in [
        ("weeding_box", "true"),
        ("weeding_lines", "true"),
        ("weeding_spacing_mm", "15"),
        ("depth", "through"),
        ("through_pressure_pct", "90"),
    ] {
        assert_eq!(
            s.edit_plotter_setting(cut, field, text),
            Ok(true),
            "{field}"
        );
    }
    s.pack("0.1.0").unwrap()
}

/// The v98 golden with Spacing 0 and Depth `deep` in its Cut.
fn build_v98_damaged() -> Vec<u8> {
    let d = unpack(98, &read_or_write("plotter_page_v98.curvyo", build_v98)).unwrap();
    let (m, _) = hpgl(&d);
    let op = d.operations(m).unwrap().into_iter().last().unwrap();
    let mut options = op.options.unwrap().as_object().unwrap().clone();
    options.insert("weeding_spacing_mm".into(), serde_json::json!(0));
    options.insert("depth".into(), serde_json::json!("deep"));
    assert!(d.write_operation_options(op.id, &options).unwrap());
    curvyo_document_core::pack(&d, "0.1.0").unwrap()
}

fn opened(bytes: &[u8]) -> (Session, Value) {
    let mut s = Session::open(98, bytes).unwrap();
    let (_, page) = hpgl(&unpack(98, bytes).unwrap());
    assert!(s.activate_page(&page.id));
    let view: Value = serde_json::from_str(&s.plotter_view_json()).unwrap();
    (s, view)
}

#[test]
fn c112_the_v98_golden_reads_back_its_weeding_cut() {
    const { assert!(CURRENT_FORMAT_VERSION >= 100) };
    let bytes = read_or_write("plotter_page_v98.curvyo", build_v98);
    assert_eq!(read_manifest(&bytes)["format_version"], 98);
    let (s, view) = opened(&bytes);
    assert_eq!(view["notice"], Value::Null);
    let cut = &view["operations"][0];
    assert_eq!(cut["numbers"]["weeding_box"], true);
    assert_eq!(cut["numbers"]["weeding_lines"], true);
    assert_eq!(cut["numbers"]["weeding_spacing_mm"], 15.0);
    assert_eq!(cut["numbers"]["depth"], "through");
    assert_eq!(cut["numbers"]["through_pressure_pct"], 90);
    let file = s.plotter_export().unwrap();
    let force = curvyo_cutter_core::GENERIC_HPGL_CUTTER
        .profile()
        .values
        .force
        .force_of(curvyo_cutter_core::PressurePct::new(90).unwrap());
    assert!(file.text.contains(&format!("FS{force};")));
    let d = unpack(98, &bytes).unwrap();
    let (m, _) = hpgl(&d);
    let again = unpack(98, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(again.operations(m).unwrap(), d.operations(m).unwrap());
}

#[test]
fn c112_the_damaged_v98_golden_reads_the_defaults_with_a_notice() {
    let bytes = read_or_write("plotter_page_damaged_v98.curvyo", build_v98_damaged);
    let (s, view) = opened(&bytes);
    assert_eq!(
        view["notice"],
        "Some stored values could not be read and show their defaults."
    );
    let cut = &view["operations"][0];
    assert_eq!(cut["numbers"]["weeding_spacing_mm"], 25.0);
    assert_eq!(cut["numbers"]["depth"], "kiss");
    let d = unpack(98, &bytes).unwrap();
    let (m, _) = hpgl(&d);
    let again = unpack(98, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        again.operations(m).unwrap(),
        d.operations(m).unwrap(),
        "nothing rewritten"
    );
}

#[test]
fn a_build_of_format_97_refuses_the_v98_goldens() {
    for name in ["plotter_page_v98.curvyo", "plotter_page_damaged_v98.curvyo"] {
        let bytes = std::fs::read(fixture_path(name)).unwrap();
        let version = read_manifest(&bytes)["format_version"].as_u64().unwrap();
        assert!(version > 97, "{name}: {version}");
    }
}
