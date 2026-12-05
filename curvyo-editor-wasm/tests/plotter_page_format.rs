//! Format 72 (`specs/0159-cutting-plotter` criteria 17 and 22, `adrs.md` PL3): the goldens
//! `plotter_page_v72.curvyo` and `plotter_page_damaged_v72.curvyo`. The first stores a plotter
//! page's process, cutter copy, its work area by name and size (12 x 24 in mat) and its Cut and
//! Draw operations, and reads back with its work area chosen and its operations unchanged; the
//! damaged one (an unknown mat fixture, a pressure out of range) reads as the defaults with a
//! notice and is not rewritten; a build of format 71 refuses both. They are no longer rewritten.
//!
//! Format 76 (`specs/0159` criterion 43, slice 3): `plotter_page_v76.curvyo` adds a Score and a
//! Perforate operation with its options; its damaged variant holds Cut length 0, a negative Gap
//! length and Blade offset 3 mm, each read as its default with a notice. The v72 goldens are then
//! the "file of the format before opens unchanged" test. Since format 77 the v76 goldens are a
//! format before too and are no longer rewritten.
//!
//! Format 79 (`specs/0159` criterion 54, slice 4): `plotter_page_v79.curvyo` adds a Wavy, a
//! Deboss, an Engrave and a Foil (Bold) operation, Cut 1 with the Rotary blade and the page copy's
//! Tools list; its damaged variant holds an unknown Blade and an unknown Foil Size, read as
//! Fine-point and Medium with a notice. The v76 goldens are then the format before. Since format
//! 80 the v79 goldens are a format before too and are no longer rewritten.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::path::PathBuf;

use curvyo_document_core::{CURRENT_FORMAT_VERSION, Document, unpack};
use curvyo_editor_wasm::Session;
use serde_json::Value;

const PLOTTER: &str = "curvyo.cutter";

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn plotter_page(d: &Document) -> curvyo_document_core::Page {
    d.manufacturings()
        .into_iter()
        .find(|m| m.process == PLOTTER)
        .and_then(|m| m.page)
        .unwrap()
}

fn opened(bytes: &[u8]) -> (Session, Value) {
    let mut s = Session::open(5, bytes).unwrap();
    let page = plotter_page(&unpack(6, bytes).unwrap());
    assert!(s.activate_page(&page.id));
    let view: Value = serde_json::from_str(&s.plotter_view_json()).unwrap();
    (s, view)
}

#[test]
fn the_golden_reads_back_its_page_and_operations() {
    const { assert!(CURRENT_FORMAT_VERSION >= 95) };
    // The format before slice 3 (`adrs.md` S1): never rewritten, it opens unchanged.
    let bytes = std::fs::read(fixture_path("plotter_page_v72.curvyo")).unwrap();
    let (s, view) = opened(&bytes);
    assert_eq!(view["profile"]["name"], "Cricut Maker 3");
    assert_eq!(view["profile"]["area"], "292.1 × 596.9 mm");
    // The page stores its work area by name and size (criterion 22): the picker chooses it.
    let picker: Value = serde_json::from_str(&s.machine_picker_json()).unwrap();
    let chosen: Vec<&str> = picker["workAreas"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|a| a["chosen"] == true)
        .map(|a| a["name"].as_str().unwrap())
        .collect();
    assert_eq!(chosen, ["12 x 24 in mat"]);
    assert_eq!(picker["workAreaNotice"], Value::Null);
    assert!(view.get("mat").is_none(), "no mat is read");
    let ops: Vec<(&str, &str)> = view["operations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|op| (op["name"].as_str().unwrap(), op["line2"].as_str().unwrap()))
        .collect();
    assert_eq!(
        ops,
        [("Draw 1", "Draw · 1 item"), ("Cut 1", "Cut · 1 item")]
    );
    assert_eq!(view["operations"][1]["numbers"]["passes"], 2);
    assert_eq!(view["notice"], Value::Null);
    // Saved again, the stored registers are unchanged.
    let again = unpack(7, &s.pack("0.1.0").unwrap()).unwrap();
    let before = unpack(8, &bytes).unwrap();
    assert_eq!(again.manufacturings(), before.manufacturings());
}

#[test]
fn the_damaged_golden_reads_the_defaults_with_a_notice() {
    let bytes = std::fs::read(fixture_path("plotter_page_damaged_v72.curvyo")).unwrap();
    let (s, view) = opened(&bytes);
    assert!(view.get("mat").is_none());
    assert_eq!(
        view["operations"][1]["numbers"]["pressure"], 40,
        "the default pressure"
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
fn a_build_of_format_71_refuses_the_goldens() {
    for name in ["plotter_page_v72.curvyo", "plotter_page_damaged_v72.curvyo"] {
        let bytes = std::fs::read(fixture_path(name)).unwrap();
        let manifest = read_manifest(&bytes);
        assert_eq!(manifest["format_version"], 72, "{name}");
        assert!(
            manifest["format_version"].as_u64().unwrap() > 71,
            "newer than 71"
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

fn rows(view: &Value) -> Vec<(String, String)> {
    view["operations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|op| {
            (
                op["name"].as_str().unwrap().to_owned(),
                op["line3"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

#[test]
fn the_v76_golden_reads_back_its_score_and_perforate() {
    let bytes = std::fs::read(fixture_path("plotter_page_v76.curvyo")).unwrap();
    assert_eq!(read_manifest(&bytes)["format_version"], 76);
    let (s, view) = opened(&bytes);
    assert_eq!(
        rows(&view),
        [
            ("Draw 1".to_owned(), "Set in Design Space".to_owned()),
            ("Score 1".to_owned(), "Scoring stylus".to_owned()),
            ("Cut 1".to_owned(), "Set in Design Space".to_owned()),
            ("Perforate 1".to_owned(), "3 mm cut, 1 mm gap".to_owned()),
        ],
        "Score with the marking kinds, Perforate with the cutting ones (criterion 37)"
    );
    assert_eq!(view["operations"][3]["numbers"]["cut_length_mm"], 3.0);
    assert_eq!(view["notice"], Value::Null);
    let again = unpack(14, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        again.manufacturings(),
        unpack(15, &bytes).unwrap().manufacturings()
    );
    let ops = again
        .operations(again.manufacturings()[0].id)
        .unwrap_or_default();
    let stored: Vec<Option<&str>> = ops.iter().map(|op| op.kind.as_deref()).collect();
    assert!(stored.contains(&Some("score")) && stored.contains(&Some("perforate")));
}

#[test]
fn the_damaged_v76_golden_reads_the_option_defaults_with_a_notice() {
    let bytes = std::fs::read(fixture_path("plotter_page_damaged_v76.curvyo")).unwrap();
    let (s, view) = opened(&bytes);
    let perforate = &view["operations"][3]["numbers"];
    assert_eq!(
        perforate["cut_length_mm"], 2.0,
        "Cut length 0 reads as 2 mm"
    );
    assert_eq!(perforate["gap_length_mm"], 1.0);
    assert_eq!(perforate["blade_offset_mm"], 0.0, "3 mm is out of range");
    assert_eq!(
        view["notice"],
        "Some stored values could not be read and show their defaults."
    );
    let again = unpack(16, &s.pack("0.1.0").unwrap()).unwrap();
    let before = unpack(17, &bytes).unwrap();
    let options = |d: &Document| {
        let m = d.manufacturings()[0].id;
        d.operations(m)
            .unwrap()
            .into_iter()
            .map(|op| op.options)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        options(&again),
        options(&before),
        "nothing rewritten on read"
    );
}

#[test]
fn a_build_of_format_75_refuses_the_v76_goldens() {
    for name in ["plotter_page_v76.curvyo", "plotter_page_damaged_v76.curvyo"] {
        let bytes = std::fs::read(fixture_path(name)).unwrap();
        let version = read_manifest(&bytes)["format_version"].as_u64().unwrap();
        assert!(version > 75, "{name}: {version}");
    }
}

fn plotter_manufacturing(d: &Document) -> curvyo_document_core::NodeId {
    d.manufacturings()
        .into_iter()
        .find(|m| m.process == PLOTTER)
        .unwrap()
        .id
}

#[test]
fn the_v79_golden_reads_back_its_slice_4_kinds_and_tools() {
    let bytes = std::fs::read(fixture_path("plotter_page_v79.curvyo")).unwrap();
    assert_eq!(read_manifest(&bytes)["format_version"], 79);
    let (s, view) = opened(&bytes);
    let rows = rows(&view);
    for row in [
        ("Cut 1", "Rotary blade"),
        ("Wavy 1", "Set in Design Space"),
        ("Deboss 1", "Set in Design Space"),
        ("Engrave 1", "Set in Design Space"),
        ("Foil 1", "Foil bold"),
    ] {
        assert!(
            rows.contains(&(row.0.to_owned(), row.1.to_owned())),
            "{row:?} in {rows:?}"
        );
    }
    assert_eq!(view["notice"], Value::Null);
    let again = unpack(24, &s.pack("0.1.0").unwrap()).unwrap();
    let before = unpack(25, &bytes).unwrap();
    assert_eq!(again.manufacturings(), before.manufacturings());
    let stored: Vec<Option<String>> = again
        .operations(plotter_manufacturing(&again))
        .unwrap()
        .into_iter()
        .map(|op| op.kind)
        .collect();
    for kind in ["wavy", "deboss", "engrave_line", "foil"] {
        assert!(stored.contains(&Some(kind.to_owned())), "{kind}");
    }
    let copy = before.manufacturings()[0].profile.clone().unwrap();
    assert_eq!(
        copy["tools"].as_array().unwrap().len(),
        7,
        "the copy carries the Tools list"
    );
}

#[test]
fn the_damaged_v79_golden_reads_blade_and_size_as_defaults_with_a_notice() {
    let bytes = std::fs::read(fixture_path("plotter_page_damaged_v79.curvyo")).unwrap();
    let (s, view) = opened(&bytes);
    let rows = rows(&view);
    assert!(
        rows.contains(&("Cut 1".to_owned(), "Set in Design Space".to_owned())),
        "Fine-point"
    );
    assert!(rows.contains(&("Foil 1".to_owned(), "Foil medium".to_owned())));
    assert_eq!(
        view["notice"],
        "Some stored values could not be read and show their defaults."
    );
    let options = |d: &Document| {
        d.operations(plotter_manufacturing(d))
            .unwrap()
            .into_iter()
            .map(|op| op.options)
            .collect::<Vec<_>>()
    };
    let again = unpack(26, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        options(&again),
        options(&unpack(27, &bytes).unwrap()),
        "nothing rewritten"
    );
}

#[test]
fn a_build_of_format_78_refuses_the_v79_goldens() {
    for name in ["plotter_page_v79.curvyo", "plotter_page_damaged_v79.curvyo"] {
        let bytes = std::fs::read(fixture_path(name)).unwrap();
        let version = read_manifest(&bytes)["format_version"].as_u64().unwrap();
        assert!(version > 78, "{name}: {version}");
    }
}

// ---- Format 85 (`specs/0159` criterion 65, slice 5), written at 86 -------------------------------

fn read_or_write(name: &str, build: impl Fn() -> Vec<u8>) -> Vec<u8> {
    if std::env::var_os("CURVYO_WRITE_FIXTURES").is_some() {
        std::fs::write(fixture_path(name), build()).unwrap();
    }
    std::fs::read(fixture_path(name)).unwrap()
}

/// The v72 page on the Generic HPGL cutter: Cut 1 linked to "Vinyl" (Drag knife 40 %, 20 mm/s,
/// 1 pass) with Passes typed 2, and a test cut of 5 cells; the material is not in the library
/// the golden is opened with.
fn build_v86() -> Vec<u8> {
    let bytes = std::fs::read(fixture_path("plotter_page_v72.curvyo")).unwrap();
    let mut s = Session::open(60, &bytes).unwrap();
    s.resize_viewport(1600.0, 1000.0);
    let page = plotter_page(&unpack(61, &bytes).unwrap());
    assert!(s.activate_page(&page.id));
    assert!(s.pick_plotter_profile(curvyo_cutter_core::GENERIC_HPGL_CUTTER.id));
    let vinyl = s.add_cutter_material("Vinyl", "", [7; 16]).unwrap();
    assert!(s.add_cutter_set(&vinyl, "drag_knife"));
    assert_eq!(
        s.edit_cutter_material(&vinyl, "drag_knife.speed", "20"),
        Ok(true)
    );
    let view: Value = serde_json::from_str(&s.plotter_view_json()).unwrap();
    let cut: curvyo_document_core::NodeId = serde_json::from_value(
        view["operations"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["name"] == "Cut 1")
            .unwrap()["id"]
            .clone(),
    )
    .unwrap();
    assert!(s.use_cutter_material(&[cut], &vinyl));
    assert_eq!(s.edit_plotter_setting(cut, "passes", "2"), Ok(true));
    s.test_grid_press(None).unwrap();
    s.pack("0.1.0").unwrap()
}

/// The v86 golden with the test cut's Cells 0 and Pressure from 70 above Pressure to 60.
fn build_v86_damaged() -> Vec<u8> {
    let d = unpack(62, &read_or_write("plotter_page_v86.curvyo", build_v86)).unwrap();
    let ops = d.operations(plotter_manufacturing(&d)).unwrap();
    let test = ops
        .iter()
        .find(|op| op.kind.as_deref() == Some("test_cut"))
        .unwrap();
    let mut options = test.options.clone().unwrap().as_object().unwrap().clone();
    options.insert("cells".into(), serde_json::json!(0));
    options.insert("pressure_from_pct".into(), serde_json::json!(70));
    d.write_operation_options(test.id, &options).unwrap();
    curvyo_document_core::pack(&d, "0.1.0").unwrap()
}

#[test]
fn c65_the_v86_golden_reads_back_its_link_and_test_cut() {
    let bytes = read_or_write("plotter_page_v86.curvyo", build_v86);
    assert_eq!(read_manifest(&bytes)["format_version"], 86);
    let (s, view) = opened(&bytes);
    let rows = rows(&view);
    assert!(
        rows.contains(&(
            "Test cut 1".to_owned(),
            "20 to 60 %, 20 mm/s, 2 ×".to_owned()
        )),
        "{rows:?}"
    );
    let cut = view["operations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "Cut 1")
        .unwrap();
    // The material is not in this library: the stored state with the numbers last seen.
    assert_eq!(cut["numbers"]["material"]["value"], "Vinyl");
    assert_eq!(cut["numbers"]["material"]["missing"], true);
    assert_eq!(cut["numbers"]["pressure"], 40);
    assert_eq!(cut["numbers"]["speed"], 20);
    assert_eq!(cut["numbers"]["passes"], 2, "the override");
    assert_eq!(view["notice"], Value::Null);
    let again = unpack(63, &s.pack("0.1.0").unwrap()).unwrap();
    let before = unpack(64, &bytes).unwrap();
    let ops = |d: &Document| d.operations(plotter_manufacturing(d)).unwrap();
    assert_eq!(ops(&again), ops(&before), "nothing rewritten");
    let test = ops(&before)
        .into_iter()
        .find(|op| op.kind.as_deref() == Some("test_cut"))
        .unwrap();
    assert_eq!(test.members.len(), 10, "five squares and five triangles");
    assert_eq!(
        before
            .operation_records(test.id, curvyo_document_core::ItemRecord::Cell)
            .unwrap()
            .len(),
        10
    );
}

#[test]
fn c65_the_damaged_v86_golden_reads_the_test_cut_defaults_with_a_notice() {
    let bytes = read_or_write("plotter_page_damaged_v86.curvyo", build_v86_damaged);
    let (s, view) = opened(&bytes);
    let rows = rows(&view);
    assert!(
        rows.contains(&(
            "Test cut 1".to_owned(),
            "20 to 60 %, 20 mm/s, 2 ×".to_owned()
        )),
        "{rows:?}"
    );
    assert_eq!(
        view["notice"],
        "Some stored values could not be read and show their defaults."
    );
    let options = |d: &Document| {
        d.operations(plotter_manufacturing(d))
            .unwrap()
            .into_iter()
            .map(|op| op.options)
            .collect::<Vec<_>>()
    };
    let again = unpack(65, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(options(&again), options(&unpack(66, &bytes).unwrap()));
}

#[test]
fn a_build_of_format_84_refuses_the_v86_goldens() {
    for name in ["plotter_page_v86.curvyo", "plotter_page_damaged_v86.curvyo"] {
        let bytes = std::fs::read(fixture_path(name)).unwrap();
        let version = read_manifest(&bytes)["format_version"].as_u64().unwrap();
        assert!(version > 84, "{name}: {version}");
    }
}
