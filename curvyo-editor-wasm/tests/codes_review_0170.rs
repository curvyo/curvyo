//! The customer review of PR #574 (`specs/0170-qr-studio`, "Changed 2026-12-05"): a text field keeps
//! what the maker typed whether or not the form is valid, in every content type, for a placed code
//! and for the pending one; the code keeps its last valid bytes and the problem line names the field.
//! The panel's text field commits on blur, Enter and after a short idle, so these tests commit with
//! `set_generated_value` the way the panel does and read the panel back.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_document_core::{Document, pack};
use curvyo_editor_wasm::{Session, Tool};
use serde_json::{Value, json};

const QR: &str = "curvyo.codes/qr";
const TYPES: [&str; 17] = [
    "text",
    "url",
    "wifi",
    "contact",
    "phone",
    "email",
    "sms",
    "calendar",
    "location",
    "payment",
    "crypto",
    "social",
    "media",
    "file",
    "product",
    "smart_home",
    "json",
];

fn session(placed: bool) -> Session {
    let mut session = Session::open(2, &pack(&Document::new(1), "0.1.0").unwrap()).unwrap();
    session.set_tool(Tool::Generators);
    session.resize_viewport(1600.0, 900.0);
    session.set_generator_kind(QR);
    if placed {
        assert!(session.place_generated(200.0, 150.0));
        session.set_tool(Tool::Select);
    }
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

/// Whether the row's `shown_when` holds for the panel's current values.
fn shown(panel: &Value, condition: &Value) -> bool {
    let switch = |key: &str| row(panel, key)["value"]["value"] == json!(true);
    match condition["kind"].as_str().unwrap() {
        "on" => switch(condition["key"].as_str().unwrap()),
        "off" => !switch(condition["key"].as_str().unwrap()),
        "is" => {
            row(panel, condition["key"].as_str().unwrap())["value"]["value"] == condition["choice"]
        }
        "all" => condition["conditions"]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| shown(panel, c)),
        "any" => condition["conditions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| shown(panel, c)),
        other => panic!("unknown condition {other}"),
    }
}

/// The text rows of the current type that are editable and shown.
fn text_keys(panel: &Value) -> Vec<String> {
    panel["rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["param"]["content"] == json!(true) && row["editable"] == json!(true))
        .filter(|row| row["param"]["kind"]["kind"] == "text")
        .filter(|row| {
            let when = &row["param"]["shown_when"];
            when.is_null() || shown(panel, when)
        })
        .map(|row| row["param"]["key"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn every_text_field_of_every_type_keeps_what_was_typed_valid_or_not() {
    for placed in [true, false] {
        for ty in TYPES {
            let mut s = session(placed);
            let answer = s.set_generated_value("content_type", &json!(ty).to_string());
            assert!(!answer.contains("error"), "{ty}: {answer}");
            let keys = text_keys(&panel(&s));
            assert!(!keys.is_empty(), "{ty} has no text field");
            for key in keys {
                // Not a valid value for any field: the commit is the panel's blur.
                let typed = "Q";
                let answer = s.set_generated_value(&key, &json!(typed).to_string());
                assert!(!answer.contains("error"), "{ty}/{key}: {answer}");
                let after = panel(&s);
                assert_eq!(
                    row(&after, &key)["value"]["value"],
                    json!(typed),
                    "{ty}/{key} (placed: {placed}) lost its text"
                );
            }
        }
    }
}

#[test]
fn a_name_typed_into_the_given_name_field_satisfies_the_contact_rule_in_both_versions() {
    for version in ["v3", "v4"] {
        for field in ["contact_given", "contact_family", "contact_organisation"] {
            let mut s = session(true);
            s.set_generated_value("content_type", &json!("contact").to_string());
            s.set_generated_value("contact_format", &json!(version).to_string());
            assert!(row(&panel(&s), "contact_given")["problem"].is_string());
            s.set_generated_value(field, &json!("Maria").to_string());
            let after = panel(&s);
            assert!(row(&after, "contact_given")["problem"].is_null(), "{field}");
            assert_eq!(row(&after, field)["value"]["value"], "Maria");
        }
    }
}

#[test]
fn an_invalid_form_keeps_the_text_and_the_last_valid_code_and_names_the_field() {
    for placed in [true, false] {
        let mut s = session(placed);
        s.set_generated_value("content_type", &json!("contact").to_string());
        s.set_generated_value("contact_given", &json!("Maria").to_string());
        let valid = row(&panel(&s), "content")["value"]["value"].clone();
        // The name is cleared and a bad birthday typed: the birthday keeps its text.
        s.set_generated_value("contact_given", &json!("").to_string());
        s.set_generated_value("contact_birthday", &json!("not a date").to_string());
        let after = panel(&s);
        assert_eq!(
            row(&after, "contact_birthday")["value"]["value"],
            "not a date"
        );
        assert!(row(&after, "contact_birthday")["problem"].is_string());
        assert!(row(&after, "contact_given")["problem"].is_string());
        assert_eq!(
            row(&after, "content")["value"]["value"],
            valid,
            "last valid bytes"
        );
    }
}

// ---- Convert to paths of a series goes through the general Object to path command -----------------

fn table_100() -> Vec<u8> {
    std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../curvyo-codes-core/tests/fixtures/batch/serials_100.csv"),
    )
    .unwrap()
}

fn series_session(template: &str) -> Session {
    let mut s = session(true);
    s.set_generated_value("content_type", &json!("text").to_string());
    s.set_generated_value("text_text", &json!(template).to_string());
    assert!(!s.set_series_value("source", "\"table\"").contains("error"));
    assert!(
        !s.load_series_table("serials_100.csv", &table_100(), false)
            .contains("error")
    );
    s
}

#[test]
fn object_to_path_converts_a_series_in_one_named_step_and_undo_brings_it_back() {
    use curvyo_editor_wasm::ObjectToPathOutcome;
    let mut s = series_session("{batch}-{serial}");
    assert_eq!(s.object_to_path(), ObjectToPathOutcome::Converted);
    assert_eq!(
        s.history_target_name(curvyo_document_core::Direction::Undo)
            .as_deref(),
        Some("QR series: Convert to paths")
    );
    assert_eq!(
        s.selected_object_count(),
        100,
        "the group's codes are selected"
    );
    s.undo();
    assert_eq!(panel(&s)["series"]["summary"]["rows"], 100);
}

#[test]
fn object_to_path_of_a_series_with_a_bad_row_refuses_with_the_sentence_and_changes_nothing() {
    use curvyo_editor_wasm::ObjectToPathOutcome;
    let mut s = series_session("{product}|{batch}|{owner}|{serial}");
    let before = s.history_target_name(curvyo_document_core::Direction::Undo);
    assert_eq!(s.object_to_path(), ObjectToPathOutcome::Ignored);
    assert_eq!(
        s.history_target_name(curvyo_document_core::Direction::Undo),
        before
    );
    assert_eq!(
        s.take_generated_refusal(),
        "2 rows cannot be encoded: 51, 81. Fix or remove them."
    );
}

// ---- Colours of a QR code (review of #574, item 6) -------------------------------------------------

fn svg(s: &Session) -> String {
    use curvyo_editor_wasm::SvgExportResult;
    use curvyo_ui_core::SvgExportOptions;
    match s.export_svg(SvgExportOptions::default()) {
        SvgExportResult::Written { text, .. } => text,
        _ => panic!("no svg"),
    }
}

#[test]
fn the_colour_rows_reach_the_stored_parts_and_the_svg_for_a_typed_code() {
    for ty in ["text", "url", "wifi", "contact", "location"] {
        let mut s = session(true);
        s.set_generated_value("content_type", &json!(ty).to_string());
        // Make the form valid in the cheapest way for the type.
        for (key, v) in [
            ("text_text", "Hi"),
            ("url_address", "https://example.com"),
            ("wifi_ssid", "Net"),
            ("wifi_password", "password1"),
            ("contact_given", "Maria"),
            ("location_lat", "52.52"),
            ("location_lon", "13.405"),
        ] {
            let _ = s.set_generated_value(key, &json!(v).to_string());
        }
        s.set_generated_value("background", "true");
        s.set_generated_value("background_colour", "[250,240,200]");
        s.set_generated_value("finder_colour_on", "true");
        s.set_generated_value("finder_colour", "[200,0,0]");
        let out = svg(&s).to_lowercase();
        assert!(
            out.contains("#faf0c8"),
            "{ty}: background in the svg: {out}"
        );
        assert!(
            out.contains("#c80000"),
            "{ty}: finder colour in the svg: {out}"
        );
    }
}

#[test]
fn colours_set_while_the_content_is_invalid_apply_once_it_is_valid_and_the_rows_keep_their_values()
{
    for placed in [true, false] {
        let mut s = session(placed);
        s.set_generated_value("content_type", &json!("contact").to_string());
        s.set_generated_value("background", "true");
        s.set_generated_value("background_colour", "[250,240,200]");
        s.set_generated_value("finder_colour_on", "true");
        s.set_generated_value("finder_colour", "[200,0,0]");
        let block = panel(&s);
        assert_eq!(
            row(&block, "background_colour")["value"]["value"],
            json!({"r":250,"g":240,"b":200})
        );
        assert_eq!(
            row(&block, "finder_colour")["value"]["value"],
            json!({"r":200,"g":0,"b":0})
        );
        s.set_generated_value("contact_given", &json!("Maria").to_string());
        if !placed {
            assert!(s.place_generated(200.0, 150.0));
            s.set_tool(Tool::Select);
        }
        let out = svg(&s).to_lowercase();
        assert!(
            out.contains("#faf0c8") && out.contains("#c80000"),
            "placed {placed}: {out}"
        );
    }
}

// ---- Colour and style edits work while the form is invalid (review of #574, lead's decision) --------

/// Every type's fresh form is invalid (nothing typed): the problem sits under a field.
fn has_problem(panel: &Value) -> bool {
    panel["rows"]
        .as_array()
        .unwrap()
        .iter()
        .any(|row| row["problem"].is_string() && row["problem_tier"] == "error")
}

#[test]
fn style_and_colour_edits_apply_to_the_last_valid_payload_while_the_form_is_invalid() {
    for placed in [true, false] {
        for ty in TYPES {
            let mut s = session(placed);
            s.set_generated_value("content_type", &json!(ty).to_string());
            if !has_problem(&panel(&s)) {
                continue; // a type whose empty form is valid has nothing to test here
            }
            let bytes = row(&panel(&s), "content")["value"]["value"].clone();
            for (key, value) in [
                ("background", "true"),
                ("background_colour", "[250,240,200]"),
                ("finder_colour_on", "true"),
                ("finder_colour", "[200,0,0]"),
                ("module_shape", "\"dot\""),
                ("module_size", "0.8"),
            ] {
                let answer = s.set_generated_value(key, value);
                assert!(!answer.contains("error"), "{ty}/{key}: {answer}");
            }
            let after = panel(&s);
            assert!(has_problem(&after), "{ty}: the problem line stays");
            assert_eq!(
                row(&after, "content")["value"]["value"],
                bytes,
                "{ty}: bytes"
            );
            if !placed {
                assert!(
                    s.place_generated(200.0, 150.0),
                    "{ty}: a pending code places"
                );
                s.set_tool(Tool::Select);
            }
            let out = svg(&s).to_lowercase();
            assert!(
                out.contains("#faf0c8"),
                "{ty} (placed {placed}): background"
            );
            assert!(
                out.contains("#c80000"),
                "{ty} (placed {placed}): finder colour"
            );
        }
    }
}

#[test]
fn a_fresh_empty_contact_draws_the_code_of_the_stored_content_with_the_problem_line() {
    let mut s = session(true);
    let before = svg(&s);
    s.set_generated_value("content_type", &json!("contact").to_string());
    let block = panel(&s);
    assert_eq!(
        row(&block, "content")["value"]["value"],
        "https://example.com"
    );
    assert!(row(&block, "contact_given")["problem"].is_string());
    assert_eq!(svg(&s), before, "the stored default code stays drawn");
    // A module size edit changes the drawing although the form has no name yet.
    s.set_generated_value("module_size", "0.8");
    assert_ne!(svg(&s), before);
}
