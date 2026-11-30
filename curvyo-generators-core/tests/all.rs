//! The integration tests of this crate in one test binary: one link instead of one per file
//! (`docs/guides/build-performance.md`).
//!
//! Each file is a module. `#[path]` keeps a file's own `mod x;` pointing into `tests/`.
//! A helper module (`support`, `cpu_time`) is loaded by each file that uses it.
#![allow(clippy::duplicate_mod)]

#[path = "acceptance_0141.rs"]
mod acceptance_0141;
#[path = "acceptance_0147.rs"]
mod acceptance_0147;
#[path = "acceptance_0149.rs"]
mod acceptance_0149;
#[path = "acceptance_0155.rs"]
mod acceptance_0155;
#[path = "acceptance_0155_curve.rs"]
mod acceptance_0155_curve;
#[path = "acceptance_0155_fingers.rs"]
mod acceptance_0155_fingers;
#[path = "acceptance_0155_layout.rs"]
mod acceptance_0155_layout;
#[path = "acceptance_0155_notices.rs"]
mod acceptance_0155_notices;
#[path = "acceptance_0155_tester.rs"]
mod acceptance_0155_tester;
#[path = "generators.rs"]
mod generators;
#[path = "hinge_box.rs"]
mod hinge_box;
#[path = "hinge_box_catch_side.rs"]
mod hinge_box_catch_side;
#[path = "hinge_box_wall.rs"]
mod hinge_box_wall;
#[path = "part_keys.rs"]
mod part_keys;
#[path = "path_box.rs"]
mod path_box;
#[path = "path_box_curves.rs"]
mod path_box_curves;
#[path = "rounded_box.rs"]
mod rounded_box;
#[path = "rounded_box_curved.rs"]
mod rounded_box_curved;
#[path = "schema_snapshot.rs"]
mod schema_snapshot;
#[path = "shared_fields.rs"]
mod shared_fields;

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
