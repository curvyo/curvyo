//! The integration tests of this crate in one test binary: one link instead of one per file
//! (`docs/guides/build-performance.md`).
//!
//! Each file is a module. `#[path]` keeps a file's own `mod x;` pointing into `tests/`.
//! A helper module (`support`, `cpu_time`) is loaded by each file that uses it.
#![allow(clippy::duplicate_mod)]

#[path = "acceptance_s3ax_tester.rs"]
mod acceptance_s3ax_tester;

#[path = "acceptance_0171_tester.rs"]
mod acceptance_0171_tester;
#[path = "acceptance_0175_tester.rs"]
mod acceptance_0175_tester;
#[path = "acceptance_0175_tester_nodes.rs"]
mod acceptance_0175_tester_nodes;
#[path = "acceptance_3q0n_s14_tester.rs"]
mod acceptance_3q0n_s14_tester;
#[path = "acceptance_3q0n_s16_tester.rs"]
mod acceptance_3q0n_s16_tester;
#[path = "acceptance_3q0n_s1b_tester.rs"]
mod acceptance_3q0n_s1b_tester;
#[path = "acceptance_3q0n_s3_tester.rs"]
mod acceptance_3q0n_s3_tester;
#[path = "acceptance_3q0n_s4b_tester.rs"]
mod acceptance_3q0n_s4b_tester;
#[path = "acceptance_cac8_tester.rs"]
mod acceptance_cac8_tester;
#[path = "acceptance_s4h2_envelope.rs"]
mod acceptance_s4h2_envelope;
#[path = "acceptance_s4h2_tester.rs"]
mod acceptance_s4h2_tester;
#[path = "colour_model_0022.rs"]
mod colour_model_0022;
#[path = "extension_points_guard.rs"]
mod extension_points_guard;
#[path = "palettes_0022.rs"]
mod palettes_0022;
#[path = "palettes_gpl_0022.rs"]
mod palettes_gpl_0022;
#[path = "palettes_projects_0022.rs"]
mod palettes_projects_0022;
#[path = "palettes_sync_0022.rs"]
mod palettes_sync_0022;
#[path = "project_history_0022.rs"]
mod project_history_0022;
#[path = "thread_link_0022.rs"]
mod thread_link_0022;

#[path = "acceptance_0004.rs"]
mod acceptance_0004;
#[path = "acceptance_0004_edge_pan.rs"]
mod acceptance_0004_edge_pan;
#[path = "acceptance_0005.rs"]
mod acceptance_0005;
#[path = "acceptance_0005_final.rs"]
mod acceptance_0005_final;
#[path = "acceptance_0005_reverify.rs"]
mod acceptance_0005_reverify;
#[path = "acceptance_0005_stroke_switch.rs"]
mod acceptance_0005_stroke_switch;
#[path = "acceptance_0005_switch.rs"]
mod acceptance_0005_switch;
#[path = "acceptance_0006.rs"]
mod acceptance_0006;
#[path = "acceptance_0007_pr2_tester.rs"]
mod acceptance_0007_pr2_tester;
#[path = "acceptance_0007_pr3_tester.rs"]
mod acceptance_0007_pr3_tester;
#[path = "acceptance_0015_pr2_session_tester.rs"]
mod acceptance_0015_pr2_session_tester;
#[path = "acceptance_0015_pr3_session_tester.rs"]
mod acceptance_0015_pr3_session_tester;
#[path = "acceptance_0015_pr3_size_fields_tester.rs"]
mod acceptance_0015_pr3_size_fields_tester;
#[path = "acceptance_0016_pr2_tester.rs"]
mod acceptance_0016_pr2_tester;
#[path = "acceptance_0016_pr3_tester.rs"]
mod acceptance_0016_pr3_tester;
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
#[path = "acceptance_0020_tester_more.rs"]
mod acceptance_0020_tester_more;
#[path = "acceptance_0021_tester.rs"]
mod acceptance_0021_tester;
#[path = "acceptance_0023_tester.rs"]
mod acceptance_0023_tester;
#[path = "acceptance_0024_export_tester.rs"]
mod acceptance_0024_export_tester;
#[path = "acceptance_0024_slice2_tester.rs"]
mod acceptance_0024_slice2_tester;
#[path = "acceptance_0024_tester.rs"]
mod acceptance_0024_tester;
#[path = "acceptance_0025_slice2_tester.rs"]
mod acceptance_0025_slice2_tester;
#[path = "acceptance_0025_slice3_photo_timing.rs"]
mod acceptance_0025_slice3_photo_timing;
#[path = "acceptance_0025_slice3_tester.rs"]
mod acceptance_0025_slice3_tester;
#[path = "acceptance_0025_tester.rs"]
mod acceptance_0025_tester;
#[path = "acceptance_0026_tester.rs"]
mod acceptance_0026_tester;
#[path = "acceptance_0029_tester.rs"]
mod acceptance_0029_tester;
#[path = "acceptance_0030_tester.rs"]
mod acceptance_0030_tester;
#[path = "acceptance_0031_tester.rs"]
mod acceptance_0031_tester;
#[path = "acceptance_0034_tester.rs"]
mod acceptance_0034_tester;
#[path = "acceptance_0035_tester.rs"]
mod acceptance_0035_tester;
#[path = "acceptance_0036_tester.rs"]
mod acceptance_0036_tester;
#[path = "acceptance_0037_tester.rs"]
mod acceptance_0037_tester;
#[path = "acceptance_0038_chip_tester.rs"]
mod acceptance_0038_chip_tester;
#[path = "acceptance_0038_rework_tester.rs"]
mod acceptance_0038_rework_tester;
#[path = "acceptance_0038_round3_tester.rs"]
mod acceptance_0038_round3_tester;
#[path = "acceptance_0038_round4_tester.rs"]
mod acceptance_0038_round4_tester;
#[path = "acceptance_0040_tester.rs"]
mod acceptance_0040_tester;
#[path = "acceptance_0041_tester.rs"]
mod acceptance_0041_tester;
#[path = "acceptance_0042_feedback_tester.rs"]
mod acceptance_0042_feedback_tester;
#[path = "acceptance_0042_tester.rs"]
mod acceptance_0042_tester;
#[path = "acceptance_0043_tester.rs"]
mod acceptance_0043_tester;
#[path = "acceptance_0044_tester.rs"]
mod acceptance_0044_tester;
#[path = "acceptance_0045_restyle_tester.rs"]
mod acceptance_0045_restyle_tester;
#[path = "acceptance_0045_tester.rs"]
mod acceptance_0045_tester;
#[path = "acceptance_0046_stage2.rs"]
mod acceptance_0046_stage2;
#[path = "acceptance_0046_tester.rs"]
mod acceptance_0046_tester;
#[path = "acceptance_0047_part_a_tester.rs"]
mod acceptance_0047_part_a_tester;
#[path = "acceptance_0047_part_b_session_tester.rs"]
mod acceptance_0047_part_b_session_tester;
#[path = "acceptance_0047_part_c_tester.rs"]
mod acceptance_0047_part_c_tester;
#[path = "acceptance_0048_tester.rs"]
mod acceptance_0048_tester;
#[path = "acceptance_0049_recheck_tester.rs"]
mod acceptance_0049_recheck_tester;
#[path = "acceptance_0049_tester.rs"]
mod acceptance_0049_tester;
#[path = "acceptance_0050_feedback.rs"]
mod acceptance_0050_feedback;
#[path = "acceptance_0050_tester.rs"]
mod acceptance_0050_tester;
#[path = "acceptance_0051_tester.rs"]
mod acceptance_0051_tester;
#[path = "acceptance_0052_round3.rs"]
mod acceptance_0052_round3;
#[path = "acceptance_0052_tester.rs"]
mod acceptance_0052_tester;
#[path = "acceptance_0052_toggle.rs"]
mod acceptance_0052_toggle;
#[path = "acceptance_0053_tester.rs"]
mod acceptance_0053_tester;
#[path = "acceptance_0054_tester.rs"]
mod acceptance_0054_tester;
#[path = "acceptance_0055_v2_tester.rs"]
mod acceptance_0055_v2_tester;
#[path = "acceptance_0056_tester.rs"]
mod acceptance_0056_tester;
#[path = "acceptance_0057_tester.rs"]
mod acceptance_0057_tester;
#[path = "acceptance_0058_tester.rs"]
mod acceptance_0058_tester;
#[path = "acceptance_0059.rs"]
mod acceptance_0059;
#[path = "acceptance_0060.rs"]
mod acceptance_0060;
#[path = "acceptance_0061_tester.rs"]
mod acceptance_0061_tester;
#[path = "acceptance_0066_chain.rs"]
mod acceptance_0066_chain;
#[path = "acceptance_0066_conics.rs"]
mod acceptance_0066_conics;
#[path = "acceptance_0066_interactions.rs"]
mod acceptance_0066_interactions;
#[path = "acceptance_0066_lifecycle.rs"]
mod acceptance_0066_lifecycle;
#[path = "acceptance_0066_rev2.rs"]
mod acceptance_0066_rev2;
#[path = "acceptance_0066_rev3.rs"]
mod acceptance_0066_rev3;
#[path = "acceptance_0066_rev4.rs"]
mod acceptance_0066_rev4;
#[path = "acceptance_0066_rev5.rs"]
mod acceptance_0066_rev5;
#[path = "acceptance_0066_revision_runtime.rs"]
mod acceptance_0066_revision_runtime;
#[path = "acceptance_0066_revision_session.rs"]
mod acceptance_0066_revision_session;
#[path = "acceptance_0066_session.rs"]
mod acceptance_0066_session;
#[path = "acceptance_0067_tester_svg.rs"]
mod acceptance_0067_tester_svg;
#[path = "acceptance_0068_tester.rs"]
mod acceptance_0068_tester;
#[path = "acceptance_0069_tester.rs"]
mod acceptance_0069_tester;
#[path = "acceptance_0070_tester.rs"]
mod acceptance_0070_tester;
#[path = "acceptance_0071_tester.rs"]
mod acceptance_0071_tester;
#[path = "acceptance_0072_tester.rs"]
mod acceptance_0072_tester;
#[path = "acceptance_0074_tester.rs"]
mod acceptance_0074_tester;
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
#[path = "acceptance_0079_slice4_tester.rs"]
mod acceptance_0079_slice4_tester;
#[path = "acceptance_0079_tester.rs"]
mod acceptance_0079_tester;
#[path = "acceptance_0080_slice2_tester.rs"]
mod acceptance_0080_slice2_tester;
#[path = "acceptance_0080_tester.rs"]
mod acceptance_0080_tester;
#[path = "acceptance_0082_tester.rs"]
mod acceptance_0082_tester;
#[path = "acceptance_0085_tester.rs"]
mod acceptance_0085_tester;
#[path = "acceptance_0087_tester.rs"]
mod acceptance_0087_tester;
#[allow(non_snake_case)]
#[path = "acceptance_0088_partA_tester.rs"]
mod acceptance_0088_partA_tester;
#[path = "acceptance_0088_partb_tester.rs"]
mod acceptance_0088_partb_tester;
#[path = "acceptance_0088_partb_text_tester.rs"]
mod acceptance_0088_partb_text_tester;
#[allow(non_snake_case)]
#[path = "acceptance_0089_sliceM_tester.rs"]
mod acceptance_0089_sliceM_tester;
#[path = "acceptance_0090_tester.rs"]
mod acceptance_0090_tester;
#[path = "acceptance_0091_slice2_off_tester.rs"]
mod acceptance_0091_slice2_off_tester;
#[path = "acceptance_0091_slice2_tester.rs"]
mod acceptance_0091_slice2_tester;
#[path = "acceptance_0091_slice3_tester.rs"]
mod acceptance_0091_slice3_tester;
#[path = "acceptance_0091_tester.rs"]
mod acceptance_0091_tester;
#[path = "acceptance_0093_tester.rs"]
mod acceptance_0093_tester;
#[path = "acceptance_0094_cpu.rs"]
mod acceptance_0094_cpu;
#[path = "acceptance_0094_parts_tester.rs"]
mod acceptance_0094_parts_tester;
#[path = "acceptance_0094_tester.rs"]
mod acceptance_0094_tester;
#[path = "acceptance_0095_tester.rs"]
mod acceptance_0095_tester;
#[path = "acceptance_0096_tester.rs"]
mod acceptance_0096_tester;
#[path = "acceptance_0098_tester.rs"]
mod acceptance_0098_tester;
#[path = "acceptance_0098_view_tester.rs"]
mod acceptance_0098_view_tester;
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
#[path = "acceptance_0106_tester.rs"]
mod acceptance_0106_tester;
#[path = "acceptance_0109.rs"]
mod acceptance_0109;
#[path = "acceptance_0110_stability_tester.rs"]
mod acceptance_0110_stability_tester;
#[path = "acceptance_0110_tester.rs"]
mod acceptance_0110_tester;
#[path = "acceptance_0111_settings_tester.rs"]
mod acceptance_0111_settings_tester;
#[path = "acceptance_0111_tester.rs"]
mod acceptance_0111_tester;
#[path = "acceptance_0112_tester.rs"]
mod acceptance_0112_tester;
#[path = "acceptance_0113_tester.rs"]
mod acceptance_0113_tester;
#[path = "acceptance_0114_lasso.rs"]
mod acceptance_0114_lasso;
#[path = "acceptance_0114_parts.rs"]
mod acceptance_0114_parts;
#[path = "acceptance_0114_rect.rs"]
mod acceptance_0114_rect;
#[path = "acceptance_0115_random_tester.rs"]
mod acceptance_0115_random_tester;
#[path = "acceptance_0115_tester.rs"]
mod acceptance_0115_tester;
#[path = "acceptance_0116_fonts_tester.rs"]
mod acceptance_0116_fonts_tester;
#[path = "acceptance_0116_tester.rs"]
mod acceptance_0116_tester;
#[path = "acceptance_0117_tester.rs"]
mod acceptance_0117_tester;
#[path = "acceptance_0118_2c_tester.rs"]
mod acceptance_0118_2c_tester;
#[path = "acceptance_0121_tester.rs"]
mod acceptance_0121_tester;
#[path = "acceptance_0123_tester.rs"]
mod acceptance_0123_tester;
#[path = "acceptance_0123_tester_image_kind.rs"]
mod acceptance_0123_tester_image_kind;
#[path = "acceptance_0124_tester.rs"]
mod acceptance_0124_tester;
#[path = "acceptance_0125_tester.rs"]
mod acceptance_0125_tester;
#[path = "acceptance_0135_dither_tester.rs"]
mod acceptance_0135_dither_tester;
#[path = "acceptance_0135_slice2_tester.rs"]
mod acceptance_0135_slice2_tester;
#[path = "acceptance_0135_slice3_tester.rs"]
mod acceptance_0135_slice3_tester;
#[path = "acceptance_0135_tester.rs"]
mod acceptance_0135_tester;
#[path = "acceptance_0137_r2.rs"]
mod acceptance_0137_r2;
#[path = "acceptance_0140_tester.rs"]
mod acceptance_0140_tester;
#[path = "acceptance_0141_tester.rs"]
mod acceptance_0141_tester;
#[path = "acceptance_0143_tester.rs"]
mod acceptance_0143_tester;
#[path = "acceptance_0147_slice3_tester.rs"]
mod acceptance_0147_slice3_tester;
#[path = "acceptance_0150_material_all_tester.rs"]
mod acceptance_0150_material_all_tester;
#[path = "acceptance_0150_tester.rs"]
mod acceptance_0150_tester;
#[path = "acceptance_0154_tester.rs"]
mod acceptance_0154_tester;
#[path = "acceptance_0158_slice1_tester.rs"]
mod acceptance_0158_slice1_tester;
#[path = "acceptance_0158_slice2a_tester.rs"]
mod acceptance_0158_slice2a_tester;
#[path = "acceptance_0158_slice2b_tester.rs"]
mod acceptance_0158_slice2b_tester;
#[path = "acceptance_0158_slice3_tester.rs"]
mod acceptance_0158_slice3_tester;
#[path = "acceptance_0158_slice4_tester.rs"]
mod acceptance_0158_slice4_tester;
#[path = "acceptance_0158_slice5_tester.rs"]
mod acceptance_0158_slice5_tester;
#[path = "acceptance_0158_slice5_timed_tester.rs"]
mod acceptance_0158_slice5_timed_tester;
#[path = "acceptance_0158_slice6_tester.rs"]
mod acceptance_0158_slice6_tester;
#[path = "acceptance_0172_slice5_tester.rs"]
mod acceptance_0172_slice5_tester;
#[path = "acceptance_0172_tester.rs"]
mod acceptance_0172_tester;
#[path = "acceptance_7v46_slot.rs"]
mod acceptance_7v46_slot;
#[path = "acceptance_advanced_selection_tester.rs"]
mod acceptance_advanced_selection_tester;
#[path = "acceptance_cb8k_tester.rs"]
mod acceptance_cb8k_tester;
#[path = "acceptance_corner_radii_part2_tester.rs"]
mod acceptance_corner_radii_part2_tester;
#[path = "acceptance_corner_radii_tester.rs"]
mod acceptance_corner_radii_tester;
#[path = "acceptance_edit_polish_pr1_escape_keys.rs"]
mod acceptance_edit_polish_pr1_escape_keys;
#[path = "acceptance_edit_polish_pr1_orientation.rs"]
mod acceptance_edit_polish_pr1_orientation;
#[path = "acceptance_edit_polish_pr2_session.rs"]
mod acceptance_edit_polish_pr2_session;
#[path = "acceptance_edit_polish_pr3_tester.rs"]
mod acceptance_edit_polish_pr3_tester;
#[path = "acceptance_edit_polish_pr4_tester.rs"]
mod acceptance_edit_polish_pr4_tester;
#[path = "acceptance_object_transform_refinements.rs"]
mod acceptance_object_transform_refinements;
#[path = "acceptance_otr_dblclick.rs"]
mod acceptance_otr_dblclick;
#[path = "acceptance_otr_tester.rs"]
mod acceptance_otr_tester;
#[path = "acceptance_path_tools_fuzz_tester.rs"]
mod acceptance_path_tools_fuzz_tester;
#[path = "acceptance_polygon_star_box_refit.rs"]
mod acceptance_polygon_star_box_refit;
#[path = "acceptance_shape_center_tester.rs"]
mod acceptance_shape_center_tester;
#[path = "acceptance_unified_editing.rs"]
mod acceptance_unified_editing;
#[path = "acceptance_unified_editing_pr2.rs"]
mod acceptance_unified_editing_pr2;
#[path = "acceptance_x0k2_slice5_tester.rs"]
mod acceptance_x0k2_slice5_tester;
#[path = "acceptance_zxzg_tester.rs"]
mod acceptance_zxzg_tester;
#[path = "advanced_selection.rs"]
mod advanced_selection;
#[path = "boolean_command.rs"]
mod boolean_command;
#[path = "bring_content_in_export.rs"]
mod bring_content_in_export;
#[path = "centre_snap_0113.rs"]
mod centre_snap_0113;
#[path = "clean_up_golden_0172.rs"]
mod clean_up_golden_0172;
#[path = "clipboard_0175.rs"]
mod clipboard_0175;
#[path = "cnc_page_format.rs"]
mod cnc_page_format;
#[path = "cnc_page_format_v100.rs"]
mod cnc_page_format_v100;
#[path = "cnc_page_format_v106.rs"]
mod cnc_page_format_v106;
#[path = "cnc_page_format_v108.rs"]
mod cnc_page_format_v108;
#[path = "cnc_page_format_v109.rs"]
mod cnc_page_format_v109;
#[path = "cnc_page_format_v110.rs"]
mod cnc_page_format_v110;
#[path = "cnc_page_format_v92.rs"]
mod cnc_page_format_v92;
#[path = "cnc_stock_object.rs"]
mod cnc_stock_object;
#[path = "codes_barcodes_session.rs"]
mod codes_barcodes_session;
#[path = "codes_checks_session.rs"]
mod codes_checks_session;
#[path = "codes_colour_rows.rs"]
mod codes_colour_rows;
#[path = "codes_review_0170.rs"]
mod codes_review_0170;
#[path = "codes_session.rs"]
mod codes_session;
#[path = "codes_session_slice2.rs"]
mod codes_session_slice2;
#[path = "codes_session_slice3.rs"]
mod codes_session_slice3;
#[path = "colour_pick_session.rs"]
mod colour_pick_session;
#[path = "combine_break_apart.rs"]
mod combine_break_apart;
#[path = "compound_node_editing_session.rs"]
mod compound_node_editing_session;
#[path = "compound_path_session.rs"]
mod compound_path_session;
#[path = "cut_session.rs"]
mod cut_session;
#[path = "document_background_session.rs"]
mod document_background_session;
#[path = "document_formats_session.rs"]
mod document_formats_session;
#[path = "document_presets_session.rs"]
mod document_presets_session;
#[path = "drag_answer_contract.rs"]
mod drag_answer_contract;
#[path = "drag_ghost_0175.rs"]
mod drag_ghost_0175;
#[path = "drag_preview_swap.rs"]
mod drag_preview_swap;
#[path = "draw_two_rectangles_tester.rs"]
mod draw_two_rectangles_tester;
#[path = "duplicate_kinds_0175.rs"]
mod duplicate_kinds_0175;
#[path = "edit_polish_escape_keys.rs"]
mod edit_polish_escape_keys;
#[path = "edit_polish_move_copy_lock.rs"]
mod edit_polish_move_copy_lock;
#[path = "edit_polish_orientation.rs"]
mod edit_polish_orientation;
#[path = "edit_polish_typed_skew_move.rs"]
mod edit_polish_typed_skew_move;
#[path = "embroidery_catalogue_font.rs"]
mod embroidery_catalogue_font;
#[path = "embroidery_lettering_file.rs"]
mod embroidery_lettering_file;
#[path = "embroidery_page_format.rs"]
mod embroidery_page_format;
#[path = "embroidery_page_format_v89.rs"]
mod embroidery_page_format_v89;
#[path = "embroidery_page_format_v91.rs"]
mod embroidery_page_format_v91;
#[path = "embroidery_page_format_v94.rs"]
mod embroidery_page_format_v94;
#[path = "embroidery_page_format_v96.rs"]
mod embroidery_page_format_v96;
#[path = "embroidery_page_format_v97.rs"]
mod embroidery_page_format_v97;
#[path = "embroidery_page_format_v99.rs"]
mod embroidery_page_format_v99;
#[path = "file_chord_gate_0051.rs"]
mod file_chord_gate_0051;
#[path = "fix_select_created_shape.rs"]
mod fix_select_created_shape;
#[path = "fixture_jobs_gaps_0103.rs"]
mod fixture_jobs_gaps_0103;
#[path = "fixture_jobs_view_contract.rs"]
mod fixture_jobs_view_contract;
#[path = "fixture_sets_view_contract.rs"]
mod fixture_sets_view_contract;
#[path = "fixtures_grid_padding_v107.rs"]
mod fixtures_grid_padding_v107;
#[path = "fixtures_view_contract.rs"]
mod fixtures_view_contract;
#[path = "font_library_session.rs"]
mod font_library_session;
#[path = "fracture_session.rs"]
mod fracture_session;
#[path = "frame_follows_input_0113.rs"]
mod frame_follows_input_0113;
#[path = "fuse_fonts.rs"]
mod fuse_fonts;
#[path = "generator_colour_pick_0151.rs"]
mod generator_colour_pick_0151;
#[path = "generator_presets_0151.rs"]
mod generator_presets_0151;
#[path = "generators_arming.rs"]
mod generators_arming;
#[path = "generators_end_in_select.rs"]
mod generators_end_in_select;
#[path = "generators_pending.rs"]
mod generators_pending;
#[path = "generators_session.rs"]
mod generators_session;
#[path = "gradient_view_contract.rs"]
mod gradient_view_contract;
#[path = "handwriting_quality.rs"]
mod handwriting_quality;
#[path = "handwriting_session.rs"]
mod handwriting_session;
#[path = "history_apply.rs"]
mod history_apply;
#[path = "history_branches.rs"]
mod history_branches;
#[path = "history_clone.rs"]
mod history_clone;
#[path = "history_preview.rs"]
mod history_preview;
#[path = "history_tab_session.rs"]
mod history_tab_session;
#[path = "into_slot_golden.rs"]
mod into_slot_golden;
#[path = "machine_profile.rs"]
mod machine_profile;
#[path = "marker_panel_session.rs"]
mod marker_panel_session;
#[path = "merged_slices_interplay.rs"]
mod merged_slices_interplay;
#[path = "mirror_negative_scale.rs"]
mod mirror_negative_scale;
#[path = "move_placement_export.rs"]
mod move_placement_export;
#[path = "multi_object_transform.rs"]
mod multi_object_transform;
#[path = "multi_object_transform_gestures.rs"]
mod multi_object_transform_gestures;
#[path = "node_axis_lock_0172.rs"]
mod node_axis_lock_0172;
#[path = "node_bar_memory_0172.rs"]
mod node_bar_memory_0172;
#[path = "node_clean_up_0172.rs"]
mod node_clean_up_0172;
#[path = "node_divide_0172.rs"]
mod node_divide_0172;
#[path = "node_keep_shape_delete_0172.rs"]
mod node_keep_shape_delete_0172;
#[path = "node_keyboard_0172.rs"]
mod node_keyboard_0172;
#[path = "node_nudge_0172.rs"]
mod node_nudge_0172;
#[path = "node_position_0172.rs"]
mod node_position_0172;
#[path = "node_remove_small_0172.rs"]
mod node_remove_small_0172;
#[path = "node_reverse_0172.rs"]
mod node_reverse_0172;
#[path = "node_round_corners_0172.rs"]
mod node_round_corners_0172;
#[path = "node_simplify_0172.rs"]
mod node_simplify_0172;
#[path = "node_smart_simplify_0172.rs"]
mod node_smart_simplify_0172;
#[path = "node_tab_0172.rs"]
mod node_tab_0172;
#[path = "object_history_session.rs"]
mod object_history_session;
#[path = "one_interaction_one_step.rs"]
mod one_interaction_one_step;
#[path = "open_outlines_session.rs"]
mod open_outlines_session;
#[path = "operation_defaults_0150.rs"]
mod operation_defaults_0150;
#[path = "operations_look_session.rs"]
mod operations_look_session;
#[path = "operations_view_fixtures.rs"]
mod operations_view_fixtures;
#[path = "output_view_contract.rs"]
mod output_view_contract;
#[path = "pages.rs"]
mod pages;
#[path = "pasteboard_0015.rs"]
mod pasteboard_0015;
#[path = "pen_drag_preview_repro.rs"]
mod pen_drag_preview_repro;
#[path = "pen_modes_0110.rs"]
mod pen_modes_0110;
#[path = "pen_path_extension.rs"]
mod pen_path_extension;
#[path = "pencil_0158.rs"]
mod pencil_0158;
#[path = "pencil_slice3.rs"]
mod pencil_slice3;
#[path = "pencil_slice3_targets.rs"]
mod pencil_slice3_targets;
#[path = "pencil_slice4.rs"]
mod pencil_slice4;
#[path = "pencil_slice4_blob.rs"]
mod pencil_slice4_blob;
#[path = "pencil_slice4_profile.rs"]
mod pencil_slice4_profile;
#[path = "pencil_slice5.rs"]
mod pencil_slice5;
#[path = "pencil_slice5_scribble.rs"]
mod pencil_slice5_scribble;
#[path = "plotter_page_format.rs"]
mod plotter_page_format;
#[path = "plotter_page_format_v90.rs"]
mod plotter_page_format_v90;
#[path = "plotter_page_format_v93.rs"]
mod plotter_page_format_v93;
#[path = "plotter_page_format_v95.rs"]
mod plotter_page_format_v95;
#[path = "plotter_page_format_v98.rs"]
mod plotter_page_format_v98;
#[path = "pointer_move_once.rs"]
mod pointer_move_once;
#[path = "polygon_star_box_refit.rs"]
mod polygon_star_box_refit;
#[path = "print_and_cut_svg_export.rs"]
mod print_and_cut_svg_export;
#[path = "probe_3q0n_s16.rs"]
mod probe_3q0n_s16;
#[path = "project_dirty_0051.rs"]
mod project_dirty_0051;
#[path = "qr_code_tool_session.rs"]
mod qr_code_tool_session;
#[path = "randomized_0145.rs"]
mod randomized_0145;
#[path = "rectangle_corner_radii.rs"]
mod rectangle_corner_radii;
#[path = "reverify_0004_stale_id.rs"]
mod reverify_0004_stale_id;
#[path = "rounded_0145.rs"]
mod rounded_0145;
#[path = "rounded_ellipse_0145.rs"]
mod rounded_ellipse_0145;
#[path = "segment_bend.rs"]
mod segment_bend;
#[path = "send_to_machine.rs"]
mod send_to_machine;
#[path = "series_session.rs"]
mod series_session;
#[path = "shape_creation_from_center.rs"]
mod shape_creation_from_center;
#[path = "sketch_instance_knobs_session.rs"]
mod sketch_instance_knobs_session;
#[path = "sketch_instances_session.rs"]
mod sketch_instances_session;
#[path = "sketch_pages_export.rs"]
mod sketch_pages_export;
#[path = "spiro_0115.rs"]
mod spiro_0115;
#[path = "split_break_apart_session.rs"]
mod split_break_apart_session;
#[path = "stroke_fill_render_session.rs"]
mod stroke_fill_render_session;
#[path = "stroke_to_path_parity.rs"]
mod stroke_to_path_parity;
#[path = "style_panel_content_session.rs"]
mod style_panel_content_session;
#[path = "style_panel_session.rs"]
mod style_panel_session;
#[path = "svg_export_golden.rs"]
mod svg_export_golden;
#[path = "svg_export_property.rs"]
mod svg_export_property;
#[path = "take_from_machine_cac8.rs"]
mod take_from_machine_cac8;
#[path = "test_grid_block_session.rs"]
mod test_grid_block_session;
#[path = "test_grid_materials_view_contract.rs"]
mod test_grid_materials_view_contract;
#[path = "tiling_session.rs"]
mod tiling_session;
#[path = "tiling_source_edits.rs"]
mod tiling_source_edits;
#[path = "transform_polish.rs"]
mod transform_polish;
#[path = "transform_polish_undo.rs"]
mod transform_polish_undo;
#[path = "undo_redo_keys.rs"]
mod undo_redo_keys;
#[path = "unified_object_editing.rs"]
mod unified_object_editing;
#[path = "unknown_output_format_golden.rs"]
mod unknown_output_format_golden;
#[path = "value_field_click.rs"]
mod value_field_click;
#[path = "variable_curve_output_0110.rs"]
mod variable_curve_output_0110;
#[path = "width_profile_transform_0110.rs"]
mod width_profile_transform_0110;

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

#[path = "acceptance_bkdk_s1b_4_tester.rs"]
mod acceptance_bkdk_s1b_4_tester;

#[path = "acceptance_bkdk_s1b_5_tester.rs"]
mod acceptance_bkdk_s1b_5_tester;

#[path = "acceptance_bkdk_s2_c9_tester.rs"]
mod acceptance_bkdk_s2_c9_tester;
#[path = "acceptance_bkdk_s2b_tester.rs"]
mod acceptance_bkdk_s2b_tester;
#[path = "acceptance_bkdk_s4_c10_tester.rs"]
mod acceptance_bkdk_s4_c10_tester;
#[path = "acceptance_cac8_s4_tester.rs"]
mod acceptance_cac8_s4_tester;
