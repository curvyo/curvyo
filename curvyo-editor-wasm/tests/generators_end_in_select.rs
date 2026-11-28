//! Customer decisions of 2026-11-28 on `specs/0151-generator-ui-polish` slices 1 and 2 (after PR
//! #535): a placement by click or Enter ends in the Select tool with the new object selected and
//! the segment released; with nothing armed a press on an object selects it in the Select tool,
//! a press on empty canvas does nothing; a release without a press (the right button, whose press
//! the host drops, `frontend/tests/secondaryPress.test.ts`) places nothing.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use curvyo_document_core::{Document, Point, pack};
use curvyo_editor_wasm::{KeyInput, KeyOutcome, Session, Tool};

const GEAR: &str = "curvyo.generators/gear";

fn session() -> Session {
    let mut s = Session::open(2, &pack(&Document::new(1), "0.1.0").unwrap()).unwrap();
    s.set_tool(Tool::Select);
    s.resize_viewport(1600.0, 900.0);
    s.set_tool(Tool::Generators);
    s
}

fn click(s: &mut Session, at: Point) {
    s.pointer_hover(at, false, false);
    s.pointer_down(at, false);
    s.pointer_up(at, false, false);
}

fn enter(s: &mut Session) -> KeyOutcome {
    s.key_down(KeyInput {
        key: "Enter",
        shift: false,
        ctrl: false,
        alt: false,
        repeat: false,
        dom_blocked: false,
        mac: false,
        time_ms: 0.0,
    })
}

#[test]
fn a_click_placement_ends_in_select_with_the_object_selected_and_the_segment_released() {
    let mut s = session();
    s.toggle_generator_kind(GEAR);
    click(&mut s, Point::new(300.0, 300.0));
    assert_eq!(s.undo_len(), 1, "one object placed");
    assert_eq!(s.tool(), Tool::Select);
    assert_eq!(s.selected_object_count(), 1);
    assert_eq!(s.generator_kind(), "", "the segment is released");
    // Back in the tool, nothing is armed.
    s.set_tool(Tool::Generators);
    assert_eq!(s.generator_kind(), "");
}

#[test]
fn an_enter_placement_ends_in_select_too() {
    let mut s = session();
    s.toggle_generator_kind(GEAR);
    assert_eq!(enter(&mut s), KeyOutcome::ToolChanged);
    assert_eq!(s.undo_len(), 1);
    assert_eq!(s.tool(), Tool::Select);
    assert_eq!(s.selected_object_count(), 1);
    assert_eq!(s.generator_kind(), "");
}

#[test]
fn with_nothing_armed_a_press_on_an_object_selects_it_in_select_and_empty_canvas_does_nothing() {
    let mut s = session();
    s.toggle_generator_kind(GEAR);
    assert!(s.place_generated(300.0, 300.0));
    // Placing ended in Select; a click on empty canvas there deselects.
    click(&mut s, Point::new(1200.0, 800.0));
    assert_eq!(s.selected_object_count(), 0);
    s.set_tool(Tool::Generators);
    assert_eq!(s.generator_kind(), "");
    // Empty canvas: nothing placed, nothing selected, the tool stays.
    click(&mut s, Point::new(1200.0, 800.0));
    assert_eq!(s.undo_len(), 1);
    assert_eq!(s.selected_object_count(), 0);
    assert_eq!(s.tool(), Tool::Generators);
    // The gear's outline (pitch radius 24 mm): selected, in the Select tool, nothing placed.
    click(&mut s, Point::new(324.0, 300.0));
    assert_eq!(s.undo_len(), 1, "nothing placed");
    assert_eq!(s.tool(), Tool::Select);
    assert_eq!(s.selected_object_count(), 1);
}

#[test]
fn a_release_without_a_press_places_nothing() {
    let mut s = session();
    s.toggle_generator_kind(GEAR);
    s.pointer_hover(Point::new(300.0, 300.0), false, false);
    s.pointer_up(Point::new(300.0, 300.0), false, false);
    assert_eq!(s.undo_len(), 0, "nothing placed");
    assert_eq!(s.generator_kind(), GEAR, "the arming is unchanged");
    assert_eq!(s.tool(), Tool::Generators);
}
