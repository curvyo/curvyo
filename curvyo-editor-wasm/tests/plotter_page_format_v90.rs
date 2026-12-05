//! Format 90 (`specs/0159-cutting-plotter` criterion 74, slice 6, `adrs.md` PL26): the goldens
//! `plotter_page_v90.curvyo` and `plotter_page_damaged_v90.curvyo`. The first is the v86 golden
//! with a second plotter page on the Silhouette Cameo 4: its copy stores `output_format` `gpgl`,
//! `carriages` 2 and `gpgl` `{ step_um, speed_levels }`, a Cut and a Draw whose Carriage is
//! picked Tool 1. The damaged one holds Carriages 0 and an unknown Carriage `tool_3`, each read
//! as its default with a notice and not rewritten. `CURVYO_WRITE_FIXTURES=1` rewrites them (run
//! with `--test plotter_page_format_v90` only).

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::path::PathBuf;

use curvyo_document_core::Point;
use curvyo_document_core::{CURRENT_FORMAT_VERSION, Document, NodeId, Page, unpack};
use curvyo_editor_wasm::{Session, Tool};
use serde_json::Value;

const PLOTTER: &str = "curvyo.cutter";
const CAMEO: &str = "Silhouette Cameo 4";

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

/// The manufacturing and page of the Cameo 4 page.
fn cameo(d: &Document) -> (NodeId, Page) {
    d.manufacturings()
        .into_iter()
        .filter(|m| m.process == PLOTTER)
        .find(|m| m.profile.as_ref().is_some_and(|p| p["name"] == CAMEO))
        .map(|m| (m.id, m.page.unwrap()))
        .unwrap()
}

fn row(view: &Value, name: &str) -> Value {
    view["operations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == name)
        .unwrap()
        .clone()
}

/// The v86 golden and a Cameo 4 page with a Cut and a Draw, the Draw picked into Tool 1.
fn build_v90() -> Vec<u8> {
    let bytes = std::fs::read(fixture_path("plotter_page_v86.curvyo")).unwrap();
    let mut s = Session::open(90, &bytes).unwrap();
    s.resize_viewport(1600.0, 1000.0);
    s.add_page_of_kind(PLOTTER, None).unwrap();
    assert!(s.pick_plotter_profile(curvyo_cutter_core::SILHOUETTE_CAMEO_4.id));
    let (_, page) = cameo(&unpack(98, &s.pack("0.1.0").unwrap()).unwrap());
    let o = page.origin;
    for (x, kind) in [(20.0, "cut"), (80.0, "draw")] {
        s.set_tool(Tool::Rectangle);
        s.pointer_down(Point::new(o.x + x, o.y + 20.0), false);
        s.pointer_up(Point::new(o.x + x + 40.0, o.y + 60.0), false, false);
        s.press_plotter_kind(kind, false).unwrap();
    }
    let view: Value = serde_json::from_str(&s.plotter_view_json()).unwrap();
    let draw: NodeId = serde_json::from_value(row(&view, "Draw 1")["id"].clone()).unwrap();
    assert_eq!(s.edit_plotter_setting(draw, "carriage", "tool_1"), Ok(true));
    s.pack("0.1.0").unwrap()
}

/// The v90 golden with Carriages 0 in the Cameo 4 copy and the Draw's Carriage `tool_3`.
fn build_v90_damaged() -> Vec<u8> {
    use curvyo_document_core::{PageAnchor, PageContents, PageCorner, ProfileChange};
    let d = unpack(91, &read_or_write("plotter_page_v90.curvyo", build_v90)).unwrap();
    let (m, page) = cameo(&d);
    let snapshot = d.manufacturings().into_iter().find(|x| x.id == m).unwrap();
    let mut copy = snapshot.profile.unwrap();
    copy.insert("carriages".into(), serde_json::json!(0));
    d.set_manufacturing_profile(
        m,
        &copy,
        page.size,
        PageAnchor::Corner(PageCorner::default()),
        ProfileChange::Reset,
        &PageContents::default(),
    )
    .unwrap();
    let draw = d
        .operations(m)
        .unwrap()
        .into_iter()
        .find(|op| op.kind.as_deref() == Some("draw"))
        .unwrap();
    let mut options = draw.options.unwrap().as_object().unwrap().clone();
    options.insert("carriage".into(), serde_json::json!("tool_3"));
    d.write_operation_options(draw.id, &options).unwrap();
    curvyo_document_core::pack(&d, "0.1.0").unwrap()
}

fn opened(bytes: &[u8]) -> (Session, Value) {
    let mut s = Session::open(92, bytes).unwrap();
    let (_, page) = cameo(&unpack(93, bytes).unwrap());
    assert!(s.activate_page(&page.id));
    let view: Value = serde_json::from_str(&s.plotter_view_json()).unwrap();
    (s, view)
}

#[test]
fn c74_the_v90_golden_reads_back_its_cameo_page_and_carriages() {
    const { assert!(CURRENT_FORMAT_VERSION >= 95) };
    let bytes = read_or_write("plotter_page_v90.curvyo", build_v90);
    assert_eq!(read_manifest(&bytes)["format_version"], 90);
    let (s, view) = opened(&bytes);
    assert_eq!(view["machineLine"], "Silhouette Cameo 4 · GPGL");
    assert_eq!(view["notice"], Value::Null);
    let draw = row(&view, "Draw 1");
    assert_eq!(draw["numbers"]["carriage"]["value"], "tool_1");
    assert_eq!(
        row(&view, "Cut 1")["numbers"]["carriage"]["value"],
        "tool_1"
    );
    let d = unpack(94, &bytes).unwrap();
    let (m, _) = cameo(&d);
    let copy = d
        .manufacturings()
        .into_iter()
        .find(|x| x.id == m)
        .unwrap()
        .profile
        .unwrap();
    assert_eq!(copy["output_format"], "gpgl");
    assert_eq!(copy["carriages"], 2);
    assert_eq!(copy["gpgl"]["step_um"], 50);
    assert_eq!(copy["gpgl"]["speed_levels"], 10);
    let again = unpack(95, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        again.manufacturings(),
        d.manufacturings(),
        "nothing rewritten"
    );
    assert_eq!(again.operations(m).unwrap(), d.operations(m).unwrap());
}

#[test]
fn c74_the_damaged_v90_golden_reads_the_carriage_defaults_with_a_notice() {
    let bytes = read_or_write("plotter_page_damaged_v90.curvyo", build_v90_damaged);
    let (s, view) = opened(&bytes);
    assert_eq!(
        view["notice"],
        "Some stored values could not be read and show their defaults."
    );
    // Carriages 0 reads as the Cameo 4's 2; Carriage tool_3 as the Draw's Tool 2.
    assert_eq!(
        row(&view, "Draw 1")["numbers"]["carriage"]["value"],
        "tool_2"
    );
    let d = unpack(96, &bytes).unwrap();
    let (m, _) = cameo(&d);
    let again = unpack(97, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(again.operations(m).unwrap(), d.operations(m).unwrap());
    assert_eq!(
        again.manufacturings(),
        d.manufacturings(),
        "nothing rewritten"
    );
}

#[test]
fn a_build_of_format_89_refuses_the_v90_goldens() {
    for name in ["plotter_page_v90.curvyo", "plotter_page_damaged_v90.curvyo"] {
        let bytes = std::fs::read(fixture_path(name)).unwrap();
        let version = read_manifest(&bytes)["format_version"].as_u64().unwrap();
        assert!(version > 89, "{name}: {version}");
    }
}
