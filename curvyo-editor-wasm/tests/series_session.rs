//! A QR series through the session (`specs/0170-qr-studio` slice 5, criteria 61 to 72, ADR 0111): the
//! Data and Layout groups' JSON, one step per edit with its name, undo and redo of a mapping change, save
//! and reopen, the 100-row demo, the encode cache, the refusals and the exports.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_document_core::{Document, Point, pack};
use curvyo_editor_wasm::{Session, Tool};
use serde_json::{Value, json};

const QR: &str = "curvyo.codes/qr";

fn table_100() -> Vec<u8> {
    std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../curvyo-codes-core/tests/fixtures/batch/serials_100.csv"),
    )
    .unwrap()
}

fn session() -> Session {
    let mut s = Session::open(2, &pack(&Document::new(1), "0.1.0").unwrap()).unwrap();
    s.set_tool(Tool::Generators);
    s.resize_viewport(1600.0, 900.0);
    s.set_generator_kind(QR);
    assert!(s.place_generated(200.0, 150.0));
    s.set_tool(Tool::Select);
    s
}

fn panel(s: &Session) -> Value {
    serde_json::from_str(&s.generated_panel_json()).unwrap()
}

fn ok(answer: &str) -> Value {
    let value: Value = serde_json::from_str(answer).unwrap();
    assert!(value.get("error").is_none(), "{answer}");
    value
}

fn set(s: &mut Session, key: &str, value: &Value) {
    ok(&s.set_generated_value(key, &value.to_string()));
}

/// A text template over the 100-row table, Source Table loaded.
fn table_series() -> Session {
    let mut s = session();
    set(&mut s, "content_type", &json!("text"));
    set(
        &mut s,
        "text_text",
        &json!("{product}|{batch}|{owner}|{serial}"),
    );
    ok(&s.set_series_value("source", "\"table\""));
    ok(&s.load_series_table("serials_100.csv", &table_100(), false));
    s
}

#[test]
fn the_demo_a_100_row_table_with_its_preview_and_summary() {
    let s = table_series();
    let series = &panel(&s)["series"];
    assert_eq!(series["source"], "table");
    assert_eq!(series["table"]["name"], "serials_100.csv");
    assert_eq!(series["table"]["delimiter"], "semicolon-separated");
    assert_eq!(series["summary"]["rows"], 100);
    // Rows 51 and 81 are too long.
    assert_eq!(
        series["summary"]["text"],
        "98 of 100 rows OK, 2 with errors."
    );
    assert_eq!(series["summary"]["problems"][0]["row"], 51);
    assert_eq!(
        series["summary"]["problems"][1]["text"],
        "Row 81 too long for error correction M"
    );
    assert_eq!(
        series["blocked"],
        "2 rows cannot be encoded: 51, 81. Fix or remove them."
    );
    // The strip: first, middle (n + 1) div 2, last, then the wrong rows.
    let rows: Vec<u64> = series["preview"]["cells"]
        .as_array()
        .unwrap()
        .iter()
        .map(|cell| cell["row"].as_u64().unwrap())
        .collect();
    assert_eq!(
        rows,
        [1, 51, 81, 101],
        "rows by index 0, 49 (number 51), 79 (81), 99 (101): got {rows:?}"
    );
    assert!(
        series["names"]
            .as_array()
            .unwrap()
            .iter()
            .any(|n| n == "owner")
    );
    assert!(
        series["layout"]["fit_warning"].is_string(),
        "100 codes do not fit an A4 page at 0.5 mm modules"
    );
    // The stored code is the first row.
    let block = panel(&s);
    let content = block["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["param"]["key"] == "content")
        .unwrap();
    assert!(
        content["value"]["value"]
            .as_str()
            .unwrap()
            .starts_with("Größe"),
        "{content}"
    );
}

#[test]
fn every_edit_is_one_step_with_a_name_and_a_mapping_change_undoes_and_redoes() {
    let mut s = table_series();
    let before = panel(&s)["series"]["summary"].clone();
    set(&mut s, "text_text", &json!("{product}"));
    assert_eq!(
        s.history_target_name(curvyo_document_core::Direction::Undo)
            .as_deref(),
        Some("QR code: Text")
    );
    let after = panel(&s)["series"]["summary"].clone();
    assert_ne!(
        before, after,
        "the duplicates line and the rows follow the template"
    );
    s.undo();
    assert_eq!(panel(&s)["series"]["summary"], before);
    s.redo();
    assert_eq!(panel(&s)["series"]["summary"], after);
    ok(&s.set_series_value("columns", "7"));
    assert_eq!(
        s.history_target_name(curvyo_document_core::Direction::Undo)
            .as_deref(),
        Some("QR series: Columns")
    );
    assert_eq!(panel(&s)["series"]["layout"]["rows"], 15);
    s.undo();
    assert_eq!(panel(&s)["series"]["layout"]["columns"], 10);
    // A reload is its own step and keeps the previous table when the file is bad.
    let again = ok(&s.load_series_table("serials_100.csv", &table_100(), true));
    assert_eq!(
        again["written"], false,
        "the same file again writes nothing"
    );
    let edited = String::from_utf8(table_100())
        .unwrap()
        .replacen("Tisch", "Bank", 1);
    ok(&s.load_series_table("serials_100.csv", edited.as_bytes(), true));
    assert_eq!(
        s.history_target_name(curvyo_document_core::Direction::Undo)
            .as_deref(),
        Some("QR series: Reload table")
    );
    let bad = s.load_series_table("bad.csv", b"a;a\n1;2\n", false);
    assert_eq!(
        serde_json::from_str::<Value>(&bad).unwrap()["error"],
        "Column name used twice."
    );
    assert_eq!(panel(&s)["series"]["summary"]["rows"], 100);
}

#[test]
fn the_series_survives_save_and_reopen_and_the_cache_is_not_in_the_file() {
    let mut s = table_series();
    ok(&s.set_series_value("columns", "5"));
    ok(&s.set_series_value("date", "\"2026-12-24\""));
    let _ = s.draw_list(); // fills the encode cache
    let bytes = s.pack("0.1.0").unwrap();
    assert!(
        bytes.len() < 120_000,
        "a series is its settings and its table: {}",
        bytes.len()
    );
    let mut reopened = Session::open(3, &bytes).unwrap();
    reopened.resize_viewport(1600.0, 900.0);
    reopened.set_tool(Tool::Select);
    reopened.pointer_down(Point::new(200.0, 150.0), false);
    reopened.pointer_up(Point::new(200.0, 150.0), false, false);
    assert_eq!(
        reopened.series_encodes(),
        0,
        "the cache starts empty: it is session state only"
    );
    let series = &panel(&reopened)["series"];
    assert_eq!(series["layout"]["columns"], 5);
    assert_eq!(series["date"], "2026-12-24");
    assert_eq!(series["summary"]["rows"], 100);
    assert_eq!(series["table"]["name"], "serials_100.csv");
}

#[test]
fn a_changed_row_re_encodes_only_that_row() {
    let mut s = table_series();
    // Make every row fit and distinct: drop the two long rows by a template that never uses their cell.
    set(&mut s, "text_text", &json!("{batch}-{serial}"));
    let _ = s.draw_list();
    let first = s.series_encodes();
    assert!(first > 0);
    let _ = s.draw_list();
    assert_eq!(
        s.series_encodes(),
        first,
        "the second frame finds every cell in the cache"
    );
    // Reload the same file with one cell changed: only that row is new.
    let mut changed = String::from_utf8(table_100()).unwrap();
    changed = changed.replacen("B00;", "B99;", 1);
    ok(&s.load_series_table("serials_100.csv", changed.as_bytes(), true));
    let _ = s.draw_list();
    assert_eq!(s.series_encodes() - first, 1, "one changed row, one encode");
}

#[test]
fn export_refuses_while_a_row_has_an_error_and_writes_every_row_when_clean() {
    let mut s = table_series();
    let refused = s.export_svg(curvyo_ui_core::SvgExportOptions::default());
    assert_eq!(
        refused,
        curvyo_editor_wasm::SvgExportResult::SeriesRefused(
            "2 rows cannot be encoded: 51, 81. Fix or remove them.".to_owned()
        )
    );
    set(&mut s, "text_text", &json!("{batch}-{serial}"));
    let curvyo_editor_wasm::SvgExportResult::Written { text, .. } =
        s.export_svg(curvyo_ui_core::SvgExportOptions::default())
    else {
        panic!("clean series exports")
    };
    // 100 codes: the last row's cell lies far to the right and below the first.
    assert!(
        text.matches('M').count() > 100 * 3,
        "every cell is in the file"
    );
}

#[test]
fn the_counter_makes_serials_and_stays_deterministic() {
    let mut s = session();
    set(&mut s, "content_type", &json!("text"));
    set(&mut s, "text_text", &json!("{serial}"));
    ok(&s.set_series_value("source", "\"counter\""));
    ok(&s.set_series_value("counter_end", "250"));
    ok(&s.set_series_value("counter_digits", "5"));
    ok(&s.set_series_value("counter_prefix", "\"SN-\""));
    let series = panel(&s)["series"].clone();
    assert_eq!(series["counter"]["line"], "250 codes: SN-00001 to SN-00250");
    assert_eq!(series["summary"]["text"], "250 rows OK.");
    let error = ok_or_error(&s.set_series_value("counter_step", "0"));
    assert!(
        error.is_none(),
        "an edit is written even when it makes no series"
    );
    assert_eq!(
        panel(&s)["series"]["counter"]["error"],
        "Step 0 makes no series."
    );
    assert_eq!(panel(&s)["series"]["summary"]["text"], "No rows.");
    s.undo();
    assert_eq!(panel(&s)["series"]["counter"]["error"], Value::Null);
    let (a, b) = (panel(&s)["series"].clone(), panel(&s)["series"].clone());
    assert_eq!(a, b);
}

fn ok_or_error(answer: &str) -> Option<String> {
    serde_json::from_str::<Value>(answer).unwrap()["error"]
        .as_str()
        .map(str::to_owned)
}

#[test]
fn convert_to_paths_is_one_step_and_refuses_while_a_row_has_an_error() {
    let mut s = table_series();
    let refused: Value = serde_json::from_str(&s.convert_selected_series()).unwrap();
    assert_eq!(
        refused["error"],
        "2 rows cannot be encoded: 51, 81. Fix or remove them."
    );
    set(&mut s, "text_text", &json!("{batch}-{serial}"));
    // 100 codes at 0.5 mm modules are well under the 32 MB cap.
    let done: Value = serde_json::from_str(&s.convert_selected_series()).unwrap();
    assert_eq!(done["converted"], true);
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
    assert_eq!(
        panel(&s)["series"]["summary"]["rows"],
        100,
        "one undo brings the series back"
    );
}

#[test]
fn the_commands_that_act_on_the_stored_code_and_jobs_refuse() {
    let mut s = table_series();
    set(&mut s, "text_text", &json!("{batch}-{serial}"));
    let _ = s.linked_clone();
    assert!(
        panel(&s)["series"]["source"] == "table",
        "a series is no clone original: nothing changed"
    );
    assert!(!s.detach_selected_part("code"));
    assert!(s.export_job("x.curvyo").is_none());
}

fn row_of(block: &Value, key: &str) -> Value {
    block["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["param"]["key"] == key)
        .unwrap_or_else(|| panic!("no row {key}"))
        .clone()
}

#[test]
fn a_template_is_read_as_the_first_row_never_as_drift_or_an_invalid_address() {
    let mut s = session();
    set(&mut s, "content_type", &json!("url"));
    set(&mut s, "url_address", &json!("https://example.com/p/1"));
    ok(&s.set_series_value("source", "\"table\""));
    ok(&s.load_series_table(
        "links.csv",
        b"link;n\nhttps://a.example/1;1\nhttps://b.example/2;2\n",
        false,
    ));
    // A URL template that is no address by itself: it must not read as an error or a refusal.
    set(&mut s, "url_address", &json!("{link}"));
    let block = panel(&s);
    assert!(
        row_of(&block, "url_address")["problem"].is_null(),
        "{}",
        row_of(&block, "url_address")
    );
    assert_eq!(
        row_of(&block, "content")["value"]["value"],
        "https://a.example/1"
    );
    assert_eq!(row_of(&block, "content_type")["value"]["value"], "url");
    assert_eq!(block["series"]["summary"]["text"], "2 rows OK.");
    // Source back to None and a style edit: the code stays a URL code, never Raw text.
    ok(&s.set_series_value("source", "\"none\""));
    set(&mut s, "rounding", &json!(30));
    let block = panel(&s);
    assert_eq!(row_of(&block, "content_type")["value"]["value"], "url");
    assert_ne!(row_of(&block, "content_raw")["value"]["value"], json!(true));
}

#[test]
fn a_text_series_keeps_its_type_row_and_the_panel_shows_the_template() {
    let s = table_series();
    let block = panel(&s);
    assert_eq!(row_of(&block, "content_type")["value"]["value"], "text");
    assert_eq!(
        row_of(&block, "text_text")["value"]["value"],
        "{product}|{batch}|{owner}|{serial}"
    );
    assert!(row_of(&block, "text_text")["problem"].is_null());
}

#[test]
fn jobs_of_a_laser_page_with_a_series_are_refused() {
    let mut s = table_series();
    set(&mut s, "text_text", &json!("{batch}-{serial}"));
    s.add_page_of_kind("curvyo.laser", None).unwrap();
    assert!(
        s.export_job("x.curvyo").is_none(),
        "no partial job while a series is in the document"
    );
}
