//! `specs/0151-generator-ui-polish` slice 4 item 3: the eyedropper of a Generator block's colour
//! rows (Finder colour, Background of a code): it takes the colour under the pointer into that
//! row, for the pending object (nothing written, remembered) and for a placed one (one step).

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use curvyo_document_core::Point;
use curvyo_editor_wasm::{Session, Tool};
use curvyo_ui_core::PaintTarget;
use serde_json::{Value, json};

const QR: &str = "curvyo.codes/qr";

fn session() -> Session {
    let mut s = Session::new(1);
    s.resize_viewport(1600.0, 900.0);
    // A solid background, so a press anywhere on the page takes a colour.
    s.set_background_hex("336699FF").unwrap();
    s.set_tool(Tool::Generators);
    s
}

fn panel(s: &Session) -> Value {
    serde_json::from_str(&s.generated_panel_json()).unwrap()
}

fn row<'a>(panel: &'a Value, key: &str) -> &'a Value {
    panel["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["param"]["key"] == key)
        .unwrap_or_else(|| panic!("no row {key}"))
}

#[test]
fn the_colour_rows_carry_their_pick_index_and_the_panel_says_which_is_picking() {
    let mut s = session();
    s.toggle_generator_kind(QR);
    let view = panel(&s);
    assert_eq!(view["picking_colour"], Value::Null);
    s.set_generated_value("finder_colour_on", "true");
    s.set_generated_value("background", "true");
    let view = panel(&s);
    let finder = row(&view, "finder_colour")["colour_index"]
        .as_u64()
        .unwrap();
    let background = row(&view, "background_colour")["colour_index"]
        .as_u64()
        .unwrap();
    assert_ne!(finder, background);
    s.begin_colour_pick(PaintTarget::from_name(&format!("generated-{background}")).unwrap());
    assert_eq!(panel(&s)["picking_colour"], json!(background));
}

#[test]
fn a_pick_sets_the_pending_objects_colour_and_a_placed_ones_in_one_step() {
    let mut s = session();
    s.toggle_generator_kind(QR);
    s.set_generated_value("background", "true");
    let index = row(&panel(&s), "background_colour")["colour_index"]
        .as_u64()
        .unwrap();
    let before = s.undo_len();
    s.begin_colour_pick(PaintTarget::from_name(&format!("generated-{index}")).unwrap());
    s.pointer_down(Point::new(150.0, 150.0), false);
    s.pointer_up(Point::new(150.0, 150.0), false, false);
    assert!(s.colour_pick_target().is_none(), "picking ended");
    assert_eq!(
        row(&panel(&s), "background_colour")["value"]["value"],
        json!({"r": 0x33, "g": 0x66, "b": 0x99}),
        "the pending value follows the pick"
    );
    assert_eq!(s.undo_len(), before, "a pending object writes no step");
    // Placed: the same pick is one undo step of the object.
    assert!(s.place_generated(100.0, 100.0));
    s.set_tool(Tool::Select);
    assert_eq!(s.selected_object_count(), 1);
    s.set_background_hex("FF8000FF").unwrap();
    let changes = |s: &mut Session| {
        let rows: Value = serde_json::from_str(&s.history_rows_json(0, 20)).unwrap();
        rows.as_array()
            .unwrap()
            .iter()
            .filter(|row| row["label"] == "change_parameter")
            .count()
    };
    assert_eq!(changes(&mut s), 0);
    s.begin_colour_pick(PaintTarget::from_name(&format!("generated-{index}")).unwrap());
    s.pointer_down(Point::new(150.0, 150.0), false);
    s.pointer_up(Point::new(150.0, 150.0), false, false);
    assert_eq!(changes(&mut s), 1, "one undo step of the object");
    assert_eq!(
        row(&panel(&s), "background_colour")["value"]["value"],
        json!({"r": 255, "g": 128, "b": 0})
    );
}
