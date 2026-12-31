//! The project-file feature `cnc.stock_object` v1 (`specs/5mrn-cnc-stock-on-canvas` criteria 6,
//! 10 and 11, `adrs.md` ST3): `cnc_stock_object_v1.curvyo` is one CNC page with a Profile Outside
//! on a 40 x 30 mm part and a 200 x 150 mm rectangle converted to the stock, turned 30 degrees,
//! Thickness 18 mm. Its damaged variant holds Thickness 0 on that stock (read as 10 mm with a
//! notice) and a second CNC page whose register names a node that is gone (read as no stock). An
//! older build opens the file without the register: no stock, nothing cut differently.
//! `CURVYO_WRITE_FIXTURES=1` rewrites the two goldens.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::many_single_char_names,
    missing_docs
)]

use std::path::PathBuf;

use curvyo_document_core::{Angle, Document, NodeId, Point, pack, unpack};
use curvyo_editor_wasm::{RowPress, Session, Tool};
use serde_json::{Value, json};

const CNC: &str = "curvyo.cnc";
const KEY: &str = "x.curvyo.cnc.stock_object";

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

/// A rectangle drawn with the Rectangle tool from work point `a` to `b` on the active page.
fn draw_rect(s: &mut Session, a: (f64, f64), b: (f64, f64)) {
    let page = s.active_page();
    let (o, h) = (page.origin, page.size.height.as_mm());
    s.set_tool(Tool::Rectangle);
    s.pointer_down(Point::new(o.x + a.0, o.y + h - a.1), false);
    s.pointer_up(Point::new(o.x + b.0, o.y + h - b.1), false, false);
    s.set_tool(Tool::Select);
}

/// One CNC page: a Profile part and a turned stock, Thickness 18.
fn build_v1() -> Vec<u8> {
    let mut s = Session::new(520);
    s.resize_viewport(1600.0, 1000.0);
    s.add_page_of_kind(CNC, None).unwrap();
    draw_rect(&mut s, (80.0, 60.0), (120.0, 90.0));
    s.press_cnc_profile("outside", false).unwrap();
    draw_rect(&mut s, (60.0, 20.0), (260.0, 170.0));
    assert_eq!(s.stock_toggle_code(), "off");
    assert!(s.toggle_stock());
    assert_eq!(s.edit_stock_thickness("18"), Ok(true));
    // Turned 30 degrees about its centre.
    let d = unpack(521, &s.pack("0.1.0").unwrap()).unwrap();
    let node = stock_node(&d, 0).unwrap();
    let board = d.object(node).unwrap();
    let (lo, hi) = curvyo_ui_core::object_bounds(&board);
    let centre = Point::new(f64::midpoint(lo.x, hi.x), f64::midpoint(lo.y, hi.y));
    d.rotate_object(&board.rotated(
        centre,
        Angle::from_radians(30_f64 * (core::f64::consts::PI / 180.0)),
    ))
    .unwrap();
    pack(&d, "0.1.0").unwrap()
}

/// The v1 golden with Thickness 0 on its stock and a second CNC page naming a gone node.
fn build_v1_damaged() -> Vec<u8> {
    let bytes = read_or_write("cnc_stock_object_v1.curvyo", build_v1);
    let mut s = Session::open(522, &bytes).unwrap();
    s.add_page_of_kind(CNC, None).unwrap();
    let d = unpack(523, &s.pack("0.1.0").unwrap()).unwrap();
    let pages = cnc_pages(&d);
    let mut first = pages[0].process_values[KEY].clone();
    first["thickness_mm"] = json!(0);
    d.set_process_register(
        pages[0].id,
        "stock_object",
        Some(&first),
        "edit_stock_thickness",
    )
    .unwrap();
    d.set_process_register(
        pages[1].id,
        "stock_object",
        Some(&json!({"node": "1:999999"})),
        "convert_to_stock",
    )
    .unwrap();
    pack(&d, "0.1.0").unwrap()
}

fn stock_node(d: &Document, page: usize) -> Option<NodeId> {
    cnc_pages(d)[page].process_values.get(KEY)?["node"]
        .as_str()
        .and_then(NodeId::from_text)
}

/// The file opened on its CNC page `page`: the session and the page's view.
fn opened(bytes: &[u8], page: usize) -> (Session, Value) {
    let mut s = Session::open(524, bytes).unwrap();
    let id = cnc_pages(&unpack(525, bytes).unwrap())[page]
        .page
        .clone()
        .unwrap()
        .id;
    assert!(s.activate_page(&id));
    let view: Value = serde_json::from_str(&s.cnc_view_json()).unwrap();
    (s, view)
}

fn label(s: &Session) -> Option<String> {
    s.fixture_labels()
        .into_iter()
        .find(|l| l.kind == "stock")
        .map(|l| l.text)
}

#[test]
fn c10_the_feature_golden_reads_back_its_turned_stock() {
    let bytes = read_or_write("cnc_stock_object_v1.curvyo", build_v1);
    let manifest = read_manifest(&bytes);
    assert_eq!(manifest["format_version"], 110, "the format stays frozen");
    assert_eq!(
        manifest["features"]["cnc.stock_object"],
        json!({"v": 1, "level": "optional", "since": "0.1.0"})
    );
    let d = unpack(526, &bytes).unwrap();
    assert_eq!(cnc_pages(&d)[0].process_values[KEY]["thickness_mm"], 18.0);
    let (mut s, view) = opened(&bytes, 0);
    s.resize_viewport(1600.0, 1000.0);
    assert_eq!(view["notice"], Value::Null);
    assert_eq!(view["exportAllowed"], true);
    let node = stock_node(&d, 0).unwrap();
    assert_eq!(s.stock_object_ids(), [node]);
    let _ = s.press_layer_row(&serde_json::to_string(&node).unwrap(), RowPress::Plain);
    assert_eq!(s.stock_toggle_code(), "pressed");
    let block: Value = serde_json::from_str(&s.stock_style_json()).unwrap();
    assert_eq!(block["thickness"], 18.0);
    let again = unpack(527, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(again.manufacturings(), d.manufacturings());
}

#[test]
fn c10_the_damaged_golden_reads_10_mm_with_a_notice_and_a_gone_node_as_no_stock() {
    let bytes = read_or_write("cnc_stock_object_damaged_v1.curvyo", build_v1_damaged);
    let (s, view) = opened(&bytes, 0);
    assert_eq!(
        view["notice"],
        "Stock thickness was out of range. It is now 10 mm."
    );
    assert_eq!(s.stock_object_ids().len(), 1, "the gone node is no stock");
    let (s, view) = opened(&bytes, 1);
    assert_eq!(view["notice"], Value::Null);
    assert_eq!(label(&s), None);
    // Nothing is rewritten on read.
    let again = unpack(528, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        again.manufacturings(),
        unpack(529, &bytes).unwrap().manufacturings()
    );
}

#[test]
fn c10_c11_an_older_reading_has_no_stock_and_cuts_the_same() {
    let bytes = std::fs::read(fixture_path("cnc_stock_object_v1.curvyo")).unwrap();
    let (s, _) = opened(&bytes, 0);
    let with = s.cnc_export().unwrap().bytes;
    // An older build ignores the register it does not know.
    let d = unpack(530, &bytes).unwrap();
    let m = &cnc_pages(&d)[0];
    d.set_process_register(m.id, "stock_object", None, "release_stock")
        .unwrap();
    let older = pack(&d, "0.1.0").unwrap();
    assert!(
        read_manifest(&older)["features"]
            .get("cnc.stock_object")
            .is_none()
    );
    let (s, _) = opened(&older, 0);
    assert_eq!(s.stock_object_ids(), Vec::<NodeId>::new());
    assert_eq!(
        s.cnc_export().unwrap().bytes,
        with,
        "nothing cut differently"
    );
}

/// Criterion 6 (and 11's guard): every CNC page of every earlier golden exports the same G-code
/// with the default 200 x 150 board converted from a rectangle at the page's front-left corner.
#[test]
fn c6_every_earlier_golden_exports_the_same_gcode_with_a_converted_stock() {
    let mut pages = 0;
    for name in [
        "cnc_page_v74",
        "cnc_page_v78",
        "cnc_page_v81",
        "cnc_page_v87",
        "cnc_page_v88",
        "cnc_page_v92",
    ] {
        let bytes = std::fs::read(fixture_path(&format!("{name}.curvyo"))).unwrap();
        for m in cnc_pages(&unpack(531, &bytes).unwrap()) {
            let id = m.page.unwrap().id;
            let mut s = Session::open(532, &bytes).unwrap();
            s.resize_viewport(1600.0, 1000.0);
            assert!(s.activate_page(&id));
            let without = s.cnc_export().map(|e| e.bytes);
            draw_rect(&mut s, (0.0, 0.0), (200.0, 150.0));
            assert!(s.toggle_stock(), "{name} {id}");
            assert_eq!(s.cnc_export().map(|e| e.bytes), without, "{name} {id}");
            pages += usize::from(without.is_some());
        }
    }
    assert!(pages >= 6, "{pages} pages exported");
}
