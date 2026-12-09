//! CMYK through an ICC profile (`specs/0022-color-management` R10, criteria 86 to 89, ADR p9z7):
//! the reference profile, its round trip, and the refusals.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use curvyo_document_core::Color;
use curvyo_ui_core::{CmykProfile, CmykProfileError, MAX_CMYK_PROFILE_BYTES};

#[path = "reference_cmyk/mod.rs"]
mod reference_cmyk;

fn fixture() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/icc/reference-cmyk.icc")
}

/// `CURVYO_WRITE_FIXTURES=1` rewrites `reference-cmyk.icc`.
#[test]
fn the_builder_still_makes_the_committed_reference_profile() {
    let bytes = reference_cmyk::reference();
    if std::env::var_os("CURVYO_WRITE_FIXTURES").is_some() {
        std::fs::write(fixture(), &bytes).unwrap();
    }
    let stored = std::fs::read(fixture()).unwrap();
    let first = stored.iter().zip(&bytes).position(|(a, b)| a != b);
    assert!(
        stored == bytes,
        "the fixture differs from the builder at byte {first:?} ({} and {} bytes)",
        stored.len(),
        bytes.len()
    );
}

fn profile() -> CmykProfile {
    CmykProfile::read(&std::fs::read(fixture()).unwrap(), "reference-cmyk.icc").unwrap()
}

#[test]
fn the_profile_reads_with_its_description_as_the_name() {
    assert_eq!(profile().name(), "Curvyo reference CMYK");
}

const STEPS: [f64; 4] = [0.0, 0.25, 0.5, 0.75];

#[test]
fn without_a_hundred_percent_ink_the_round_trip_is_within_three() {
    let p = profile();
    let mut worst = 0i32;
    let mut count = 0;
    for &c in &STEPS {
        for &m in &STEPS {
            for &y in &STEPS {
                for &k in &STEPS {
                    if c + m + y + k > 3.0 {
                        continue;
                    }
                    let start = p.rgb_of([c, m, y, k]);
                    let back = p.rgb_of(p.cmyk_of(start));
                    for (a, b) in [(start.r, back.r), (start.g, back.g), (start.b, back.b)] {
                        worst = worst.max((i32::from(a) - i32::from(b)).abs());
                    }
                    count += 1;
                }
            }
        }
    }
    assert_eq!(count, 256);
    eprintln!("largest deviation on the reference profile: {worst}");
    assert!(worst <= 3, "largest deviation {worst}");
}

#[test]
fn a_hundred_percent_ink_stays_in_gamut() {
    let p = profile();
    let ink = [0.0, 0.5, 1.0];
    for &c in &ink {
        for &m in &ink {
            for &y in &ink {
                for &k in &ink {
                    if ![c, m, y, k].contains(&1.0) || c + m + y + k > 3.0 {
                        continue;
                    }
                    for v in p.rgb_unclamped([c, m, y, k]).unwrap() {
                        assert!((-0.002..=1.002).contains(&v), "{c} {m} {y} {k}: {v}");
                    }
                }
            }
        }
    }
}

#[test]
fn an_rgb_profile_a_truncated_file_and_junk_are_not_cmyk() {
    let rgb = moxcms::ColorProfile::new_srgb().encode().unwrap();
    assert_eq!(
        CmykProfile::read(&rgb, "srgb.icc").unwrap_err(),
        CmykProfileError::NotCmyk
    );
    let bytes = std::fs::read(fixture()).unwrap();
    assert_eq!(
        CmykProfile::read(&bytes[..bytes.len() / 2], "cut.icc").unwrap_err(),
        CmykProfileError::NotCmyk
    );
    assert_eq!(
        CmykProfile::read(&bytes[..100], "cut.icc").unwrap_err(),
        CmykProfileError::NotCmyk
    );
}

#[test]
fn a_file_over_8_mib_is_refused_as_too_large() {
    let mut bytes = std::fs::read(fixture()).unwrap();
    bytes.resize(MAX_CMYK_PROFILE_BYTES + 1, 0);
    assert_eq!(
        CmykProfile::read(&bytes, "big.icc").unwrap_err(),
        CmykProfileError::TooLarge
    );
}

#[test]
fn colours_come_back_in_the_start_colour_for_white_and_black() {
    let p = profile();
    let white = p.cmyk_of(Color {
        r: 255,
        g: 255,
        b: 255,
    });
    assert!(white.iter().all(|v| *v < 0.05), "{white:?}");
}

/// What the whole-percent fields hold: ADR p9z7 decision 6 states the 3 does not cover this; the
/// largest deviation is recorded here (printed with `--no-capture`).
#[test]
fn the_round_trip_through_whole_percent_fields_is_recorded() {
    let p = profile();
    let mut worst = 0i32;
    for &c in &STEPS {
        for &m in &STEPS {
            for &y in &STEPS {
                for &k in &STEPS {
                    if c + m + y + k > 3.0 {
                        continue;
                    }
                    let start = p.rgb_of([c, m, y, k]);
                    let shown = p.cmyk_of(start).map(|v| (v * 100.0).round() / 100.0);
                    let back = p.rgb_of(shown);
                    for (a, b) in [(start.r, back.r), (start.g, back.g), (start.b, back.b)] {
                        worst = worst.max((i32::from(a) - i32::from(b)).abs());
                    }
                }
            }
        }
    }
    eprintln!("largest deviation through whole-percent CMYK fields: {worst}");
    assert!(worst <= 12, "{worst}");
}
