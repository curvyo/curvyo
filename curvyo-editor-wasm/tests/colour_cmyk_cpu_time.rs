//! The cost of the CMYK profile (`specs/0022-color-management` R10, ADR p9z7 decision 7): reading a
//! profile of the 8 MiB class and building both transforms takes at most 300 ms of thread CPU
//! time, one colour both ways at most 0.1 ms afterwards; asserted in release builds, printed in
//! debug builds: `cargo test --release -p curvyo-editor-wasm --test budget colour_cmyk_cpu_time:: -- --nocapture`.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod cpu_time;
#[path = "../../curvyo-ui-core/tests/reference_cmyk/mod.rs"]
mod reference_cmyk;

use std::time::Duration;

use cpu_time::cpu_time_of;
use curvyo_document_core::Color;
use curvyo_ui_core::{CmykProfile, MAX_CMYK_PROFILE_BYTES};

const READ_BUDGET: Duration = Duration::from_millis(300);
const COLOUR_BUDGET: Duration = Duration::from_micros(100);

#[test]
fn a_profile_of_the_8_mib_class_reads_and_converts_within_the_budget() {
    // 31 points in four dimensions and 65 in three: about 7.7 MB.
    let bytes = reference_cmyk::build(31, 65);
    assert!(
        bytes.len() > 7_000_000 && bytes.len() <= MAX_CMYK_PROFILE_BYTES,
        "{}",
        bytes.len()
    );
    let (profile, spent) = cpu_time_of(|| CmykProfile::read(&bytes, "big.icc").unwrap());
    println!("read + both transforms of {} bytes: {spent:?}", bytes.len());
    if !cfg!(debug_assertions) {
        assert!(
            spent <= READ_BUDGET,
            "reading took {spent:?}, budget {READ_BUDGET:?}"
        );
    }
    let colours: Vec<Color> = (0..1000u32)
        .map(|i| Color {
            r: u8::try_from(i % 256).unwrap(),
            g: u8::try_from((i * 7) % 256).unwrap(),
            b: u8::try_from((i * 13) % 256).unwrap(),
        })
        .collect();
    let ((), spent) = cpu_time_of(|| {
        for c in &colours {
            let cmyk = profile.cmyk_of(*c);
            let _ = profile.rgb_of(cmyk);
        }
    });
    let each = spent / 1000;
    println!("one colour both ways: {each:?}");
    if !cfg!(debug_assertions) {
        assert!(
            each <= COLOUR_BUDGET,
            "{each:?} per colour, budget {COLOUR_BUDGET:?}"
        );
    }
}
