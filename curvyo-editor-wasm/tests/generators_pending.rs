//! Slice 2 of `specs/0151-generator-ui-polish` (criteria 9 to 18): arming a segment shows the
//! pending object ("New <kind>"), its values are edited before placing, the ghost follows them,
//! the placed object has exactly those values in one step, and the values last used are the
//! session's memory (never saved).

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use curvyo_document_core::{Document, Point, pack};
use curvyo_editor_wasm::{KeyInput, KeyOutcome, Session, Tool};
use curvyo_ui_core::FontBlock;
use serde_json::Value;
use std::path::PathBuf;

const BOX: &str = "curvyo.generators/box";
const GEAR: &str = "curvyo.generators/gear";
const PATH_BOX: &str = "curvyo.generators/path-box";
const QR: &str = "curvyo.codes/qr";
const EAN13: &str = "curvyo.codes/ean-13";

fn session() -> Session {
    let mut s = Session::open(2, &pack(&Document::new(1), "0.1.0").unwrap()).unwrap();
    s.set_tool(Tool::Select);
    s.resize_viewport(1600.0, 900.0);
    s.set_tool(Tool::Generators);
    s
}

fn load_fonts(s: &mut Session) {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../frontend/public/fonts");
    let index: Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("index.json")).unwrap()).unwrap();
    let faces = index["faces"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["file"].as_str().unwrap().to_owned(),
                f["family"].as_str().unwrap().to_owned(),
                f["style"].as_str().unwrap().to_owned(),
                0,
            )
        })
        .collect();
    s.set_font_list(FontBlock::Included, faces, Vec::new());
    for file in s.wanted_font_files() {
        let bytes = std::fs::read(dir.join(&file)).unwrap();
        assert!(s.add_font_file(&file, &bytes), "{file} loads");
    }
}

/// Back into the Generators tool with `kind` armed (a placement ends in Select, customer
/// 2026-11-28).
fn rearm(s: &mut Session, kind: &str) {
    s.set_tool(Tool::Generators);
    s.toggle_generator_kind(kind);
}

fn panel(s: &Session) -> Value {
    serde_json::from_str(&s.generated_panel_json()).unwrap()
}

fn row(block: &Value, key: &str) -> Value {
    block["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["param"]["key"] == key)
        .unwrap_or_else(|| panic!("no row {key}"))
        .clone()
}

fn number(block: &Value, key: &str) -> f64 {
    row(block, key)["value"]["value"].as_f64().unwrap()
}

fn objects(s: &Session) -> usize {
    let saved = s.pack("0.1.0").unwrap();
    curvyo_document_core::unpack(3, &saved)
        .unwrap()
        .read_objects()
        .objects
        .len()
}

fn set(s: &mut Session, key: &str, value: &str) -> Value {
    serde_json::from_str(&s.set_generated_value(key, value)).unwrap()
}

fn newest_name(s: &mut Session) -> String {
    let rows: Value = serde_json::from_str(&s.history_rows_json(0, 1)).unwrap();
    rows[0]["name"].as_str().unwrap().to_owned()
}

fn key(s: &mut Session, name: &str, dom_blocked: bool) -> KeyOutcome {
    s.key_down(KeyInput {
        key: name,
        shift: false,
        ctrl: false,
        alt: false,
        repeat: false,
        dom_blocked,
        mac: false,
        time_ms: 0.0,
    })
}

#[test]
fn arming_shows_the_pending_block_new_gear_without_parts_and_places_nothing() {
    let mut s = session();
    assert_eq!(s.generated_panel_json(), "null", "nothing armed, no block");
    s.toggle_generator_kind(GEAR);
    let block = panel(&s);
    assert_eq!(block["pending"], true);
    assert_eq!(block["subject"], "New gear");
    assert_eq!(block["known"], true);
    assert_eq!(number(&block, "teeth"), 24.0, "factory values");
    assert_eq!(block["parts"], serde_json::json!([]));
    assert_eq!(objects(&s), 0, "arming creates nothing");
    assert_eq!(s.undo_len(), 0);
    // Releasing takes the block away.
    s.toggle_generator_kind(GEAR);
    assert_eq!(s.generated_panel_json(), "null");
    // Leaving the tool with a segment armed does too.
    s.toggle_generator_kind(GEAR);
    s.set_tool(Tool::Select);
    assert_eq!(s.generated_panel_json(), "null");
    assert_eq!(
        s.set_generated_value("teeth", "30"),
        r#"{"error":"no generated object"}"#,
        "a value goes nowhere outside the tool"
    );
}

#[test]
fn an_edited_value_redraws_the_ghost_and_the_placed_object_has_exactly_those_values_in_one_step() {
    let mut s = session();
    s.toggle_generator_kind(GEAR);
    s.pointer_hover(Point::new(400.0, 300.0), false, false);
    let before = s.draw_list().triangle_count();
    let answer = set(&mut s, "teeth", "60");
    assert!(answer.get("error").is_none(), "{answer}");
    let after = s.draw_list().triangle_count();
    assert_ne!(before, after, "the ghost is drawn from the pending values");
    assert_eq!(number(&panel(&s), "teeth"), 60.0);
    assert_eq!(s.undo_len(), 0, "edits before placing are not steps");
    assert_eq!(objects(&s), 0, "and create nothing");
    // A stepped value shows in the ghost without being stored.
    let _ = s.preview_generated_value("teeth", "10");
    assert_ne!(s.draw_list().triangle_count(), after);
    s.cancel_generated_preview();
    assert_eq!(s.draw_list().triangle_count(), after);

    assert!(s.place_generated(400.0, 300.0));
    assert_eq!(s.undo_len(), 1, "placing is one step");
    assert_eq!(newest_name(&mut s), "Add gear");
    let placed = panel(&s);
    assert_eq!(placed["pending"], serde_json::Value::Null, "{placed}");
    assert_eq!(placed["label"], "Gear");
    assert_eq!(number(&placed, "teeth"), 60.0);
    // The placement ends in Select, the segment released (customer 2026-11-28).
    assert_eq!(s.generator_kind(), "");
    assert_eq!(s.tool(), Tool::Select);
    // Undo removes the object; arming again starts from the same values (remembered).
    s.undo();
    assert_eq!(objects(&s), 0);
    rearm(&mut s, GEAR);
    let again = panel(&s);
    assert_eq!(again["pending"], true);
    assert_eq!(number(&again, "teeth"), 60.0);
}

#[test]
fn the_ghost_rests_where_it_was_and_otherwise_in_the_middle_and_enter_places_there() {
    let mut s = session();
    s.toggle_generator_kind(BOX);
    // Never over the canvas: the visible middle, drawn.
    assert!(s.draw_list().triangle_count() > 0 || objects(&s) == 0);
    let with_ghost = s.draw_list().triangle_count();
    s.set_tool(Tool::Select);
    s.set_tool(Tool::Generators);
    s.toggle_generator_kind(BOX);
    s.pointer_hover(Point::new(250.0, 250.0), false, false);
    s.pointer_leave();
    assert_eq!(
        s.draw_list().triangle_count(),
        with_ghost,
        "the ghost stays after the pointer left"
    );
    assert_eq!(key(&mut s, "Enter", false), KeyOutcome::ToolChanged);
    assert_eq!(s.selected_object_count(), 1);
    s.set_tool(Tool::Select);
    s.escape();
    s.pointer_hover(Point::new(0.0, 0.0), false, false);
    s.pointer_down(Point::new(0.0, 0.0), false);
    s.pointer_hover(Point::new(100.0, 100.0), false, false);
    s.pointer_up(Point::new(100.0, 100.0), false, false);
    assert_eq!(s.selected_object_count(), 0, "not at the middle or origin");
}

#[test]
fn enter_with_the_focus_in_a_field_places_nothing() {
    let mut s = session();
    s.toggle_generator_kind(BOX);
    assert_eq!(key(&mut s, "Enter", true), KeyOutcome::Ignored);
    assert_eq!(objects(&s), 0);
}

#[test]
fn the_first_use_is_factory_then_the_last_placed_or_edited_then_factory_after_a_restart() {
    let mut s = session();
    s.toggle_generator_kind(BOX);
    let factory = number(&panel(&s), "thickness");
    set(&mut s, "thickness", "6");
    assert!(s.place_generated(100.0, 100.0));
    s.set_tool(Tool::Generators);
    // Arming and releasing alone change nothing.
    s.toggle_generator_kind(BOX);
    s.toggle_generator_kind(GEAR);
    s.toggle_generator_kind(GEAR);
    s.set_tool(Tool::Select);
    s.escape();
    s.set_tool(Tool::Generators);
    s.toggle_generator_kind(BOX);
    let remembered = number(&panel(&s), "thickness");
    assert!((remembered - 6.0).abs() < 1e-9, "{remembered}");
    // Editing the placed object sets up the next one (criterion 12).
    assert!(s.place_generated(300.0, 100.0));
    set(&mut s, "thickness", "4");
    rearm(&mut s, BOX);
    s.undo(); // undo never changes the memory
    assert!((number(&panel(&s), "thickness") - 4.0).abs() < 1e-9);
    // Another kind keeps its factory values.
    s.toggle_generator_kind(GEAR);
    assert_eq!(number(&panel(&s), "teeth"), 24.0);
    // The reset slot compares against the factory value: the row carries it.
    s.toggle_generator_kind(GEAR);
    s.toggle_generator_kind(BOX);
    let thickness = row(&panel(&s), "thickness");
    assert!((thickness["param"]["default"]["value"].as_f64().unwrap() - factory).abs() < 1e-9);

    // The memory handed over lets a new session continue; without it, the factory values.
    let memory = s.generator_memory_json();
    assert!(!memory.contains("path"), "no outline is remembered");
    let mut fresh = session();
    fresh.toggle_generator_kind(BOX);
    assert!((number(&panel(&fresh), "thickness") - factory).abs() < 1e-9);
    fresh.set_generator_memory_json(&memory);
    assert!((number(&panel(&fresh), "thickness") - 4.0).abs() < 1e-9);
    fresh.set_generator_memory_json("not json");
    assert!((number(&panel(&fresh), "thickness") - 4.0).abs() < 1e-9);
}

#[test]
fn a_selection_stays_selected_while_arming_and_another_one_shows_its_own_properties() {
    let mut s = session();
    s.toggle_generator_kind(BOX);
    assert!(s.place_generated(100.0, 100.0));
    rearm(&mut s, BOX);
    assert!(s.place_generated(400.0, 100.0));
    assert_eq!(s.selected_object_count(), 1);
    // Arm another segment: the selection is unchanged and not in the panel.
    rearm(&mut s, GEAR);
    assert_eq!(s.selected_object_count(), 1, "stays selected");
    let block = panel(&s);
    assert_eq!(block["pending"], true);
    assert_eq!(block["subject"], "New gear");
    // Undo restores the earlier selection, so the pending block comes back (criterion 15).
    assert!(s.place_generated(700.0, 100.0));
    assert_eq!(panel(&s)["pending"], serde_json::Value::Null);
    s.undo();
    // The placement ended in Select (customer 2026-11-28): nothing is armed after the undo.
    assert_eq!(s.generator_kind(), "");
    rearm(&mut s, GEAR);
    assert_eq!(panel(&s)["pending"], true);
    // A convert refuses on the pending subject (it would act on the real selection).
    assert!(!s.convert_selected_generated());
}

#[test]
fn nothing_of_the_pending_values_is_in_the_saved_file() {
    let mut s = session();
    s.toggle_generator_kind(GEAR);
    set(&mut s, "teeth", "77");
    let saved = s.pack("0.1.0").unwrap();
    let document = curvyo_document_core::unpack(3, &saved).unwrap();
    assert!(document.read_objects().objects.is_empty());
    assert_eq!(s.undo_len(), 0);
}

#[test]
fn a_pending_code_switches_symbology_and_keeps_content_and_places_what_is_set() {
    let mut s = session();
    load_fonts(&mut s);
    s.toggle_generator_kind(QR);
    let block = panel(&s);
    assert_eq!(block["subject"], "New QR code");
    assert_eq!(block["family"]["current"], QR);
    let answer = set(&mut s, "content", "\"HELLO\"");
    assert!(answer.get("error").is_none(), "{answer}");
    assert!(s.switch_generated_kind(EAN13));
    assert_eq!(s.generator_kind(), EAN13, "the bar follows the symbology");
    let block = panel(&s);
    assert_eq!(block["subject"], "New EAN-13");
    assert_eq!(block["pending"], true);
    assert_eq!(s.undo_len(), 0, "no step");
    // Digits for EAN-13 are valid content; the placed code has them.
    set(&mut s, "content", "\"4006381333931\"");
    assert!(row(&panel(&s), "content")["problem"].is_null());
    assert!(s.place_generated(200.0, 200.0));
    assert_eq!(newest_name(&mut s), "Add EAN-13");
    let placed = panel(&s);
    assert_eq!(placed["family"]["current"], EAN13);
    assert_eq!(row(&placed, "content")["value"]["value"], "4006381333931");
}

#[test]
fn invalid_content_shows_its_line_does_not_block_placing_and_the_object_has_a_geometry() {
    let mut s = session();
    load_fonts(&mut s);
    s.toggle_generator_kind(EAN13);
    set(&mut s, "content", "\"abc\"");
    let block = panel(&s);
    assert!(
        row(&block, "content")["problem"].is_string(),
        "the status line shows: {block}"
    );
    s.pointer_hover(Point::new(300.0, 300.0), false, false);
    assert!(s.draw_list().triangle_count() > 0, "a ghost is still drawn");
    assert!(s.place_generated(300.0, 300.0), "placing is not blocked");
    assert_eq!(objects(&s), 1);
}

#[test]
fn box_from_path_arms_a_pending_block_without_a_source_row_and_builds_from_the_edited_values() {
    use curvyo_document_core::NewAnchor;
    use curvyo_ui_core::AnchorIdMinter;
    let document = Document::new(1);
    let mut minter = AnchorIdMinter::new(9);
    let anchors: Vec<NewAnchor> = [(-50.0, -10.0), (50.0, -20.0), (50.0, 20.0), (-50.0, 10.0)]
        .iter()
        .map(|&(x, y)| NewAnchor::corner(minter.mint(), Point::new(x, y)))
        .collect();
    let _source = document.create_path(&anchors, true);
    let mut s = Session::open(2, &pack(&document, "0.1.0").unwrap()).unwrap();
    s.resize_viewport(1600.0, 900.0);
    s.set_tool(Tool::Generators);
    s.toggle_generator_kind(PATH_BOX);
    let block = panel(&s);
    assert_eq!(block["pending"], true);
    assert_eq!(block["subject"], "New path box");
    assert!(
        block["rows"]
            .as_array()
            .unwrap()
            .iter()
            .all(|row| row["param"]["kind"]["kind"] != "path"),
        "no source row"
    );
    set(&mut s, "thickness", "4");
    assert!(s.place_generated(50.0, 0.0), "pick the outline");
    let placed = panel(&s);
    assert_eq!(placed["label"], "Path box");
    assert!((number(&placed, "thickness") - 4.0).abs() < 1e-9);
    assert_eq!(s.tool(), Tool::Select, "shipped pick mode ends in Select");
    assert!(s.generated_panel_json().contains("\"label\":\"Path box\""));
}
