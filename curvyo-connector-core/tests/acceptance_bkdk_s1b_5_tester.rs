//! Tester's acceptance tests of `specs/bkdk-canonical-machine-interface` slice 1b, steps 5 and 6,
//! at the connector's core: the E1 classifier and the app's local refusal words (S1b-C30, S1b-C31),
//! and the translation of the hand-written `hello_mill.ngc` to the `mill-grbl` and `mill-linuxcnc`
//! goldens with the defaults (S1b-C30, S1b-C20 for an unmoved default). Written from
//! specification.md and ux-notes.md 1.4 before the implementation was read; only public names.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use curvyo_connector_core::canonical::{CanonicalFacts, Family, canonize, sha256_hex};
use curvyo_connector_core::{
    Formats, JobMode, NO_CANONICAL, RejectReason, canonical_lead, canonical_refusal,
};

const HELLO: &str =
    include_str!("../../machine-formats-core/tests/fixtures/canonical/hello_mill.ngc");
const HELLO_GRBL: &str =
    include_str!("../../machine-formats-core/tests/fixtures/canonical/hello_mill.mill-grbl.gcode");
const HELLO_LINUXCNC: &str = include_str!(
    "../../machine-formats-core/tests/fixtures/canonical/hello_mill.mill-linuxcnc.gcode"
);

fn formats(canonical: &[u32]) -> Formats {
    Formats {
        version: "0.1.0".to_owned(),
        canonical: canonical.to_vec(),
        config: Vec::new(),
    }
}

/// `HELLO` with `inserted` placed after its E1 line.
fn after_e1(inserted: &str) -> String {
    let mut lines = HELLO.lines();
    let first = lines.next().unwrap();
    let rest: Vec<&str> = lines.collect();
    format!("{first}\n{inserted}\n{}\n", rest.join("\n"))
}

// ---- S1b-C30 and S1b-C31: which file is a canonical job ----

#[test]
fn c30_the_e1_line_as_first_line_makes_a_canonical_file_of_version_one() {
    let lead = canonical_lead(HELLO).expect("hello_mill.ngc starts with its E1 line");
    assert_eq!(lead.line, 1);
    assert_eq!(lead.version, Some(1));
}

#[test]
fn c30_blank_and_percent_lines_before_the_e1_line_are_skipped_and_counted() {
    let text = "\n   \n%\n(curvyo canonical 2 spindle)\nG21\n";
    let lead = canonical_lead(text).expect("the first line that is not blank or % is the E1 line");
    assert_eq!(
        lead.line, 4,
        "the line number counts every line of the file"
    );
    assert_eq!(lead.version, Some(2));
}

#[test]
fn c30_a_crlf_e1_line_is_still_the_e1_line() {
    let lead = canonical_lead("(curvyo canonical 1 spindle)\r\nG21\r\n").expect("CRLF E1 line");
    assert_eq!(lead.line, 1);
    assert_eq!(lead.version, Some(1));
}

#[test]
fn c30_a_file_whose_e1_line_has_no_version_word_still_begins_with_the_marker() {
    let lead = canonical_lead("(curvyo canonical spindle)\nG21\n").expect("the marker is the rule");
    assert_eq!(lead.version, None, "no number after the word: no version");
    assert_eq!(canonical_refusal(lead, Some(&formats(&[1]))), None);
}

#[test]
fn c31_an_e1_line_further_down_makes_the_file_plain() {
    assert_eq!(
        canonical_lead("G21\n(curvyo canonical 1 spindle)\nG0 X1\n"),
        None
    );
}

#[test]
fn c31_a_curvyo_comment_that_is_not_the_e1_word_makes_the_file_plain() {
    assert_eq!(
        canonical_lead("(curvyo job from the other app)\nG21\n"),
        None
    );
    assert_eq!(canonical_lead("(curvyo canonic 1 spindle)\nG21\n"), None);
}

#[test]
fn c31_a_percent_line_followed_by_other_text_makes_the_file_plain() {
    assert_eq!(
        canonical_lead("%\nG21\n(curvyo canonical 1 spindle)\n%\n"),
        None
    );
}

#[test]
fn c31_an_empty_file_and_a_file_of_blank_lines_are_plain() {
    assert_eq!(canonical_lead(""), None);
    assert_eq!(canonical_lead("\n\n   \n%\n"), None);
}

// ---- S1b-C30: the app's local refusal, with the words of ux-notes 1.4 ----

#[test]
fn c30_no_canonical_capability_refuses_with_the_words_of_ux_1_4() {
    assert_eq!(
        NO_CANONICAL,
        "This connector takes no canonical jobs; it needs a newer connector"
    );
    let lead = canonical_lead(HELLO).unwrap();
    assert_eq!(canonical_refusal(lead, None).as_deref(), Some(NO_CANONICAL));
}

#[test]
fn c30_a_version_the_connector_lacks_is_refused_with_its_line() {
    let text = after_e1("G21");
    let text = text.replacen(
        "(curvyo canonical 1 spindle)",
        "(curvyo canonical 2 spindle)",
        1,
    );
    let lead = canonical_lead(&text).unwrap();
    assert_eq!(
        canonical_refusal(lead, Some(&formats(&[1]))).as_deref(),
        Some("Line 1: canonical 2 needs a newer connector")
    );
}

#[test]
fn c30_a_connector_that_reads_only_version_two_refuses_version_one() {
    let lead = canonical_lead(HELLO).unwrap();
    assert_eq!(
        canonical_refusal(lead, Some(&formats(&[2]))).as_deref(),
        Some("Line 1: canonical 1 needs a newer connector")
    );
}

#[test]
fn c30_a_version_the_connector_reads_is_not_refused_locally() {
    let lead = canonical_lead(HELLO).unwrap();
    assert_eq!(canonical_refusal(lead, Some(&formats(&[1, 2]))), None);
}

#[test]
fn c30_an_empty_formats_list_refuses_a_versioned_file_and_never_sends_it_as_gcode() {
    let lead = canonical_lead(HELLO).unwrap();
    assert!(canonical_refusal(lead, Some(&formats(&[]))).is_some());
}

// ---- S1b-C30: hello_mill.ngc to the goldens, with the defaults (no stored config) ----

#[test]
fn c30_hello_mill_translated_for_grbl_is_the_mill_grbl_golden() {
    let out = canonize(
        HELLO,
        &sha256_hex(HELLO),
        (None, Some(JobMode::Spindle)),
        &CanonicalFacts {
            family: Family::Grbl,
            s_max: None,
        },
        &curvyo_connector_core::canonical::Held::default(),
    )
    .expect("hello_mill.ngc is a canonical job for GRBL");
    assert_eq!(out.text, HELLO_GRBL, "GRBL bytes are the dialect golden");
    assert_eq!(out.mode, JobMode::Spindle);
}

#[test]
fn c30_hello_mill_translated_for_linuxcnc_is_the_mill_linuxcnc_golden() {
    let out = canonize(
        HELLO,
        &sha256_hex(HELLO),
        (None, Some(JobMode::Spindle)),
        &CanonicalFacts {
            family: Family::LinuxCnc,
            s_max: None,
        },
        &curvyo_connector_core::canonical::Held::default(),
    )
    .expect("hello_mill.ngc is a canonical job for LinuxCNC");
    assert_eq!(out.text, HELLO_LINUXCNC);
    assert!(out.text.contains("T2 M6"), "the tool change of the golden");
    assert!(out.text.contains("G43"), "the length offset of the golden");
    assert!(
        out.text.contains("G81"),
        "the drill cycle of the golden holes"
    );
}

// ---- S1b-C30 and S1-C21: a file the connector refuses is refused, never sent ----

#[test]
fn c30_a_forbidden_word_after_the_e1_line_is_refused_not_canonical() {
    let text = after_e1("G20");
    let refused = canonize(
        &text,
        &sha256_hex(&text),
        (None, Some(JobMode::Spindle)),
        &CanonicalFacts {
            family: Family::Grbl,
            s_max: None,
        },
        &curvyo_connector_core::canonical::Held::default(),
    )
    .expect_err("G20 is not taken in a canonical job");
    assert_eq!(refused.reason, RejectReason::NotCanonical);
}

#[test]
fn c30_a_laser_e1_line_on_a_spindle_controller_is_a_mode_mismatch() {
    let text = HELLO.replacen(
        "(curvyo canonical 1 spindle)",
        "(curvyo canonical 1 laser)",
        1,
    );
    let refused = canonize(
        &text,
        &sha256_hex(&text),
        (None, Some(JobMode::Spindle)),
        &CanonicalFacts {
            family: Family::Grbl,
            s_max: None,
        },
        &curvyo_connector_core::canonical::Held::default(),
    )
    .expect_err("a laser file is not a spindle job");
    assert_eq!(refused.reason, RejectReason::ModeMismatch);
}
