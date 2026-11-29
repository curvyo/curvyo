//! The integration tests of this crate in one test binary: one link instead of one per file
//! (`docs/guides/build-performance.md`).
//!
//! Each file is a module. `#[path]` keeps a file's own `mod x;` pointing into `tests/`.
//! A helper module (`support`, `cpu_time`) is loaded by each file that uses it.
#![allow(clippy::duplicate_mod)]

#[path = "acceptance_0066_core.rs"]
mod acceptance_0066_core;
#[path = "acceptance_0066_revision_chain.rs"]
mod acceptance_0066_revision_chain;
#[path = "acceptance_0066_revision_modes.rs"]
mod acceptance_0066_revision_modes;
#[path = "axes.rs"]
mod axes;
#[path = "axis_angle_and_ellipse_radius.rs"]
mod axis_angle_and_ellipse_radius;
#[path = "axis_distance.rs"]
mod axis_distance;
#[path = "checkpoint.rs"]
mod checkpoint;
#[path = "construction.rs"]
mod construction;
#[path = "continuation.rs"]
mod continuation;
#[path = "drag_goals.rs"]
mod drag_goals;
#[path = "drag_reach.rs"]
mod drag_reach;
#[path = "formulas.rs"]
mod formulas;
#[path = "operations.rs"]
mod operations;
#[path = "point_on_and_symmetry.rs"]
mod point_on_and_symmetry;
#[path = "relations.rs"]
mod relations;
#[path = "remap.rs"]
mod remap;
#[path = "solver.rs"]
mod solver;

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
