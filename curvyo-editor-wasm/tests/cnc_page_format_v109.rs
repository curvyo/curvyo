//! Format 109 of `specs/0161-cnc-output` slices 13 and 14 (criteria 145, 148, 150, `adrs.md`
//! CN56): `cnc_page_v109.curvyo` is the v108 golden and one CNC page with four Pockets of 30 x
//! 20 mm: Rings with Offset -1 mm, Adaptive at 20 % with Leave 0.2 mm and Offset -0.5 mm, Plunge Staggered at 80 %
//! without Finish, Plunge with Offset +1 mm. Its damaged variant holds `clearing: "spiral"` and
//! `offset_mm: 99` on the first Pocket: read as Rings and 0 with a notice and not rewritten. A
//! v108 file opens with Rings, exports the G-code of `cnc_page_v108_export.nc` and is not
//! rewritten. `cnc_page_v109_pockets.nc` is the Pockets page's G-code as the native build writes
//! it; `frontend/tests/cncWasm.test.ts` compares the wasm build's bytes with it (CN52).
//! The same format 109 (still unreleased) holds the operations of
//! `specs/bn46-cnc-flat-and-round-operations`: a further page "CNC 13" with a Face of shapes, a
//! Face of the work area, a Bore, a Chamfer and a Dogbone slot, and in the damaged variant each
//! kind's out-of-range or unknown values (criteria 14, 24, 31, 40).
//! `CURVYO_WRITE_FIXTURES=1` rewrites the goldens.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use crate::cnc_page_format_v100::but_stock;
use std::path::PathBuf;

use curvyo_document_core::{CURRENT_FORMAT_VERSION, Document, NodeId, Point, unpack};
use curvyo_editor_wasm::{Session, Tool};
use serde_json::{Value, json};

const CNC: &str = "curvyo.cnc";
/// The page of the four Pockets: after the eleven pages of the v108 golden.
const POCKET_PAGE: usize = 11;
/// That page's name.
const POCKET_PAGE_NAME: &str = "CNC 12";
/// The page of the bn46 operations: after the Pockets page.
const FLAT_PAGE: usize = 12;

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

/// The fields each Pocket gets, in order.
const POCKETS: [&[(&str, &str)]; 4] = [
    &[("offset_mm", "-1")],
    &[
        ("clearing", "adaptive"),
        ("engagement_percent", "20"),
        ("leave_mm", "0.2"),
        ("offset_mm", "-0.5"),
    ],
    &[
        ("clearing", "plunge"),
        ("pattern", "staggered"),
        ("spacing_percent", "80"),
        ("finish", "false"),
    ],
    &[("clearing", "plunge"), ("offset_mm", "1")],
];

/// The v108 golden and a page of four Pockets.
fn build_v109() -> Vec<u8> {
    let bytes = std::fs::read(fixture_path("cnc_page_v108.curvyo")).unwrap();
    let mut s = Session::open(109, &bytes).unwrap();
    s.resize_viewport(1600.0, 1000.0);
    s.add_page_of_kind(CNC, None).unwrap();
    let d = unpack(110, &s.pack("0.1.0").unwrap()).unwrap();
    let o = cnc_pages(&d)[POCKET_PAGE].page.as_ref().unwrap().origin;
    for (n, fields) in POCKETS.iter().enumerate() {
        let y = o.y + 20.0 + 40.0 * f64::from(u8::try_from(n).unwrap());
        s.set_tool(Tool::Rectangle);
        s.pointer_down(Point::new(o.x + 20.0, y), false);
        s.pointer_up(Point::new(o.x + 50.0, y + 20.0), false, false);
        let id: NodeId = s.press_cnc_profile("pocket", true).unwrap();
        for (field, text) in *fields {
            assert_eq!(s.edit_cnc_setting(id, field, text), Ok(true), "{field}");
        }
    }
    add_flat_page(&mut s);
    s.pack("0.1.0").unwrap()
}

/// The page of the bn46 kinds: a Face of a 30 x 20 mm shape, a Face of the work area, a Bore of
/// a 20 mm circle, a Chamfer and a Dogbone slot.
fn add_flat_page(s: &mut Session) {
    s.add_page_of_kind(CNC, None).unwrap();
    let d = unpack(210, &s.pack("0.1.0").unwrap()).unwrap();
    let o = cnc_pages(&d)[FLAT_PAGE].page.as_ref().unwrap().origin;
    let draw = |s: &mut Session, tool: Tool, from: (f64, f64), to: (f64, f64)| {
        s.set_tool(tool);
        s.pointer_down(Point::new(o.x + from.0, o.y + from.1), false);
        s.pointer_up(Point::new(o.x + to.0, o.y + to.1), false, false);
    };
    draw(s, Tool::Rectangle, (20.0, 20.0), (50.0, 40.0));
    s.press_cnc_profile("face", true).unwrap();
    draw(s, Tool::Ellipse, (70.0, 20.0), (90.0, 40.0));
    s.press_cnc_profile("bore", true).unwrap();
    draw(s, Tool::Rectangle, (20.0, 60.0), (50.0, 80.0));
    s.press_cnc_profile("chamfer", true).unwrap();
    draw(s, Tool::Rectangle, (70.0, 60.0), (100.0, 66.0));
    let slot = s.press_cnc_profile("dogbone", true).unwrap();
    assert_eq!(s.edit_cnc_setting(slot, "style", "side"), Ok(true));
    s.set_tool(Tool::Select);
    s.escape();
    s.press_cnc_profile("face", true).unwrap();
}

/// The first operation of kind `kind` on page `at` of `d` with `fields` of its options replaced.
fn damage(d: &Document, at: usize, kind: &str, fields: &[(&str, Value)]) {
    damage_nth(d, at, (kind, 0), fields);
}

/// The `n`th operation of kind `kind` on page `at` of `d` with `fields` of its options replaced.
fn damage_nth(d: &Document, at: usize, (kind, n): (&str, usize), fields: &[(&str, Value)]) {
    let m = cnc_pages(d)[at].id;
    let ops = d.operations(m).unwrap();
    let op = ops
        .iter()
        .filter(|o| o.kind.as_deref() == Some(kind))
        .nth(n)
        .unwrap();
    let mut options = op.options.clone().unwrap().as_object().unwrap().clone();
    for (key, value) in fields {
        options.insert((*key).into(), value.clone());
    }
    d.write_operation_options(op.id, &options).unwrap();
}

/// The v109 golden with `clearing: "spiral"` and `offset_mm: 99` on the first Pocket.
fn build_v109_damaged() -> Vec<u8> {
    let d = unpack(111, &read_or_write("cnc_page_v109.curvyo", build_v109)).unwrap();
    let m = cnc_pages(&d)[POCKET_PAGE].id;
    let first = &d.operations(m).unwrap()[0];
    let mut options = first.options.clone().unwrap().as_object().unwrap().clone();
    options.insert("clearing".into(), json!("spiral"));
    options.insert("offset_mm".into(), json!(99));
    d.write_operation_options(first.id, &options).unwrap();
    damage(
        &d,
        FLAT_PAGE,
        "face",
        &[
            ("step_over_pct", json!(0)),
            ("ramp_angle_deg", json!(0)),
            ("area", json!("everywhere")),
        ],
    );
    // The member-less Face of the work area: a stored area it cannot read is Shapes.
    damage_nth(&d, FLAT_PAGE, ("face", 1), &[("area", json!("everywhere"))]);
    damage(
        &d,
        FLAT_PAGE,
        "bore",
        &[("leave_mm", json!(5)), ("entry", json!("spiral"))],
    );
    damage(
        &d,
        FLAT_PAGE,
        "chamfer",
        &[("width_mm", json!(0)), ("side", json!("sideways"))],
    );
    damage(
        &d,
        FLAT_PAGE,
        "dogbone",
        &[("ramp_angle_deg", json!(0)), ("style", json!("wavy"))],
    );
    curvyo_document_core::pack(&d, "0.1.0").unwrap()
}

fn opened(bytes: &[u8]) -> (Session, Value) {
    let mut s = Session::open(112, bytes).unwrap();
    let d = unpack(113, bytes).unwrap();
    let page = cnc_pages(&d)[POCKET_PAGE].page.clone().unwrap();
    assert!(s.activate_page(&page.id));
    let view: Value = serde_json::from_str(&s.cnc_view_json()).unwrap();
    (s, view)
}

fn line3(view: &Value) -> Vec<String> {
    view["operations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["line3"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn c145_c150_the_v109_golden_reads_back_every_clearing_and_offset() {
    const { assert!(CURRENT_FORMAT_VERSION >= 109) };
    let bytes = read_or_write("cnc_page_v109.curvyo", build_v109);
    assert_eq!(read_manifest(&bytes)["format_version"], 109);
    let (s, view) = opened(&bytes);
    assert_eq!(
        line3(&view),
        [
            "Ø 3.175 mm, 3 mm deep, 3 levels, 40 %, offset \u{2212}1 mm",
            "Ø 3.175 mm, 3 mm deep, Adaptive 20 %, leave 0.2 mm, offset \u{2212}0.5 mm",
            "Ø 3.175 mm, 3 mm deep, Plunge 80 %",
            "Ø 3.175 mm, 3 mm deep, Plunge 90 %, finish, offset 1 mm",
        ]
    );
    let numbers = &view["operations"][2]["numbers"];
    assert_eq!(numbers["pattern"], "staggered");
    assert_eq!(numbers["finish"], false);
    assert_eq!(view["notice"], Value::Null);
    let notes = view["notes"].as_array().unwrap();
    assert_eq!(notes.len(), 2, "{notes:?}");
    assert!(notes[0].as_str().unwrap().starts_with("Pocket 3: Plunge, "));
    let text = String::from_utf8(s.cnc_export().unwrap().bytes).unwrap();
    assert!(!text.contains("G8"), "no canned cycle");
    let again = unpack(114, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        but_stock(again.manufacturings()),
        but_stock(unpack(115, &bytes).unwrap().manufacturings())
    );
}

#[test]
fn c145_the_damaged_v109_golden_reads_rings_and_offset_0_with_a_notice() {
    let bytes = read_or_write("cnc_page_damaged_v109.curvyo", build_v109_damaged);
    let (s, view) = opened(&bytes);
    assert_eq!(
        view["notice"],
        "Some stored values could not be read and show their defaults."
    );
    assert_eq!(line3(&view)[0], "Ø 3.175 mm, 3 mm deep, 3 levels, 40 %");
    let again = unpack(116, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        but_stock(again.manufacturings()),
        but_stock(unpack(117, &bytes).unwrap().manufacturings()),
        "nothing rewritten on read"
    );
}

#[test]
fn c148_a_v108_file_opens_with_rings_and_writes_no_new_key() {
    let bytes = std::fs::read(fixture_path("cnc_page_v108.curvyo")).unwrap();
    let d = unpack(118, &bytes).unwrap();
    let s = Session::open(119, &bytes).unwrap();
    let again = unpack(120, &s.pack("0.1.0").unwrap()).unwrap();
    for m in cnc_pages(&d) {
        let before = d.operations(m.id).unwrap();
        for op in &before {
            let stored = op.options.clone().unwrap_or_default();
            assert!(stored.get("clearing").is_none(), "{stored:?}");
        }
        assert_eq!(again.operations(m.id).unwrap(), before);
    }
}

#[test]
fn a_build_of_format_108_refuses_the_v109_goldens() {
    for name in ["cnc_page_v109.curvyo", "cnc_page_damaged_v109.curvyo"] {
        let bytes = std::fs::read(fixture_path(name)).unwrap();
        let version = read_manifest(&bytes)["format_version"].as_u64().unwrap();
        assert!(version > 108, "{name}: {version}");
    }
}

/// Every CNC page's G-code of `bytes`, each after a `; page <name>` line.
fn every_page_gcode(s: &mut Session, d: &Document) -> Vec<u8> {
    let mut out = Vec::new();
    for m in cnc_pages(d) {
        let page = m.page.unwrap();
        assert!(s.activate_page(&page.id));
        out.extend(format!("; page {}\n", page.name).bytes());
        out.extend(s.cnc_export().map(|e| e.bytes).unwrap_or_default());
    }
    out
}

#[test]
fn c148_a_v108_file_exports_its_golden_g_code_and_is_not_rewritten() {
    let bytes = std::fs::read(fixture_path("cnc_page_v108.curvyo")).unwrap();
    let d = unpack(121, &bytes).unwrap();
    let mut s = Session::open(122, &bytes).unwrap();
    let out = every_page_gcode(&mut s, &d);
    assert_eq!(
        out,
        read_or_write("cnc_page_v108_export.nc", || out.clone())
    );
    let again = unpack(123, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        but_stock(again.manufacturings()),
        but_stock(d.manufacturings())
    );
    for m in cnc_pages(&d) {
        assert_eq!(again.operations(m.id).unwrap(), d.operations(m.id).unwrap());
    }
}

#[test]
fn cn52_the_v109_pockets_page_writes_its_native_golden() {
    let bytes = read_or_write("cnc_page_v109.curvyo", build_v109);
    let (s, _) = opened(&bytes);
    let d = unpack(124, &bytes).unwrap();
    // The frontend's wasm test finds the page by this name.
    assert_eq!(
        cnc_pages(&d)[POCKET_PAGE].page.as_ref().unwrap().name,
        POCKET_PAGE_NAME
    );
    let out = s.cnc_export().unwrap().bytes;
    assert_eq!(
        out,
        read_or_write("cnc_page_v109_pockets.nc", || out.clone())
    );
}

fn flat_view(bytes: &[u8]) -> (Session, Value) {
    let mut s = Session::open(212, bytes).unwrap();
    let d = unpack(213, bytes).unwrap();
    let page = cnc_pages(&d)[FLAT_PAGE].page.clone().unwrap();
    assert!(s.activate_page(&page.id));
    let view: Value = serde_json::from_str(&s.cnc_view_json()).unwrap();
    (s, view)
}

fn rows(view: &Value) -> Vec<(String, String)> {
    view["operations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["line2"].as_str().unwrap().to_owned(),
                r["line3"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

#[test]
fn bn46_the_v109_golden_reads_back_the_four_kinds_and_writes_their_file() {
    let bytes = read_or_write("cnc_page_v109.curvyo", build_v109);
    assert_eq!(read_manifest(&bytes)["format_version"], 109);
    let (s, view) = flat_view(&bytes);
    let rows = rows(&view);
    assert_eq!(rows.len(), 5, "{rows:?}");
    assert_eq!(rows[0].0, "Face \u{b7} 1 item");
    assert!(
        rows[0]
            .1
            .ends_with("Flat 3.175 mm, 1 mm deep, 1 level, 50 %"),
        "{rows:?}"
    );
    assert_eq!(rows[1].0, "Bore \u{b7} 1 item");
    assert!(rows[2].0.starts_with("Chamfer \u{b7} Outside"), "{rows:?}");
    assert_eq!(rows[3].0, "Dogbone slot \u{b7} Side \u{b7} 1 item");
    assert_eq!(rows[4].0, "Face \u{b7} Work area");
    assert_eq!(view["notice"], Value::Null);
    let text = String::from_utf8(s.cnc_export().unwrap().bytes).unwrap();
    assert!(
        text.lines()
            .any(|l| l.starts_with("G2 ") && l.contains(" Z")),
        "the Bore's helix"
    );
    let again = unpack(214, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        but_stock(again.manufacturings()),
        but_stock(unpack(215, &bytes).unwrap().manufacturings())
    );
}

#[test]
fn bn46_the_damaged_v109_golden_reads_each_kind_as_its_defaults_with_a_notice() {
    let bytes = read_or_write("cnc_page_damaged_v109.curvyo", build_v109_damaged);
    let (s, view) = flat_view(&bytes);
    assert_eq!(
        view["notice"],
        "Some stored values could not be read and show their defaults."
    );
    let rows = rows(&view);
    assert!(
        rows[0]
            .1
            .ends_with("Flat 3.175 mm, 1 mm deep, 1 level, 50 %"),
        "{rows:?}"
    );
    assert!(rows[1].1.ends_with("3 mm deep, 3 levels, 40 %"), "{rows:?}");
    assert_eq!(rows[3].0, "Dogbone slot \u{b7} Inline \u{b7} 1 item");
    assert_eq!(
        rows[4].0, "Face \u{b7} 0 items",
        "the work-area Face's unreadable area reads as Shapes"
    );
    let numbers = &view["operations"][0]["numbers"];
    assert_eq!(
        (numbers["area"].clone(), numbers["ramp_angle_deg"].clone()),
        (json!("shapes"), json!(3.0))
    );
    let again = unpack(216, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        but_stock(again.manufacturings()),
        but_stock(unpack(217, &bytes).unwrap().manufacturings()),
        "nothing rewritten on read"
    );
}
