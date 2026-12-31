//! The integration tests of this crate in one test binary: one link instead of one per file
//! (`docs/guides/build-performance.md`).
//!
//! Each file is a module. `#[path]` keeps a file's own `mod x;` pointing into `tests/`.
//! A helper module (`support`, `cpu_time`) is loaded by each file that uses it.
#![allow(clippy::duplicate_mod)]

#[path = "acceptance_0138_tester.rs"]
mod acceptance_0138_tester;
#[path = "acceptance_0152_tester.rs"]
mod acceptance_0152_tester;
#[path = "acceptance_0153_tester.rs"]
mod acceptance_0153_tester;
#[path = "acceptance_3q0n_s11_tester.rs"]
mod acceptance_3q0n_s11_tester;
#[path = "acceptance_3q0n_s12_tester.rs"]
mod acceptance_3q0n_s12_tester;
#[path = "acceptance_3q0n_s14_tester.rs"]
mod acceptance_3q0n_s14_tester;
#[path = "acceptance_3q0n_s1b_tester.rs"]
mod acceptance_3q0n_s1b_tester;
#[path = "acceptance_3q0n_s3_tester.rs"]
mod acceptance_3q0n_s3_tester;
#[path = "acceptance_3q0n_s4b_tester.rs"]
mod acceptance_3q0n_s4b_tester;
#[path = "acceptance_bkdk_s2b_r3_tester.rs"]
mod acceptance_bkdk_s2b_r3_tester;
#[path = "golden.rs"]
mod golden;
#[path = "keywords_generator.rs"]
mod keywords_generator;
#[path = "keywords_notices.rs"]
mod keywords_notices;
#[path = "loop_3q0n_s14.rs"]
mod loop_3q0n_s14;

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

#[path = "acceptance_0140_tester.rs"]
mod acceptance_0140_tester;
