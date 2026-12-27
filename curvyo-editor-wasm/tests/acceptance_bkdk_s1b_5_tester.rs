//! Tester's acceptance tests of `specs/bkdk-canonical-machine-interface` slice 1b, step 5 and 6, at
//! the shared classifier of Send job... (`machine_job::file_check`, the function the browser build
//! and the host both call): S1b-C30 (an E1 file is canonical, refused locally with the words of
//! ux-notes 1.4 when the connector lacks the version or names no canonical capability, never sent as
//! gcode) and S1b-C31 (every other file is plain). Written from the specification before the
//! implementation was read.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use curvyo_editor_wasm::machine_job::file_check;
use serde_json::{Value, json};

const HELLO: &str =
    include_str!("../../curvyo-connector-core/tests/fixtures/canonical/hello_mill.ngc");

fn check(text: &str, canonical: &str) -> Value {
    serde_json::from_str(&file_check(text, canonical)).expect("file_check answers JSON")
}

#[test]
fn c30_hello_mill_is_canonical_when_the_connector_reads_version_one() {
    assert_eq!(check(HELLO, "[1]"), json!({ "kind": "canonical" }));
}

#[test]
fn c30_a_canonical_file_is_refused_locally_when_the_connector_names_no_canonical_capability() {
    assert_eq!(
        check(HELLO, ""),
        json!({
            "kind": "refused",
            "text": "This connector takes no canonical jobs; it needs a newer connector"
        })
    );
}

#[test]
fn c30_a_version_the_connector_lacks_is_refused_with_its_line_and_version() {
    let text = HELLO.replacen(
        "(curvyo canonical 1 spindle)",
        "(curvyo canonical 3 spindle)",
        1,
    );
    assert_eq!(
        check(&text, "[1, 2]"),
        json!({ "kind": "refused", "text": "Line 1: canonical 3 needs a newer connector" })
    );
}

#[test]
fn c30_the_refusal_line_counts_blank_and_percent_lines_above_the_e1_line() {
    let text = "\n%\n(curvyo canonical 2 spindle)\nG21\n";
    assert_eq!(
        check(text, "[1]"),
        json!({ "kind": "refused", "text": "Line 3: canonical 2 needs a newer connector" })
    );
}

#[test]
fn c30_a_canonical_file_is_never_plain_when_the_connector_is_absent() {
    // The refusal is the app's; a canonical file must not fall through to gcode.
    let answer = check("(curvyo canonical 1 spindle)\nG21\n", "");
    assert_ne!(answer["kind"], "plain", "{answer}");
}

#[test]
fn c31_a_gcode_file_is_plain_whatever_the_connector_says() {
    assert_eq!(
        check("G21 G90\nG0 X10 Y10\n", "[1]"),
        json!({ "kind": "plain" })
    );
    assert_eq!(
        check("G21 G90\nG0 X10 Y10\n", ""),
        json!({ "kind": "plain" })
    );
}

#[test]
fn c31_an_e1_line_further_down_is_plain_and_not_refused() {
    let text = "G21\n(curvyo canonical 2 spindle)\n";
    assert_eq!(check(text, ""), json!({ "kind": "plain" }));
    assert_eq!(check(text, "[1]"), json!({ "kind": "plain" }));
}

#[test]
fn c31_a_curvyo_comment_that_is_not_the_e1_line_is_a_plain_comment() {
    assert_eq!(
        check("(curvyo wrote this)\nG21\n", "[1]"),
        json!({ "kind": "plain" })
    );
}

#[test]
fn c31_an_empty_file_is_plain() {
    assert_eq!(check("", "[1]"), json!({ "kind": "plain" }));
}
