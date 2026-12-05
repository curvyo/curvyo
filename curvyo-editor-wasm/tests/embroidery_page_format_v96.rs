//! Format 96 of `specs/0160-embroidery` (slice 13, criterion 156, `adrs.md` EM52, EM53):
//! `embroidery_page_v96.curvyo` is the format 94 golden with, on its VP3 page, a Pattern stitch
//! on a line with a "V" motif, a Cross stitch (Method Half), a Tartan of three colours and a
//! Tatami with a fill pattern (a square motif, Shift). Its damaged variant holds an empty sett,
//! a Coverage of 0 and a motif id that names no item, each read as its default (the default sett,
//! 50 %, no motif) with a notice and not rewritten. `CURVYO_WRITE_FIXTURES=1` rewrites the two
//! v96 goldens (run with `--test all embroidery_page_format_v96` only).

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::path::PathBuf;

use curvyo_document_core::{
    AnchorId, CURRENT_FORMAT_VERSION, Document, NewAnchor, Point, SettingsStep, SettingsWrite,
    pack, unpack,
};
use curvyo_editor_wasm::{Session, Tool};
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

/// The manufacturing of the VP3 page (the third embroidery page).
fn vp3_page(d: &Document) -> curvyo_document_core::ManufacturingSnapshot {
    d.manufacturings()
        .into_iter()
        .filter(|m| m.process == EMBROIDERY)
        .nth(2)
        .unwrap()
}

fn origin(d: &Document) -> Point {
    vp3_page(d).page.unwrap().origin
}

/// A path through `points` (mm from the page's corner).
fn path(d: &Document, key: u64, points: &[(f64, f64)], closed: bool) {
    let o = origin(d);
    let anchors: Vec<NewAnchor> = points
        .iter()
        .zip(1..)
        .map(|(&(x, y), n)| NewAnchor::corner(AnchorId::new(key, n), Point::new(o.x + x, o.y + y)))
        .collect();
    let _ = d.create_path(&anchors, closed);
}

fn square(d: &Document, key: u64, (x, y): (f64, f64), side: f64) {
    path(
        d,
        key,
        &[(x, y), (x + side, y), (x + side, y + side), (x, y + side)],
        true,
    );
}

fn click(s: &mut Session, o: Point, (x, y): (f64, f64)) {
    let at = Point::new(o.x + x, o.y + y);
    s.set_tool(Tool::Select);
    s.pointer_hover(at, false, false);
    s.pointer_down(at, false);
    s.pointer_up(at, false, false);
}

/// The v94 golden with the four slice-13 operations on its VP3 page.
fn build_v96() -> Vec<u8> {
    let d = unpack(
        96,
        &std::fs::read(fixture_path("embroidery_page_v94.curvyo")).unwrap(),
    )
    .unwrap();
    path(&d, 961, &[(10.0, 20.0), (60.0, 20.0)], false);
    path(&d, 962, &[(70.0, 20.0), (72.0, 18.0), (74.0, 20.0)], false);
    square(&d, 963, (10.0, 40.0), 30.0);
    square(&d, 964, (50.0, 40.0), 30.0);
    square(&d, 965, (10.0, 90.0), 40.0);
    square(&d, 966, (70.0, 90.0), 8.0);
    let o = origin(&d);
    let mut s = Session::open(97, &pack(&d, "0.1.0").unwrap()).unwrap();
    s.resize_viewport(1600.0, 1000.0);
    assert!(s.activate_page(&vp3_page(&d).page.unwrap().id));
    click(&mut s, o, (35.0, 20.0));
    let pattern = s.press_embroidery_kind("pattern_stitch", false).unwrap();
    click(&mut s, o, (71.0, 19.0));
    assert_eq!(s.edit_operation_field(pattern, "motif", "set"), Ok(true));
    click(&mut s, o, (10.0, 55.0));
    let cross = s.press_embroidery_kind("cross_stitch", false).unwrap();
    assert_eq!(s.edit_operation_field(cross, "method", "half"), Ok(true));
    click(&mut s, o, (50.0, 55.0));
    let tartan = s.press_embroidery_kind("tartan", false).unwrap();
    assert_eq!(s.edit_operation_field(tartan, "sett.add", ""), Ok(true));
    assert_eq!(
        s.edit_operation_field(tartan, "sett.colour.2", "#F2C400"),
        Ok(true)
    );
    click(&mut s, o, (10.0, 110.0));
    let tatami = s.press_embroidery_kind("tatami", true).unwrap();
    click(&mut s, o, (70.0, 94.0));
    assert_eq!(
        s.edit_operation_field(tatami, "fill_pattern.motif", "set"),
        Ok(true)
    );
    assert_eq!(
        s.edit_operation_field(tatami, "fill_pattern.mode", "shift"),
        Ok(true)
    );
    s.pack("0.1.0").unwrap()
}

/// The v96 golden with an empty sett, a Coverage of 0 and a motif id that names no item.
fn build_v96_damaged() -> Vec<u8> {
    let d = unpack(98, &read_or_write("embroidery_page_v96.curvyo", build_v96)).unwrap();
    let ops = d.operations(vp3_page(&d).id).unwrap();
    let mut writes = Vec::new();
    for (kind, key, value) in [
        ("tartan", "sett", json!([])),
        ("cross_stitch", "coverage_pct", json!(0)),
        (
            "pattern_stitch",
            "motif",
            json!({ "peer": "4242", "counter": 4242 }),
        ),
    ] {
        let op = ops
            .iter()
            .find(|op| op.kind.as_deref() == Some(kind))
            .unwrap();
        let mut settings = op.settings.clone().unwrap().as_object().unwrap().clone();
        settings.insert(key.into(), value);
        writes.push(SettingsWrite {
            operation: op.id,
            value: Some(settings),
        });
    }
    d.write_operation_settings(SettingsStep::EditSettings, &writes)
        .unwrap();
    pack(&d, "0.1.0").unwrap()
}

fn opened(bytes: &[u8]) -> (Session, Value) {
    let mut s = Session::open(99, bytes).unwrap();
    let page = vp3_page(&unpack(100, bytes).unwrap()).page.unwrap();
    assert!(s.activate_page(&page.id));
    let view: Value = serde_json::from_str(&s.embroidery_view_json()).unwrap();
    (s, view)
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
fn c156_the_v96_golden_reads_back_its_pattern_operations() {
    const { assert!(CURRENT_FORMAT_VERSION >= 100) };
    let bytes = read_or_write("embroidery_page_v96.curvyo", build_v96);
    assert_eq!(read_manifest(&bytes)["format_version"], 96);
    let d = unpack(101, &bytes).unwrap();
    let ops = d.operations(vp3_page(&d).id).unwrap();
    let stored = |kind: &str| {
        ops.iter()
            .find(|op| op.kind.as_deref() == Some(kind))
            .and_then(|op| op.settings.clone())
            .unwrap()
    };
    assert_eq!(stored("pattern_stitch")["repeat_length_mm"], 4.0);
    assert!(stored("pattern_stitch")["motif"]["peer"].is_string());
    assert_eq!(stored("cross_stitch")["method"], "half");
    assert_eq!(stored("tartan")["sett"].as_array().unwrap().len(), 3);
    assert_eq!(stored("tartan")["sett"][2]["colour"], "#F2C400");
    assert_eq!(stored("tatami")["fill_pattern"]["mode"], "shift");
    let (s, view) = opened(&bytes);
    assert_eq!(view["notice"], Value::Null);
    assert_eq!(row(&view, "pattern_stitch")["line3"], "4 mm, 100 %, 2.5 mm");
    assert_eq!(row(&view, "cross_stitch")["line3"], "3 mm, Half, 50 %");
    assert_eq!(row(&view, "tartan")["line3"], "3 colours, 0°, 0.6 mm");
    assert!(
        row(&view, "tatami")["line3"]
            .as_str()
            .unwrap()
            .ends_with(", pattern")
    );
    let again = unpack(102, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        again.operations(vp3_page(&again).id),
        d.operations(vp3_page(&d).id)
    );
}

#[test]
fn c156_the_damaged_v96_golden_reads_defaults_with_a_notice_and_is_not_rewritten() {
    let bytes = read_or_write("embroidery_page_damaged_v96.curvyo", build_v96_damaged);
    let (s, view) = opened(&bytes);
    assert_eq!(
        view["notice"],
        "Some stored values could not be read and show their defaults."
    );
    assert_eq!(
        row(&view, "tartan")["line3"],
        "2 colours, 0°, 0.6 mm",
        "the default sett"
    );
    assert_eq!(row(&view, "cross_stitch")["line3"], "3 mm, Half, 50 %");
    assert_eq!(
        row(&view, "pattern_stitch")["line3"],
        "No motif: running stitch"
    );
    let again = unpack(103, &s.pack("0.1.0").unwrap()).unwrap();
    let d = unpack(104, &bytes).unwrap();
    assert_eq!(
        again.operations(vp3_page(&again).id),
        d.operations(vp3_page(&d).id),
        "nothing rewritten on read"
    );
}

#[test]
fn a_build_of_format_95_refuses_the_v96_goldens() {
    for name in [
        "embroidery_page_v96.curvyo",
        "embroidery_page_damaged_v96.curvyo",
    ] {
        let bytes = std::fs::read(fixture_path(name)).unwrap();
        let version = read_manifest(&bytes)["format_version"].as_u64().unwrap();
        assert!(version > 95, "{name}: {version}");
    }
}
