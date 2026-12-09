//! The Picker tab's value fields and the CMYK profile in a session (`specs/0022-color-management`
//! R10, criteria 83 to 89, ADR p9z7).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines,
    missing_docs
)]

use curvyo_document_core::Point;
use curvyo_editor_wasm::{ColourSide, Session, Tool};
use curvyo_ui_core::StyleField;
use serde_json::Value;

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn ready() -> Session {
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
    s.colour_history_saved();
    s.load_colour_history(None);
    s
}

fn fields(s: &mut Session, side: ColourSide) -> Value {
    serde_json::from_str(&s.colour_model_json(side)).unwrap()
}

fn texts(v: &Value) -> Vec<String> {
    v["fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["text"].as_str().unwrap().to_owned())
        .collect()
}

fn reference() -> Vec<u8> {
    std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../curvyo-ui-core/tests/fixtures/icc/reference-cmyk.icc"
    ))
    .unwrap()
}

#[test]
fn the_fields_show_whole_numbers_of_the_chosen_model_and_the_model_is_one_for_both_blocks() {
    let mut s = ready();
    assert_eq!(
        s.set_style_text(StyleField::StrokeColor, "#D32F2F"),
        Ok(true)
    );
    let v = fields(&mut s, ColourSide::Stroke);
    assert_eq!(v["model"], "rgb");
    assert_eq!(texts(&v), ["211", "47", "47"]);
    assert_eq!(v["fields"][0]["name"], "Stroke red");
    assert!(s.set_colour_model("hsl"));
    let v = fields(&mut s, ColourSide::Stroke);
    assert_eq!(texts(&v), ["0", "65", "51"]);
    assert_eq!(v["fields"][0]["unit"], "°");
    assert_eq!(v["fields"][1]["unit"], "%");
    assert_eq!(
        fields(&mut s, ColourSide::Fill)["model"],
        "hsl",
        "one choice for both blocks"
    );
    assert!(s.set_colour_model("hsv"));
    assert_eq!(
        texts(&fields(&mut s, ColourSide::Stroke)),
        ["0", "78", "83"]
    );
    assert!(s.set_colour_model("cmyk"));
    let v = fields(&mut s, ColourSide::Stroke);
    assert_eq!(texts(&v), ["0", "78", "78", "17"]);
    assert_eq!(v["group"], "CMYK (no profile)");
    assert_eq!(v["fields"][3]["name"], "Stroke black");
    assert!(!s.set_colour_model("lab"));
}

#[test]
fn a_typed_value_is_one_commit_and_one_undo_step_and_keeps_the_alpha() {
    let mut s = ready();
    assert_eq!(
        s.set_style_text(StyleField::StrokeColor, "#D32F2F"),
        Ok(true)
    );
    assert_eq!(s.set_style_text(StyleField::StrokeOpacity, "50"), Ok(true));
    s.set_colour_model("hsv");
    let steps = s.history_len();
    assert_eq!(
        s.set_colour_field_text(ColourSide::Stroke, 0, "215°"),
        "committed"
    );
    assert_eq!(s.history_len(), steps + 1);
    let v = fields(&mut s, ColourSide::Stroke);
    assert_eq!(v["fields"][0]["text"], "215");
    assert_eq!(v["fields"][1]["text"], "78", "the other fields stay");
    assert_eq!(
        s.set_colour_field_text(ColourSide::Stroke, 0, "215"),
        "unchanged"
    );
    assert_eq!(
        s.history_len(),
        steps + 1,
        "a value left as it was commits nothing"
    );
    assert_eq!(
        s.set_colour_field_text(ColourSide::Stroke, 1, "101"),
        "invalid:range"
    );
    assert_eq!(
        s.set_colour_field_text(ColourSide::Stroke, 1, "x"),
        "invalid:number"
    );
    assert_eq!(s.history_len(), steps + 1);
    s.undo();
    assert_eq!(fields(&mut s, ColourSide::Stroke)["fields"][0]["text"], "0");
    // The opacity of 50 % was never touched.
    s.redo();
    assert!(s.set_colour_model("rgb"));
    let view: Value = serde_json::from_str(&s.colour_blocks_json()).unwrap();
    assert!(
        view["stroke"]["current"].as_str().unwrap().ends_with("80"),
        "{view}"
    );
}

#[test]
fn a_drag_previews_and_commits_once_on_release() {
    let mut s = ready();
    assert_eq!(
        s.set_style_text(StyleField::StrokeColor, "#D32F2F"),
        Ok(true)
    );
    s.set_colour_model("rgb");
    let steps = s.history_len();
    for v in [10.0, 40.0, 90.0] {
        s.preview_colour_field(ColourSide::Stroke, 0, v);
    }
    assert_eq!(s.history_len(), steps, "nothing is written while dragging");
    s.commit_style_preview();
    assert_eq!(s.history_len(), steps + 1);
    assert_eq!(
        fields(&mut s, ColourSide::Stroke)["fields"][0]["text"],
        "90"
    );
}

#[test]
fn a_grey_keeps_the_last_hue_and_saturation_in_the_fields() {
    let mut s = ready();
    s.set_colour_model("hsv");
    assert_eq!(
        s.set_style_text(StyleField::StrokeColor, "#D32F2F"),
        Ok(true)
    );
    let before = texts(&fields(&mut s, ColourSide::Stroke));
    assert_eq!(
        s.set_style_text(StyleField::StrokeColor, "#808080"),
        Ok(true)
    );
    let grey = texts(&fields(&mut s, ColourSide::Stroke));
    assert_eq!(grey[0], before[0]);
    assert_eq!(grey[1], before[1]);
    assert_eq!(grey[2], "50");
}

#[test]
fn without_a_profile_cmyk_is_the_plain_formula_and_a_profile_changes_the_values() {
    let mut s = ready();
    assert_eq!(
        s.set_style_text(StyleField::StrokeColor, "#D32F2F"),
        Ok(true)
    );
    s.set_colour_model("cmyk");
    let plain = texts(&fields(&mut s, ColourSide::Stroke));
    assert_eq!(
        s.load_cmyk_profile(&reference(), "reference-cmyk.icc"),
        Ok(())
    );
    let v = fields(&mut s, ColourSide::Stroke);
    assert_eq!(v["group"], "CMYK, Curvyo reference CMYK");
    assert_eq!(v["profile"], "Curvyo reference CMYK");
    assert_ne!(texts(&v), plain);
    // The colour itself is untouched (criterion 89).
    let view: Value = serde_json::from_str(&s.colour_blocks_json()).unwrap();
    assert_eq!(view["stroke"]["current"], "#D32F2FFF");
    assert!(s.forget_cmyk_profile());
    assert_eq!(texts(&fields(&mut s, ColourSide::Stroke)), plain);
    assert!(!s.forget_cmyk_profile(), "none loaded");
}

#[test]
fn a_refused_file_changes_nothing_and_says_why() {
    let mut s = ready();
    let refusal = s.load_cmyk_profile(b"junk", "x.icc").unwrap_err();
    assert_eq!(refusal.to_string(), "Not a CMYK profile.");
    let big = vec![0u8; 8 * 1024 * 1024 + 1];
    assert_eq!(
        s.load_cmyk_profile(&big, "big.icc")
            .unwrap_err()
            .to_string(),
        "File is too large."
    );
    s.set_colour_model("cmyk");
    assert_eq!(fields(&mut s, ColourSide::Stroke)["profile"], Value::Null);
}

#[test]
fn a_stored_profile_that_no_longer_reads_is_no_profile() {
    let mut s = ready();
    s.set_colour_model("cmyk");
    s.restore_cmyk_profile(b"damaged", "old.icc");
    assert_eq!(fields(&mut s, ColourSide::Stroke)["profile"], Value::Null);
    s.restore_cmyk_profile(&reference(), "reference-cmyk.icc");
    assert_eq!(
        fields(&mut s, ColourSide::Stroke)["profile"],
        "Curvyo reference CMYK"
    );
}

#[test]
fn the_project_never_holds_the_profile_or_cmyk_values() {
    let mut s = ready();
    s.load_cmyk_profile(&reference(), "reference-cmyk.icc")
        .unwrap();
    s.set_colour_model("cmyk");
    assert_eq!(
        s.set_colour_field_text(ColourSide::Stroke, 0, "50"),
        "committed"
    );
    let bytes = s.pack_for_save().unwrap();
    assert!(
        bytes.len() < 200_000,
        "the 2.7 MB profile is not in the file ({})",
        bytes.len()
    );
    let text = String::from_utf8_lossy(&bytes);
    assert!(!text.contains("Curvyo reference CMYK"));
}

#[test]
fn a_mixed_selection_shows_mixed_fields() {
    let mut s = ready();
    s.set_tool(Tool::Rectangle);
    s.pointer_down(pt(100.0, 0.0), false);
    s.pointer_up(pt(120.0, 20.0), false, false);
    // The new square is the selection: give it another colour, then select both.
    assert_eq!(
        s.set_style_text(StyleField::StrokeColor, "#FF0000"),
        Ok(true)
    );
    s.set_tool(Tool::Select);
    s.key_down(curvyo_editor_wasm::KeyInput {
        key: "a",
        ctrl: true,
        ..curvyo_editor_wasm::KeyInput::default()
    });
    assert_eq!(s.selected_object_count(), 2);
    let v = fields(&mut s, ColourSide::Stroke);
    assert!(
        v["fields"]
            .as_array()
            .unwrap()
            .iter()
            .all(|f| f["mixed"] == true && f["text"] == ""),
        "{v}"
    );
}

#[test]
fn the_fields_follow_a_drag_in_flight_and_a_held_arrow_key_is_one_undo_step() {
    let mut s = ready();
    assert_eq!(
        s.set_style_text(StyleField::StrokeColor, "#D32F2F"),
        Ok(true)
    );
    s.set_colour_model("rgb");
    let steps = s.history_len();
    let entries = s.colour_history().len();
    // A drag: the field shows what the drag shows, and so does the current colour.
    s.preview_colour_field(ColourSide::Stroke, 0, 40.0);
    assert_eq!(
        fields(&mut s, ColourSide::Stroke)["fields"][0]["text"],
        "40"
    );
    let view: Value = serde_json::from_str(&s.colour_blocks_json()).unwrap();
    assert!(
        view["stroke"]["current"]
            .as_str()
            .unwrap()
            .starts_with("#282F2F"),
        "{view}"
    );
    s.commit_style_preview();
    assert_eq!(s.history_len(), steps + 1);
    assert_eq!(s.colour_history().len(), entries + 1);
    // A held arrow key: each repeat previews from what is shown; the key-up commits once.
    let steps = s.history_len();
    let entries = s.colour_history().len();
    for _ in 0..5 {
        s.step_colour_field(ColourSide::Stroke, 0, 1);
    }
    assert_eq!(
        s.history_len(),
        steps,
        "nothing is written while the key is held"
    );
    assert_eq!(
        fields(&mut s, ColourSide::Stroke)["fields"][0]["text"],
        "45"
    );
    s.commit_style_preview();
    assert_eq!(s.history_len(), steps + 1, "one undo step");
    assert_eq!(s.colour_history().len(), entries + 1, "one history entry");
    s.undo();
    assert_eq!(
        fields(&mut s, ColourSide::Stroke)["fields"][0]["text"],
        "40"
    );
}

#[test]
fn an_edit_starts_from_the_values_the_fields_show() {
    let mut s = ready();
    s.set_colour_model("hsv");
    assert_eq!(
        s.set_style_text(StyleField::StrokeColor, "#2040CC"),
        Ok(true)
    );
    let shown = texts(&fields(&mut s, ColourSide::Stroke));
    assert_eq!(
        s.set_style_text(StyleField::StrokeColor, "#000000"),
        Ok(true)
    );
    let black = texts(&fields(&mut s, ColourSide::Stroke));
    assert_eq!(
        &black[..2],
        &shown[..2],
        "a black keeps the last hue and saturation"
    );
    assert_eq!(black[2], "0");
    // Typing V 50 on that black gives what the fields said: that hue and saturation at half value.
    assert_eq!(
        s.set_colour_field_text(ColourSide::Stroke, 2, "50"),
        "committed"
    );
    let after = texts(&fields(&mut s, ColourSide::Stroke));
    assert_eq!(after[2], "50");
    assert_eq!(&after[..2], &shown[..2]);
    let view: Value = serde_json::from_str(&s.colour_blocks_json()).unwrap();
    assert_ne!(view["stroke"]["current"], "#808080FF", "not a grey");
}

#[test]
fn a_mixed_selection_keeps_each_objects_alpha_when_a_field_is_edited() {
    let mut s = ready();
    assert_eq!(s.set_style_text(StyleField::StrokeOpacity, "50"), Ok(true));
    s.set_tool(Tool::Rectangle);
    s.pointer_down(pt(100.0, 0.0), false);
    s.pointer_up(pt(120.0, 20.0), false, false);
    assert_eq!(
        s.set_style_text(StyleField::StrokeColor, "#FF0000"),
        Ok(true)
    );
    s.set_tool(Tool::Select);
    s.key_down(curvyo_editor_wasm::KeyInput {
        key: "a",
        ctrl: true,
        ..curvyo_editor_wasm::KeyInput::default()
    });
    assert!(s.style_panel_view().stroke_opacity_mixed);
    s.set_colour_model("rgb");
    assert_eq!(
        s.set_colour_field_text(ColourSide::Stroke, 1, "200"),
        "committed"
    );
    assert!(
        s.style_panel_view().stroke_opacity_mixed,
        "the alphas are still 50 % and 100 %"
    );
}
