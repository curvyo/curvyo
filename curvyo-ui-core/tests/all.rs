//! The integration tests of this crate in one test binary: one link instead of one per file
//! (`docs/guides/build-performance.md`).
//!
//! Each file is a module. `#[path]` keeps a file's own `mod x;` pointing into `tests/`.
//! A helper module (`support`, `cpu_time`) is loaded by each file that uses it.
#![allow(clippy::duplicate_mod)]

#[path = "acceptance_0002.rs"]
mod acceptance_0002;
#[path = "acceptance_0003.rs"]
mod acceptance_0003;
#[path = "acceptance_0004.rs"]
mod acceptance_0004;
#[path = "acceptance_0005.rs"]
mod acceptance_0005;
#[path = "acceptance_0007_pr3_tester.rs"]
mod acceptance_0007_pr3_tester;
#[path = "acceptance_0015_pr1_tester.rs"]
mod acceptance_0015_pr1_tester;
#[path = "acceptance_0015_pr2_ruler_tester.rs"]
mod acceptance_0015_pr2_ruler_tester;
#[path = "acceptance_0015_pr3_tester.rs"]
mod acceptance_0015_pr3_tester;
#[path = "acceptance_0016_pr2_tester.rs"]
mod acceptance_0016_pr2_tester;
#[path = "acceptance_0017_block1_tester.rs"]
mod acceptance_0017_block1_tester;
#[path = "acceptance_0018_tester.rs"]
mod acceptance_0018_tester;
#[path = "acceptance_0019_properties_tester.rs"]
mod acceptance_0019_properties_tester;
#[path = "acceptance_0019_tester.rs"]
mod acceptance_0019_tester;
#[path = "acceptance_0020_tester.rs"]
mod acceptance_0020_tester;
#[path = "acceptance_0021_tester.rs"]
mod acceptance_0021_tester;
#[path = "acceptance_0024_export_tester.rs"]
mod acceptance_0024_export_tester;
#[path = "acceptance_0024_slice2_tester.rs"]
mod acceptance_0024_slice2_tester;
#[path = "acceptance_0024_slice3_tester.rs"]
mod acceptance_0024_slice3_tester;
#[path = "acceptance_0030_tester.rs"]
mod acceptance_0030_tester;
#[path = "acceptance_0043_tester.rs"]
mod acceptance_0043_tester;
#[path = "acceptance_0047_reference_tester.rs"]
mod acceptance_0047_reference_tester;
#[path = "acceptance_0050_tester.rs"]
mod acceptance_0050_tester;
#[path = "acceptance_0051_tester.rs"]
mod acceptance_0051_tester;
#[path = "acceptance_0053_tester.rs"]
mod acceptance_0053_tester;
#[path = "acceptance_0055_tester.rs"]
mod acceptance_0055_tester;
#[path = "acceptance_0057_tester.rs"]
mod acceptance_0057_tester;
#[path = "acceptance_0058_tester.rs"]
mod acceptance_0058_tester;
#[path = "acceptance_0060.rs"]
mod acceptance_0060;
#[path = "acceptance_0061_tester.rs"]
mod acceptance_0061_tester;
#[path = "acceptance_0066_rev2.rs"]
mod acceptance_0066_rev2;
#[path = "acceptance_0066_rev5.rs"]
mod acceptance_0066_rev5;
#[path = "acceptance_0067_tester.rs"]
mod acceptance_0067_tester;
#[path = "acceptance_0069_tester.rs"]
mod acceptance_0069_tester;
#[path = "acceptance_0075_tester.rs"]
mod acceptance_0075_tester;
#[path = "acceptance_0076_tester.rs"]
mod acceptance_0076_tester;
#[path = "acceptance_0077_tester.rs"]
mod acceptance_0077_tester;
#[path = "acceptance_0078_tester.rs"]
mod acceptance_0078_tester;
#[path = "acceptance_0079_slice2_tester.rs"]
mod acceptance_0079_slice2_tester;
#[path = "acceptance_0079_slice3_tester.rs"]
mod acceptance_0079_slice3_tester;
#[path = "acceptance_0079_tester.rs"]
mod acceptance_0079_tester;
#[path = "acceptance_0080_slice2_tester.rs"]
mod acceptance_0080_slice2_tester;
#[path = "acceptance_0080_tester.rs"]
mod acceptance_0080_tester;
#[path = "acceptance_0082.rs"]
mod acceptance_0082;
#[path = "acceptance_0088_c16_join_tester.rs"]
mod acceptance_0088_c16_join_tester;
#[path = "acceptance_0088_c16_tester.rs"]
mod acceptance_0088_c16_tester;
#[path = "acceptance_0090_tester.rs"]
mod acceptance_0090_tester;
#[path = "acceptance_0091_tester.rs"]
mod acceptance_0091_tester;
#[path = "acceptance_0093_tester.rs"]
mod acceptance_0093_tester;
#[path = "acceptance_0094_mask.rs"]
mod acceptance_0094_mask;
#[path = "acceptance_0094_parts.rs"]
mod acceptance_0094_parts;
#[path = "acceptance_0094_parts_tester.rs"]
mod acceptance_0094_parts_tester;
#[path = "acceptance_0094_tester.rs"]
mod acceptance_0094_tester;
#[path = "acceptance_0097_tester.rs"]
mod acceptance_0097_tester;
#[path = "acceptance_0099_tester.rs"]
mod acceptance_0099_tester;
#[path = "acceptance_0105_tester.rs"]
mod acceptance_0105_tester;
#[path = "acceptance_0106_tester.rs"]
mod acceptance_0106_tester;
#[path = "acceptance_0109.rs"]
mod acceptance_0109;
#[path = "acceptance_0114_lasso.rs"]
mod acceptance_0114_lasso;
#[path = "acceptance_0124_tester.rs"]
mod acceptance_0124_tester;
#[path = "acceptance_0136_tester.rs"]
mod acceptance_0136_tester;
#[path = "acceptance_0137_r2.rs"]
mod acceptance_0137_r2;
#[path = "acceptance_0137_tester.rs"]
mod acceptance_0137_tester;
#[path = "acceptance_0147_slice2_tester.rs"]
mod acceptance_0147_slice2_tester;
#[path = "acceptance_0149.rs"]
mod acceptance_0149;
#[path = "acceptance_0152_rework_tester.rs"]
mod acceptance_0152_rework_tester;
#[path = "acceptance_0152_tester.rs"]
mod acceptance_0152_tester;
#[path = "acceptance_0180_export_tester.rs"]
mod acceptance_0180_export_tester;
#[path = "acceptance_advanced_selection_tester.rs"]
mod acceptance_advanced_selection_tester;
#[path = "acceptance_corner_radii_part2_tester.rs"]
mod acceptance_corner_radii_part2_tester;
#[path = "acceptance_corner_radii_tester.rs"]
mod acceptance_corner_radii_tester;
#[path = "acceptance_object_transform_refinements.rs"]
mod acceptance_object_transform_refinements;
#[path = "acceptance_otr_tester.rs"]
mod acceptance_otr_tester;
#[path = "acceptance_shape_center_tester.rs"]
mod acceptance_shape_center_tester;
#[path = "acceptance_yccg_a3_tester.rs"]
mod acceptance_yccg_a3_tester;
#[path = "acceptance_yccg_c1_tester.rs"]
mod acceptance_yccg_c1_tester;
#[path = "advanced_selection_gestures.rs"]
mod advanced_selection_gestures;
#[path = "advanced_selection_hit_test.rs"]
mod advanced_selection_hit_test;
#[path = "align.rs"]
mod align;
#[path = "align_commit.rs"]
mod align_commit;
#[path = "boolean_open_0054.rs"]
mod boolean_open_0054;
#[path = "clip_export.rs"]
mod clip_export;
#[path = "code_paint.rs"]
mod code_paint;
#[path = "codes_barcodes.rs"]
mod codes_barcodes;
#[path = "codes_checks_0170.rs"]
mod codes_checks_0170;
#[path = "codes_content_0170.rs"]
mod codes_content_0170;
#[path = "codes_content_0170_slice2.rs"]
mod codes_content_0170_slice2;
#[path = "codes_content_0170_slice3.rs"]
mod codes_content_0170_slice3;
#[path = "codes_instance.rs"]
mod codes_instance;
#[path = "colour_cmyk_0022.rs"]
mod colour_cmyk_0022;
#[path = "combine_open_0054.rs"]
mod combine_open_0054;
#[path = "compound_node_tool.rs"]
mod compound_node_tool;
#[path = "compound_path_select.rs"]
mod compound_path_select;
#[path = "cut_plan.rs"]
mod cut_plan;
#[path = "cuttable_check.rs"]
mod cuttable_check;
#[path = "edit_polish_move_copy_lock.rs"]
mod edit_polish_move_copy_lock;
#[path = "edit_polish_typed_skew_move.rs"]
mod edit_polish_typed_skew_move;
#[path = "evaluate_path_0110.rs"]
mod evaluate_path_0110;
#[path = "flip.rs"]
mod flip;
#[path = "font_library_file.rs"]
mod font_library_file;
#[path = "generated_instance.rs"]
mod generated_instance;
#[path = "generator_presets_0151.rs"]
mod generator_presets_0151;
#[path = "groups_select.rs"]
mod groups_select;
#[path = "hinge_box_view.rs"]
mod hinge_box_view;
#[path = "history_names_guard.rs"]
mod history_names_guard;
#[path = "image_import_texts.rs"]
mod image_import_texts;
#[path = "lbrn2_import.rs"]
mod lbrn2_import;
#[path = "library_came_from_svg.rs"]
mod library_came_from_svg;
#[path = "library_keywords_0153.rs"]
mod library_keywords_0153;
#[path = "marker_panel.rs"]
mod marker_panel;
#[path = "multi_object_transform.rs"]
mod multi_object_transform;
#[path = "negative_scale.rs"]
mod negative_scale;
#[path = "negative_scale_entry.rs"]
mod negative_scale_entry;
#[path = "palette_gpl_0022.rs"]
mod palette_gpl_0022;
#[path = "palette_store_0022.rs"]
mod palette_store_0022;
#[path = "palette_sync_0022.rs"]
mod palette_sync_0022;
#[path = "palettes_0022.rs"]
mod palettes_0022;
#[path = "parameter_handle_clone.rs"]
mod parameter_handle_clone;
#[path = "path_box_source.rs"]
mod path_box_source;
#[path = "path_commands.rs"]
mod path_commands;
#[path = "pattern_output.rs"]
mod pattern_output;
#[path = "pen_line_mode_0110.rs"]
mod pen_line_mode_0110;
#[path = "pen_window_place_golden.rs"]
mod pen_window_place_golden;
#[path = "picture_width_0110.rs"]
mod picture_width_0110;
#[path = "polygon_star_box_refit.rs"]
mod polygon_star_box_refit;
#[path = "randomized_0145.rs"]
mod randomized_0145;
#[path = "recognise_job.rs"]
mod recognise_job;
#[path = "recognise_reference.rs"]
mod recognise_reference;
#[path = "rectangle_corner_radii.rs"]
mod rectangle_corner_radii;
#[path = "rounded_0145.rs"]
mod rounded_0145;
#[path = "rounded_box_curved_top.rs"]
mod rounded_box_curved_top;
#[path = "select_lasso_area.rs"]
mod select_lasso_area;
#[path = "series_layout_0170.rs"]
mod series_layout_0170;
#[path = "series_output_0170.rs"]
mod series_output_0170;
#[path = "shape_creation_from_center.rs"]
mod shape_creation_from_center;
#[path = "sharing_concept_0105.rs"]
mod sharing_concept_0105;
#[path = "sketch_instance_handles.rs"]
mod sketch_instance_handles;
#[path = "sketch_instances_export.rs"]
mod sketch_instances_export;
#[path = "sketch_instances_rows.rs"]
mod sketch_instances_rows;
#[path = "sketch_revision.rs"]
mod sketch_revision;
#[path = "split_and_break_apart.rs"]
mod split_and_break_apart;
#[path = "split_open_0054.rs"]
mod split_open_0054;
#[path = "stretch_conversion.rs"]
mod stretch_conversion;
#[path = "stroke_fill_hit_order.rs"]
mod stroke_fill_hit_order;
#[path = "style_panel.rs"]
mod style_panel;
#[path = "svg_clip_import.rs"]
mod svg_clip_import;
#[path = "svg_export_options.rs"]
mod svg_export_options;
#[path = "svg_gradient.rs"]
mod svg_gradient;
#[path = "svg_import_fixtures.rs"]
mod svg_import_fixtures;
#[path = "svg_import_golden.rs"]
mod svg_import_golden;
#[path = "svg_import_inkscape_shapes.rs"]
mod svg_import_inkscape_shapes;
#[path = "svg_import_slice2_fixtures.rs"]
mod svg_import_slice2_fixtures;
#[path = "svg_round_trip.rs"]
mod svg_round_trip;
#[path = "svg_text_import.rs"]
mod svg_text_import;
#[path = "text_clones.rs"]
mod text_clones;
#[path = "text_kerned_letters.rs"]
mod text_kerned_letters;
#[path = "text_on_path.rs"]
mod text_on_path;
#[path = "text_taper.rs"]
mod text_taper;
#[path = "tiling_export.rs"]
mod tiling_export;
#[path = "trace_shape_sweep.rs"]
mod trace_shape_sweep;
#[path = "trace_shapes.rs"]
mod trace_shapes;
#[path = "transform_polish.rs"]
mod transform_polish;
#[path = "undo_memory.rs"]
mod undo_memory;
#[path = "unified_object_editing.rs"]
mod unified_object_editing;
#[path = "width_edit_geometry_0110.rs"]
mod width_edit_geometry_0110;
#[path = "width_gesture_0110.rs"]
mod width_gesture_0110;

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

#[path = "acceptance_0022_r10_tester.rs"]
mod acceptance_0022_r10_tester;
#[path = "acceptance_0022_r_tester.rs"]
mod acceptance_0022_r_tester;
#[path = "acceptance_yccg_a4_tester.rs"]
mod acceptance_yccg_a4_tester;
#[path = "acceptance_yccg_b4_tester.rs"]
mod acceptance_yccg_b4_tester;
#[path = "acceptance_yccg_b4b_tester.rs"]
mod acceptance_yccg_b4b_tester;
#[path = "acceptance_yccg_c1b_tester.rs"]
mod acceptance_yccg_c1b_tester;
#[path = "acceptance_yccg_c2c3_tester.rs"]
mod acceptance_yccg_c2c3_tester;
