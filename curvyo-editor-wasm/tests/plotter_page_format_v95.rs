//! Format 95 (`specs/0159-cutting-plotter` criterion 90, slice 8, `adrs.md` PL28): the goldens
//! `plotter_page_v95.curvyo` and `plotter_page_damaged_v95.curvyo`. The first is the v93 golden
//! with a fourth plotter page on the Cricut Maker (`CutcutGo`): its copy stores `output_format`
//! `cutcutgo` and the `cutcutgo` fields, a Draw and a Cut. The damaged one holds a Tool down Z
//! above Tool up Z, read as the defaults with a notice and not rewritten.
//! `CURVYO_WRITE_FIXTURES=1` rewrites them (run with `--test plotter_page_format_v95` only).

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::path::PathBuf;

use curvyo_document_core::Point;
use curvyo_document_core::{CURRENT_FORMAT_VERSION, Document, NodeId, Page, unpack};
use curvyo_editor_wasm::{Session, Tool};
use serde_json::Value;

const PLOTTER: &str = "curvyo.cutter";
const CUTCUTGO: &str = "Cricut Maker (CutcutGo)";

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

/// The manufacturing and page of the `CutcutGo` page.
fn cutcutgo(d: &Document) -> (NodeId, Page) {
    d.manufacturings()
        .into_iter()
        .filter(|m| m.process == PLOTTER)
        .find(|m| m.profile.as_ref().is_some_and(|p| p["name"] == CUTCUTGO))
        .map(|m| (m.id, m.page.unwrap()))
        .unwrap()
}

/// The v93 golden and a `CutcutGo` page with a Cut and a Draw.
fn build_v95() -> Vec<u8> {
    let bytes = std::fs::read(fixture_path("plotter_page_v93.curvyo")).unwrap();
    let mut s = Session::open(93, &bytes).unwrap();
    s.resize_viewport(1600.0, 1000.0);
    s.add_page_of_kind(PLOTTER, None).unwrap();
    assert!(s.pick_plotter_profile(curvyo_cutter_core::CRICUT_MAKER_CUTCUTGO.id));
    let (_, page) = cutcutgo(&unpack(98, &s.pack("0.1.0").unwrap()).unwrap());
    let o = page.origin;
    for (x, kind) in [(20.0, "cut"), (80.0, "draw")] {
        s.set_tool(Tool::Rectangle);
        s.pointer_down(Point::new(o.x + x, o.y + 20.0), false);
        s.pointer_up(Point::new(o.x + x + 40.0, o.y + 60.0), false, false);
        s.press_plotter_kind(kind, false).unwrap();
    }
    s.pack("0.1.0").unwrap()
}

/// The v95 golden with Tool down Z above Tool up Z in the `CutcutGo` copy.
fn build_v95_damaged() -> Vec<u8> {
    use curvyo_document_core::{PageAnchor, PageContents, PageCorner, ProfileChange};
    let d = unpack(91, &read_or_write("plotter_page_v95.curvyo", build_v95)).unwrap();
    let (m, page) = cutcutgo(&d);
    let snapshot = d.manufacturings().into_iter().find(|x| x.id == m).unwrap();
    let mut copy = snapshot.profile.unwrap();
    copy["cutcutgo"]["tool_down_z_mm"] = serde_json::json!(5.0);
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
    let (_, page) = cutcutgo(&unpack(93, bytes).unwrap());
    assert!(s.activate_page(&page.id));
    let view: Value = serde_json::from_str(&s.plotter_view_json()).unwrap();
    (s, view)
}

#[test]
fn c90_the_v95_golden_reads_back_its_cutcutgo_page() {
    const { assert!(CURRENT_FORMAT_VERSION >= 95) };
    let bytes = read_or_write("plotter_page_v95.curvyo", build_v95);
    assert_eq!(read_manifest(&bytes)["format_version"], 95);
    let (s, view) = opened(&bytes);
    assert_eq!(view["machineLine"], "Cricut Maker (CutcutGo) · CutcutGo");
    assert_eq!(view["notice"], Value::Null);
    assert_eq!(view["operations"].as_array().unwrap().len(), 2);
    let d = unpack(94, &bytes).unwrap();
    let (m, _) = cutcutgo(&d);
    let copy = d
        .manufacturings()
        .into_iter()
        .find(|x| x.id == m)
        .unwrap()
        .profile
        .unwrap();
    assert_eq!(copy["output_format"], "cutcutgo");
    assert_eq!(copy["cutcutgo"]["tool_down_z_mm"], -10.0);
    assert_eq!(copy["cutcutgo"]["left_margin_mm"], 40.0);
    let again = unpack(95, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        again.manufacturings(),
        d.manufacturings(),
        "nothing rewritten"
    );
    assert_eq!(again.operations(m).unwrap(), d.operations(m).unwrap());
}

#[test]
fn c90_the_damaged_v95_golden_reads_the_z_defaults_with_a_notice() {
    let bytes = read_or_write("plotter_page_damaged_v95.curvyo", build_v95_damaged);
    let (s, view) = opened(&bytes);
    assert_eq!(
        view["notice"],
        "Some stored values could not be read and show their defaults."
    );
    let file = s.plotter_export().unwrap();
    assert!(file.text.contains("G1 Z-10 F10"), "the default Tool down Z");
    let d = unpack(96, &bytes).unwrap();
    let again = unpack(97, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        again.manufacturings(),
        d.manufacturings(),
        "nothing rewritten"
    );
}

#[test]
fn a_build_of_format_94_refuses_the_v95_goldens() {
    for name in ["plotter_page_v95.curvyo", "plotter_page_damaged_v95.curvyo"] {
        let bytes = std::fs::read(fixture_path(name)).unwrap();
        let version = read_manifest(&bytes)["format_version"].as_u64().unwrap();
        assert!(version > 94, "{name}: {version}");
    }
}
