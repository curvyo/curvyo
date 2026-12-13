//! Format 100 of `specs/0161-cnc-output` (slice 11): `cnc_page_v100.curvyo` is the v92 golden and a
//! third CNC page on the Generic GRBL router with the old Stock record `x.curvyo.cnc.stock` on (the
//! default 200 x 150 x 10 mm board, Into the bed 0.3 mm) and a Profile Outside cutting through
//! within the allowance (Depth 10.3 mm). Its damaged variant holds Thickness 0 and a board outside
//! the work area. Since `specs/5mrn-cnc-stock-on-canvas` (criterion 10, `adrs.md` ST4) both are the
//! input of the open-time migration to a stock object; no build writes them any more, so this
//! test only reads them.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::path::PathBuf;

use curvyo_document_core::{Direction, Document, NodeId, ObjectSnapshot, unpack};
use curvyo_editor_wasm::Session;
use serde_json::{Value, json};

const CNC: &str = "curvyo.cnc";
const OLD: &str = "x.curvyo.cnc.stock";
const NEW: &str = "x.curvyo.cnc.stock_object";

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name),
    )
    .unwrap()
}

/// `manufacturings` without the old stock record and the stock object register: what the other
/// CNC goldens compare after an open, since the open converts the old record
/// (`specs/5mrn-cnc-stock-on-canvas` ST4) and leaves everything else as it was.
pub(crate) fn but_stock(
    mut manufacturings: Vec<curvyo_document_core::ManufacturingSnapshot>,
) -> Vec<curvyo_document_core::ManufacturingSnapshot> {
    for m in &mut manufacturings {
        m.process_values.remove(OLD);
        m.process_values.remove(NEW);
    }
    manufacturings
}

fn read_manifest(bytes: &[u8]) -> Value {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    serde_json::from_reader(zip.by_name("manifest.json").unwrap()).unwrap()
}

/// The manufacturing of the page with stock (the third CNC page).
fn stock_page(d: &Document) -> curvyo_document_core::ManufacturingSnapshot {
    d.manufacturings()
        .into_iter()
        .filter(|m| m.process == CNC)
        .nth(2)
        .unwrap()
}

/// The file opened, its stock page active: the session, the saved document and the page's view.
fn opened(bytes: &[u8]) -> (Session, Document, Value) {
    let mut s = Session::open(103, bytes).unwrap();
    let saved = unpack(104, &s.pack("0.1.0").unwrap()).unwrap();
    let page = stock_page(&saved).page.unwrap();
    assert!(s.activate_page(&page.id));
    let view: Value = serde_json::from_str(&s.cnc_view_json()).unwrap();
    (s, saved, view)
}

/// The migrated stock object's corners in work mm (front-left, back-right) and its register.
fn migrated(d: &Document) -> ((f64, f64), (f64, f64), Value) {
    let m = stock_page(d);
    assert!(
        !m.process_values.contains_key(OLD),
        "the old key is removed"
    );
    let register = m.process_values[NEW].clone();
    let node = NodeId::from_text(register["node"].as_str().unwrap()).unwrap();
    let page = m.page.unwrap();
    let (o, h) = (page.origin, page.size.height.as_mm());
    let ObjectSnapshot::Primitive(rect) = d.object(node).expect("a live object") else {
        panic!("a rectangle")
    };
    let (lo, hi) = curvyo_ui_core::object_bounds(&ObjectSnapshot::Primitive(rect));
    let work = |x: f64, y: f64| (round(x - o.x), round(o.y + h - y));
    (work(lo.x, hi.y), work(hi.x, lo.y), register)
}

fn round(v: f64) -> f64 {
    (v * 1_000.0).round() / 1_000.0
}

#[test]
fn c10_the_v100_golden_opens_as_a_rectangle_stock_object() {
    let bytes = fixture("cnc_page_v100.curvyo");
    assert_eq!(read_manifest(&bytes)["format_version"], 100);
    let d = unpack(105, &bytes).unwrap();
    assert_eq!(
        stock_page(&d).process_values[OLD],
        json!({"width_mm": 200.0, "length_mm": 150.0, "thickness_mm": 10.0, "x_mm": 0.0, "y_mm": 0.0, "into_bed_mm": 0.3})
    );
    let (mut s, saved, view) = opened(&bytes);
    let (front_left, back_right, register) = migrated(&saved);
    assert_eq!((front_left, back_right), ((0.0, 0.0), (200.0, 150.0)));
    assert_eq!(register.get("thickness_mm"), None, "the default 10 mm");
    // The page reads as before: the through-cut stays within the allowance.
    assert_eq!(view["notice"], Value::Null);
    assert_eq!(view["exportAllowed"], true);
    // The migration is no step.
    assert_eq!(s.history_target_name(Direction::Undo), None);
}

#[test]
fn c10_the_damaged_v100_golden_opens_as_the_default_board() {
    let (_, saved, _) = opened(&fixture("cnc_page_damaged_v100.curvyo"));
    let (front_left, back_right, register) = migrated(&saved);
    assert_eq!((front_left, back_right), ((0.0, 0.0), (200.0, 150.0)));
    assert_eq!(register.get("thickness_mm"), None);
}

#[test]
fn a_build_of_format_99_refuses_the_v100_goldens() {
    for name in ["cnc_page_v100.curvyo", "cnc_page_damaged_v100.curvyo"] {
        let version = read_manifest(&fixture(name))["format_version"]
            .as_u64()
            .unwrap();
        assert!(version > 99, "{name}: {version}");
    }
}

/// Review 5: a page that holds both the old record and a stock object (an older build wrote the
/// old one back) opens with the stock object as it was, the old record dropped, and clean.
#[test]
fn review5_both_records_open_as_the_stock_object_without_the_old_one_and_clean() {
    let (_, saved, _) = opened(&fixture("cnc_page_v100.curvyo"));
    let before = migrated(&saved);
    let old = json!({"width_mm": 100.0, "length_mm": 50.0, "thickness_mm": 12.0, "x_mm": 5.0, "y_mm": 5.0, "into_bed_mm": 0.3});
    saved
        .set_process_register(stock_page(&saved).id, "stock", Some(&old), "x")
        .unwrap();
    let both = curvyo_document_core::pack(&saved, "0.1.0").unwrap();
    let again = Session::open(107, &both).unwrap();
    assert!(!again.is_dirty(), "the open leaves the project clean");
    let reopened = unpack(108, &again.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(migrated(&reopened), before, "the stock object as it was");
}

/// Review 5: Release, save and open again: no stock comes back from an old record.
#[test]
fn review5_a_released_stock_stays_released_after_save_and_open() {
    let (mut s, saved, _) = opened(&fixture("cnc_page_v100.curvyo"));
    let node = NodeId::from_text(
        stock_page(&saved).process_values[NEW]["node"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    s.set_tool(curvyo_editor_wasm::Tool::Select);
    let _ = s.press_layer_row(
        &serde_json::to_string(&node).unwrap(),
        curvyo_editor_wasm::RowPress::Plain,
    );
    assert_eq!(s.stock_toggle_code(), "pressed");
    assert!(s.toggle_stock());
    let bytes = s.pack("0.1.0").unwrap();
    let again = Session::open(109, &bytes).unwrap();
    assert!(
        again.stock_object_ids().is_empty(),
        "no stock after the open"
    );
    let d = unpack(110, &again.pack("0.1.0").unwrap()).unwrap();
    let m = stock_page(&d);
    assert!(!m.process_values.contains_key(OLD) && !m.process_values.contains_key(NEW));
}
