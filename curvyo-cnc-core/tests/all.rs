//! The integration tests of this crate in one test binary: one link instead of one per file
//! (`docs/guides/build-performance.md`).
//!
//! Each file is a module. `#[path]` keeps a file's own `mod x;` pointing into `tests/`.
//! A helper module (`support`, `cpu_time`) is loaded by each file that uses it.
#![allow(clippy::duplicate_mod)]

#[path = "acceptance_0161_slice13_tester.rs"]
mod acceptance_0161_slice13_tester;
#[path = "acceptance_0161_slice15_tester.rs"]
mod acceptance_0161_slice15_tester;
#[path = "acceptance_0161_tester.rs"]
mod acceptance_0161_tester;
#[path = "acceptance_3q0n_s15_tester.rs"]
mod acceptance_3q0n_s15_tester;
#[path = "acceptance_3q0n_s16_tester.rs"]
mod acceptance_3q0n_s16_tester;
#[path = "acceptance_3q0n_s1b_tester.rs"]
mod acceptance_3q0n_s1b_tester;
#[path = "acceptance_3q0n_s3_tester.rs"]
mod acceptance_3q0n_s3_tester;
#[path = "acceptance_3q0n_s4c_tester.rs"]
mod acceptance_3q0n_s4c_tester;
#[path = "acceptance_3q0n_s7_tester.rs"]
mod acceptance_3q0n_s7_tester;
#[path = "acceptance_3q0n_s9_tester.rs"]
mod acceptance_3q0n_s9_tester;
#[path = "acceptance_bn46_tester.rs"]
mod acceptance_bn46_tester;
#[path = "acceptance_cac8_tester.rs"]
mod acceptance_cac8_tester;
#[path = "acceptance_t049_tester.rs"]
mod acceptance_t049_tester;
#[path = "acceptance_x0k2_slice1_tester.rs"]
mod acceptance_x0k2_slice1_tester;
#[path = "bn46_followups.rs"]
mod bn46_followups;
#[path = "bn46_operations.rs"]
mod bn46_operations;
#[path = "canonical_budget.rs"]
mod canonical_budget;
#[path = "canonical_map_bkdk.rs"]
mod canonical_map_bkdk;
#[path = "canonical_one_tool_bkdk.rs"]
mod canonical_one_tool_bkdk;
#[path = "canonical_outputs_bkdk.rs"]
mod canonical_outputs_bkdk;
#[path = "change_height_r4q1.rs"]
mod change_height_r4q1;
#[path = "changer_3q0n_s9.rs"]
mod changer_3q0n_s9;
#[path = "formats_edge_bkdk.rs"]
mod formats_edge_bkdk;
#[path = "grbl_goldens.rs"]
mod grbl_goldens;
#[path = "guide_typed_steps_bkdk.rs"]
mod guide_typed_steps_bkdk;
#[path = "height_map_0161.rs"]
mod height_map_0161;
#[path = "keep_out_3q0n_s15.rs"]
mod keep_out_3q0n_s15;
#[path = "machine_config_bkdk.rs"]
mod machine_config_bkdk;
#[path = "machine_db_cac8.rs"]
mod machine_db_cac8;
#[path = "machine_differences_cac8.rs"]
mod machine_differences_cac8;
#[path = "material_goldens.rs"]
mod material_goldens;
#[path = "material_records.rs"]
mod material_records;
#[path = "pass_starts_x0k2.rs"]
mod pass_starts_x0k2;
#[path = "program_lines_3q0n.rs"]
mod program_lines_3q0n;
#[path = "reference_marks_x0k2.rs"]
mod reference_marks_x0k2;
#[path = "safe_before_drill_bkdk.rs"]
mod safe_before_drill_bkdk;
#[path = "slice13_clearing.rs"]
mod slice13_clearing;
#[path = "slice15_passes.rs"]
mod slice15_passes;
#[path = "slice3_goldens.rs"]
mod slice3_goldens;
#[path = "slice4_goldens.rs"]
mod slice4_goldens;
#[path = "slice5_goldens.rs"]
mod slice5_goldens;
#[path = "slice6_goldens.rs"]
mod slice6_goldens;
#[path = "slice7_goldens.rs"]
mod slice7_goldens;
#[path = "stock_point_wins_r4q1.rs"]
mod stock_point_wins_r4q1;
#[path = "t049_goldens.rs"]
mod t049_goldens;
#[path = "tool_change_3q0n_s7.rs"]
mod tool_change_3q0n_s7;
#[path = "tool_records.rs"]
mod tool_records;

#[path = "acceptance_bkdk_s1_step12_tester.rs"]
mod acceptance_bkdk_s1_step12_tester;

#[path = "acceptance_bkdk_s1_step3_tester.rs"]
mod acceptance_bkdk_s1_step3_tester;

#[path = "acceptance_bkdk_s1b_1_tester.rs"]
mod acceptance_bkdk_s1b_1_tester;
#[path = "acceptance_cac8_slice3_tester.rs"]
mod acceptance_cac8_slice3_tester;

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
#[path = "acceptance_bkdk_s1_step6_tester.rs"]
mod acceptance_bkdk_s1_step6_tester;
#[path = "acceptance_bkdk_s2b_tester.rs"]
mod acceptance_bkdk_s2b_tester;
#[path = "machine_id_0177.rs"]
mod machine_id_0177;
#[path = "tool_table_ranges_cac8.rs"]
mod tool_table_ranges_cac8;
