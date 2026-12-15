//! The integration tests of this crate in one test binary: one link instead of one per file
//! (`docs/guides/build-performance.md`).
//!
//! Each file is a module. `#[path]` keeps a file's own `mod x;` pointing into `tests/`.
//! A helper module (`support`, `cpu_time`) is loaded by each file that uses it.
#![allow(clippy::duplicate_mod)]

#[path = "acceptance_0058_tester.rs"]
mod acceptance_0058_tester;
#[path = "acceptance_0087_tester.rs"]
mod acceptance_0087_tester;
#[path = "acceptance_0135_slice2_tester.rs"]
mod acceptance_0135_slice2_tester;
#[path = "acceptance_0135_slice3_tester.rs"]
mod acceptance_0135_slice3_tester;
#[path = "acceptance_0135_tester.rs"]
mod acceptance_0135_tester;
#[path = "acceptance_cb8k_tester.rs"]
mod acceptance_cb8k_tester;
#[path = "adjust_ai_goldens.rs"]
mod adjust_ai_goldens;
#[path = "encode_png.rs"]
mod encode_png;
#[path = "fixtures_golden.rs"]
mod fixtures_golden;
#[path = "thumbnail.rs"]
mod thumbnail;
#[path = "working_limit.rs"]
mod working_limit;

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
