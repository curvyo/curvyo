//! The integration tests of this crate in one test binary: one link instead of one per file
//! (`docs/guides/build-performance.md`).
//!
//! Each file is a module. `#[path]` keeps a file's own `mod x;` pointing into `tests/`.
//! A helper module (`support`, `cpu_time`) is loaded by each file that uses it.
#![allow(clippy::duplicate_mod)]

#[path = "acceptance_0096_tester.rs"]
mod acceptance_0096_tester;
#[path = "acceptance_0097_tester.rs"]
mod acceptance_0097_tester;
#[path = "acceptance_yccg_b4_tester.rs"]
mod acceptance_yccg_b4_tester;
#[path = "backup.rs"]
mod backup;
#[path = "envelope.rs"]
mod envelope;
#[path = "identity_and_wraps.rs"]
mod identity_and_wraps;
#[path = "keyring_codec.rs"]
mod keyring_codec;
#[path = "keyring_forks.rs"]
mod keyring_forks;
#[path = "keyring_join.rs"]
mod keyring_join;
#[path = "keyring_lifecycle.rs"]
mod keyring_lifecycle;
#[path = "noise_channel.rs"]
mod noise_channel;
#[path = "pairing.rs"]
mod pairing;
#[path = "recovery_code.rs"]
mod recovery_code;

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
