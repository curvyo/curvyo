//! The integration tests of this crate in one test binary: one link instead of one per file
//! (`docs/guides/build-performance.md`).
//!
//! Each file is a module. `#[path]` keeps a file's own `mod x;` pointing into `tests/`.
//! A helper module (`support`, `cpu_time`) is loaded by each file that uses it.
#![allow(clippy::duplicate_mod)]

#[path = "acceptance_0144.rs"]
mod acceptance_0144;
#[path = "acceptance_0144_slice2.rs"]
mod acceptance_0144_slice2;
#[path = "batch_counter.rs"]
mod batch_counter;
#[path = "batch_placeholders.rs"]
mod batch_placeholders;
#[path = "batch_series.rs"]
mod batch_series;
#[path = "batch_table.rs"]
mod batch_table;
#[path = "content_decoder.rs"]
mod content_decoder;
#[path = "content_generation.rs"]
mod content_generation;
#[path = "content_goldens.rs"]
mod content_goldens;
#[path = "content_location.rs"]
mod content_location;
#[path = "content_props.rs"]
mod content_props;
#[path = "content_pure.rs"]
mod content_pure;
#[path = "content_read.rs"]
mod content_read;
#[path = "content_slice2_generation.rs"]
mod content_slice2_generation;
#[path = "content_slice3.rs"]
mod content_slice3;
#[path = "content_slice3_generation.rs"]
mod content_slice3_generation;
#[path = "content_vcard.rs"]
mod content_vcard;
#[path = "content_vcard_read.rs"]
mod content_vcard_read;
#[path = "content_wifi.rs"]
mod content_wifi;
#[path = "datamatrix.rs"]
mod datamatrix;
#[path = "decoder.rs"]
mod decoder;
#[path = "golden.rs"]
mod golden;
#[path = "linear_decoder.rs"]
mod linear_decoder;
#[path = "linear_golden.rs"]
mod linear_golden;
#[path = "paint.rs"]
mod paint;
#[path = "scan_conditions.rs"]
mod scan_conditions;
#[path = "scan_decode.rs"]
mod scan_decode;

/// Cargo no longer finds the files of `tests/` by itself: each is listed here, in `budget.rs`
/// or as a `[[test]]` of `Cargo.toml`.
#[test]
fn every_test_file_is_in_a_test_binary() {
    let tests = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut listed = String::from(include_str!("all.rs"));
    listed.push_str(include_str!("../Cargo.toml"));
    if let Ok(budget) = std::fs::read_to_string(tests.join("budget.rs")) {
        listed.push_str(&budget);
    }
    let Ok(entries) = std::fs::read_dir(&tests) else {
        panic!("{} is not readable", tests.display());
    };
    let mut missing = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_rust = std::path::Path::new(&name)
            .extension()
            .is_some_and(|e| e == "rs");
        let is_test_file = is_rust && name != "all.rs" && name != "budget.rs";
        if is_test_file
            && !listed.contains(&format!("\"{name}\""))
            && !listed.contains(&format!("/{name}\""))
        {
            missing.push(name);
        }
    }
    assert!(missing.is_empty(), "in no test binary: {missing:?}");
}
