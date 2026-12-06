//! The Colours rows of a code keep their own values (`specs/0144-qr-and-barcodes` slice 4, ADR 0091
//! P3): a colour dragged in the picker is written at the release (`commit_generated_preview`), and
//! switching the Background or the Finder colour on or off never changes the other switch or
//! colour, for a placed code and for the pending one.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_document_core::{Document, pack};
use curvyo_editor_wasm::{Session, Tool};
use serde_json::{Value, json};

const QR: &str = "curvyo.codes/qr";
const RED: &str = "[255,0,0]";
const CREAM: &str = "[250,240,200]";

fn armed() -> Session {
    let mut session = Session::open(2, &pack(&Document::new(1), "0.1.0").unwrap()).unwrap();
    session.set_tool(Tool::Generators);
    session.resize_viewport(1600.0, 900.0);
    session.set_generator_kind(QR);
    session
}

fn placed() -> Session {
    let mut session = armed();
    assert!(session.place_generated(200.0, 150.0));
    session.set_tool(Tool::Select);
    session
}

fn value(s: &Session, key: &str) -> Value {
    let panel: Value = serde_json::from_str(&s.generated_panel_json()).unwrap();
    panel["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["param"]["key"] == key)
        .map_or(Value::Null, |row| row["value"]["value"].clone())
}

fn rgb(r: u8, g: u8, b: u8) -> Value {
    json!({"r": r, "g": g, "b": b})
}

/// A colour dragged as the panel does it: ticks previewed, the release commits the last one.
fn pick(s: &mut Session, key: &str, colour: &str) {
    s.preview_generated_value(key, "[128,0,0]");
    s.preview_generated_value(key, colour);
    let answer: Value = serde_json::from_str(&s.commit_generated_preview()).unwrap();
    assert_eq!(answer["written"], true, "{key}: {answer}");
}

fn switch(s: &mut Session, key: &str, on: bool) {
    let answer = s.set_generated_value(key, if on { "true" } else { "false" });
    assert!(!answer.contains("error"), "{key}: {answer}");
}

fn finder_then_background(mut s: Session) {
    switch(&mut s, "finder_colour_on", true);
    pick(&mut s, "finder_colour", RED);
    assert_eq!(value(&s, "finder_colour"), rgb(255, 0, 0));
    switch(&mut s, "background", true);
    assert_eq!(value(&s, "finder_colour"), rgb(255, 0, 0));
    assert_eq!(value(&s, "background_colour"), rgb(255, 255, 255));
    pick(&mut s, "background_colour", CREAM);
    switch(&mut s, "finder_colour_on", false);
    switch(&mut s, "finder_colour_on", true);
    assert_eq!(value(&s, "finder_colour"), rgb(255, 0, 0));
    assert_eq!(value(&s, "background_colour"), rgb(250, 240, 200));
}

fn background_then_finder(mut s: Session) {
    switch(&mut s, "background", true);
    pick(&mut s, "background_colour", CREAM);
    switch(&mut s, "finder_colour_on", true);
    assert_eq!(value(&s, "background"), true);
    assert_eq!(value(&s, "background_colour"), rgb(250, 240, 200));
}

#[test]
fn a_placed_code_keeps_the_finder_colour_when_the_background_is_switched_on() {
    finder_then_background(placed());
}

#[test]
fn a_pending_code_keeps_the_finder_colour_when_the_background_is_switched_on() {
    finder_then_background(armed());
}

#[test]
fn a_placed_code_keeps_the_background_when_the_finder_colour_is_first_switched_on() {
    background_then_finder(placed());
}

#[test]
fn a_pending_code_keeps_the_background_when_the_finder_colour_is_first_switched_on() {
    background_then_finder(armed());
}

#[test]
fn a_commit_without_a_value_preview_writes_nothing() {
    let mut s = placed();
    switch(&mut s, "finder_colour_on", true);
    let answer: Value = serde_json::from_str(&s.commit_generated_preview()).unwrap();
    assert_eq!(answer["written"], false);
    s.preview_generated_value("finder_colour", RED);
    s.cancel_generated_preview();
    let answer: Value = serde_json::from_str(&s.commit_generated_preview()).unwrap();
    assert_eq!(answer["written"], false);
    assert_eq!(value(&s, "finder_colour"), rgb(0, 0, 0));
}
