//! Format 100 of `specs/0161-cnc-output` (slice 11, criteria 129 and 130, `adrs.md` CN48):
//! `cnc_page_v100.curvyo` is the v92 golden and a third CNC page on the Generic GRBL router with
//! Stock on (the default 200 x 150 x 10 mm board, Into the bed 0.3 mm) and a Profile Outside
//! cutting through within the allowance (Depth 10.3 mm); its register `x.curvyo.cnc.stock`. Its
//! damaged variant holds Thickness 0 and a stock outside the work area, read as the default
//! stock with a notice and not rewritten. `CURVYO_WRITE_FIXTURES=1` rewrites the two v100
//! goldens.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::path::PathBuf;

use curvyo_document_core::{CURRENT_FORMAT_VERSION, Document, Point, unpack};
use curvyo_editor_wasm::{Session, Tool};
use serde_json::{Value, json};

const CNC: &str = "curvyo.cnc";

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

/// The manufacturing of the page with stock (the third CNC page).
fn stock_page(d: &Document) -> curvyo_document_core::ManufacturingSnapshot {
    d.manufacturings()
        .into_iter()
        .filter(|m| m.process == CNC)
        .nth(2)
        .unwrap()
}

/// The v92 golden and a page with the default stock and a Profile Outside 10.3 mm deep.
fn build_v100() -> Vec<u8> {
    let bytes = std::fs::read(fixture_path("cnc_page_v92.curvyo")).unwrap();
    let mut s = Session::open(100, &bytes).unwrap();
    s.resize_viewport(1600.0, 1000.0);
    s.add_page_of_kind(CNC, None).unwrap();
    let page = stock_page(&unpack(101, &s.pack("0.1.0").unwrap()).unwrap())
        .page
        .unwrap();
    let o = page.origin;
    s.set_tool(Tool::Rectangle);
    s.pointer_down(Point::new(o.x + 20.0, o.y + 200.0), false);
    s.pointer_up(Point::new(o.x + 70.0, o.y + 230.0), false, false);
    let op = s.press_cnc_profile("outside", false).unwrap();
    assert!(s.set_cnc_stock(true));
    assert_eq!(s.edit_cnc_setting(op, "depth_mm", "10.3"), Ok(true));
    s.pack("0.1.0").unwrap()
}

/// The v100 golden with Thickness 0 and the stock moved past the work area's right edge.
fn build_v100_damaged() -> Vec<u8> {
    let d = unpack(102, &read_or_write("cnc_page_v100.curvyo", build_v100)).unwrap();
    let m = stock_page(&d);
    let mut stock = m.process_values["x.curvyo.cnc.stock"].clone();
    stock["thickness_mm"] = json!(0);
    stock["x_mm"] = json!(250);
    assert!(
        d.set_process_register(m.id, "stock", Some(&stock), "edit_cnc_stock")
            .unwrap()
    );
    curvyo_document_core::pack(&d, "0.1.0").unwrap()
}

fn opened(bytes: &[u8]) -> (Session, Value) {
    let mut s = Session::open(103, bytes).unwrap();
    let page = stock_page(&unpack(104, bytes).unwrap()).page.unwrap();
    assert!(s.activate_page(&page.id));
    let view: Value = serde_json::from_str(&s.cnc_view_json()).unwrap();
    (s, view)
}

fn picker_stock(s: &Session) -> Value {
    let picker: Value = serde_json::from_str(&s.machine_picker_json()).unwrap();
    picker["cncStock"].clone()
}

#[test]
fn c130_the_v100_golden_reads_back_its_stock() {
    const { assert!(CURRENT_FORMAT_VERSION >= 100) };
    let bytes = read_or_write("cnc_page_v100.curvyo", build_v100);
    assert_eq!(read_manifest(&bytes)["format_version"], 100);
    let d = unpack(105, &bytes).unwrap();
    assert_eq!(
        stock_page(&d).process_values["x.curvyo.cnc.stock"],
        json!({"width_mm": 200.0, "length_mm": 150.0, "thickness_mm": 10.0, "x_mm": 0.0, "y_mm": 0.0, "into_bed_mm": 0.3})
    );
    let (s, view) = opened(&bytes);
    assert_eq!(picker_stock(&s)["on"], true);
    assert_eq!(view["notice"], Value::Null);
    assert_eq!(
        view["exportAllowed"], true,
        "a through-cut within the allowance"
    );
    let again = unpack(106, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(again.manufacturings(), d.manufacturings());
}

#[test]
fn c130_the_damaged_v100_golden_reads_the_default_stock_with_a_notice() {
    let bytes = read_or_write("cnc_page_damaged_v100.curvyo", build_v100_damaged);
    let (s, view) = opened(&bytes);
    assert_eq!(
        view["notice"],
        "Some stored values could not be read and show their defaults."
    );
    let fields = picker_stock(&s)["fields"].clone();
    let value = |key: &str| {
        fields
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["key"] == key)
            .unwrap()["value"]
            .clone()
    };
    assert_eq!((value("thickness"), value("x")), (json!(10.0), json!(0.0)));
    let again = unpack(107, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        again.manufacturings(),
        unpack(108, &bytes).unwrap().manufacturings(),
        "nothing rewritten on read"
    );
}

#[test]
fn a_build_of_format_99_refuses_the_v100_goldens() {
    for name in ["cnc_page_v100.curvyo", "cnc_page_damaged_v100.curvyo"] {
        let bytes = std::fs::read(fixture_path(name)).unwrap();
        let version = read_manifest(&bytes)["format_version"].as_u64().unwrap();
        assert!(version > 99, "{name}: {version}");
    }
}

/// Criterion 129 (the guard): every CNC page of every earlier golden exports the same G-code with
/// the default stock switched on.
#[test]
fn c129_every_earlier_golden_exports_the_same_gcode_with_stock_on() {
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
        let ids: Vec<String> = unpack(109, &bytes)
            .unwrap()
            .manufacturings()
            .into_iter()
            .filter(|m| m.process == CNC)
            .map(|m| m.page.unwrap().id)
            .collect();
        for id in ids {
            let mut s = Session::open(110, &bytes).unwrap();
            assert!(s.activate_page(&id));
            let off = s.cnc_export().map(|e| e.bytes);
            assert!(s.set_cnc_stock(true));
            let on = s.cnc_export().map(|e| e.bytes);
            assert_eq!(on, off, "{name} {id}");
            pages += usize::from(off.is_some());
        }
    }
    assert!(pages >= 6, "{pages} pages exported");
}
