//! The CMYK conversion through the reference profile, as bytes (`specs/s3ax-same-bytes-everywhere`
//! criterion 18, ADR vtqk decision 13, Frage ckrz A): the wasm build is where the result is
//! stored, so it must give exactly the committed numbers on every system; a native build is outside
//! the promise (moxcms uses fused multiply-add on aarch64 and run-time SIMD elsewhere), so it
//! compares within a tolerance: one level of an 8-bit channel, and 1e-6 of a CMYK ink.
//!
//! `tests/fixtures/icc/reference-cmyk-converted.txt` has, for every CMYK point of the grid
//! 0, 0.25, 0.5, 0.75, 1 per ink, `c m y k r g b` (the four inks as hexadecimal `f64` bits, the
//! colour as bytes), and for every sRGB point of the grid 0, 51, ... 255 per channel
//! `r g b c m y k` (the inks as `f64` bits). The profile and the list are embedded, so the same
//! comparison runs natively and in Node on `wasm32-unknown-unknown`:
//!
//! ```text
//! cargo test --target wasm32-unknown-unknown -p curvyo-ui-core --test colour_cmyk_golden
//! ```
//!
//! `CURVYO_UPDATE_GOLDEN=1` rewrites the list natively; the diff is reviewed value by value.

#![allow(clippy::unwrap_used, missing_docs)]

use std::fmt::Write as _;

use curvyo_document_core::Color;
use curvyo_ui_core::CmykProfile;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

const PROFILE: &[u8] = include_bytes!("fixtures/icc/reference-cmyk.icc");
const GOLDEN: &str = include_str!("fixtures/icc/reference-cmyk-converted.txt");

const INK_STEPS: [f64; 5] = [0.0, 0.25, 0.5, 0.75, 1.0];

fn bits(v: f64) -> String {
    format!("{:016x}", v.to_bits())
}

/// The list as text, one line per grid point.
fn converted() -> String {
    let profile = CmykProfile::read(PROFILE, "reference-cmyk.icc").unwrap();
    let mut text = String::new();
    for &c in &INK_STEPS {
        for &m in &INK_STEPS {
            for &y in &INK_STEPS {
                for &k in &INK_STEPS {
                    let rgb = profile.rgb_of([c, m, y, k]);
                    writeln!(
                        text,
                        "{} {} {} {} {} {} {}",
                        bits(c),
                        bits(m),
                        bits(y),
                        bits(k),
                        rgb.r,
                        rgb.g,
                        rgb.b
                    )
                    .unwrap();
                }
            }
        }
    }
    for r in (0..=255u8).step_by(51) {
        for g in (0..=255u8).step_by(51) {
            for b in (0..=255u8).step_by(51) {
                let [c, m, y, k] = profile.cmyk_of(Color { r, g, b });
                writeln!(
                    text,
                    "{r} {g} {b} {} {} {} {}",
                    bits(c),
                    bits(m),
                    bits(y),
                    bits(k)
                )
                .unwrap();
            }
        }
    }
    text
}

#[cfg(not(target_arch = "wasm32"))]
fn update(text: &str) -> bool {
    if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_none() {
        return false;
    }
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/icc/reference-cmyk-converted.txt");
    std::fs::write(path, text).unwrap();
    true
}

#[cfg(target_arch = "wasm32")]
fn update(_: &str) -> bool {
    false
}

/// Whether two fields agree: byte fields within one level, ink fields within 1e-6.
#[cfg(not(target_arch = "wasm32"))]
fn near(got: &str, want: &str, is_ink: bool) -> bool {
    if is_ink {
        let ink = |s: &str| f64::from_bits(u64::from_str_radix(s, 16).unwrap());
        (ink(got) - ink(want)).abs() <= 1e-6
    } else {
        let byte = |s: &str| s.parse::<i32>().unwrap();
        (byte(got) - byte(want)).abs() <= 1
    }
}

#[test]
fn the_reference_profile_converts_to_the_committed_numbers() {
    let now = converted();
    if update(&now) {
        return;
    }
    assert_eq!(now.lines().count(), GOLDEN.lines().count());
    #[cfg(target_arch = "wasm32")]
    for (n, (got, want)) in now.lines().zip(GOLDEN.lines()).enumerate() {
        assert_eq!(got, want, "line {n}: the wasm result is the reference");
    }
    #[cfg(not(target_arch = "wasm32"))]
    for (n, (got, want)) in now.lines().zip(GOLDEN.lines()).enumerate() {
        let (got, want): (Vec<_>, Vec<_>) = (got.split(' ').collect(), want.split(' ').collect());
        // CMYK points: four inks then three bytes; sRGB points: three bytes then four inks.
        let inks_first = n < INK_STEPS.len().pow(4);
        for (i, (g, w)) in got.iter().zip(&want).enumerate() {
            let is_ink = if inks_first { i < 4 } else { i >= 3 };
            assert!(
                *g == *w || near(g, w, is_ink),
                "line {n} field {i}: {g} against {w}"
            );
        }
    }
}
