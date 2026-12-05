//! Format 73 (`specs/0160-embroidery` criteria 20 and 23, `adrs.md` EM5): the goldens
//! `embroidery_page_v73.curvyo` and `embroidery_page_damaged_v73.curvyo`. The first stores an
//! embroidery page's process, profile copy, its work area by name and size (100 x 100 mm) and its
//! Running stitch and Tatami fill operations with their numbers and threads, and reads them back
//! with the work area chosen and unchanged; the damaged one (an unknown hoop fixture, a row
//! spacing out of range) reads as the defaults with a notice and is not rewritten; a build of
//! format 72 refuses both.
//!
//! Format 77 (slice 3, criterion 44): `embroidery_page_v77.curvyo` adds a Bean (Repeats 2), a
//! Manual and a Zigzag (Width 3 mm) operation on one line; its damaged variant holds Repeats 0 and
//! Width 0, each read as its default with a notice. The v73 goldens are then the "file of the
//! format before opens unchanged" test. Since format 78 every golden here is a format before and
//! none is rewritten.
//!
//! Format 80 (slice 4, criterion 53): `embroidery_page_v80.curvyo` adds an E-stitch (Side Outside)
//! on a line and a Ripple (Lines 3, Outward) on a square; its damaged variant holds Lines 1 and
//! an unknown Side, each read as its default with a notice. The v77 goldens are then the format
//! before. Since format 81 the v80 goldens are a format before too and are no longer rewritten.
//!
//! Format 82 (slice 5, criterion 67): `embroidery_page_v82.curvyo` adds a Satin column with all
//! three underlays on a Combine of two rails; its damaged variant holds Zigzag spacing 0, Centre
//! walk repeats 0 and a Short stitch inset of 80 %, each read as its default with a notice and not
//! rewritten. The v80 goldens are then the format before.
//!
//! Format 83 (slice 6, criterion 79): `embroidery_page_v83.curvyo` adds a Contour (Single spiral,
//! Mitered) on a square and a Tatami with underlay and End row spacing 0.5 mm on another; its
//! damaged variant holds Staggers 0, an unknown Strategy and an underlay Row spacing of 0, each
//! read as its default with a notice and not rewritten. The v82 goldens are then the format
//! before.
//!
//! Format 84 (slice 7, criterion 92): `embroidery_page_v84.curvyo` adds a Guided (Parallel offset)
//! on a square with its guide line, a Meander (diamond-square, Seed 3), a Circular and a Gradient
//! (From 80 %), with an own centre on the Circular's square; its damaged variant holds an unknown
//! Pattern, Scale 0 and an own centre outside the square's box, each read as its default (the
//! centroid) with a notice and not rewritten. The v83 goldens are then the format before.
//!
//! Format 86 (slice 8, criterion 103): `embroidery_page_v86.curvyo` puts the v84 page on Knit
//! (T-shirt) with the first Tatami's Row spacing typed (one override); its damaged variant holds a
//! fabric link with a Fill density of 0, read as Woven cotton's with a notice and not rewritten.
//! The v84 goldens are then the format before. `CURVYO_WRITE_FIXTURES=1` rewrites the two v86
//! goldens.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::path::PathBuf;

use curvyo_document_core::own_centres::OwnCentre;
use curvyo_document_core::{
    AnchorId, CURRENT_FORMAT_VERSION, Document, ItemRecord, MOVE_CENTRE_COMMIT_LABEL, NewAnchor,
    NodeId, Point, SettingsStep, SettingsWrite, member_key_text, pack, unpack,
};
use curvyo_editor_wasm::{Session, Tool};
use serde_json::{Value, json};

/// The work area the golden's page stores, by name and size.
const WORK_AREA: &str = "100 x 100 mm";
const EMBROIDERY: &str = "curvyo.embroidery";

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn embroidery_page(d: &Document) -> curvyo_document_core::Page {
    d.manufacturings()
        .into_iter()
        .find(|m| m.process == EMBROIDERY)
        .and_then(|m| m.page)
        .unwrap()
}

fn opened(bytes: &[u8]) -> (Session, Value) {
    let mut s = Session::open(5, bytes).unwrap();
    let page = embroidery_page(&unpack(6, bytes).unwrap());
    assert!(s.activate_page(&page.id));
    let view: Value = serde_json::from_str(&s.embroidery_view_json()).unwrap();
    (s, view)
}

#[test]
fn the_golden_reads_back_its_page_and_operations() {
    const { assert!(CURRENT_FORMAT_VERSION >= 95) };
    let bytes = std::fs::read(fixture_path("embroidery_page_v73.curvyo")).unwrap();
    let (s, view) = opened(&bytes);
    assert_eq!(view["profile"]["name"], "W6 EU7");
    assert!(view.get("hoop").is_none(), "no hoop is read");
    // The page stores its work area by name and size (criterion 23): the picker chooses it.
    let picker: Value = serde_json::from_str(&s.machine_picker_json()).unwrap();
    let chosen: Vec<&str> = picker["workAreas"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|a| a["chosen"] == true)
        .map(|a| a["name"].as_str().unwrap())
        .collect();
    assert_eq!(chosen, [WORK_AREA]);
    assert_eq!(picker["workAreaNotice"], Value::Null);
    let ops: Vec<(&str, &str, &str)> = view["operations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|op| {
            (
                op["name"].as_str().unwrap(),
                op["line3"].as_str().unwrap(),
                op["thread"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        ops,
        [
            ("Running stitch 1", "2.5 mm, 3 ×", "#000000"),
            ("Tatami fill 1", "45°, 0.25 mm, 3 mm", "#C8102E")
        ]
    );
    assert_eq!(view["notice"], Value::Null);
    let again = unpack(7, &s.pack("0.1.0").unwrap()).unwrap();
    let before = unpack(8, &bytes).unwrap();
    assert_eq!(again.manufacturings(), before.manufacturings());
}

#[test]
fn the_damaged_golden_reads_the_defaults_with_a_notice() {
    let bytes = std::fs::read(fixture_path("embroidery_page_damaged_v73.curvyo")).unwrap();
    let (s, view) = opened(&bytes);
    assert!(view.get("hoop").is_none());
    assert_eq!(
        view["operations"][1]["numbers"]["row_spacing_mm"], 0.25,
        "the default row spacing"
    );
    assert_eq!(
        view["notice"],
        "Some stored values could not be read and show their defaults."
    );
    let again = unpack(9, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        again.manufacturings(),
        unpack(10, &bytes).unwrap().manufacturings(),
        "nothing rewritten on read"
    );
}

#[test]
fn a_build_of_format_72_refuses_the_goldens() {
    for name in [
        "embroidery_page_v73.curvyo",
        "embroidery_page_damaged_v73.curvyo",
    ] {
        let bytes = std::fs::read(fixture_path(name)).unwrap();
        let manifest = read_manifest(&bytes);
        assert_eq!(manifest["format_version"], 73, "{name}");
        assert!(
            manifest["format_version"].as_u64().unwrap() > 72,
            "newer than 72"
        );
    }
}

/// The `manifest.json` of a project file.
fn read_manifest(bytes: &[u8]) -> Value {
    let reader = std::io::Cursor::new(bytes);
    let mut zip = zip::ZipArchive::new(reader).unwrap();
    let file = zip.by_name("manifest.json").unwrap();
    serde_json::from_reader(file).unwrap()
}

/// The rows' kinds, line 3 and numbers of `view`.
fn kinds_and_lines(view: &Value) -> Vec<(String, String)> {
    view["operations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|op| {
            (
                op["kind"].as_str().unwrap_or_default().to_owned(),
                op["line3"].as_str().unwrap_or_default().to_owned(),
            )
        })
        .collect()
}

#[test]
fn the_v77_golden_reads_back_its_bean_manual_and_zigzag() {
    let bytes = std::fs::read(fixture_path("embroidery_page_v77.curvyo")).unwrap();
    let (s, view) = opened(&bytes);
    let rows = kinds_and_lines(&view);
    assert_eq!(
        rows[2..],
        [
            ("bean".to_owned(), "2.5 mm, 2 ×".to_owned()),
            ("manual".to_owned(), String::new()),
            ("zigzag".to_owned(), "3 mm, 2 mm".to_owned()),
        ]
    );
    assert_eq!(view["notice"], Value::Null);
    let again = unpack(14, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        again.manufacturings(),
        unpack(15, &bytes).unwrap().manufacturings()
    );
}

#[test]
fn the_damaged_v77_golden_reads_repeats_and_width_as_defaults_with_a_notice() {
    let bytes = std::fs::read(fixture_path("embroidery_page_damaged_v77.curvyo")).unwrap();
    let (s, view) = opened(&bytes);
    assert_eq!(view["operations"][2]["numbers"]["repeats"], 1);
    assert_eq!(view["operations"][4]["numbers"]["width_mm"], 2.0);
    assert_eq!(
        view["notice"],
        "Some stored values could not be read and show their defaults."
    );
    let again = unpack(16, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        again.manufacturings(),
        unpack(17, &bytes).unwrap().manufacturings(),
        "nothing rewritten on read"
    );
}

#[test]
fn a_build_of_format_76_refuses_the_v77_goldens() {
    for name in [
        "embroidery_page_v77.curvyo",
        "embroidery_page_damaged_v77.curvyo",
    ] {
        let bytes = std::fs::read(fixture_path(name)).unwrap();
        assert_eq!(read_manifest(&bytes)["format_version"], 77, "{name}");
    }
}

#[test]
fn the_v80_golden_reads_back_its_e_stitch_and_ripple() {
    const { assert!(CURRENT_FORMAT_VERSION >= 95) };
    let bytes = std::fs::read(fixture_path("embroidery_page_v80.curvyo")).unwrap();
    assert_eq!(read_manifest(&bytes)["format_version"], 80);
    let (s, view) = opened(&bytes);
    let rows = kinds_and_lines(&view);
    assert_eq!(
        rows[5..],
        [
            ("e_stitch".to_owned(), "2.5 mm, 2 mm, Outside".to_owned()),
            (
                "ripple".to_owned(),
                "3 lines, 2 mm, Outward, 2.5 mm".to_owned()
            ),
        ]
    );
    assert_eq!(view["operations"][5]["numbers"]["side"], "outside");
    assert_eq!(view["notice"], Value::Null);
    let again = unpack(21, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        again.manufacturings(),
        unpack(22, &bytes).unwrap().manufacturings()
    );
}

#[test]
fn the_damaged_v80_golden_reads_lines_and_side_as_defaults_with_a_notice() {
    let bytes = std::fs::read(fixture_path("embroidery_page_damaged_v80.curvyo")).unwrap();
    let (s, view) = opened(&bytes);
    assert_eq!(view["operations"][5]["numbers"]["side"], "inside");
    assert_eq!(view["operations"][6]["numbers"]["lines"], 5);
    assert_eq!(
        view["notice"],
        "Some stored values could not be read and show their defaults."
    );
    let again = unpack(23, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        again.manufacturings(),
        unpack(24, &bytes).unwrap().manufacturings(),
        "nothing rewritten on read"
    );
}

#[test]
fn a_build_of_format_79_refuses_the_v80_goldens() {
    for name in [
        "embroidery_page_v80.curvyo",
        "embroidery_page_damaged_v80.curvyo",
    ] {
        let bytes = std::fs::read(fixture_path(name)).unwrap();
        assert_eq!(read_manifest(&bytes)["format_version"], 80, "{name}");
    }
}

fn read_or_write(name: &str, build: impl Fn() -> Vec<u8>) -> Vec<u8> {
    if std::env::var_os("CURVYO_WRITE_FIXTURES").is_some() {
        std::fs::write(fixture_path(name), build()).unwrap();
    }
    std::fs::read(fixture_path(name)).unwrap()
}

fn click(s: &mut Session, at: Point, shift: bool) {
    s.set_tool(Tool::Select);
    s.pointer_hover(at, shift, false);
    s.pointer_down(at, shift);
    s.pointer_up(at, shift, false);
}

/// The v80 design with a Satin column (all three underlays) on a Combine of two 40 mm rails
/// 3 mm apart.
fn build_v82() -> Vec<u8> {
    let bytes = std::fs::read(fixture_path("embroidery_page_v80.curvyo")).unwrap();
    let d = unpack(25, &bytes).unwrap();
    let o = embroidery_page(&d).origin;
    for (k, y) in [(1, 30.0), (2, 33.0)] {
        let anchors: Vec<NewAnchor> = [(30.0, y), (70.0, y)]
            .iter()
            .zip(1..)
            .map(|(&(x, y), n)| {
                NewAnchor::corner(AnchorId::new(k, n), Point::new(o.x + x, o.y + y))
            })
            .collect();
        let _ = d.create_path(&anchors, false);
    }
    let mut s = Session::open(26, &pack(&d, "0.1.0").unwrap()).unwrap();
    s.resize_viewport(1600.0, 1000.0);
    assert!(s.activate_page(&embroidery_page(&d).id));
    click(&mut s, Point::new(o.x + 50.0, o.y + 30.0), false);
    click(&mut s, Point::new(o.x + 50.0, o.y + 33.0), true);
    let _ = s.apply_combine();
    let column = s.press_embroidery_kind("satin_column", false).unwrap();
    for key in ["centre_walk", "contour", "zigzag_underlay"] {
        assert_eq!(s.edit_embroidery_setting(column, key, "true"), Ok(true));
    }
    s.pack("0.1.0").unwrap()
}

/// The v82 golden with Satin column 1's Zigzag spacing 0, Centre walk repeats 0 and Short stitch
/// inset 80 %.
fn build_v82_damaged() -> Vec<u8> {
    let d = unpack(27, &read_or_write("embroidery_page_v82.curvyo", build_v82)).unwrap();
    let m = d
        .manufacturings()
        .into_iter()
        .find(|m| m.process == EMBROIDERY)
        .unwrap();
    let ops = d.operations(m.id).unwrap();
    let column = ops
        .iter()
        .find(|op| op.kind.as_deref() == Some("satin_column"))
        .unwrap();
    let mut settings = column
        .settings
        .clone()
        .unwrap()
        .as_object()
        .unwrap()
        .clone();
    settings.insert("zigzag_spacing_mm".into(), json!(0));
    settings.insert("centre_walk_repeats".into(), json!(0));
    settings.insert("short_inset_pct".into(), json!(80));
    d.write_operation_settings(
        SettingsStep::EditSettings,
        &[SettingsWrite {
            operation: column.id,
            value: Some(settings),
        }],
    )
    .unwrap();
    pack(&d, "0.1.0").unwrap()
}

#[test]
fn c67_the_v82_golden_reads_back_its_satin_column_and_underlays() {
    const { assert!(CURRENT_FORMAT_VERSION >= 95) };
    let bytes = read_or_write("embroidery_page_v82.curvyo", build_v82);
    assert_eq!(read_manifest(&bytes)["format_version"], 82);
    let (s, view) = opened(&bytes);
    let rows = kinds_and_lines(&view);
    assert_eq!(
        rows.last().unwrap(),
        &(
            "satin_column".to_owned(),
            "0.4 mm, 0 mm, Walk + Contour + Zigzag".to_owned()
        )
    );
    let row = &view["operations"][rows.len() - 1];
    assert_eq!(row["line2"], "Satin column · 1 item", "the combined rails");
    assert!(row["time"].is_string(), "it sews");
    let numbers = &row["numbers"];
    assert_eq!(numbers["centre_walk"], true);
    assert_eq!(numbers["zigzag_underlay_inset_mm"], 0.2);
    assert_eq!(view["notice"], Value::Null);
    let again = unpack(28, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        again.manufacturings(),
        unpack(29, &bytes).unwrap().manufacturings()
    );
}

#[test]
fn c67_the_damaged_v82_golden_reads_defaults_with_a_notice_and_is_not_rewritten() {
    let bytes = read_or_write("embroidery_page_damaged_v82.curvyo", build_v82_damaged);
    let (s, view) = opened(&bytes);
    let last = view["operations"].as_array().unwrap().len() - 1;
    let numbers = &view["operations"][last]["numbers"];
    assert_eq!(numbers["zigzag_spacing_mm"], 0.4);
    assert_eq!(numbers["centre_walk_repeats"], 2);
    assert_eq!(numbers["short_inset_pct"], 15);
    assert_eq!(
        view["notice"],
        "Some stored values could not be read and show their defaults."
    );
    let again = unpack(30, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        again.manufacturings(),
        unpack(31, &bytes).unwrap().manufacturings(),
        "nothing rewritten on read"
    );
}

#[test]
fn a_build_of_format_81_refuses_the_v82_goldens() {
    for name in [
        "embroidery_page_v82.curvyo",
        "embroidery_page_damaged_v82.curvyo",
    ] {
        let bytes = std::fs::read(fixture_path(name)).unwrap();
        assert_eq!(read_manifest(&bytes)["format_version"], 82, "{name}");
    }
}

/// A closed square of `side` mm at `at` mm from the page origin.
fn square(doc: &Document, key: u64, at: (f64, f64), side: f64) {
    let origin = embroidery_page(doc).origin;
    let (left, top) = at;
    let corners = [
        (left, top),
        (left + side, top),
        (left + side, top + side),
        (left, top + side),
    ];
    let anchors: Vec<NewAnchor> = corners
        .iter()
        .zip(1..)
        .map(|(&(px, py), n)| {
            NewAnchor::corner(
                AnchorId::new(key, n),
                Point::new(origin.x + px, origin.y + py),
            )
        })
        .collect();
    let _ = doc.create_path(&anchors, true);
}

/// The v82 design with a Contour on a 20 mm square and a Tatami with underlay and End row spacing
/// on another.
fn build_v83() -> Vec<u8> {
    let bytes = std::fs::read(fixture_path("embroidery_page_v82.curvyo")).unwrap();
    let d = unpack(32, &bytes).unwrap();
    let o = embroidery_page(&d).origin;
    square(&d, 3, (10.0, 50.0), 20.0);
    square(&d, 4, (50.0, 50.0), 20.0);
    let mut s = Session::open(33, &pack(&d, "0.1.0").unwrap()).unwrap();
    s.resize_viewport(1600.0, 1000.0);
    assert!(s.activate_page(&embroidery_page(&d).id));
    click(&mut s, Point::new(o.x + 20.0, o.y + 50.0), false);
    let contour = s.press_embroidery_kind("contour", true).unwrap();
    for (key, text) in [("strategy", "single_spiral"), ("join", "miter")] {
        assert_eq!(s.edit_embroidery_setting(contour, key, text), Ok(true));
    }
    click(&mut s, Point::new(o.x + 60.0, o.y + 50.0), false);
    let tatami = s.press_embroidery_kind("tatami", true).unwrap();
    // End row spacing switched on starts at twice the Row spacing, 0.5 mm.
    for (key, text) in [("underlay", "true"), ("end_row_spacing_mm", "true")] {
        assert_eq!(s.edit_embroidery_setting(tatami, key, text), Ok(true));
    }
    s.pack("0.1.0").unwrap()
}

/// The v83 golden with the new Tatami's Staggers 0 and underlay Row spacing 0 and the Contour's
/// Strategy "zigzag".
fn build_v83_damaged() -> Vec<u8> {
    let d = unpack(34, &read_or_write("embroidery_page_v83.curvyo", build_v83)).unwrap();
    let m = d
        .manufacturings()
        .into_iter()
        .find(|m| m.process == EMBROIDERY)
        .unwrap();
    let ops = d.operations(m.id).unwrap();
    let mut writes = Vec::new();
    for (kind, edits) in [
        ("contour", vec![("strategy", json!("zigzag"))]),
        (
            "tatami",
            vec![("staggers", json!(0)), ("underlay_spacing_mm", json!(0))],
        ),
    ] {
        let op = ops
            .iter()
            .rev()
            .find(|op| op.kind.as_deref() == Some(kind))
            .unwrap();
        let mut settings = op.settings.clone().unwrap().as_object().unwrap().clone();
        for (key, value) in edits {
            settings.insert(key.into(), value);
        }
        writes.push(SettingsWrite {
            operation: op.id,
            value: Some(settings),
        });
    }
    d.write_operation_settings(SettingsStep::EditSettings, &writes)
        .unwrap();
    pack(&d, "0.1.0").unwrap()
}

#[test]
fn c79_the_v83_golden_reads_back_its_contour_and_tatami_underlay() {
    const { assert!(CURRENT_FORMAT_VERSION >= 95) };
    let bytes = read_or_write("embroidery_page_v83.curvyo", build_v83);
    assert_eq!(read_manifest(&bytes)["format_version"], 83);
    let (s, view) = opened(&bytes);
    let rows = kinds_and_lines(&view);
    let n = rows.len();
    assert_eq!(
        rows[n - 2..],
        [
            (
                "contour".to_owned(),
                "0.25 mm, 2.5 mm, Single spiral".to_owned()
            ),
            (
                "tatami".to_owned(),
                "0°, 0.25 mm, 3 mm, underlay".to_owned()
            ),
        ]
    );
    assert_eq!(view["operations"][n - 2]["numbers"]["join"], "miter");
    let tatami = &view["operations"][n - 1]["numbers"];
    assert_eq!(tatami["end_row_spacing_mm"], 0.5);
    assert_eq!(tatami["underlay"], true);
    assert_eq!(tatami["staggers"], 4);
    assert!(view["operations"][n - 2]["time"].is_string(), "it sews");
    assert_eq!(view["notice"], Value::Null);
    let again = unpack(35, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        again.manufacturings(),
        unpack(36, &bytes).unwrap().manufacturings()
    );
}

#[test]
fn c79_the_damaged_v83_golden_reads_defaults_with_a_notice_and_is_not_rewritten() {
    let bytes = read_or_write("embroidery_page_damaged_v83.curvyo", build_v83_damaged);
    let (s, view) = opened(&bytes);
    let n = view["operations"].as_array().unwrap().len();
    assert_eq!(
        view["operations"][n - 2]["numbers"]["strategy"],
        "inner_to_outer"
    );
    let tatami = &view["operations"][n - 1]["numbers"];
    assert_eq!(tatami["staggers"], 4);
    assert_eq!(tatami["underlay_spacing_mm"], 0.75);
    assert_eq!(
        view["notice"],
        "Some stored values could not be read and show their defaults."
    );
    let again = unpack(37, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        again.manufacturings(),
        unpack(38, &bytes).unwrap().manufacturings(),
        "nothing rewritten on read"
    );
}

#[test]
fn a_build_of_format_82_refuses_the_v83_goldens() {
    for name in [
        "embroidery_page_v83.curvyo",
        "embroidery_page_damaged_v83.curvyo",
    ] {
        let bytes = std::fs::read(fixture_path(name)).unwrap();
        assert_eq!(read_manifest(&bytes)["format_version"], 83, "{name}");
    }
}

/// The v83 design with a Guided (Parallel offset) on a square and its guide, a Meander
/// (diamond-square, Seed 3), a Circular and a Gradient (From 80 %).
fn build_v84() -> Vec<u8> {
    let bytes = std::fs::read(fixture_path("embroidery_page_v83.curvyo")).unwrap();
    let d = unpack(40, &bytes).unwrap();
    let o = embroidery_page(&d).origin;
    for (k, x) in [(5, 10.0), (6, 30.0), (7, 50.0), (8, 70.0)] {
        square(&d, k, (x, 75.0), 15.0);
    }
    let guide: Vec<NewAnchor> = [(5.0, 95.0), (30.0, 92.0)]
        .iter()
        .zip(1..)
        .map(|(&(x, y), n)| NewAnchor::corner(AnchorId::new(9, n), Point::new(o.x + x, o.y + y)))
        .collect();
    let _ = d.create_path(&guide, false);
    let mut s = Session::open(41, &pack(&d, "0.1.0").unwrap()).unwrap();
    s.resize_viewport(1600.0, 1000.0);
    assert!(s.activate_page(&embroidery_page(&d).id));
    click(&mut s, Point::new(o.x + 17.5, o.y + 93.5), false);
    let _ = s.press_embroidery_kind("guided", true).unwrap();
    click(&mut s, Point::new(o.x + 17.5, o.y + 75.0), false);
    let guided = s.press_embroidery_kind("guided", false).unwrap();
    assert_eq!(
        s.edit_embroidery_setting(guided, "strategy", "parallel_offset"),
        Ok(true)
    );
    click(&mut s, Point::new(o.x + 37.5, o.y + 75.0), false);
    let meander = s.press_embroidery_kind("meander", true).unwrap();
    assert_eq!(
        s.edit_embroidery_setting(meander, "pattern", "diamond-square"),
        Ok(true)
    );
    assert_eq!(s.edit_embroidery_setting(meander, "seed", "3"), Ok(true));
    click(&mut s, Point::new(o.x + 57.5, o.y + 75.0), false);
    let _ = s.press_embroidery_kind("circular", true).unwrap();
    click(&mut s, Point::new(o.x + 77.5, o.y + 75.0), false);
    let gradient = s.press_embroidery_kind("gradient", true).unwrap();
    assert_eq!(
        s.edit_embroidery_setting(gradient, "from_pct", "80"),
        Ok(true)
    );
    let d = unpack(47, &s.pack("0.1.0").unwrap()).unwrap();
    let centre = OwnCentre::new(0.75, 0.25).unwrap().to_map();
    write_centre(&d, centre);
    pack(&d, "0.1.0").unwrap()
}

/// The Circular operation of the golden `d` and the membership key text of its square.
fn circular_item(d: &Document) -> (NodeId, String) {
    let m = d
        .manufacturings()
        .into_iter()
        .find(|m| m.process == EMBROIDERY)
        .unwrap();
    let ops = d.operations(m.id).unwrap();
    let op = ops
        .iter()
        .find(|op| op.kind.as_deref() == Some("circular"))
        .unwrap();
    (op.id, member_key_text(&op.members[0]))
}

fn write_centre(d: &Document, centre: serde_json::Map<String, Value>) {
    let (op, key) = circular_item(d);
    let writes = [(ItemRecord::Centre, key, Some(centre))];
    assert!(
        d.write_operation_records(op, &writes, MOVE_CENTRE_COMMIT_LABEL)
            .unwrap()
    );
}

/// The stored own centres of the golden's Circular operation.
fn centres(bytes: &[u8]) -> Vec<(String, Value)> {
    let d = unpack(48, bytes).unwrap();
    let (op, _) = circular_item(&d);
    d.operation_records(op, ItemRecord::Centre)
        .unwrap()
        .into_iter()
        .collect()
}

/// The v84 golden with the Meander's Pattern "N3-11a", Scale 0 and the Circular's own centre at
/// 150 % across its box.
fn build_v84_damaged() -> Vec<u8> {
    let d = unpack(42, &read_or_write("embroidery_page_v84.curvyo", build_v84)).unwrap();
    let m = d
        .manufacturings()
        .into_iter()
        .find(|m| m.process == EMBROIDERY)
        .unwrap();
    let ops = d.operations(m.id).unwrap();
    let op = ops
        .iter()
        .find(|op| op.kind.as_deref() == Some("meander"))
        .unwrap();
    let mut settings = op.settings.clone().unwrap().as_object().unwrap().clone();
    settings.insert("pattern".into(), json!("N3-11a"));
    settings.insert("scale_pct".into(), json!(0));
    d.write_operation_settings(
        SettingsStep::EditSettings,
        &[SettingsWrite {
            operation: op.id,
            value: Some(settings),
        }],
    )
    .unwrap();
    write_centre(
        &d,
        json!({ "u": 1.5, "v": 0.25 }).as_object().unwrap().clone(),
    );
    pack(&d, "0.1.0").unwrap()
}

#[test]
fn c92_the_v84_golden_reads_back_its_guided_meander_circular_and_gradient() {
    const { assert!(CURRENT_FORMAT_VERSION >= 95) };
    let bytes = read_or_write("embroidery_page_v84.curvyo", build_v84);
    assert_eq!(read_manifest(&bytes)["format_version"], 84);
    let (s, view) = opened(&bytes);
    let rows = kinds_and_lines(&view);
    let n = rows.len();
    assert_eq!(
        rows[n - 4..],
        [
            (
                "guided".to_owned(),
                "Parallel offset, 0.25 mm, 3 mm".to_owned()
            ),
            (
                "meander".to_owned(),
                "diamonds and squares, 100 %, 0°".to_owned()
            ),
            ("circular".to_owned(), "0.25 mm, 2.5 mm".to_owned()),
            ("gradient".to_owned(), "0°, 0.25 mm, 80 % to 0 %".to_owned()),
        ]
    );
    assert_eq!(
        view["operations"][n - 4]["line2"],
        "Guided · 2 items",
        "the square and its guide"
    );
    assert_eq!(view["operations"][n - 3]["numbers"]["seed"], 3);
    assert_eq!(view["notice"], Value::Null);
    assert_eq!(
        centres(&bytes),
        [(
            centres(&bytes)[0].0.clone(),
            json!({ "u": 0.75, "v": 0.25 })
        )],
        "the Circular's own centre"
    );
    assert_eq!(centres(&s.pack("0.1.0").unwrap()), centres(&bytes));
    let again = unpack(43, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        again.manufacturings(),
        unpack(44, &bytes).unwrap().manufacturings()
    );
}

#[test]
fn c92_the_damaged_v84_golden_reads_defaults_with_a_notice_and_is_not_rewritten() {
    let bytes = read_or_write("embroidery_page_damaged_v84.curvyo", build_v84_damaged);
    let (s, view) = opened(&bytes);
    let n = view["operations"].as_array().unwrap().len();
    let meander = &view["operations"][n - 3]["numbers"];
    assert_eq!(meander["pattern"], "hexagon", "the first tile");
    assert_eq!(meander["scale_pct"], 100);
    assert_eq!(
        view["notice"],
        "Some stored values could not be read and show their defaults."
    );
    assert_eq!(
        centres(&s.pack("0.1.0").unwrap())[0].1,
        json!({ "u": 1.5, "v": 0.25 }),
        "the damaged centre is kept"
    );
    let again = unpack(45, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        again.manufacturings(),
        unpack(46, &bytes).unwrap().manufacturings(),
        "nothing rewritten on read"
    );
}

#[test]
fn a_build_of_format_83_refuses_the_v84_goldens() {
    for name in [
        "embroidery_page_v84.curvyo",
        "embroidery_page_damaged_v84.curvyo",
    ] {
        let bytes = std::fs::read(fixture_path(name)).unwrap();
        assert_eq!(read_manifest(&bytes)["format_version"], 84, "{name}");
    }
}

/// The v84 golden on Knit (T-shirt), the first Tatami's Row spacing typed to 0.30 mm.
fn build_v86() -> Vec<u8> {
    let bytes = std::fs::read(fixture_path("embroidery_page_v84.curvyo")).unwrap();
    let mut s = Session::open(50, &bytes).unwrap();
    s.resize_viewport(1600.0, 1000.0);
    let d = unpack(51, &bytes).unwrap();
    assert!(s.activate_page(&embroidery_page(&d).id));
    assert!(s.use_fabric("knit"));
    let view: Value = serde_json::from_str(&s.embroidery_view_json()).unwrap();
    let tatami = view["operations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["kind"] == "tatami")
        .unwrap()["id"]
        .clone();
    let tatami: NodeId = serde_json::from_value(tatami).unwrap();
    assert_eq!(
        s.edit_embroidery_setting(tatami, "row_spacing_mm", "0.3"),
        Ok(true)
    );
    s.pack("0.1.0").unwrap()
}

fn embroidery_id(d: &Document) -> NodeId {
    d.manufacturings()
        .into_iter()
        .find(|m| m.process == EMBROIDERY)
        .unwrap()
        .id
}

/// The v86 golden with the fabric link's Fill density 0.
fn build_v86_damaged() -> Vec<u8> {
    let d = unpack(52, &read_or_write("embroidery_page_v86.curvyo", build_v86)).unwrap();
    let m = d
        .manufacturings()
        .into_iter()
        .find(|m| m.process == EMBROIDERY)
        .unwrap();
    let mut link = m.process_values["x.curvyo.embroidery.fabric"].clone();
    link["values"]["fill_density_mm"] = json!(0);
    assert!(
        d.set_process_register(embroidery_id(&d), "fabric", Some(&link), "use_fabric")
            .unwrap()
    );
    pack(&d, "0.1.0").unwrap()
}

fn tatami_row(view: &Value) -> Value {
    view["operations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["kind"] == "tatami")
        .unwrap()
        .clone()
}

#[test]
fn c103_the_v86_golden_reads_back_its_fabric_and_override() {
    const { assert!(CURRENT_FORMAT_VERSION >= 95) };
    let bytes = read_or_write("embroidery_page_v86.curvyo", build_v86);
    assert_eq!(read_manifest(&bytes)["format_version"], 86);
    let (s, view) = opened(&bytes);
    assert_eq!(view["fabric"]["chosen"]["name"], "Knit (T-shirt)");
    assert_eq!(view["fabric"]["chosen"]["missing"], false);
    let tatami = tatami_row(&view);
    assert_eq!(tatami["numbers"]["row_spacing_mm"], 0.3, "the override");
    assert_eq!(tatami["numbers"]["expand_mm"], 0.3, "Knit's");
    assert_eq!(tatami["fabric"]["typed"], json!(["row_spacing_mm"]));
    let satin = view["operations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["kind"] == "satin_column")
        .unwrap()
        .clone();
    assert_eq!(satin["numbers"]["pull_comp_mm"], 0.3);
    assert_eq!(view["notice"], Value::Null);
    let again = unpack(53, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        again.manufacturings(),
        unpack(54, &bytes).unwrap().manufacturings()
    );
}

#[test]
fn c103_the_damaged_v86_golden_reads_the_default_with_a_notice_and_is_not_rewritten() {
    let bytes = read_or_write("embroidery_page_damaged_v86.curvyo", build_v86_damaged);
    let (s, view) = opened(&bytes);
    assert_eq!(
        view["notice"],
        "Some stored values could not be read and show their defaults."
    );
    let again = unpack(55, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        again.manufacturings(),
        unpack(56, &bytes).unwrap().manufacturings(),
        "nothing rewritten on read"
    );
}

#[test]
fn a_build_of_format_84_refuses_the_v86_goldens() {
    for name in [
        "embroidery_page_v86.curvyo",
        "embroidery_page_damaged_v86.curvyo",
    ] {
        let bytes = std::fs::read(fixture_path(name)).unwrap();
        assert_eq!(read_manifest(&bytes)["format_version"], 86, "{name}");
    }
}

/// Criterion 102's guard: the v84 golden, which has no fabric, sews as before on this build.
#[test]
fn c102_a_page_without_a_fabric_reads_no_fabric() {
    let bytes = std::fs::read(fixture_path("embroidery_page_v84.curvyo")).unwrap();
    let (_, view) = opened(&bytes);
    assert_eq!(view["fabric"]["chosen"], Value::Null);
    assert_eq!(tatami_row(&view)["fabric"], Value::Null);
}
