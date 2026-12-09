//! The colour block's session behaviour (`specs/0022-color-management` criteria 5 to 8, 10, 11,
//! 14 to 21, 23): the old colours, the colour history, palettes and their host writes.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::too_many_lines)]

use std::fmt::Write as _;

use curvyo_document_core::Point;
use curvyo_editor_wasm::{ColourSide, PaletteWrite, Session, Tool};
use curvyo_ui_core::StyleField;
use curvyo_ui_core::colour_swatch::Swatch;
use serde_json::Value;

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

/// `n` 20 mm squares in a row, 40 mm apart.
fn squares(n: u32) -> Session {
    let mut s = Session::new(1);
    for k in 0..n {
        s.set_tool(Tool::Rectangle);
        let x = f64::from(k) * 40.0;
        s.pointer_down(pt(x, 0.0), false);
        s.pointer_up(pt(x + 20.0, 20.0), false, false);
    }
    s
}

/// Selects the squares `which` (contiguous) with a marquee.
fn select(s: &mut Session, which: &[u32]) {
    let lo = f64::from(*which.iter().min().unwrap());
    let hi = f64::from(*which.iter().max().unwrap());
    s.set_tool(Tool::Select);
    s.escape();
    let from = pt(lo * 40.0 - 15.0, -30.0);
    let to = pt(hi * 40.0 + 35.0, 30.0);
    s.pointer_hover(from, false, false);
    s.pointer_down(from, false);
    s.pointer_hover(to, false, false);
    s.pointer_up(to, false, false);
    assert_eq!(s.selected_object_count(), which.len());
}

fn blocks(s: &mut Session) -> Value {
    serde_json::from_str(&s.colour_blocks_json()).unwrap()
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

fn history(s: &Session) -> Vec<String> {
    s.colour_history().iter().map(|x| x.hex()).collect()
}

/// A session with `n` squares whose first is selected and an empty history.
fn ready(n: u32) -> Session {
    let mut s = squares(n);
    select(&mut s, &[0]);
    s.colour_history_saved();
    s.load_colour_history(None);
    s.take_palette_outbox();
    s
}

fn swatch(hex: &str) -> Swatch {
    Swatch::from_hex(hex).unwrap()
}

fn set_hex(s: &mut Session, field: StyleField, hex: &str) {
    assert_eq!(s.set_style_text(field, hex), Ok(true));
}

// ----------------------------------------------------------- old and current (5, 6)

#[test]
fn old_is_taken_when_the_selection_changes_and_kept_by_edits_and_undo() {
    let mut s = ready(2);
    let first = text(&blocks(&mut s)["stroke"]["old"]).to_owned();
    assert_eq!(blocks(&mut s)["stroke"]["differs"], false);
    set_hex(&mut s, StyleField::StrokeColor, "#AA0000FF");
    let b = blocks(&mut s);
    assert_eq!(text(&b["stroke"]["old"]), first);
    assert_eq!(text(&b["stroke"]["current"]), "#AA0000FF");
    assert_eq!(b["stroke"]["differs"], true);
    s.undo();
    let b = blocks(&mut s);
    assert_eq!(text(&b["stroke"]["old"]), first);
    s.redo();
    // Another object, then back: old is the colour the object has by then.
    select(&mut s, &[1]);
    assert_eq!(text(&blocks(&mut s)["stroke"]["old"]), first);
    select(&mut s, &[0]);
    let b = blocks(&mut s);
    assert_eq!(text(&b["stroke"]["old"]), "#AA0000FF");
    assert_eq!(b["stroke"]["differs"], false);
}

#[test]
fn applying_right_after_a_selection_keeps_the_colour_before_it_as_old() {
    let mut s = squares(2);
    select(&mut s, &[1]);
    // No read of the view between the selection and the apply.
    assert!(s.apply_colour_swatch(ColourSide::Stroke, swatch("#00AA00FF")));
    let b = blocks(&mut s);
    assert_ne!(text(&b["stroke"]["old"]), "#00AA00FF");
    assert_eq!(b["stroke"]["differs"], true);
}

#[test]
fn restore_old_is_one_undo_step_and_inert_when_nothing_differs() {
    let mut s = ready(1);
    let old = text(&blocks(&mut s)["stroke"]["old"]).to_owned();
    let steps = s.history_len();
    assert!(!s.restore_old_colours(ColourSide::Stroke));
    assert_eq!(s.history_len(), steps);
    set_hex(&mut s, StyleField::StrokeColor, "#0000BBCC");
    let steps = s.history_len();
    assert!(s.restore_old_colours(ColourSide::Stroke));
    assert_eq!(s.history_len(), steps + 1);
    let b = blocks(&mut s);
    assert_eq!(text(&b["stroke"]["current"]), old);
    assert_eq!(b["stroke"]["differs"], false);
    s.undo();
    assert_eq!(text(&blocks(&mut s)["stroke"]["current"]), "#0000BBCC");
}

#[test]
fn restore_gives_each_object_its_own_old_colour_and_leaves_paint_alone() {
    let mut s = squares(2);
    select(&mut s, &[0]);
    set_hex(&mut s, StyleField::FillColor, "#FF0000FF");
    s.set_fill_paint(true);
    select(&mut s, &[1]);
    set_hex(&mut s, StyleField::FillColor, "#0000FFFF");
    s.set_fill_paint(false);
    select(&mut s, &[0, 1]);
    let b = blocks(&mut s);
    assert_eq!(b["fill"]["oldMixed"], true);
    assert!(s.apply_colour_swatch(ColourSide::Fill, swatch("#00FF00FF")));
    assert_eq!(text(&blocks(&mut s)["fill"]["current"]), "#00FF00FF");
    assert!(s.restore_old_colours(ColourSide::Fill));
    let b = blocks(&mut s);
    assert_eq!(b["fill"]["currentMixed"], true);
    // The second object's fill was off and stays off.
    select(&mut s, &[1]);
    let view = s.style_panel_view();
    assert!(!view.fill_rows);
    select(&mut s, &[0]);
    assert_eq!(text(&blocks(&mut s)["fill"]["current"]), "#FF0000FF");
}

#[test]
fn restore_does_not_turn_a_stroke_back_on() {
    let mut s = squares(2);
    select(&mut s, &[0, 1]);
    let before = blocks(&mut s);
    assert_eq!(before["stroke"]["differs"], false);
    set_hex(&mut s, StyleField::StrokeColor, "#10203040");
    s.set_stroke_paint(false);
    assert!(s.restore_old_colours(ColourSide::Stroke));
    assert!(!s.style_panel_view().stroke_rows, "the stroke stays off");
}

// ----------------------------------------------------------- history (7, 8, 10, 11)

#[test]
fn a_hex_commit_a_picker_release_and_a_swatch_click_each_record_one_entry() {
    let mut s = ready(1);
    set_hex(&mut s, StyleField::StrokeColor, "#2F6FEEFF");
    assert_eq!(history(&s), ["#2F6FEEFF"]);
    // A drag records on release only.
    s.preview_style_hsv(StyleField::StrokeColor, 10.0, 1.0, 1.0);
    s.preview_style_hsv(StyleField::StrokeColor, 20.0, 1.0, 1.0);
    assert_eq!(history(&s).len(), 1);
    s.commit_style_preview();
    assert_eq!(history(&s).len(), 2);
    assert!(s.apply_colour_swatch(ColourSide::Fill, swatch("#12345678")));
    assert_eq!(history(&s)[0], "#12345678");
    assert_eq!(history(&s).len(), 3);
}

#[test]
fn opacity_edits_noops_and_reverted_drags_record_nothing() {
    let mut s = ready(1);
    set_hex(&mut s, StyleField::StrokeColor, "#2F6FEEFF");
    s.take_palette_outbox();
    assert_eq!(s.set_style_text(StyleField::StrokeOpacity, "50"), Ok(true));
    assert_eq!(
        history(&s).len(),
        1,
        "an Opacity field edit records nothing"
    );
    set_hex(&mut s, StyleField::StrokeColor, "#2F6FEE40");
    assert_eq!(history(&s).len(), 2);
    // The same colour again changes nothing.
    let len = history(&s).len();
    assert_eq!(
        s.set_style_text(StyleField::StrokeColor, "#2F6FEE40"),
        Ok(true)
    );
    assert_eq!(history(&s).len(), len);
    s.preview_style_hsv(StyleField::StrokeColor, 120.0, 1.0, 1.0);
    s.cancel_style_preview();
    s.commit_style_preview();
    assert_eq!(history(&s).len(), len);
}

#[test]
fn the_history_holds_24_and_an_equal_entry_moves_to_the_front() {
    let mut s = ready(1);
    for n in 0..26u8 {
        assert!(s.apply_colour_swatch(ColourSide::Fill, swatch(&format!("#{n:02X}0000FF"))));
    }
    let entries = history(&s);
    assert_eq!(entries.len(), 24);
    assert_eq!(entries[0], "#190000FF");
    assert_eq!(entries[23], "#020000FF");
    // Colours of a difference of alpha are separate entries.
    assert!(s.apply_colour_swatch(ColourSide::Fill, swatch("#190000A0")));
    assert_eq!(history(&s).len(), 24);
    assert!(s.apply_colour_swatch(ColourSide::Fill, swatch("#100000FF")));
    let entries = history(&s);
    assert_eq!(entries[0], "#100000FF");
    assert_eq!(entries.iter().filter(|e| *e == "#100000FF").count(), 1);
}

#[test]
fn a_mixed_alpha_selection_records_alpha_ff() {
    let mut s = squares(2);
    select(&mut s, &[0]);
    set_hex(&mut s, StyleField::StrokeColor, "#00000080");
    select(&mut s, &[1]);
    set_hex(&mut s, StyleField::StrokeColor, "#000000FF");
    select(&mut s, &[0, 1]);
    s.colour_history_saved();
    s.load_colour_history(None);
    // The picker keeps each object's alpha and sets the RGB of both.
    s.preview_style_hsv(StyleField::StrokeColor, 0.0, 1.0, 1.0);
    s.commit_style_preview();
    assert_eq!(history(&s), ["#FF0000FF"]);
}

#[test]
fn a_swatch_click_is_one_step_with_alpha_and_never_turns_a_fill_on() {
    let mut s = ready(1);
    s.set_fill_paint(false);
    let steps = s.history_len();
    assert!(s.apply_colour_swatch(ColourSide::Fill, swatch("#336699AA")));
    assert_eq!(s.history_len(), steps + 1);
    assert!(!s.style_panel_view().fill_rows, "the fill stays off");
    s.set_stroke_paint(false);
    assert!(s.apply_colour_swatch(ColourSide::Stroke, swatch("#336699AA")));
    assert!(s.style_panel_view().stroke_rows, "the stroke turns on");
    s.undo();
    s.undo();
    // Undo takes the colour back and does not remove the entries.
    assert_eq!(history(&s).len(), 1);
}

#[test]
fn the_eyedropper_records_the_picked_colour() {
    let mut s = squares(2);
    select(&mut s, &[1]);
    // Square 0 is the colour source: give it a fill and take it with the eyedropper.
    select(&mut s, &[0]);
    set_hex(&mut s, StyleField::FillColor, "#C0FFEEFF");
    s.set_fill_paint(true);
    select(&mut s, &[1]);
    s.colour_history_saved();
    s.load_colour_history(None);
    s.begin_colour_pick(curvyo_ui_core::PaintTarget::Fill);
    let at = pt(10.0, 10.0);
    s.pointer_hover(at, false, false);
    s.pointer_down(at, false);
    s.pointer_up(at, false, false);
    assert_eq!(history(&s), ["#C0FFEEFF"]);
}

#[test]
fn the_history_text_is_shared_through_read_put_first_write() {
    let mut s = ready(1);
    set_hex(&mut s, StyleField::StrokeColor, "#2F6FEEFF");
    let writes = s.take_palette_outbox();
    let [PaletteWrite::History { swatch: first }] = &writes[..] else {
        panic!("one history write expected, got {writes:?}");
    };
    let stored = s.merge_colour_history(None, *first).unwrap();
    s.colour_history_saved();
    // Another window recorded an entry in the meantime.
    let other = ready(1);
    let stored = other
        .merge_colour_history(Some(&stored), swatch("#AABBCCDD"))
        .unwrap();
    s.load_colour_history(Some(&stored));
    assert_eq!(history(&s), ["#AABBCCDD", "#2F6FEEFF"]);
    // After a restart the list is the same.
    let mut restarted = Session::new(2);
    restarted.load_colour_history(Some(&stored));
    assert_eq!(history(&restarted), history(&s));
}

#[test]
fn a_newer_history_file_is_never_written_and_a_damaged_one_starts_empty() {
    let mut s = ready(1);
    s.load_colour_history(Some("{\"format_version\":2,\"entries\":[]}"));
    set_hex(&mut s, StyleField::StrokeColor, "#2F6FEEFF");
    assert_eq!(history(&s), ["#2F6FEEFF"], "kept in memory for this run");
    assert!(s.take_palette_outbox().is_empty(), "nothing to write");
    // A refresh from the host does not drop the entries of this run.
    s.load_colour_history(Some("{\"format_version\":2,\"entries\":[]}"));
    assert_eq!(history(&s), ["#2F6FEEFF"]);
    s.load_colour_history(Some("not json"));
    assert_eq!(history(&s), Vec::<String>::new());
}

// ----------------------------------------------------------- palettes (12 to 21, 23)

fn add_current(s: &mut Session) -> Result<(), curvyo_ui_core::palettes::PaletteRefusal> {
    s.add_current_colour(ColourSide::Stroke, 10)
}

#[test]
fn a_fresh_install_has_no_palette_and_the_buttons_say_so() {
    let mut s = ready(1);
    let b = blocks(&mut s);
    assert_eq!(b["palettes"].as_array().unwrap().len(), 0);
    assert!(b["active"].is_null());
    assert_eq!(text(&b["stroke"]["addCause"]), "No palette");
    assert_eq!(
        s.add_current_colour(ColourSide::Stroke, 1),
        Err(curvyo_ui_core::palettes::PaletteRefusal::NoPalette)
    );
    assert!(
        s.take_palette_outbox().is_empty(),
        "nothing creates a palette on its own"
    );
    let first = s.new_palette(5).unwrap();
    let copy = s.copy_palette(&first, 6);
    assert!(copy.is_err() || blocks(&mut s)["palettes"].as_array().unwrap().len() == 2);
}

#[test]
fn palette_edits_are_stored_at_once_and_are_no_document_step() {
    let mut s = ready(1);
    set_hex(&mut s, StyleField::StrokeColor, "#2F6FEEFF");
    s.take_palette_outbox();
    let steps = s.history_len();
    let dirty = s.is_dirty();
    let id = s.new_palette(100).unwrap();
    assert_eq!(s.rename_palette(&id, "  Workshop ", 101), Ok(None));
    assert_eq!(add_current(&mut s), Ok(()));
    assert_eq!(s.history_len(), steps);
    assert_eq!(s.is_dirty(), dirty);
    let writes = s.take_palette_outbox();
    assert!(matches!(writes[0], PaletteWrite::Write { .. }));
    assert!(matches!(writes[1], PaletteWrite::Choice { .. }));
    let last_text = writes
        .iter()
        .rev()
        .find_map(|w| match w {
            PaletteWrite::Write { text, .. } => Some(text.clone()),
            _ => None,
        })
        .unwrap();
    assert!(last_text.contains("Name: Workshop") && last_text.contains("2F6FEE"));
    // After a restart the palette is as before.
    let mut restarted = Session::new(2);
    restarted.load_palettes(&[(format!("{id}.gpl"), last_text)], &[], true, None);
    let b = blocks(&mut restarted);
    assert_eq!(text(&b["palettes"][0]["name"]), "Workshop");
    assert_eq!(b["palettes"][0]["entries"][0]["hex"], "#2F6FEEFF");
}

#[test]
fn add_current_is_refused_for_every_cause_in_the_order_of_the_spec() {
    let mut s = ready(2);
    set_hex(&mut s, StyleField::StrokeColor, "#2F6FEEFF");
    let id = s.new_palette(1).unwrap();
    assert_eq!(text(&blocks(&mut s)["stroke"]["addCause"]), "");
    assert_eq!(add_current(&mut s), Ok(()));
    assert_eq!(
        text(&blocks(&mut s)["stroke"]["addCause"]),
        "Already in the palette"
    );
    // A palette of 512 entries is full (criterion 49).
    let mut file = String::from("GIMP Palette\nName: Full\n");
    for n in 0..512u32 {
        let _ = writeln!(file, "{} {} 7", n % 256, n / 256);
    }
    let full = s.import_gpl(file.as_bytes(), "full.gpl", 3).unwrap();
    assert_eq!(full.count, 512);
    set_hex(&mut s, StyleField::StrokeColor, "#FEDCBAFF");
    assert_eq!(
        text(&blocks(&mut s)["stroke"]["addCause"]),
        "The palette is full"
    );
    assert!(add_current(&mut s).is_err());
    // A mixed selection.
    s.remove_palette_entry(&full.id, 511, 5).unwrap();
    s.delete_palette(&id).unwrap();
    select(&mut s, &[0, 1]);
    assert_eq!(
        text(&blocks(&mut s)["stroke"]["addCause"]),
        "The selected colors differ"
    );
    assert!(add_current(&mut s).is_err());
}

#[test]
fn the_cap_is_100_user_palettes_and_unreadable_ones_are_counted_and_do_not_count() {
    let mut s = ready(1);
    let first = s.new_palette(1).unwrap();
    let mut last = first.clone();
    let mut previous = first.clone();
    for n in 2..=100 {
        previous = last;
        last = s.new_palette(n).unwrap();
    }
    assert!(s.new_palette(101).is_err());
    assert!(s.copy_palette(&first, 101).is_err());
    assert_eq!(blocks(&mut s)["atCap"], true);
    s.delete_palette(&last).unwrap();
    assert_eq!(blocks(&mut s)["atCap"], false);
    assert_eq!(
        blocks(&mut s)["active"],
        previous.as_str(),
        "the previous palette is active"
    );
    // A palette that is damaged or newer counts for the notice only.
    let mut t = Session::new(2);
    t.load_palettes(
        &[
            (
                "0b6c3f1e-2a4d-4b8e-9c7f-1d2e3f4a5b6c.gpl".to_owned(),
                "{".to_owned(),
            ),
            (
                "1a2b3c4d-1111-4222-8333-444455556666.gpl".to_owned(),
                "{\"format_version\":2}".to_owned(),
            ),
        ],
        &[],
        true,
        None,
    );
    let view = blocks(&mut t);
    assert_eq!(view["unreadable"], 2);
    assert_eq!(view["atCap"], false);
    assert!(t.new_palette(1).is_ok());
}

#[test]
fn removing_and_moving_entries_are_stored_() {
    let mut s = ready(1);
    let id = s.new_palette(1).unwrap();
    for hex in ["#010000FF", "#020000FF", "#030000FF"] {
        s.apply_colour_swatch(ColourSide::Stroke, swatch(hex));
        add_current(&mut s).unwrap();
    }
    s.move_palette_entry(&id, 0, 2, 5).unwrap();
    s.remove_palette_entry(&id, 0, 6).unwrap();
    let b = blocks(&mut s);
    let hexes: Vec<&str> = b["palettes"][0]["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| text(&e["hex"]))
        .collect();
    assert_eq!(hexes, ["#030000FF", "#010000FF"]);
    assert!(s.move_palette_entry("missing", 0, 1, 7).is_err());
    assert!(s.remove_palette_entry("missing", 0, 7).is_err());
}

#[test]
fn the_active_palette_is_kept_in_the_choice_file() {
    let mut s = ready(1);
    let id = s.new_palette(1).unwrap();
    let writes = s.take_palette_outbox();
    let choice = writes
        .iter()
        .find_map(|w| match w {
            PaletteWrite::Choice { text } => Some(text.clone()),
            _ => None,
        })
        .unwrap();
    let record = writes
        .iter()
        .find_map(|w| match w {
            PaletteWrite::Write { text, .. } => Some(text.clone()),
            _ => None,
        })
        .unwrap();
    let mut t = Session::new(2);
    t.load_palettes(&[(format!("{id}.gpl"), record)], &[], true, Some(&choice));
    assert_eq!(blocks(&mut t)["active"], id.as_str());
    // The old choice file named "basic": no palette is active (criterion 46).
    let mut old = Session::new(3);
    old.load_palettes(
        &[],
        &[],
        true,
        Some("{\"format_version\":1,\"active\":\"basic\"}"),
    );
    assert!(blocks(&mut old)["active"].is_null());
}

#[test]
fn history_and_palette_clicks_apply_to_all_selected_objects_of_a_mixed_selection() {
    let mut s = squares(2);
    select(&mut s, &[0]);
    set_hex(&mut s, StyleField::StrokeColor, "#FF0000FF");
    select(&mut s, &[0, 1]);
    let b = blocks(&mut s);
    assert_eq!(b["stroke"]["currentMixed"], true);
    assert!(b["stroke"]["current"].is_null());
    assert!(s.apply_colour_swatch(ColourSide::Stroke, swatch("#00FF00FF")));
    let b = blocks(&mut s);
    assert_eq!(text(&b["stroke"]["current"]), "#00FF00FF");
    assert_eq!(b["stroke"]["oldMixed"], true);
}

#[test]
fn an_entry_whose_write_failed_is_kept_and_goes_into_the_next_write() {
    let mut s = ready(1);
    set_hex(&mut s, StyleField::StrokeColor, "#2F6FEEFF");
    let [PaletteWrite::History { swatch: first }] = &s.take_palette_outbox()[..] else {
        panic!("one history write expected");
    };
    // The host could not read or write the file: nothing is marked saved, the list is read again.
    assert_eq!(*first, swatch("#2F6FEEFF"));
    s.load_colour_history(None);
    assert_eq!(history(&s), ["#2F6FEEFF"]);
    set_hex(&mut s, StyleField::StrokeColor, "#112233FF");
    let [PaletteWrite::History { swatch: second }] = &s.take_palette_outbox()[..] else {
        panic!("one history write expected");
    };
    let text = s.merge_colour_history(None, *second).unwrap();
    s.colour_history_saved();
    let mut restarted = Session::new(2);
    restarted.load_colour_history(Some(&text));
    assert_eq!(history(&restarted), ["#112233FF", "#2F6FEEFF"]);
}

// ----------------------------------------------------------- pick into the palette (R4)

/// A session with two squares: square 0 filled `#C0FFEE80`, square 1 selected.
fn pick_session() -> Session {
    let mut s = squares(2);
    select(&mut s, &[0]);
    set_hex(&mut s, StyleField::FillColor, "#C0FFEE80");
    s.set_fill_paint(true);
    select(&mut s, &[1]);
    s.colour_history_saved();
    s.load_colour_history(None);
    s.take_palette_outbox();
    s
}

fn click_at(s: &mut Session, at: Point) {
    s.pointer_hover(at, false, false);
    s.pointer_down(at, false);
    s.pointer_up(at, false, false);
}

#[test]
fn picking_into_the_palette_appends_the_colour_with_its_alpha_and_changes_nothing_else() {
    let mut s = pick_session();
    let id = s.new_palette(1).unwrap();
    s.take_palette_outbox();
    let steps = s.history_len();
    let project = s.project_colour_history();
    s.begin_colour_pick(curvyo_ui_core::PaintTarget::Palette);
    assert_eq!(blocks(&mut s)["pickTarget"], "palette");
    click_at(&mut s, pt(10.0, 10.0));
    let b = blocks(&mut s);
    assert_eq!(b["palettes"][0]["entries"][0]["hex"], "#C0FFEE80");
    assert_eq!(b["pickTarget"], "", "picking ends");
    let pick = s.take_palette_pick().unwrap();
    assert!(pick.added && pick.index == 0);
    assert_eq!(s.history_len(), steps, "no undo step");
    assert_eq!(s.project_colour_history(), project, "no history entry");
    assert_eq!(s.selected_object_count(), 1, "the selection stays");
    assert_eq!(history(&s), Vec::<String>::new());
    let writes = s.take_palette_outbox();
    assert!(matches!(&writes[0], PaletteWrite::Write { id: written, .. } if *written == id));
    assert_eq!(
        s.take_colour_pick_announcement(),
        "Added #C0FFEE80 to Palette 1."
    );
}

#[test]
fn a_colour_already_in_the_palette_adds_nothing_and_says_so() {
    let mut s = pick_session();
    s.new_palette(1).unwrap();
    for _ in 0..2 {
        s.begin_colour_pick(curvyo_ui_core::PaintTarget::Palette);
        click_at(&mut s, pt(10.0, 10.0));
    }
    let b = blocks(&mut s);
    assert_eq!(b["palettes"][0]["entries"].as_array().unwrap().len(), 1);
    let pick = s.take_palette_pick().unwrap();
    assert!(!pick.added && pick.index == 0);
    assert_eq!(s.take_colour_pick_announcement(), "Already in the palette");
}

#[test]
fn pick_is_inert_without_a_palette_and_with_a_full_one_and_escape_ends_it() {
    let mut s = pick_session();
    assert_eq!(text(&blocks(&mut s)["pickCause"]), "No palette");
    let mut file = String::from("GIMP Palette\nName: Full\n");
    for n in 0..512u32 {
        let _ = writeln!(file, "{} {} 3", n % 256, n / 256);
    }
    s.import_gpl(file.as_bytes(), "full.gpl", 1).unwrap();
    assert_eq!(text(&blocks(&mut s)["pickCause"]), "The palette is full");
    // Starting the colour eyedropper ends picking into the palette, and Escape ends it.
    s.begin_colour_pick(curvyo_ui_core::PaintTarget::Palette);
    s.begin_colour_pick(curvyo_ui_core::PaintTarget::Stroke);
    assert_eq!(blocks(&mut s)["pickTarget"], "stroke");
    s.end_colour_pick();
    s.begin_colour_pick(curvyo_ui_core::PaintTarget::Palette);
    s.end_colour_pick();
    assert_eq!(blocks(&mut s)["pickTarget"], "");
    assert!(s.take_palette_pick().is_none());
}

// ----------------------------------------------------------- the migration marker (R1, criterion 46)

fn legacy_record(id: &str, name: &str) -> (String, String) {
    (
        format!("{id}.json"),
        format!(
            "{{\n  \"format_version\": 1,\n  \"id\": \"{id}\",\n  \"created\": 1,\n  \"modified\": 2,\n  \"name\": \"{name}\",\n  \"entries\": [\n    {{ \"rgba\": \"#D32F2F80\" }}\n  ]\n}}\n"
        ),
    )
}

#[test]
fn the_marker_is_the_last_write_and_a_failed_write_leaves_it_off_so_the_next_start_finishes() {
    let one = "6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f";
    let two = "0b6c3f1e-2a4d-4b8e-9c7f-1d2e3f4a5b6c";
    let legacy = [legacy_record(one, "One"), legacy_record(two, "Two")];
    let mut s = Session::new(1);
    s.load_palettes(&[], &legacy, false, None);
    let writes = s.take_palette_outbox();
    assert_eq!(writes.len(), 3);
    assert!(matches!(writes[0], PaletteWrite::Write { .. }));
    assert!(matches!(writes[1], PaletteWrite::Write { .. }));
    assert!(
        matches!(writes[2], PaletteWrite::Marker),
        "the marker comes after the store files"
    );
    // The migrated palettes are listed at once.
    assert_eq!(blocks(&mut s)["palettes"].as_array().unwrap().len(), 2);
    // The host wrote the first file, failed on the second and so wrote no marker: the next start
    // sees one store file and no marker, and writes the missing one and then the marker.
    let PaletteWrite::Write { id, text } = &writes[0] else {
        panic!("a write");
    };
    let mut next = Session::new(2);
    next.load_palettes(&[(format!("{id}.gpl"), text.clone())], &legacy, false, None);
    let again = next.take_palette_outbox();
    assert_eq!(again.len(), 2, "only the missing store file and the marker");
    assert!(matches!(&again[0], PaletteWrite::Write { id: other, .. } if other != id));
    assert!(matches!(again[1], PaletteWrite::Marker));
    // With the marker present nothing is migrated again, and the old files are never written.
    let mut done = Session::new(3);
    done.load_palettes(&[], &legacy, true, None);
    assert_eq!(done.take_palette_outbox(), []);
    assert_eq!(blocks(&mut done)["palettes"].as_array().unwrap().len(), 0);
}
