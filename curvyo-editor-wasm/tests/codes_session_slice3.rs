//! Slice 3 of `specs/0170-qr-studio` through the session: the nine new types are typed forms with one
//! undo step per committed field, the calendar's offsets are written with the edited field in one
//! step, a payment and a Bitcoin link start their preset without the content, and a full event, a
//! transfer and a JSON text survive save and reopen.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_document_core::{Document, Point, pack};
use curvyo_editor_wasm::{Session, Tool};
use serde_json::{Value, json};

const QR: &str = "curvyo.codes/qr";
const IBAN: &str = "DE89370400440532013000";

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

fn value<'a>(panel: &'a Value, key: &str) -> &'a Value {
    &row(panel, key)["value"]["value"]
}

fn undo_name(s: &mut Session) -> Option<String> {
    s.history_target_name(curvyo_document_core::Direction::Undo)
}

fn set(s: &mut Session, key: &str, value: &Value) {
    let answer = s.set_generated_value(key, &value.to_string());
    assert!(!answer.contains("error"), "{key}: {answer}");
}

fn marquee(s: &mut Session) {
    s.set_tool(Tool::Select);
    s.pointer_hover(Point::new(100.0, 50.0), false, false);
    s.pointer_down(Point::new(100.0, 50.0), false);
    s.pointer_hover(Point::new(300.0, 250.0), false, false);
    s.pointer_up(Point::new(300.0, 250.0), false, false);
    assert_eq!(s.selected_object_count(), 1);
}

fn payload(s: &Session) -> String {
    value(&panel(s), "content").as_str().unwrap().to_owned()
}

#[test]
fn a_calendar_edit_writes_the_field_and_the_zone_offsets_in_one_step_named_after_the_field() {
    let mut s = session();
    set(&mut s, "content_type", &json!("calendar"));
    set(&mut s, "calendar_title", &json!("Open day"));
    let before = s.undo_len();
    let answer = s.set_generated_values(
        r#"[["calendar_start_date","2026-07-01"],["calendar_start_time","12:00"],["calendar_start_offset","+02:00"],["calendar_zone_name","Europe/Berlin"]]"#,
    );
    assert!(answer.contains("\"written\":true"), "{answer}");
    assert_eq!(s.undo_len(), before + 1);
    assert_eq!(undo_name(&mut s).as_deref(), Some("QR code: Start"));
    assert!(payload(&s).contains("DTSTART:20260701T100000Z\r\n"));
    s.undo();
    assert_eq!(value(&panel(&s), "calendar_start_date"), "");
    s.redo();
    assert!(payload(&s).contains("DTSTART:20260701T100000Z\r\n"));
    // A repeated hour is an error under its choice until the choice resolves the offset.
    let answer = s.set_generated_values(
        r#"[["calendar_start_date","2026-10-25"],["calendar_start_time","02:30"],["calendar_start_offset","ambiguous"],["calendar_ambiguous",true]]"#,
    );
    assert!(answer.contains("\"written\":true"), "{answer}");
    let block = panel(&s);
    assert_eq!(
        row(&block, "calendar_fold")["problem"],
        "Ambiguous: pick before or after the change"
    );
    assert!(
        payload(&s).contains("DTSTART:20260701T100000Z"),
        "the last valid code stays"
    );
    let answer =
        s.set_generated_values(r#"[["calendar_fold","after"],["calendar_start_offset","+01:00"]]"#);
    assert!(answer.contains("\"written\":true"), "{answer}");
    assert!(payload(&s).contains("DTSTART:20261025T013000Z"));
}

#[test]
fn a_payment_is_one_step_per_field_and_its_preset_starts_without_the_content() {
    let mut s = session();
    set(&mut s, "content_type", &json!("payment"));
    set(&mut s, "payment_name", &json!("Max Mustermann"));
    set(&mut s, "payment_iban", &json!(IBAN));
    assert_eq!(undo_name(&mut s).as_deref(), Some("QR code: IBAN"));
    assert_eq!(
        payload(&s),
        format!("BCD\n002\n1\nSCT\n\nMax Mustermann\n{IBAN}")
    );
    let block = panel(&s);
    assert_eq!(block["content"]["sensitive"], true);
    let presets: Value = serde_json::from_str(&s.generator_presets_json()).unwrap();
    assert_eq!(presets["keep_default"], false);
    assert!(
        !undo_name(&mut s).unwrap().contains("DE89"),
        "no step name holds a value"
    );
    set(&mut s, "payment_iban", &json!("DE89370400440532013001"));
    let block = panel(&s);
    assert_eq!(
        row(&block, "payment_iban")["problem"],
        "Check digits do not match"
    );
    assert_eq!(
        payload(&s),
        format!("BCD\n002\n1\nSCT\n\nMax Mustermann\n{IBAN}"),
        "the last valid code stays"
    );
}

#[test]
fn a_bitcoin_link_starts_its_preset_without_the_content_and_shows_its_network_read_only() {
    let mut s = session();
    set(&mut s, "content_type", &json!("crypto"));
    set(
        &mut s,
        "crypto_address",
        &json!("3J98t1WpEZ73CNmQviecrnyiWrnqRhWNLy"),
    );
    set(&mut s, "crypto_amount", &json!("0.5"));
    assert_eq!(
        payload(&s),
        "bitcoin:3J98t1WpEZ73CNmQviecrnyiWrnqRhWNLy?amount=0.5"
    );
    let block = panel(&s);
    assert_eq!(
        value(&block, "crypto_network"),
        "Bitcoin (bitcoin:, BIP-21)"
    );
    assert_eq!(row(&block, "crypto_network")["editable"], false);
    let presets: Value = serde_json::from_str(&s.generator_presets_json()).unwrap();
    assert_eq!(presets["keep_default"], false);
}

#[test]
fn compact_is_a_plain_write_of_the_field_in_one_step_named_json() {
    let mut s = session();
    set(&mut s, "content_type", &json!("json"));
    set(&mut s, "json_text", &json!("{ \"a\" : [ 1, 2 ] }"));
    let content = panel(&s)["content"].clone();
    assert_eq!(content["compact"]["text"], "{\"a\":[1,2]}");
    assert_eq!(content["compact"]["saved"], 7);
    let before = s.undo_len();
    set(&mut s, "json_text", &content["compact"]["text"]);
    assert_eq!(s.undo_len(), before + 1);
    assert_eq!(undo_name(&mut s).as_deref(), Some("QR code: JSON"));
    assert_eq!(payload(&s), "{\"a\":[1,2]}");
    assert!(panel(&s)["content"]["compact"].is_null());
}

#[test]
fn every_new_type_survives_save_and_reopen() {
    let cases: [(&str, Vec<(&str, Value)>); 8] = [
        (
            "calendar",
            vec![
                ("calendar_title", json!("Open day")),
                ("calendar_start_date", json!("12.09.2026")),
                ("calendar_start_time", json!("10am")),
                ("calendar_zone", json!("utc")),
            ],
        ),
        (
            "payment",
            vec![
                ("payment_name", json!("Max")),
                ("payment_iban", json!(IBAN)),
                ("payment_amount", json!("12.5")),
            ],
        ),
        (
            "crypto",
            vec![(
                "crypto_address",
                json!("bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4"),
            )],
        ),
        (
            "social",
            vec![
                ("social_platform", json!("github")),
                ("social_profile", json!("octocat")),
            ],
        ),
        ("media", vec![("media_url", json!("youtu.be/dQw4w9WgXcQ"))]),
        (
            "file",
            vec![
                ("file_url", json!("https://example.com/a.pdf")),
                ("file_label", json!("Manual")),
            ],
        ),
        (
            "product",
            vec![
                ("product_mode", json!("link")),
                ("product_gtin", json!("4006381333931")),
                ("product_lot", json!("L1")),
            ],
        ),
        (
            "smart_home",
            vec![
                ("smart_home_mode", json!("deep")),
                ("smart_home_address", json!("homeassistant://navigate/x")),
            ],
        ),
    ];
    for (ty, fields) in cases {
        let mut s = session();
        set(&mut s, "content_type", &json!(ty));
        for (key, field) in &fields {
            set(&mut s, key, field);
        }
        let before = payload(&s);
        assert!(
            !before.is_empty() && before != "https://example.com",
            "{ty}"
        );
        let drawn = s.draw_list().triangles.len();
        let mut reopened = Session::open(2, &s.pack("0.1.0").unwrap()).unwrap();
        marquee(&mut reopened);
        assert_eq!(payload(&reopened), before, "{ty}");
        assert_eq!(value(&panel(&reopened), "content_type"), ty);
        for (key, field) in &fields {
            // Typed dates and times come back written as ISO text; every other field as typed.
            if !key.starts_with("calendar_start_") {
                assert_eq!(value(&panel(&reopened), key), field, "{ty}/{key}");
            }
        }
        assert_eq!(reopened.draw_list().triangles.len(), drawn, "{ty}");
    }
}

#[test]
fn the_calendar_text_the_shell_asks_the_core_to_read_is_normalised_by_the_core() {
    assert_eq!(
        curvyo_ui_core::content_problems::normalised_calendar_text("date", "24.12.2026").as_deref(),
        Some("2026-12-24")
    );
    assert_eq!(
        curvyo_ui_core::content_problems::normalised_calendar_text("time", "5pm").as_deref(),
        Some("17:00")
    );
    assert_eq!(
        curvyo_ui_core::content_problems::normalised_calendar_text("time", "x"),
        None
    );
}
