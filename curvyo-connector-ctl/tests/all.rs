//! The integration tests of this crate in one test binary: one link instead of one per file
//! (`docs/guides/build-performance.md`).
//!
//! Each file is a module. `#[path]` keeps a file's own `mod x;` pointing into `tests/`.
//! A helper module (`support`, `cpu_time`) is loaded by each file that uses it.
#![allow(clippy::duplicate_mod)]

#[path = "acceptance_0128_tester.rs"]
mod acceptance_0128_tester;
#[path = "acceptance_0174_tester.rs"]
mod acceptance_0174_tester;
#[path = "acceptance_0177_tester.rs"]
mod acceptance_0177_tester;
#[path = "acceptance_3q0n_s10a_tester.rs"]
mod acceptance_3q0n_s10a_tester;
#[path = "acceptance_3q0n_s10bc_tester.rs"]
mod acceptance_3q0n_s10bc_tester;
#[path = "acceptance_3q0n_s11_tester.rs"]
mod acceptance_3q0n_s11_tester;
#[path = "acceptance_3q0n_s1_tester.rs"]
mod acceptance_3q0n_s1_tester;
#[path = "acceptance_3q0n_s2_tester.rs"]
mod acceptance_3q0n_s2_tester;
#[path = "acceptance_3q0n_s4c_tester.rs"]
mod acceptance_3q0n_s4c_tester;
#[path = "acceptance_3q0n_s6_tester.rs"]
mod acceptance_3q0n_s6_tester;
#[path = "acceptance_kf5v_tester.rs"]
mod acceptance_kf5v_tester;
#[path = "analyse_0174.rs"]
mod analyse_0174;
#[path = "calibrate_3q0n_s11.rs"]
mod calibrate_3q0n_s11;
#[path = "crx6_fixed.rs"]
mod crx6_fixed;
#[path = "ctl_cloud_yccg.rs"]
mod ctl_cloud_yccg;
#[path = "ctl_owner_0128.rs"]
mod ctl_owner_0128;
#[path = "ctl_setup_0128.rs"]
mod ctl_setup_0128;
#[path = "duet_3q0n_s10c.rs"]
mod duet_3q0n_s10c;
#[path = "goto_kf5v.rs"]
mod goto_kf5v;
#[path = "hook_jog_3q0n_s6.rs"]
mod hook_jog_3q0n_s6;
#[path = "linuxcnc_3q0n_s10a.rs"]
mod linuxcnc_3q0n_s10a;
#[path = "locks_3q0n_s2.rs"]
mod locks_3q0n_s2;
#[path = "loop_3q0n_s14.rs"]
mod loop_3q0n_s14;
#[path = "machine_0177.rs"]
mod machine_0177;
#[path = "points_3q0n_s4c.rs"]
mod points_3q0n_s4c;
#[path = "settings_3q0n.rs"]
mod settings_3q0n;
#[path = "smoothie_3q0n_s10b.rs"]
mod smoothie_3q0n_s10b;
#[path = "tools_cac8.rs"]
mod tools_cac8;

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
