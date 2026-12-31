//! The integration tests of this crate in one test binary: one link instead of one per file
//! (`docs/guides/build-performance.md`).
//!
//! Each file is a module. `#[path]` keeps a file's own `mod x;` pointing into `tests/`.
//! A helper module (`support`, `cpu_time`) is loaded by each file that uses it.
#![allow(clippy::duplicate_mod)]

#[path = "acceptance_0001.rs"]
mod acceptance_0001;
#[path = "acceptance_0003.rs"]
mod acceptance_0003;
#[path = "acceptance_0004.rs"]
mod acceptance_0004;
#[path = "acceptance_0005.rs"]
mod acceptance_0005;
#[path = "acceptance_0005_peers.rs"]
mod acceptance_0005_peers;
#[path = "acceptance_0005_tester.rs"]
mod acceptance_0005_tester;
#[path = "acceptance_0006.rs"]
mod acceptance_0006;
#[path = "acceptance_0007_pr1_tester.rs"]
mod acceptance_0007_pr1_tester;
#[path = "acceptance_0015_pr1_tester.rs"]
mod acceptance_0015_pr1_tester;
#[path = "acceptance_0015_pr1_whitebox_tester.rs"]
mod acceptance_0015_pr1_whitebox_tester;
#[path = "acceptance_0016_pr2_tester.rs"]
mod acceptance_0016_pr2_tester;
#[path = "acceptance_0017_block1_tester.rs"]
mod acceptance_0017_block1_tester;
#[path = "acceptance_0018_tester.rs"]
mod acceptance_0018_tester;
#[path = "acceptance_0019_stretch_tester.rs"]
mod acceptance_0019_stretch_tester;
#[path = "acceptance_0019_tester.rs"]
mod acceptance_0019_tester;
#[path = "acceptance_0020_tester.rs"]
mod acceptance_0020_tester;
#[path = "acceptance_0021_tester.rs"]
mod acceptance_0021_tester;
#[path = "acceptance_0023_tester.rs"]
mod acceptance_0023_tester;
#[path = "acceptance_0026_tester.rs"]
mod acceptance_0026_tester;
#[path = "acceptance_0028_tester.rs"]
mod acceptance_0028_tester;
#[path = "acceptance_0030_tester.rs"]
mod acceptance_0030_tester;
#[path = "acceptance_0040_tester.rs"]
mod acceptance_0040_tester;
#[path = "acceptance_0041_tester.rs"]
mod acceptance_0041_tester;
#[path = "acceptance_0042_feedback_tester.rs"]
mod acceptance_0042_feedback_tester;
#[path = "acceptance_0042_tester.rs"]
mod acceptance_0042_tester;
#[path = "acceptance_0045_restyle_tester.rs"]
mod acceptance_0045_restyle_tester;
#[path = "acceptance_0045_tester.rs"]
mod acceptance_0045_tester;
#[path = "acceptance_0046_tester.rs"]
mod acceptance_0046_tester;
#[path = "acceptance_0049_recheck_tester.rs"]
mod acceptance_0049_recheck_tester;
#[path = "acceptance_0049_tester.rs"]
mod acceptance_0049_tester;
#[path = "acceptance_0050_tester.rs"]
mod acceptance_0050_tester;
#[path = "acceptance_0053_tester.rs"]
mod acceptance_0053_tester;
#[path = "acceptance_0054_tester.rs"]
mod acceptance_0054_tester;
#[path = "acceptance_0055_v2_tester.rs"]
mod acceptance_0055_v2_tester;
#[path = "acceptance_0057_tester.rs"]
mod acceptance_0057_tester;
#[path = "acceptance_0058_tester.rs"]
mod acceptance_0058_tester;
#[path = "acceptance_0059.rs"]
mod acceptance_0059;
#[path = "acceptance_0060.rs"]
mod acceptance_0060;
#[path = "acceptance_0066_document.rs"]
mod acceptance_0066_document;
#[path = "acceptance_0066_format29.rs"]
mod acceptance_0066_format29;
#[path = "acceptance_0066_revision_document.rs"]
mod acceptance_0066_revision_document;
#[path = "acceptance_0067_tester.rs"]
mod acceptance_0067_tester;
#[path = "acceptance_0067_tester_leftovers.rs"]
mod acceptance_0067_tester_leftovers;
#[path = "acceptance_0069_tester.rs"]
mod acceptance_0069_tester;
#[path = "acceptance_0070_tester.rs"]
mod acceptance_0070_tester;
#[path = "acceptance_0071_tester.rs"]
mod acceptance_0071_tester;
#[path = "acceptance_0079_slice2_tester.rs"]
mod acceptance_0079_slice2_tester;
#[path = "acceptance_0079_slice3_tester.rs"]
mod acceptance_0079_slice3_tester;
#[path = "acceptance_0079_slice4_tester.rs"]
mod acceptance_0079_slice4_tester;
#[path = "acceptance_0079_tester.rs"]
mod acceptance_0079_tester;
#[path = "acceptance_0080_slice2_tester.rs"]
mod acceptance_0080_slice2_tester;
#[path = "acceptance_0080_tester.rs"]
mod acceptance_0080_tester;
#[path = "acceptance_0090_tester.rs"]
mod acceptance_0090_tester;
#[path = "acceptance_0092_tester.rs"]
mod acceptance_0092_tester;
#[path = "acceptance_0093_tester.rs"]
mod acceptance_0093_tester;
#[path = "acceptance_0095_tester.rs"]
mod acceptance_0095_tester;
#[path = "acceptance_0096_tester.rs"]
mod acceptance_0096_tester;
#[path = "acceptance_0097_tester.rs"]
mod acceptance_0097_tester;
#[path = "acceptance_0098_tester.rs"]
mod acceptance_0098_tester;
#[path = "acceptance_0099_tester.rs"]
mod acceptance_0099_tester;
#[path = "acceptance_0100_tester.rs"]
mod acceptance_0100_tester;
#[path = "acceptance_0101_tester.rs"]
mod acceptance_0101_tester;
#[path = "acceptance_0101_v2_tester.rs"]
mod acceptance_0101_v2_tester;
#[path = "acceptance_0102_tester.rs"]
mod acceptance_0102_tester;
#[path = "acceptance_0102_tester_rev2.rs"]
mod acceptance_0102_tester_rev2;
#[path = "acceptance_0103_tester.rs"]
mod acceptance_0103_tester;
#[path = "acceptance_0105_tester.rs"]
mod acceptance_0105_tester;
#[path = "acceptance_0109.rs"]
mod acceptance_0109;
#[path = "acceptance_0110_tester.rs"]
mod acceptance_0110_tester;
#[path = "acceptance_0111_tester.rs"]
mod acceptance_0111_tester;
#[path = "acceptance_0113_tester.rs"]
mod acceptance_0113_tester;
#[path = "acceptance_0114.rs"]
mod acceptance_0114;
#[path = "acceptance_0118_2c_tester.rs"]
mod acceptance_0118_2c_tester;
#[path = "acceptance_0121_tester.rs"]
mod acceptance_0121_tester;
#[path = "acceptance_0124_tester.rs"]
mod acceptance_0124_tester;
#[path = "acceptance_0135_slice2_tester.rs"]
mod acceptance_0135_slice2_tester;
#[path = "acceptance_0135_slice3_tester.rs"]
mod acceptance_0135_slice3_tester;
#[path = "acceptance_0135_tester.rs"]
mod acceptance_0135_tester;
#[path = "acceptance_0137_r2.rs"]
mod acceptance_0137_r2;
#[path = "acceptance_0137_tester.rs"]
mod acceptance_0137_tester;
#[path = "acceptance_0138_tester.rs"]
mod acceptance_0138_tester;
#[path = "acceptance_0139_tester.rs"]
mod acceptance_0139_tester;
#[path = "acceptance_0140_tester.rs"]
mod acceptance_0140_tester;
#[path = "acceptance_0146_tester.rs"]
mod acceptance_0146_tester;
#[path = "acceptance_0150_tester.rs"]
mod acceptance_0150_tester;
#[path = "acceptance_0172_tester.rs"]
mod acceptance_0172_tester;
#[path = "acceptance_3q0n_s3_tester.rs"]
mod acceptance_3q0n_s3_tester;
#[path = "acceptance_bkdk_s4_tester.rs"]
mod acceptance_bkdk_s4_tester;
#[path = "acceptance_cb8k_tester.rs"]
mod acceptance_cb8k_tester;
#[path = "acceptance_corner_radii_tester.rs"]
mod acceptance_corner_radii_tester;
#[path = "acceptance_edit_polish_pr4_tester.rs"]
mod acceptance_edit_polish_pr4_tester;
#[path = "acceptance_otr_tester.rs"]
mod acceptance_otr_tester;
#[path = "acceptance_tqjr_tester.rs"]
mod acceptance_tqjr_tester;
#[path = "acceptance_x0k2_slice8_tester.rs"]
mod acceptance_x0k2_slice8_tester;
#[path = "acceptance_yccg_c1_tester.rs"]
mod acceptance_yccg_c1_tester;
#[path = "acceptance_yccg_c3_tester.rs"]
mod acceptance_yccg_c3_tester;
#[path = "arc_curve_format.rs"]
mod arc_curve_format;
#[path = "bring_content_in.rs"]
mod bring_content_in;
#[path = "bring_content_in_format.rs"]
mod bring_content_in_format;
#[path = "came_from_format.rs"]
mod came_from_format;
#[path = "clean_up_paths_0172.rs"]
mod clean_up_paths_0172;
#[path = "clipboard_0175.rs"]
mod clipboard_0175;
#[path = "clone_commands.rs"]
mod clone_commands;
#[path = "clone_format.rs"]
mod clone_format;
#[path = "clone_held_back.rs"]
mod clone_held_back;
#[path = "clone_history.rs"]
mod clone_history;
#[path = "clone_hostile_sizes.rs"]
mod clone_hostile_sizes;
#[path = "clone_overrides.rs"]
mod clone_overrides;
#[path = "clone_overrides_format.rs"]
mod clone_overrides_format;
#[path = "clone_repair_guard.rs"]
mod clone_repair_guard;
#[path = "cloud_recent_c3.rs"]
mod cloud_recent_c3;
#[path = "cloud_summaries_c1.rs"]
mod cloud_summaries_c1;
#[path = "cloud_thumb_c2.rs"]
mod cloud_thumb_c2;
#[path = "cnc_reference_marks_format.rs"]
mod cnc_reference_marks_format;
#[path = "colour_goldens_0022.rs"]
mod colour_goldens_0022;
#[path = "compound_node_editing.rs"]
mod compound_node_editing;
#[path = "compound_open_0054.rs"]
mod compound_open_0054;
#[path = "compound_path.rs"]
mod compound_path;
#[path = "container_edge_cases.rs"]
mod container_edge_cases;
#[path = "container_fixtures.rs"]
mod container_fixtures;
#[path = "cooperative_0092.rs"]
mod cooperative_0092;
#[path = "corner_radii_fixtures.rs"]
mod corner_radii_fixtures;
#[path = "credits_derived.rs"]
mod credits_derived;
#[path = "dash_format.rs"]
mod dash_format;
#[path = "devices_list_0096.rs"]
mod devices_list_0096;
#[path = "devices_list_machine_heads_golden.rs"]
mod devices_list_machine_heads_golden;
#[path = "devices_list_machines_golden.rs"]
mod devices_list_machines_golden;
#[path = "devices_list_recovery_code.rs"]
mod devices_list_recovery_code;
#[path = "dimension_format.rs"]
mod dimension_format;
#[path = "document_background.rs"]
mod document_background;
#[path = "document_presets.rs"]
mod document_presets;
#[path = "document_size.rs"]
mod document_size;
#[path = "drawing_insert.rs"]
mod drawing_insert;
#[path = "edit_polish_duplicate.rs"]
mod edit_polish_duplicate;
#[path = "editable_curve_0110.rs"]
mod editable_curve_0110;
#[path = "fixture_height_format.rs"]
mod fixture_height_format;
#[path = "fixture_jobs_commands.rs"]
mod fixture_jobs_commands;
#[path = "fixture_jobs_format.rs"]
mod fixture_jobs_format;
#[path = "fixture_sets_commands.rs"]
mod fixture_sets_commands;
#[path = "fixture_sets_format.rs"]
mod fixture_sets_format;
#[path = "fixtures_commands.rs"]
mod fixtures_commands;
#[path = "fixtures_format.rs"]
mod fixtures_format;
#[path = "focus_pulse_format.rs"]
mod focus_pulse_format;
#[path = "font_assets.rs"]
mod font_assets;
#[path = "format_features_dqvc.rs"]
mod format_features_dqvc;
#[path = "format_library.rs"]
mod format_library;
#[path = "fragment_group.rs"]
mod fragment_group;
#[path = "fragment_import.rs"]
mod fragment_import;
#[path = "fragment_import_more.rs"]
mod fragment_import_more;
#[path = "fresh_save_stable.rs"]
mod fresh_save_stable;
#[path = "generated_convert_reopen.rs"]
mod generated_convert_reopen;
#[path = "generated_format.rs"]
mod generated_format;
#[path = "generated_part_paint_format.rs"]
mod generated_part_paint_format;
#[path = "generated_parts.rs"]
mod generated_parts;
#[path = "generated_parts_format.rs"]
mod generated_parts_format;
#[path = "gradient_follow.rs"]
mod gradient_follow;
#[path = "gradient_format.rs"]
mod gradient_format;
#[path = "grid_format.rs"]
mod grid_format;
#[path = "groups_commands.rs"]
mod groups_commands;
#[path = "groups_format.rs"]
mod groups_format;
#[path = "groups_object_history.rs"]
mod groups_object_history;
#[path = "guides_format.rs"]
mod guides_format;
#[path = "guides_model.rs"]
mod guides_model;
#[path = "history_branches.rs"]
mod history_branches;
#[path = "history_preview.rs"]
mod history_preview;
#[path = "history_rows.rs"]
mod history_rows;
#[path = "history_versions.rs"]
mod history_versions;
#[path = "image_adjust_ai_format.rs"]
mod image_adjust_ai_format;
#[path = "image_adjust_crop_format.rs"]
mod image_adjust_crop_format;
#[path = "image_adjust_format.rs"]
mod image_adjust_format;
#[path = "image_format.rs"]
mod image_format;
#[path = "image_laser_grey_format.rs"]
mod image_laser_grey_format;
#[path = "image_preset_laser_auto_format.rs"]
mod image_preset_laser_auto_format;
#[path = "images.rs"]
mod images;
#[path = "join_split_outline_records.rs"]
mod join_split_outline_records;
#[path = "laser_air_pump_format.rs"]
mod laser_air_pump_format;
#[path = "laser_burn_format.rs"]
mod laser_burn_format;
#[path = "laser_gcode_dialects_format.rs"]
mod laser_gcode_dialects_format;
#[path = "laser_heads_format.rs"]
mod laser_heads_format;
#[path = "laser_output_format.rs"]
mod laser_output_format;
#[path = "laser_path_options_format.rs"]
mod laser_path_options_format;
#[path = "laser_reference_marks_format.rs"]
mod laser_reference_marks_format;
#[path = "laser_settings_format.rs"]
mod laser_settings_format;
#[path = "laser_stored_points_format.rs"]
mod laser_stored_points_format;
#[path = "laser_watts_format.rs"]
mod laser_watts_format;
#[path = "layers_format.rs"]
mod layers_format;
#[path = "layers_model.rs"]
mod layers_model;
#[path = "library_fonts_0116.rs"]
mod library_fonts_0116;
#[path = "library_list_0116.rs"]
mod library_list_0116;
#[path = "library_list_presets_0151.rs"]
mod library_list_presets_0151;
#[path = "linked_clone.rs"]
mod linked_clone;
#[path = "loro_1_20_bytes.rs"]
mod loro_1_20_bytes;
#[path = "loro_revival_canary.rs"]
mod loro_revival_canary;
#[path = "machine_operation_output_format.rs"]
mod machine_operation_output_format;
#[path = "machine_profile.rs"]
mod machine_profile;
#[path = "manufacturing.rs"]
mod manufacturing;
#[path = "marker_format.rs"]
mod marker_format;
#[path = "material_pick_format.rs"]
mod material_pick_format;
#[path = "membership_0097.rs"]
mod membership_0097;
#[path = "object_clone_lineage.rs"]
mod object_clone_lineage;
#[path = "object_index_timeline.rs"]
mod object_index_timeline;
#[path = "object_undo_redo.rs"]
mod object_undo_redo;
#[path = "object_wipe.rs"]
mod object_wipe;
#[path = "offset_write.rs"]
mod offset_write;
#[path = "operation_defaults_format.rs"]
mod operation_defaults_format;
#[path = "operation_tools_format.rs"]
mod operation_tools_format;
#[path = "operations.rs"]
mod operations;
#[path = "operations_format.rs"]
mod operations_format;
#[path = "page_kinds.rs"]
mod page_kinds;
#[path = "pages.rs"]
mod pages;
#[path = "path_extend.rs"]
mod path_extend;
#[path = "pattern_format.rs"]
mod pattern_format;
#[path = "pen_modes_format.rs"]
mod pen_modes_format;
#[path = "placed_pages.rs"]
mod placed_pages;
#[path = "power_ramp_format.rs"]
mod power_ramp_format;
#[path = "program_lines_format.rs"]
mod program_lines_format;
#[path = "project_colours_0022.rs"]
mod project_colours_0022;
#[path = "randomized_0145.rs"]
mod randomized_0145;
#[path = "raster_engraving_format.rs"]
mod raster_engraving_format;
#[path = "remove_small_paths_0172.rs"]
mod remove_small_paths_0172;
#[path = "replace_with_path_at.rs"]
mod replace_with_path_at;
#[path = "replace_with_pieces.rs"]
mod replace_with_pieces;
#[path = "rounded_ellipse.rs"]
mod rounded_ellipse;
#[path = "rounded_format.rs"]
mod rounded_format;
#[path = "segment_bend.rs"]
mod segment_bend;
#[path = "sketch_document.rs"]
mod sketch_document;
#[path = "sketch_instance_links.rs"]
mod sketch_instance_links;
#[path = "sketch_instance_links_format.rs"]
mod sketch_instance_links_format;
#[path = "sketch_instances.rs"]
mod sketch_instances;
#[path = "sketch_instances_format.rs"]
mod sketch_instances_format;
#[path = "sketch_labels.rs"]
mod sketch_labels;
#[path = "sketch_page_commands.rs"]
mod sketch_page_commands;
#[path = "sketch_pages.rs"]
mod sketch_pages;
#[path = "snapping_centres.rs"]
mod snapping_centres;
#[path = "snapping_fixtures.rs"]
mod snapping_fixtures;
#[path = "snapping_format.rs"]
mod snapping_format;
#[path = "snapping_zones.rs"]
mod snapping_zones;
#[path = "spiro_placement_0110.rs"]
mod spiro_placement_0110;
#[path = "stack_machine_log.rs"]
mod stack_machine_log;
#[path = "stroke_fill_styling.rs"]
mod stroke_fill_styling;
#[path = "stroke_to_path_write.rs"]
mod stroke_to_path_write;
#[path = "style_format.rs"]
mod style_format;
#[path = "template_load.rs"]
mod template_load;
#[path = "test_grid_format.rs"]
mod test_grid_format;
#[path = "text_clones.rs"]
mod text_clones;
#[path = "text_format.rs"]
mod text_format;
#[path = "text_kerning_format.rs"]
mod text_kerning_format;
#[path = "text_layout_format.rs"]
mod text_layout_format;
#[path = "text_on_path.rs"]
mod text_on_path;
#[path = "text_single_line_format.rs"]
mod text_single_line_format;
#[path = "text_taper_format.rs"]
mod text_taper_format;
#[path = "text_vertical_format.rs"]
mod text_vertical_format;
#[path = "tiling_commands.rs"]
mod tiling_commands;
#[path = "tiling_format.rs"]
mod tiling_format;
#[path = "tiling_source_scale.rs"]
mod tiling_source_scale;
#[path = "tool_change_format.rs"]
mod tool_change_format;
#[path = "tool_changer_format.rs"]
mod tool_changer_format;
#[path = "trace_mask_format.rs"]
mod trace_mask_format;
#[path = "transform_objects.rs"]
mod transform_objects;
#[path = "undo_created_only.rs"]
mod undo_created_only;
#[path = "undo_groups.rs"]
mod undo_groups;
#[path = "undo_redo_engine.rs"]
mod undo_redo_engine;
#[path = "user_origin_format.rs"]
mod user_origin_format;
#[path = "width_profile_0110.rs"]
mod width_profile_0110;
#[path = "wipe.rs"]
mod wipe;
#[path = "workspace_disk_plan_0095.rs"]
mod workspace_disk_plan_0095;
#[path = "workspace_list_0095.rs"]
mod workspace_list_0095;
#[path = "workspace_share_0095.rs"]
mod workspace_share_0095;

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

#[path = "acceptance_0022_r_tester.rs"]
mod acceptance_0022_r_tester;
#[path = "acceptance_bkdk_s2b_tester.rs"]
mod acceptance_bkdk_s2b_tester;
#[path = "acceptance_x0k2_slice7_tester.rs"]
mod acceptance_x0k2_slice7_tester;
#[path = "old_file_whole.rs"]
mod old_file_whole;
#[path = "zip_container_golden.rs"]
mod zip_container_golden;
#[path = "zip_host_byte.rs"]
mod zip_host_byte;
