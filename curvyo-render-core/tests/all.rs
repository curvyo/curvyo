//! The integration tests of this crate in one test binary: one link instead of one per file
//! (`docs/guides/build-performance.md`).
//!
//! Each file is a module. `#[path]` keeps a file's own `mod x;` pointing into `tests/`.
//! A helper module (`support`, `cpu_time`) is loaded by each file that uses it.
#![allow(clippy::duplicate_mod)]

#[path = "acceptance_0007_pr2_tester.rs"]
mod acceptance_0007_pr2_tester;
#[path = "acceptance_0015_pr2_tester.rs"]
mod acceptance_0015_pr2_tester;
#[path = "acceptance_0016_pr2_tester.rs"]
mod acceptance_0016_pr2_tester;
#[path = "acceptance_0017_block1_tester.rs"]
mod acceptance_0017_block1_tester;
#[path = "acceptance_0018_tester.rs"]
mod acceptance_0018_tester;
#[path = "acceptance_0040_tester.rs"]
mod acceptance_0040_tester;
#[path = "acceptance_0054_tester.rs"]
mod acceptance_0054_tester;
#[path = "acceptance_0066_rev2.rs"]
mod acceptance_0066_rev2;
#[path = "acceptance_0124_tester.rs"]
mod acceptance_0124_tester;
#[path = "acceptance_0135_slice2_tester.rs"]
mod acceptance_0135_slice2_tester;
#[path = "acceptance_advanced_selection_tester.rs"]
mod acceptance_advanced_selection_tester;
#[path = "acceptance_corner_radii_tester.rs"]
mod acceptance_corner_radii_tester;
#[path = "acceptance_edit_polish_pr2.rs"]
mod acceptance_edit_polish_pr2;
#[path = "acceptance_x0k2_slice5_tester.rs"]
mod acceptance_x0k2_slice5_tester;
#[path = "axis_aligned_stroke_geometry.rs"]
mod axis_aligned_stroke_geometry;
#[path = "compound_artwork.rs"]
mod compound_artwork;
#[path = "min_display_stroke_at_extreme_zoom_out.rs"]
mod min_display_stroke_at_extreme_zoom_out;
#[path = "open_outlines_0054.rs"]
mod open_outlines_0054;
#[path = "registration_mark_artwork.rs"]
mod registration_mark_artwork;
#[path = "stroke_markers.rs"]
mod stroke_markers;
#[path = "style_artwork.rs"]
mod style_artwork;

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
