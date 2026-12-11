//! The project's colour history (`specs/0022-color-management` R5, criteria 59 to 63, ADR pbzb):
//! recorded with the app history, saved in the file, outside undo, empty in an older project.
//! `CURVYO_WRITE_FIXTURES=1` rewrites `colour_history_v110.curvyo`.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::path::PathBuf;

use curvyo_document_core::{CURRENT_FORMAT_VERSION, Point};
use curvyo_editor_wasm::{ColourSide, Session, Tool};
use curvyo_ui_core::StyleField;
use curvyo_ui_core::colour_swatch::Swatch;

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn swatch(hex: &str) -> Swatch {
    Swatch::from_hex(hex).unwrap()
}

/// A session with one selected square.
fn selected() -> Session {
    let mut s = Session::new(1);
    s.set_tool(Tool::Rectangle);
    s.pointer_down(pt(0.0, 0.0), false);
    s.pointer_up(pt(20.0, 20.0), false, false);
    s.set_tool(Tool::Select);
    s.escape();
    s.pointer_hover(pt(-15.0, -30.0), false, false);
    s.pointer_down(pt(-15.0, -30.0), false);
    s.pointer_hover(pt(35.0, 30.0), false, false);
    s.pointer_up(pt(35.0, 30.0), false, false);
    assert_eq!(s.selected_object_count(), 1);
    s
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

#[test]
fn a_commit_records_in_the_app_history_and_in_the_project() {
    let mut s = selected();
    assert_eq!(s.project_colour_history(), Vec::<String>::new());
    assert!(s.apply_colour_swatch(ColourSide::Fill, swatch("#112233FF")));
    assert_eq!(
        s.set_style_text(StyleField::StrokeColor, "#445566AA"),
        Ok(true)
    );
    assert_eq!(s.project_colour_history(), ["#445566AA", "#112233FF"]);
    let app: Vec<String> = s.colour_history().iter().map(|x| x.hex()).collect();
    assert_eq!(app, ["#445566AA", "#112233FF"]);
    let view: serde_json::Value = serde_json::from_str(&s.colour_blocks_json()).unwrap();
    assert_eq!(view["projectHistory"][0], "#445566AA");
}

#[test]
fn the_project_history_holds_24_with_the_dedupe_of_criterion_8() {
    let mut s = selected();
    for n in 0..30u8 {
        assert!(s.apply_colour_swatch(ColourSide::Fill, swatch(&format!("#{n:02X}0000FF"))));
    }
    let history = s.project_colour_history();
    assert_eq!(history.len(), 24);
    assert_eq!(history[0], "#1D0000FF");
    assert!(s.apply_colour_swatch(ColourSide::Fill, swatch("#100000FF")));
    let history = s.project_colour_history();
    assert_eq!(history[0], "#100000FF");
    assert_eq!(history.iter().filter(|h| *h == "#100000FF").count(), 1);
}

#[test]
fn undo_redo_and_the_timeline_never_touch_the_project_history() {
    let mut s = selected();
    let steps = s.history_len();
    assert!(s.apply_colour_swatch(ColourSide::Fill, swatch("#112233FF")));
    // The colour is one step; recording the project history added none.
    assert_eq!(s.history_len(), steps + 1);
    s.undo();
    assert_eq!(
        s.project_colour_history(),
        ["#112233FF"],
        "undo does not remove the entry"
    );
    s.redo();
    assert_eq!(s.project_colour_history(), ["#112233FF"]);
    assert!(s.apply_colour_swatch(ColourSide::Fill, swatch("#778899FF")));
    s.undo();
    s.undo();
    assert_eq!(s.project_colour_history(), ["#778899FF", "#112233FF"]);
}

#[test]
fn apply_save_close_open_keeps_the_project_history_in_order_and_the_app_history_alone() {
    let mut s = selected();
    assert!(s.apply_colour_swatch(ColourSide::Fill, swatch("#112233FF")));
    assert!(s.apply_colour_swatch(ColourSide::Fill, swatch("#778899FF")));
    let bytes = s.pack_for_save().unwrap();
    let mut reopened = Session::open(2, &bytes).unwrap();
    assert_eq!(
        reopened.project_colour_history(),
        ["#778899FF", "#112233FF"]
    );
    // Opening a project never changes the app history (criterion 63).
    reopened.load_colour_history(Some("{\"format_version\":1,\"entries\":[\"#AABBCCDD\"]}"));
    let app: Vec<String> = reopened.colour_history().iter().map(|x| x.hex()).collect();
    assert_eq!(app.last().map(String::as_str), Some("#AABBCCDD"));
    let manifest = read_manifest(&bytes);
    assert_eq!(manifest["format_version"], CURRENT_FORMAT_VERSION);
}

fn read_manifest(bytes: &[u8]) -> serde_json::Value {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    serde_json::from_reader(zip.by_name("manifest.json").unwrap()).unwrap()
}

#[test]
fn a_project_of_an_older_build_opens_with_an_empty_history_and_nothing_is_written() {
    let bytes = std::fs::read(fixture("cnc_page_v108.curvyo")).unwrap();
    let mut s = Session::open(1, &bytes).unwrap();
    assert_eq!(s.project_colour_history(), Vec::<String>::new());
    let view: serde_json::Value = serde_json::from_str(&s.colour_blocks_json()).unwrap();
    assert_eq!(view["projectHistory"].as_array().unwrap().len(), 0);
}

#[test]
fn the_v110_golden_reads_back_its_history() {
    let build = || {
        let mut s = selected();
        assert!(s.apply_colour_swatch(ColourSide::Fill, swatch("#112233FF")));
        assert!(s.apply_colour_swatch(ColourSide::Fill, swatch("#44556680")));
        s.pack_for_save().unwrap()
    };
    if std::env::var_os("CURVYO_WRITE_FIXTURES").is_some() {
        std::fs::write(fixture("colour_history_v110.curvyo"), build()).unwrap();
    }
    let bytes = std::fs::read(fixture("colour_history_v110.curvyo")).unwrap();
    assert_eq!(read_manifest(&bytes)["format_version"], 110);
    let s = Session::open(3, &bytes).unwrap();
    assert_eq!(s.project_colour_history(), ["#44556680", "#112233FF"]);
}
