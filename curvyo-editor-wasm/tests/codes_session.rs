//! The QR code through the session (`specs/0144-qr-and-barcodes` criteria 5 and 13, ADR 0091): the
//! bar offers it between Gear and Rounded box, a press places it with the step "Add QR code", text
//! typed into the Content field previews and commits, a text that cannot be drawn keeps the last
//! geometry, shows its reason in the panel and draws the No solution outline.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_document_core::{Document, Point, pack};
use curvyo_editor_wasm::{Session, Tool};
use serde_json::Value;

const QR: &str = "curvyo.codes/qr";

fn session() -> Session {
    let mut session = Session::open(2, &pack(&Document::new(1), "0.1.0").unwrap()).unwrap();
    session.set_tool(Tool::Generators);
    session.resize_viewport(1600.0, 900.0);
    session.set_generator_kind(QR);
    assert!(session.place_generated(200.0, 150.0));
    session.set_tool(Tool::Select);
    session
}

fn panel(session: &Session) -> Value {
    serde_json::from_str(&session.generated_panel_json()).unwrap()
}

fn row<'a>(panel: &'a Value, key: &str) -> &'a Value {
    panel["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["param"]["key"] == key)
        .unwrap_or_else(|| panic!("no row {key}"))
}

/// A marquee around the code placed at (200, 150).
fn marquee(s: &mut Session) {
    s.set_tool(Tool::Select);
    s.pointer_hover(Point::new(100.0, 50.0), false, false);
    s.pointer_down(Point::new(100.0, 50.0), false);
    s.pointer_hover(Point::new(300.0, 250.0), false, false);
    s.pointer_up(Point::new(300.0, 250.0), false, false);
    assert_eq!(s.selected_object_count(), 1);
}

fn quote(text: &str) -> String {
    serde_json::to_string(text).unwrap()
}

#[test]
fn a_press_places_a_qr_code_in_one_step_called_add_qr_code() {
    let mut s = session();
    assert_eq!(s.tool(), Tool::Select);
    let block = panel(&s);
    assert_eq!(block["label"], "QR code");
    assert_eq!(
        row(&block, "content")["value"]["value"],
        "https://example.com"
    );
    assert_eq!(row(&block, "content")["param"]["kind"]["kind"], "text");
    assert_eq!(
        row(&block, "module_fill")["param"]["kind"]["kind"],
        "percent"
    );
    assert!(row(&block, "content")["problem"].is_null());
    assert_eq!(
        block["contrast_low"], false,
        "black on the default background"
    );
    let name = s.history_target_name(curvyo_document_core::Direction::Undo);
    assert_eq!(name.as_deref(), Some("Add QR code"));
    let kinds: Value = serde_json::from_str(&s.generator_kinds_json()).unwrap();
    // One segment "Code" for the whole family, in the place of the QR code's own (slice 2, criterion 5).
    assert_eq!(kinds[2]["segment"], "Code");
    assert_eq!(kinds[2]["label"], "QR code");
    assert_eq!(kinds[2]["icon"], "QrCode");
}

#[test]
fn typed_text_previews_then_commits_as_one_step_named_after_the_field() {
    let mut s = session();
    let answer = s.preview_generated_value("content", &quote("Hello"));
    assert!(!answer.contains("error"), "{answer}");
    assert_eq!(
        row(&panel(&s), "content")["value"]["value"],
        "Hello",
        "the field follows the preview"
    );
    let answer = s.set_generated_value("content", &quote("Hello"));
    assert!(answer.contains("\"written\":true"), "{answer}");
    let name = s.history_target_name(curvyo_document_core::Direction::Undo);
    assert_eq!(
        name.as_deref(),
        // A new code is a URL: its payload is the Encoded content (`0170` criterion 7).
        Some("QR code: Encoded content"),
        "never the text itself"
    );
}

#[test]
fn a_text_that_cannot_be_drawn_is_stored_with_its_reason_and_the_no_solution_outline() {
    let mut s = session();
    let valid = s.draw_list().triangles.len();
    let answer = s.set_generated_value("content", &quote(""));
    assert!(answer.contains("\"written\":true"), "{answer}");
    let block = panel(&s);
    assert_eq!(row(&block, "content")["problem"], "Enter a text to encode.");
    assert_eq!(row(&block, "content")["value"]["value"], "");
    assert!(
        s.draw_list().triangles.len() > valid,
        "the kept outline adds the dashed No solution look"
    );
    s.set_generated_value("content", &quote("Hello"));
    assert!(row(&panel(&s), "content")["problem"].is_null());
    s.set_generated_value("content", &quote(&"a".repeat(2332)));
    assert_eq!(
        row(&panel(&s), "content")["problem"],
        "Too long for a QR code at error correction M: 2332 bytes, at most 2331."
    );
}

#[test]
fn a_saved_and_reopened_code_keeps_its_params_and_a_refused_one_keeps_its_line_and_outline() {
    let mut s = session();
    s.set_generated_value("content", &quote("Hello"));
    s.set_generated_value("module_shape", "\"dot\"");
    let valid = s.draw_list().triangles.len();
    let bytes = s.pack("0.1.0").unwrap();
    let mut reopened = Session::open(2, &bytes).unwrap();
    marquee(&mut reopened);
    let block = panel(&reopened);
    assert_eq!(row(&block, "content")["value"]["value"], "Hello");
    assert_eq!(row(&block, "module_shape")["value"]["value"], "dot");
    assert!(row(&block, "content")["problem"].is_null());
    assert_eq!(
        reopened.draw_list().triangles.len(),
        valid,
        "drawn as stored"
    );

    s.set_generated_value("content", &quote(""));
    let refused = s.draw_list().triangles.len();
    assert!(refused > valid, "the outline is there");
    let bytes = s.pack("0.1.0").unwrap();
    let mut reopened = Session::open(2, &bytes).unwrap();
    marquee(&mut reopened);
    let block = panel(&reopened);
    assert_eq!(row(&block, "content")["problem"], "Enter a text to encode.");
    assert_eq!(row(&block, "content")["value"]["value"], "");
    assert_eq!(
        reopened.draw_list().triangles.len(),
        refused,
        "the No solution outline is drawn again after reopening"
    );
}

// ---- `specs/0170-qr-studio` slice 1: typed content through the session ---------------------------------

fn undo_name(s: &mut Session) -> Option<String> {
    s.history_target_name(curvyo_document_core::Direction::Undo)
}

fn value<'a>(panel: &'a Value, key: &str) -> &'a Value {
    &row(panel, key)["value"]["value"]
}

fn set(s: &mut Session, key: &str, text: &str) {
    let answer = s.set_generated_value(key, &quote(text));
    assert!(!answer.contains("error"), "{key}: {answer}");
}

#[test]
fn a_type_switch_and_a_field_edit_are_one_undoable_step_each_named_after_the_field() {
    let mut s = session();
    let undo_before = s.undo_len();
    set(&mut s, "content_type", "email");
    assert_eq!(s.undo_len(), undo_before + 1);
    assert_eq!(undo_name(&mut s).as_deref(), Some("QR code: Content type"));
    set(&mut s, "email_to", "a@b.de");
    assert_eq!(undo_name(&mut s).as_deref(), Some("QR code: To"));
    assert_eq!(value(&panel(&s), "content"), "mailto:a@b.de");
    s.undo();
    assert_eq!(value(&panel(&s), "email_to"), "", "the field is back");
    s.undo();
    let block = panel(&s);
    assert_eq!(value(&block, "content_type"), "url");
    assert_eq!(value(&block, "content"), "https://example.com");
    s.redo();
    s.redo();
    assert_eq!(value(&panel(&s), "content"), "mailto:a@b.de");
}

#[test]
fn a_step_name_never_holds_a_value_even_for_a_very_long_one() {
    let mut s = session();
    set(&mut s, "content_type", "email");
    let long = format!("SECRET-BODY-{}", "x".repeat(10_000));
    set(&mut s, "email_to", "a@b.de");
    set(&mut s, "email_body", &long);
    let name = undo_name(&mut s).unwrap();
    assert_eq!(name, "QR code: Body");
    assert!(!name.contains("SECRET"));
}

#[test]
fn a_raw_commit_the_type_reads_keeps_the_type_and_one_it_cannot_makes_raw_text_and_undo_restores() {
    let mut s = session();
    set(&mut s, "content", "https://example.org/typed");
    let block = panel(&s);
    assert_eq!(value(&block, "content_raw"), false);
    assert_eq!(value(&block, "url_address"), "https://example.org/typed");
    assert_eq!(
        undo_name(&mut s).as_deref(),
        Some("QR code: Encoded content")
    );
    set(&mut s, "content", "plain words, no link");
    let block = panel(&s);
    assert_eq!(
        value(&block, "content_raw"),
        true,
        "Raw text in the same step"
    );
    assert_eq!(
        value(&block, "content_type"),
        "url",
        "the previous type is kept"
    );
    assert_eq!(row(&block, "content")["editable"], true);
    // The URL form was kept under Raw text and comes back with a pick; one undo step takes it away.
    set(&mut s, "content_type", "url");
    let block = panel(&s);
    assert_eq!(value(&block, "url_address"), "https://example.org/typed");
    s.undo();
    assert_eq!(value(&panel(&s), "content_raw"), true);
    // In Raw text the one field keeps today's step name.
    set(&mut s, "content", "plain words again");
    assert_eq!(undo_name(&mut s).as_deref(), Some("QR code: Content"));
    s.undo();
    s.undo();
    let block = panel(&s);
    assert_eq!(
        value(&block, "content_raw"),
        false,
        "Ctrl+Z restores type and fields"
    );
    assert_eq!(value(&block, "content"), "https://example.org/typed");
}

#[test]
fn save_and_reopen_restore_type_fields_raw_state_and_every_style_parameter() {
    let mut s = session();
    set(&mut s, "content_type", "email");
    set(&mut s, "email_to", "a@b.de");
    set(&mut s, "email_subject", "Gr\u{fc}\u{df}e");
    s.set_generated_value("module_shape", "\"dot\"");
    s.set_generated_value("logo", "true");
    let drawn = s.draw_list().triangles.len();
    let mut reopened = Session::open(2, &s.pack("0.1.0").unwrap()).unwrap();
    marquee(&mut reopened);
    let block = panel(&reopened);
    assert_eq!(value(&block, "content_type"), "email");
    assert_eq!(value(&block, "email_to"), "a@b.de");
    assert_eq!(value(&block, "email_subject"), "Gr\u{fc}\u{df}e");
    assert_eq!(value(&block, "module_shape"), "dot");
    assert_eq!(value(&block, "logo"), true);
    assert_eq!(value(&block, "content_raw"), false);
    assert_eq!(reopened.draw_list().triangles.len(), drawn);
    // Raw text and the fields kept under it.
    set(&mut s, "content", "free text");
    let mut raw = Session::open(2, &s.pack("0.1.0").unwrap()).unwrap();
    marquee(&mut raw);
    let block = panel(&raw);
    assert_eq!(value(&block, "content_raw"), true);
    assert_eq!(value(&block, "content"), "free text");
    set(&mut raw, "content_type", "email");
    assert_eq!(
        value(&panel(&raw), "email_subject"),
        "Gr\u{fc}\u{df}e",
        "the form comes back"
    );
}

#[test]
fn a_field_left_invalid_keeps_its_line_and_its_outline_through_every_panel_read() {
    let mut s = session();
    let valid = s.draw_list().triangles.len();
    set(&mut s, "url_address", "example.com");
    for _ in 0..2 {
        let block = panel(&s);
        let url = row(&block, "url_address");
        assert_eq!(url["problem"], "The link needs a scheme such as https://.");
        assert_eq!(url["problem_tier"], "error");
        assert_eq!(url["problem_fix"]["label"], "Use https://");
        assert_eq!(url["problem_fix"]["value"], "https://example.com");
        assert_eq!(url["value"]["value"], "example.com", "what was typed");
    }
    // Changed 2026-12-05 (review of #574): the last valid code stays drawn, no No solution outline.
    assert_eq!(s.draw_list().triangles.len(), valid, "the last valid code");
    set(&mut s, "module_shape", "dot");
    assert!(
        row(&panel(&s), "url_address")["problem"].is_string(),
        "a style edit keeps it"
    );
    set(&mut s, "url_address", "https://example.com");
    assert!(row(&panel(&s), "url_address")["problem"].is_null());
}

#[test]
fn several_values_are_one_step_named_after_the_first_key_and_one_undo_takes_them_all_back() {
    let mut s = session();
    let before = s.undo_len();
    let answer = s.set_generated_values(
        r#"[["content_type","email"],["email_to","a@b.de"],["email_subject","Hi"]]"#,
    );
    assert!(answer.contains("\"written\":true"), "{answer}");
    assert_eq!(s.undo_len(), before + 1);
    assert_eq!(undo_name(&mut s).as_deref(), Some("QR code: Content type"));
    assert_eq!(value(&panel(&s), "content"), "mailto:a@b.de?subject=Hi");
    s.undo();
    assert_eq!(value(&panel(&s), "content"), "https://example.com");
    assert!(s.set_generated_values("not json").contains("error"));
    assert!(
        s.set_generated_values(r#"[["nope","x"]]"#)
            .contains("error")
    );
}

#[test]
fn the_panel_carries_the_readout_and_the_url_suggestion_and_no_scanner_line() {
    let mut s = session();
    let block = panel(&s);
    // Changed 2026-12-05 (customer review of #574): the scanner line is removed.
    assert!(block["content"].get("help").is_none());
    assert_eq!(block["content"]["readout"]["bytes"], 19);
    assert_eq!(block["content"]["readout"]["capacity"], 2331);
    assert_eq!(block["content"]["readout"]["level"], "M");
    set(&mut s, "content", "plain words");
    assert!(panel(&s)["content"]["suggestion"].is_null());
    set(&mut s, "content", "https://example.com/\u{fc}");
    assert_eq!(panel(&s)["content"]["suggestion"], "url_changes");
    assert_eq!(
        row(&panel(&s), "content_type")["param"]["kind"]["options"][1]["group"],
        "Basics"
    );
}

#[test]
fn a_pending_code_keeps_its_type_and_fields_until_it_is_placed() {
    let mut s = Session::open(2, &pack(&Document::new(1), "0.1.0").unwrap()).unwrap();
    s.set_tool(Tool::Generators);
    s.resize_viewport(1600.0, 900.0);
    s.set_generator_kind(QR);
    assert_eq!(panel(&s)["pending"], true);
    let answer =
        s.set_generated_values(r#"[["content_type","phone"],["phone_number","+49 30 1"]]"#);
    assert!(answer.contains("\"written\":true"), "{answer}");
    let block = panel(&s);
    assert_eq!(value(&block, "content_type"), "phone");
    assert_eq!(value(&block, "phone_number"), "+49 30 1");
    assert_eq!(value(&block, "content"), "tel:+49301");
    assert!(s.place_generated(200.0, 150.0));
    s.set_tool(Tool::Select);
    let placed = panel(&s);
    assert_eq!(value(&placed, "content_type"), "phone");
    assert_eq!(value(&placed, "content"), "tel:+49301");
}

#[test]
fn a_typed_code_too_long_for_the_symbol_keeps_its_line_and_outline_through_every_panel_read() {
    let mut s = session();
    let valid = s.draw_list().triangles.len();
    set(
        &mut s,
        "url_address",
        &format!("https://e.org/{}", "a".repeat(2400)),
    );
    for _ in 0..2 {
        let block = panel(&s);
        assert_eq!(
            row(&block, "content")["problem"],
            "Too long for a QR code at error correction M: 2414 bytes, at most 2331."
        );
        assert_eq!(
            value(&block, "content_raw"),
            false,
            "never Raw text by itself"
        );
        assert_eq!(value(&block, "content"), "https://example.com");
    }
    assert!(
        s.draw_list().triangles.len() > valid,
        "the No solution outline"
    );
    set(&mut s, "module_shape", "dot");
    assert_eq!(value(&panel(&s), "content_raw"), false);
    assert!(row(&panel(&s), "content")["problem"].is_string());
    set(&mut s, "url_address", "https://e.org/ok");
    assert!(row(&panel(&s), "content")["problem"].is_null());
    assert_eq!(value(&panel(&s), "content"), "https://e.org/ok");
}
