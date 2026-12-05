//! Format 93 (`specs/0159-cutting-plotter` criterion 82, slice 7, `adrs.md` PL27): the goldens
//! `plotter_page_v93.curvyo` and `plotter_page_damaged_v93.curvyo`. The first is the v90 golden
//! with a third plotter page on the Brother `ScanNCut` SDX: its copy stores `output_format` `dxf`, a
//! Cut and a Draw. The damaged one holds a `ScanNCut` work area 0 mm wide, read as the built-in's
//! with a notice and not rewritten. `CURVYO_WRITE_FIXTURES=1` rewrites them (run with `--test
//! plotter_page_format_v93` only).

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::path::PathBuf;

use curvyo_document_core::Point;
use curvyo_document_core::{CURRENT_FORMAT_VERSION, Document, NodeId, Page, unpack};
use curvyo_editor_wasm::{Session, Tool};
use serde_json::Value;

const PLOTTER: &str = "curvyo.cutter";
const SCANNCUT: &str = "Brother ScanNCut SDX";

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

/// The manufacturing and page of the `ScanNCut` page.
fn scanncut(d: &Document) -> (NodeId, Page) {
    d.manufacturings()
        .into_iter()
        .filter(|m| m.process == PLOTTER)
        .find(|m| m.profile.as_ref().is_some_and(|p| p["name"] == SCANNCUT))
        .map(|m| (m.id, m.page.unwrap()))
        .unwrap()
}

/// The v90 golden and a `ScanNCut` page with a Cut and a Draw.
fn build_v93() -> Vec<u8> {
    let bytes = std::fs::read(fixture_path("plotter_page_v90.curvyo")).unwrap();
    let mut s = Session::open(93, &bytes).unwrap();
    s.resize_viewport(1600.0, 1000.0);
    s.add_page_of_kind(PLOTTER, None).unwrap();
    assert!(s.pick_plotter_profile(curvyo_cutter_core::BROTHER_SCANNCUT_SDX.id));
    let (_, page) = scanncut(&unpack(98, &s.pack("0.1.0").unwrap()).unwrap());
    let o = page.origin;
    for (x, kind) in [(20.0, "cut"), (80.0, "draw")] {
        s.set_tool(Tool::Rectangle);
        s.pointer_down(Point::new(o.x + x, o.y + 20.0), false);
        s.pointer_up(Point::new(o.x + x + 40.0, o.y + 60.0), false, false);
        s.press_plotter_kind(kind, false).unwrap();
    }
    s.pack("0.1.0").unwrap()
}

/// The v93 golden with the `ScanNCut` copy's first work area 0 mm wide.
fn build_v93_damaged() -> Vec<u8> {
    use curvyo_document_core::{PageAnchor, PageContents, PageCorner, ProfileChange};
    let d = unpack(91, &read_or_write("plotter_page_v93.curvyo", build_v93)).unwrap();
    let (m, page) = scanncut(&d);
    let snapshot = d.manufacturings().into_iter().find(|x| x.id == m).unwrap();
    let mut copy = snapshot.profile.unwrap();
    copy["work_areas"][0]["width_mm"] = serde_json::json!(0.0);
    d.set_manufacturing_profile(
        m,
        &copy,
        page.size,
        PageAnchor::Corner(PageCorner::default()),
        ProfileChange::Reset,
        &PageContents::default(),
    )
    .unwrap();
    curvyo_document_core::pack(&d, "0.1.0").unwrap()
}

fn opened(bytes: &[u8]) -> (Session, Value) {
    let mut s = Session::open(92, bytes).unwrap();
    let (_, page) = scanncut(&unpack(93, bytes).unwrap());
    assert!(s.activate_page(&page.id));
    let view: Value = serde_json::from_str(&s.plotter_view_json()).unwrap();
    (s, view)
}

#[test]
fn c82_the_v93_golden_reads_back_its_scanncut_page() {
    const { assert!(CURRENT_FORMAT_VERSION >= 95) };
    let bytes = read_or_write("plotter_page_v93.curvyo", build_v93);
    assert_eq!(read_manifest(&bytes)["format_version"], 93);
    let (s, view) = opened(&bytes);
    assert_eq!(view["machineLine"], "Brother ScanNCut SDX · DXF");
    assert_eq!(view["notice"], Value::Null);
    assert_eq!(view["operations"].as_array().unwrap().len(), 2);
    let d = unpack(94, &bytes).unwrap();
    let (m, _) = scanncut(&d);
    let copy = d
        .manufacturings()
        .into_iter()
        .find(|x| x.id == m)
        .unwrap()
        .profile
        .unwrap();
    assert_eq!(copy["output_format"], "dxf");
    let again = unpack(95, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        again.manufacturings(),
        d.manufacturings(),
        "nothing rewritten"
    );
    assert_eq!(again.operations(m).unwrap(), d.operations(m).unwrap());
}

#[test]
fn c82_the_damaged_v93_golden_reads_the_work_areas_with_a_notice() {
    let bytes = read_or_write("plotter_page_damaged_v93.curvyo", build_v93_damaged);
    let (s, view) = opened(&bytes);
    assert_eq!(
        view["notice"],
        "Some stored values could not be read and show their defaults."
    );
    assert_eq!(view["profile"]["area"], "296.0 × 296.0 mm");
    let d = unpack(96, &bytes).unwrap();
    let again = unpack(97, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        again.manufacturings(),
        d.manufacturings(),
        "nothing rewritten"
    );
}

#[test]
fn a_build_of_format_92_refuses_the_v93_goldens() {
    for name in ["plotter_page_v93.curvyo", "plotter_page_damaged_v93.curvyo"] {
        let bytes = std::fs::read(fixture_path(name)).unwrap();
        let version = read_manifest(&bytes)["format_version"].as_u64().unwrap();
        assert!(version > 92, "{name}: {version}");
    }
}
