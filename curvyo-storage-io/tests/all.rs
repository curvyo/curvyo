//! The integration tests of this crate in one test binary: one link instead of one per file
//! (`docs/guides/build-performance.md`).
//!
//! Each file is a module. `#[path]` keeps a file's own `mod x;` pointing into `tests/`.
//! A helper module (`support`, `cpu_time`) is loaded by each file that uses it.
#![allow(clippy::duplicate_mod)]

#[path = "acceptance_0001.rs"]
mod acceptance_0001;
#[path = "acceptance_0040_tester.rs"]
mod acceptance_0040_tester;
#[path = "acceptance_0075_tester.rs"]
mod acceptance_0075_tester;
#[path = "acceptance_0076_tester_bugs.rs"]
mod acceptance_0076_tester_bugs;
#[path = "acceptance_0083_tester.rs"]
mod acceptance_0083_tester;
#[path = "acceptance_0095_tester.rs"]
mod acceptance_0095_tester;
#[path = "acceptance_0096_tester.rs"]
mod acceptance_0096_tester;
#[path = "acceptance_0105_tester.rs"]
mod acceptance_0105_tester;
#[path = "acceptance_0136_tester.rs"]
mod acceptance_0136_tester;
#[path = "acceptance_0137_tester.rs"]
mod acceptance_0137_tester;
#[path = "acceptance_0138_tester.rs"]
mod acceptance_0138_tester;
#[path = "container_thumbnail_0095.rs"]
mod container_thumbnail_0095;
#[path = "devices_0096.rs"]
mod devices_0096;
#[path = "filesystem_edge_cases.rs"]
mod filesystem_edge_cases;
#[path = "key_file_golden.rs"]
mod key_file_golden;
#[path = "library_0116.rs"]
mod library_0116;
#[path = "open_writes_nothing.rs"]
mod open_writes_nothing;
#[path = "recent_documents_39n4.rs"]
mod recent_documents_39n4;
#[path = "workspace_0095.rs"]
mod workspace_0095;
#[path = "workspace_around_file_0105.rs"]
mod workspace_around_file_0105;
#[path = "workspace_ended_0097.rs"]
mod workspace_ended_0097;
#[path = "workspace_room_tagged_c2.rs"]
mod workspace_room_tagged_c2;
#[path = "workspace_share_0095.rs"]
mod workspace_share_0095;
#[path = "workspace_shared_tree_0095.rs"]
mod workspace_shared_tree_0095;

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
