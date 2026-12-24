//! The integration tests of this crate in one test binary: one link instead of one per file
//! (`docs/guides/build-performance.md`).
//!
//! Each file is a module. `#[path]` keeps a file's own `mod x;` pointing into `tests/`.
//! A helper module (`support`, `cpu_time`) is loaded by each file that uses it.
#![allow(clippy::duplicate_mod)]

#[path = "acceptance_0064_q.rs"]
mod acceptance_0064_q;
#[path = "acceptance_0173_tester.rs"]
mod acceptance_0173_tester;
#[path = "acceptance_3q0n_s6_tester.rs"]
mod acceptance_3q0n_s6_tester;
#[path = "d2_check_yccg.rs"]
mod d2_check_yccg;
#[path = "d3_keyring_check_yccg.rs"]
mod d3_keyring_check_yccg;
#[path = "d3_marker_run_yccg.rs"]
mod d3_marker_run_yccg;
#[path = "hook_pwm_sysfs_gy9m.rs"]
mod hook_pwm_sysfs_gy9m;
#[path = "input_hook.rs"]
mod input_hook;
#[path = "input_hook_uinput_nightly.rs"]
mod input_hook_uinput_nightly;
#[path = "process.rs"]
mod process;
#[path = "serial_and_exit.rs"]
mod serial_and_exit;
#[path = "service_0128.rs"]
mod service_0128;
#[path = "shutdown_0169.rs"]
mod shutdown_0169;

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
