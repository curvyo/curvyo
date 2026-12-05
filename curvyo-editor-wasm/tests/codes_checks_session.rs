//! The Checks group through the session (`specs/0170-qr-studio` slice 4, criteria 51, 52, 53 and 59,
//! ADR 0108 amendment A3 and A7): the statements ride the Generator block, the decoder test is a
//! request the worker runs and a report the session keeps while it still describes the code, a change
//! reads Not run, the state is dropped with the selection, and nothing of it is in the history or
//! the saved file.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_document_core::{Document, Point, pack};
use curvyo_editor_wasm::{Session, Tool, run_code_scan};
use serde_json::{Value, json};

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

fn checks(s: &Session) -> Value {
    let panel: Value = serde_json::from_str(&s.generated_panel_json()).unwrap();
    panel["checks"].clone()
}

fn state(c: &Value, statement: &str) -> String {
    c[statement]["state"].as_str().unwrap().to_owned()
}

fn run(s: &mut Session) -> String {
    let request = s.code_scan_request_json();
    assert!(request.len() > 10);
    let answer = run_code_scan(&request);
    assert!(!answer.contains("\"error\""), "{answer}");
    assert!(s.set_code_scan_report(&answer));
    answer
}

#[test]
fn a_new_code_shows_the_three_statements_and_no_fixed_note() {
    let s = session();
    let c = checks(&s);
    assert_eq!(state(&c, "encoding"), "passed");
    assert_eq!(state(&c, "decoder"), "not_run");
    assert_eq!(state(&c, "manufacturing"), "not_available");
    // Changed 2026-12-05 (customer review of #574): the fixed decoder note is removed.
    assert!(c.get("note").is_none());
    // The default page is a drawing page: the code is not on a machine page.
    assert_eq!(
        c["manufacturing"]["why"][0]["text"],
        "Place the code on a machine page to check it."
    );
}

#[test]
fn the_decoder_test_reads_the_code_back_and_the_report_names_the_decoder() {
    let mut s = session();
    run(&mut s);
    let c = checks(&s);
    assert_eq!(state(&c, "decoder"), "passed");
    let line = c["decoder"]["why"][0]["text"].as_str().unwrap();
    assert!(
        line.starts_with("Read back exactly by rqrr 0.11.0 at 10 pixels per module"),
        "{line}"
    );
    assert_eq!(c["decoded"], "https://example.com");
    // the static statement does not depend on the test
    assert_eq!(state(&c, "encoding"), "passed");
}

#[test]
fn any_change_of_the_code_reads_not_run_and_a_stale_report_is_dropped() {
    let mut s = session();
    let request = s.code_scan_request_json();
    let answer = run_code_scan(&request);
    assert!(s.set_code_scan_report(&answer));
    let written = s.set_generated_value("module_shape", "\"dot\"");
    assert!(written.contains("\"written\":true"), "{written}");
    let c = checks(&s);
    assert_eq!(state(&c, "decoder"), "not_run");
    assert_eq!(
        c["decoder"]["why"][0]["text"],
        "The code changed since the last test."
    );
    // the answer of the picture before the change no longer describes the code
    assert!(!s.set_code_scan_report(&answer));
    assert_eq!(state(&checks(&s), "decoder"), "not_run");
}

#[test]
fn a_condition_makes_a_new_test_and_the_report_lists_it() {
    let mut s = session();
    run(&mut s);
    assert!(s.set_code_scan_conditions(&json!({"blur": 2, "rotation": 15}).to_string()));
    assert_eq!(state(&checks(&s), "decoder"), "not_run");
    run(&mut s);
    let c = checks(&s);
    assert_eq!(state(&c, "decoder"), "passed");
    let line = c["decoder"]["why"][0]["text"].as_str().unwrap();
    assert!(line.contains("with rotation 15\u{b0}, blur 2 px"), "{line}");
    // values come back inside their limits
    assert!(s.set_code_scan_conditions(&json!({"rotation": 900, "noise": -4}).to_string()));
    assert_eq!(checks(&s)["conditions"]["rotation"], 180);
    assert_eq!(checks(&s)["conditions"]["noise"], 0);
}

#[test]
fn the_results_are_session_state_of_the_selection_and_never_written() {
    let mut s = session();
    let undo_before = s.undo_len();
    assert!(s.set_code_scan_conditions(&json!({"blur": 1}).to_string()));
    run(&mut s);
    assert_eq!(s.undo_len(), undo_before, "running a test writes no step");
    // a reopened file starts with nothing selected, so no result and no conditions
    let reopened = Session::open(3, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(reopened.generated_panel_json(), "null");
    // deselect, select again: everything is dropped
    s.set_tool(Tool::Select);
    s.pointer_down(Point::new(900.0, 700.0), false);
    s.pointer_up(Point::new(900.0, 700.0), false, false);
    assert_eq!(s.selected_object_count(), 0);
    assert_eq!(s.generated_panel_json(), "null");
    s.pointer_hover(Point::new(100.0, 50.0), false, false);
    s.pointer_down(Point::new(100.0, 50.0), false);
    s.pointer_hover(Point::new(300.0, 250.0), false, false);
    s.pointer_up(Point::new(300.0, 250.0), false, false);
    assert_eq!(s.selected_object_count(), 1);
    let c = checks(&s);
    assert_eq!(state(&c, "decoder"), "not_run");
    assert_eq!(c["conditions"]["blur"], 0);
}

#[test]
fn a_content_the_generator_refused_fails_encoding_valid_and_offers_no_request() {
    let mut s = session();
    let empty = s.set_generated_value("url_address", "\"\"");
    assert!(!empty.contains("error"), "{empty}");
    let c = checks(&s);
    assert_eq!(state(&c, "encoding"), "failed");
    assert!(
        c["encoding"]["why"][0]["text"]
            .as_str()
            .unwrap()
            .starts_with("The content cannot be encoded: ")
    );
}

#[test]
fn a_report_for_another_picture_or_a_text_that_is_no_request_is_refused() {
    let mut s = session();
    assert!(!s.set_code_scan_report("{\"key\": \"other\", \"report\": {}}"));
    assert!(!s.set_code_scan_report("not json"));
    assert!(run_code_scan("not json").contains("\"error\""));
}

#[test]
fn the_checks_never_change_the_object() {
    let mut s = session();
    let before = s.generated_panel_json();
    let rows_before: Value = serde_json::from_str(&before).unwrap();
    run(&mut s);
    let after: Value = serde_json::from_str(&s.generated_panel_json()).unwrap();
    assert_eq!(rows_before["rows"], after["rows"]);
}

#[test]
fn no_check_reaches_for_the_network() {
    // The request and the report are plain data passed by value; the scan source files name no I/O.
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    for file in [
        "src/session/generators/checks.rs",
        "src/scan_job.rs",
        "../curvyo-ui-core/src/code_checks.rs",
        "../curvyo-ui-core/src/code_static_checks.rs",
        "../curvyo-ui-core/src/code_scan_input.rs",
    ] {
        let text = std::fs::read_to_string(root.join(file)).unwrap();
        for word in [
            "std::net",
            "std::fs",
            "fetch",
            "reqwest",
            "XMLHttpRequest",
            "std::process",
        ] {
            assert!(!text.contains(word), "{file} names {word}");
        }
    }
    for dir in ["../curvyo-codes-core/src/scan"] {
        for entry in std::fs::read_dir(root.join(dir)).unwrap().flatten() {
            let text = std::fs::read_to_string(entry.path()).unwrap();
            for word in [
                "std::net",
                "std::fs",
                "reqwest",
                "std::process",
                "std::time",
            ] {
                assert!(!text.contains(word), "{:?} names {word}", entry.path());
            }
        }
    }
}
