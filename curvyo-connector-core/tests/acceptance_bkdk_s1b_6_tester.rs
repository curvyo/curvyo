//! Tester's acceptance tests of `specs/bkdk-canonical-machine-interface` slice 1b "no fallback"
//! (Frage r4q1, 2026-12-26) at the connector's core: a connector that reads canonical 1 only
//! refuses a version-2 job by name (S1b-C36), and a version-2 job is taken by one that reads
//! version 2 (S1b-C32). Written from specification.md before the implementation was read.
//!
//! Seam: `CANONICAL_VERSIONS` is a constant, so no test here starts a connector that announces
//! only version 1 over the wire. The refusal is tested as the connector's own check, with a
//! `Formats` that names version 1 only; the wire half of S1b-C36 is not covered (see the report).
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use curvyo_connector_core::canonical::CANONICAL_VERSIONS;
use curvyo_connector_core::{Formats, canonical_lead, canonical_refusal};

const RAISED: &str =
    include_str!("../../machine-formats-core/tests/fixtures/canonical/change_raised.ngc");
const HOME: &str =
    include_str!("../../machine-formats-core/tests/fixtures/canonical/laser_home.ngc");
const STOCK: &str =
    include_str!("../../machine-formats-core/tests/fixtures/canonical/stock_centre.ngc");

fn formats(canonical: &[u32]) -> Formats {
    Formats {
        version: "0.1.0".to_owned(),
        canonical: canonical.to_vec(),
        config: Vec::new(),
    }
}

// S1b-C36: a connector that reads canonical 1 only refuses a raised-change job by name, line 1.
#[test]
fn s1b_c36_a_version_one_connector_refuses_a_raised_change_job_by_name_on_line_1() {
    let lead = canonical_lead(RAISED).expect("the raised golden starts with its E1 line");
    assert_eq!(
        canonical_refusal(lead, Some(&formats(&[1]))).as_deref(),
        Some("Line 1: canonical 2 needs a newer connector")
    );
}

#[test]
fn s1b_c36_a_version_one_connector_refuses_the_stock_centre_and_the_laser_home_the_same_way() {
    for text in [STOCK, HOME] {
        let lead = canonical_lead(text).expect("an E1 line");
        assert_eq!(
            canonical_refusal(lead, Some(&formats(&[1]))).as_deref(),
            Some("Line 1: canonical 2 needs a newer connector")
        );
    }
}

// S1b-C32: a connector that reads version 2 takes the raised-change job (no refusal).
#[test]
fn s1b_c32_a_version_two_connector_takes_the_raised_change_job() {
    let lead = canonical_lead(RAISED).unwrap();
    assert_eq!(canonical_refusal(lead, Some(&formats(&[1, 2]))), None);
}

// S1b-C36: the connector announces the versions it reads, and version 2 is among them.
#[test]
fn s1b_c36_the_connector_announces_versions_one_and_two() {
    assert_eq!(
        CANONICAL_VERSIONS,
        [1, 2],
        "the versions the connector reads"
    );
}
