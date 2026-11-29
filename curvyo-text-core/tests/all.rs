//! The integration tests of this crate in one test binary: one link instead of one per file
//! (`docs/guides/build-performance.md`).
//!
//! Each file is a module. `#[path]` keeps a file's own `mod x;` pointing into `tests/`.
//! A helper module (`support`, `cpu_time`) is loaded by each file that uses it.
#![allow(clippy::duplicate_mod)]

#[path = "acceptance_0076_tester.rs"]
mod acceptance_0076_tester;
#[path = "acceptance_0076_tester_bugs.rs"]
mod acceptance_0076_tester_bugs;
#[path = "acceptance_0077.rs"]
mod acceptance_0077;
#[path = "acceptance_0078_tester.rs"]
mod acceptance_0078_tester;
#[path = "acceptance_0079_slice2_tester.rs"]
mod acceptance_0079_slice2_tester;
#[path = "acceptance_0079_slice3_tester.rs"]
mod acceptance_0079_slice3_tester;
#[path = "acceptance_0079_slice4_tester.rs"]
mod acceptance_0079_slice4_tester;
#[path = "acceptance_0079_tester.rs"]
mod acceptance_0079_tester;
#[path = "acceptance_0082.rs"]
mod acceptance_0082;
#[path = "acceptance_0083_tester.rs"]
mod acceptance_0083_tester;
#[allow(non_snake_case)]
#[path = "acceptance_0088_partA_tester.rs"]
mod acceptance_0088_partA_tester;
#[path = "engine.rs"]
mod engine;
#[path = "font_archive.rs"]
mod font_archive;
#[path = "font_info.rs"]
mod font_info;
#[path = "font_library_reads.rs"]
mod font_library_reads;
#[path = "glyph_list.rs"]
mod glyph_list;
#[path = "hostile.rs"]
mod hostile;
#[path = "hostile_archive.rs"]
mod hostile_archive;
#[path = "included_fonts.rs"]
mod included_fonts;
#[path = "kerning.rs"]
mod kerning;
#[path = "layout_options.rs"]
mod layout_options;
#[path = "recognise.rs"]
mod recognise;
#[path = "recognise_strokes.rs"]
mod recognise_strokes;
#[path = "svg_fonts.rs"]
mod svg_fonts;
#[path = "taper.rs"]
mod taper;
#[path = "unicode_names.rs"]
mod unicode_names;
#[path = "vertical.rs"]
mod vertical;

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
