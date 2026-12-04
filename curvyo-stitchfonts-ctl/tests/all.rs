//! The integration tests of this crate in one test binary: one link instead of one per file
//! (`docs/guides/build-performance.md`).
#![allow(clippy::duplicate_mod)]

#[path = "catalogue_e15.rs"]
mod catalogue_e15;

/// Cargo no longer finds the files of `tests/` by itself: each is listed here.
#[test]
fn every_test_file_is_in_a_test_binary() {
    let tests = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let listed = include_str!("all.rs");
    let Ok(entries) = std::fs::read_dir(&tests) else {
        panic!("{} is not readable", tests.display());
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_rust = std::path::Path::new(&name)
            .extension()
            .is_some_and(|e| e == "rs");
        if is_rust && name != "all.rs" {
            assert!(
                listed.contains(&format!("\"{name}\"")),
                "{name} is not in all.rs"
            );
        }
    }
}
