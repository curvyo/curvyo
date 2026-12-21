//! Tester's acceptance tests of spec `cac8` slices 1 and 2 at the session (criteria 1 and 4, and the
//! customer's case): showing the differences changes neither the history nor the page, Take from
//! machine on the page is one undo step that Undo reverts, the 400 x 400 mm mill with controller
//! travel 300 mm, and a controller that sends no settings. Written from the specification and the
//! ADR notes before the implementation's tests were read; the session's public methods were read
//! for wiring only. The browser build's facade is not compiled natively, so the session is used.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::float_cmp,
    clippy::too_many_lines,
    missing_docs
)]

use curvyo_editor_wasm::Session;
use serde_json::Value;

const NOW: i64 = 1_762_171_200_000;

/// A session with a user CNC machine of 400 x 400 mm and an output page that uses it. The machine's
/// size is set before the page is added, so the page copy and the record agree.
fn mill_page(seed: u8) -> (Session, String) {
    let mut s = Session::new(u64::from(seed));
    let id = s
        .add_machine("generic-grbl-router", [seed; 16], NOW)
        .expect("the machine was added");
    s.set_machine_value(&id, "width", "400", NOW).unwrap();
    s.set_machine_value(&id, "height", "400", NOW).unwrap();
    s.add_page_of_kind("curvyo.cnc", Some(&id))
        .expect("the output page was added");
    (s, id)
}

/// The controller's settings with a travel only, as the connector sends them.
const TRAVEL_300_BY_400: &str = r#"{"travel":[300.0,400.0]}"#;

fn rows(json: &str) -> Vec<Value> {
    let v: Value = serde_json::from_str(json).unwrap_or(Value::Null);
    v.get("rows")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

// ---- Criterion 1: showing the differences changes neither the history nor the page ----

#[test]
fn cac8_c01_showing_the_differences_changes_no_state() {
    let (mut s, id) = mill_page(81);
    let steps = s.history_len();
    let size = s.size_text();
    let _ = s.machine_differences_json(&id, TRAVEL_300_BY_400);
    let _ = s.machine_differences_json("", TRAVEL_300_BY_400);
    assert_eq!(s.history_len(), steps, "no history step by showing");
    assert_eq!(s.size_text(), size, "the page is unchanged by showing");
}

// ---- Criteria 2 and 4 (the customer's case): one row, one press, one undo step, Undo restores ----

#[test]
fn cac8_c04_customer_case_take_is_one_undo_step_and_undo_restores_the_page() {
    let (mut s, id) = mill_page(82);
    let before_size = s.size_text();
    let before_steps = s.history_len();

    let shown = rows(&s.machine_differences_json(&id, TRAVEL_300_BY_400));
    assert_eq!(shown.len(), 1, "one row: the work area: {shown:?}");

    assert!(s.take_from_machine_of("", TRAVEL_300_BY_400, NOW));
    assert_eq!(
        s.history_len(),
        before_steps + 1,
        "one undo step for the Take"
    );
    assert_ne!(s.size_text(), before_size, "the page's work area changed");
    assert!(
        rows(&s.machine_differences_json(&id, TRAVEL_300_BY_400)).is_empty(),
        "no row is left after Take"
    );

    let _ = s.undo();
    assert_eq!(
        s.size_text(),
        before_size,
        "Undo brings the 400 x 400 mm page back"
    );
    assert_eq!(
        rows(&s.machine_differences_json(&id, TRAVEL_300_BY_400)).len(),
        1,
        "the row comes back after Undo"
    );
}

// ---- Edge: a controller that sends no settings gives nothing and no error ----

#[test]
fn cac8_edge_controller_without_settings_gives_nothing_and_takes_nothing() {
    let (mut s, id) = mill_page(83);
    let steps = s.history_len();
    let size = s.size_text();
    assert_eq!(rows(&s.machine_differences_json(&id, "null")).len(), 0);
    let _ = s.take_from_machine_of("", "null", NOW);
    assert_eq!(s.history_len(), steps, "no history step for nothing");
    assert_eq!(s.size_text(), size);
}

// ---- Edge: nothing differs after a Take gives no row ----

#[test]
fn cac8_edge_nothing_differs_after_take_gives_no_row() {
    let (mut s, id) = mill_page(84);
    let _ = s.take_from_machine_of("", TRAVEL_300_BY_400, NOW);
    assert_eq!(
        rows(&s.machine_differences_json(&id, TRAVEL_300_BY_400)).len(),
        0
    );
}
