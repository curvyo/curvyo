//! The integration tests of this crate in one test binary: one link instead of one per file
//! (`docs/guides/build-performance.md`).
//!
//! Each file is a module. `#[path]` keeps a file's own `mod x;` pointing into `tests/`.
//! A helper module (`support`, `cpu_time`) is loaded by each file that uses it.
#![allow(clippy::duplicate_mod)]

#[path = "acceptance_0002.rs"]
mod acceptance_0002;
#[path = "acceptance_0007_pr2_tester.rs"]
mod acceptance_0007_pr2_tester;
#[path = "acceptance_0016.rs"]
mod acceptance_0016;
#[path = "acceptance_0031_tester.rs"]
mod acceptance_0031_tester;
#[path = "acceptance_0035_tester.rs"]
mod acceptance_0035_tester;
#[path = "acceptance_0037_tester.rs"]
mod acceptance_0037_tester;
#[path = "acceptance_0038.rs"]
mod acceptance_0038;
#[path = "acceptance_0038_rework_tester.rs"]
mod acceptance_0038_rework_tester;
#[path = "acceptance_0068_tester.rs"]
mod acceptance_0068_tester;
#[path = "acceptance_0071_bits_tester.rs"]
mod acceptance_0071_bits_tester;
#[path = "acceptance_0071_tester.rs"]
mod acceptance_0071_tester;
#[path = "acceptance_0085_tester.rs"]
mod acceptance_0085_tester;
#[path = "acceptance_0110_tester.rs"]
mod acceptance_0110_tester;
#[path = "acceptance_0115_random_tester.rs"]
mod acceptance_0115_random_tester;
#[path = "acceptance_0115_tester.rs"]
mod acceptance_0115_tester;
#[path = "acceptance_0117_stress_tester.rs"]
mod acceptance_0117_stress_tester;
#[path = "acceptance_0117_tester.rs"]
mod acceptance_0117_tester;
#[path = "acceptance_0121_tester.rs"]
mod acceptance_0121_tester;
#[path = "acceptance_0156.rs"]
mod acceptance_0156;
#[path = "acceptance_0158_slice1_tester.rs"]
mod acceptance_0158_slice1_tester;
#[path = "acceptance_0172_tester.rs"]
mod acceptance_0172_tester;
#[path = "acceptance_0180_dash_corners_tester.rs"]
mod acceptance_0180_dash_corners_tester;
#[path = "boolean_degenerate.rs"]
mod boolean_degenerate;
#[path = "boolean_golden.rs"]
mod boolean_golden;
#[path = "boolean_operations.rs"]
mod boolean_operations;
#[path = "boolean_properties.rs"]
mod boolean_properties;
#[path = "bspline_0110.rs"]
mod bspline_0110;
#[path = "centre_lines_properties.rs"]
mod centre_lines_properties;
#[path = "centre_lines_stages.rs"]
mod centre_lines_stages;
#[path = "curve_intersections.rs"]
mod curve_intersections;
#[path = "dash_fit_0180.rs"]
mod dash_fit_0180;
#[path = "fracture_flatten.rs"]
mod fracture_flatten;
#[path = "fuse_golden.rs"]
mod fuse_golden;
#[path = "nib_sweep.rs"]
mod nib_sweep;
#[path = "nib_sweep_crossings.rs"]
mod nib_sweep_crossings;
#[path = "offset.rs"]
mod offset;
#[path = "offset_properties.rs"]
mod offset_properties;
#[path = "open_outlines_0054.rs"]
mod open_outlines_0054;
#[path = "outline_refit.rs"]
mod outline_refit;
#[path = "outline_touch_nesting.rs"]
mod outline_touch_nesting;
#[path = "path_reduce_0172.rs"]
mod path_reduce_0172;
#[path = "path_reduce_golden_0172.rs"]
mod path_reduce_golden_0172;
#[path = "path_simplify_0172.rs"]
mod path_simplify_0172;
#[path = "path_simplify_golden_0172.rs"]
mod path_simplify_golden_0172;
#[path = "pattern_pieces.rs"]
mod pattern_pieces;
#[path = "randomized_0145.rs"]
mod randomized_0145;
#[path = "rounded_0145.rs"]
mod rounded_0145;
#[path = "segment_bend.rs"]
mod segment_bend;
#[path = "spiro_0110_wasm.rs"]
mod spiro_0110_wasm;
#[path = "spiro_g2_reference_0115.rs"]
mod spiro_g2_reference_0115;
#[path = "spiro_production_0110.rs"]
mod spiro_production_0110;
#[path = "stroke_outline.rs"]
mod stroke_outline;
#[path = "stroke_shapes.rs"]
mod stroke_shapes;
#[path = "stroke_shapes_kinds.rs"]
mod stroke_shapes_kinds;
#[path = "stroke_shapes_timed.rs"]
mod stroke_shapes_timed;
#[path = "variable_stroke_0110.rs"]
mod variable_stroke_0110;
#[path = "width_profile.rs"]
mod width_profile;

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
