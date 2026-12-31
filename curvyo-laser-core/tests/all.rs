//! The integration tests of this crate in one test binary: one link instead of one per file
//! (`docs/guides/build-performance.md`).
//!
//! Each file is a module. `#[path]` keeps a file's own `mod x;` pointing into `tests/`.
//! A helper module (`support`, `cpu_time`) is loaded by each file that uses it.
#![allow(clippy::duplicate_mod)]

#[path = "acceptance_0026_tester.rs"]
mod acceptance_0026_tester;
#[path = "acceptance_0029_tester.rs"]
mod acceptance_0029_tester;
#[path = "acceptance_0029_tester_core.rs"]
mod acceptance_0029_tester_core;
#[path = "acceptance_0101_tester.rs"]
mod acceptance_0101_tester;
#[path = "acceptance_0102_tester.rs"]
mod acceptance_0102_tester;
#[path = "acceptance_0102_tester_rev2.rs"]
mod acceptance_0102_tester_rev2;
#[path = "acceptance_0103_tester.rs"]
mod acceptance_0103_tester;
#[path = "acceptance_0111_tester.rs"]
mod acceptance_0111_tester;
#[path = "acceptance_0112_tester.rs"]
mod acceptance_0112_tester;
#[path = "acceptance_0113_tester.rs"]
mod acceptance_0113_tester;
#[path = "acceptance_0118_2b_tester.rs"]
mod acceptance_0118_2b_tester;
#[path = "acceptance_0118_2c_tester.rs"]
mod acceptance_0118_2c_tester;
#[path = "acceptance_0118_2d_tester.rs"]
mod acceptance_0118_2d_tester;
#[path = "acceptance_0121_tester.rs"]
mod acceptance_0121_tester;
#[path = "acceptance_0123_tester.rs"]
mod acceptance_0123_tester;
#[path = "acceptance_0135_slice2_tester.rs"]
mod acceptance_0135_slice2_tester;
#[path = "acceptance_0135_tester.rs"]
mod acceptance_0135_tester;
#[path = "acceptance_0139_slice2_tester.rs"]
mod acceptance_0139_slice2_tester;
#[path = "acceptance_0139_tester.rs"]
mod acceptance_0139_tester;
#[path = "acceptance_0146_tester.rs"]
mod acceptance_0146_tester;
#[path = "acceptance_0150_tester.rs"]
mod acceptance_0150_tester;
#[path = "acceptance_0154_tester.rs"]
mod acceptance_0154_tester;
#[path = "acceptance_0166_tester.rs"]
mod acceptance_0166_tester;
#[path = "acceptance_0174_c31_tester.rs"]
mod acceptance_0174_c31_tester;
#[path = "acceptance_0174_tester.rs"]
mod acceptance_0174_tester;
#[path = "acceptance_0174_tester_s3.rs"]
mod acceptance_0174_tester_s3;
#[path = "acceptance_0179_lbrn2_tester.rs"]
mod acceptance_0179_lbrn2_tester;
#[path = "acceptance_3q0n_s11_tester.rs"]
mod acceptance_3q0n_s11_tester;
#[path = "acceptance_3q0n_s12_tester.rs"]
mod acceptance_3q0n_s12_tester;
#[path = "acceptance_3q0n_s1b_tester.rs"]
mod acceptance_3q0n_s1b_tester;
#[path = "acceptance_3q0n_s3_tester.rs"]
mod acceptance_3q0n_s3_tester;
#[path = "acceptance_bkdk_s2_tester.rs"]
mod acceptance_bkdk_s2_tester;
#[path = "acceptance_bkdk_s4_tester.rs"]
mod acceptance_bkdk_s4_tester;
#[path = "acceptance_cac8_tester.rs"]
mod acceptance_cac8_tester;
#[path = "acceptance_cb8k_tester.rs"]
mod acceptance_cb8k_tester;
#[path = "acceptance_qg91_tester.rs"]
mod acceptance_qg91_tester;
#[path = "acceptance_x0k2_slice7_tester.rs"]
mod acceptance_x0k2_slice7_tester;
#[path = "adjust_ai_job.rs"]
mod adjust_ai_job;
#[path = "adjust_job.rs"]
mod adjust_job;
#[path = "air_output_bkdk.rs"]
mod air_output_bkdk;
#[path = "burn_document_goldens.rs"]
mod burn_document_goldens;
#[path = "burn_goldens.rs"]
mod burn_goldens;
#[path = "canonical_budget.rs"]
mod canonical_budget;
#[path = "crop_limits_agree.rs"]
mod crop_limits_agree;
#[path = "fixture_jobs_limits_0103.rs"]
mod fixture_jobs_limits_0103;
#[path = "fixture_sets_align.rs"]
mod fixture_sets_align;
#[path = "fixtures_stored.rs"]
mod fixtures_stored;
#[path = "focus_pulse_0118.rs"]
mod focus_pulse_0118;
#[path = "formats_edge_bkdk.rs"]
mod formats_edge_bkdk;
#[path = "frame_goldens_0118.rs"]
mod frame_goldens_0118;
#[path = "frame_power_0140.rs"]
mod frame_power_0140;
#[path = "gcode_dialects_bkdk_s4.rs"]
mod gcode_dialects_bkdk_s4;
#[path = "image_adjust_goldens.rs"]
mod image_adjust_goldens;
#[path = "job_builder.rs"]
mod job_builder;
#[path = "job_effects.rs"]
mod job_effects;
#[path = "job_output_goldens.rs"]
mod job_output_goldens;
#[path = "laser_optimise_0174.rs"]
mod laser_optimise_0174;
#[path = "laser_output_goldens.rs"]
mod laser_output_goldens;
#[path = "lbrn2_read.rs"]
mod lbrn2_read;
#[path = "machine_addons_qg91.rs"]
mod machine_addons_qg91;
#[path = "machine_config_bkdk.rs"]
mod machine_config_bkdk;
#[path = "machine_db_cac8.rs"]
mod machine_db_cac8;
#[path = "machine_differences_cac8.rs"]
mod machine_differences_cac8;
#[path = "machine_heads_qg91.rs"]
mod machine_heads_qg91;
#[path = "machine_heads_watts_qg91.rs"]
mod machine_heads_watts_qg91;
#[path = "machine_profile_records.rs"]
mod machine_profile_records;
#[path = "material_pick_0146.rs"]
mod material_pick_0146;
#[path = "material_records_v2.rs"]
mod material_records_v2;
#[path = "material_records_v3.rs"]
mod material_records_v3;
#[path = "material_records_v4.rs"]
mod material_records_v4;
#[path = "material_records_v5.rs"]
mod material_records_v5;
#[path = "operation_defaults_0150.rs"]
mod operation_defaults_0150;
#[path = "operation_tools_goldens.rs"]
mod operation_tools_goldens;
#[path = "operations.rs"]
mod operations;
#[path = "path_options_document_goldens.rs"]
mod path_options_document_goldens;
#[path = "path_options_goldens.rs"]
mod path_options_goldens;
#[path = "photo_preview.rs"]
mod photo_preview;
#[path = "picture_dither_job.rs"]
mod picture_dither_job;
#[path = "power_test_record_3q0n_s12.rs"]
mod power_test_record_3q0n_s12;
#[path = "preset_quality.rs"]
mod preset_quality;
#[path = "profile_point_0140.rs"]
mod profile_point_0140;
#[path = "program_lines_3q0n.rs"]
mod program_lines_3q0n;
#[path = "raster_engraving_goldens.rs"]
mod raster_engraving_goldens;
#[path = "raster_goldens.rs"]
mod raster_goldens;
#[path = "raster_job.rs"]
mod raster_job;
#[path = "reference_marks_x0k2.rs"]
mod reference_marks_x0k2;
#[path = "settings_goldens.rs"]
mod settings_goldens;
#[path = "stored_point_0140.rs"]
mod stored_point_0140;
#[path = "tabs_document_goldens.rs"]
mod tabs_document_goldens;
#[path = "tabs_goldens.rs"]
mod tabs_goldens;
#[path = "test_grid_goldens.rs"]
mod test_grid_goldens;
#[path = "tester_mh26.rs"]
mod tester_mh26;
#[path = "user_origin_0118.rs"]
mod user_origin_0118;

#[path = "acceptance_bkdk_s1_step12_tester.rs"]
mod acceptance_bkdk_s1_step12_tester;

#[path = "acceptance_bkdk_s1_step3_tester.rs"]
mod acceptance_bkdk_s1_step3_tester;

#[path = "acceptance_bkdk_s1b_1_tester.rs"]
mod acceptance_bkdk_s1b_1_tester;
#[path = "acceptance_cac8_slice3_tester.rs"]
mod acceptance_cac8_slice3_tester;
#[path = "canonical_marks_r4q1.rs"]
mod canonical_marks_r4q1;
#[path = "job_write_outputs.rs"]
mod job_write_outputs;
#[path = "machine_id_0177.rs"]
mod machine_id_0177;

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

#[path = "acceptance_0140_tester.rs"]
mod acceptance_0140_tester;
