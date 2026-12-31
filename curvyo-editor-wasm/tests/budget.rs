//! The tests of this crate that measure time, in one test binary: the nightly filter of
//! `.config/nextest.toml` leaves it out by its name (`docs/guides/test-suite.md`).
//!
//! Each file is a module. `#[path]` keeps a file's own `mod x;` pointing into `tests/`.
//! A helper module (`support`, `cpu_time`) is loaded by each file that uses it.
#![allow(clippy::duplicate_mod)]

#[path = "acceptance_0019_budgets_tester.rs"]
mod acceptance_0019_budgets_tester;
#[path = "acceptance_0019_stretch_budgets_tester.rs"]
mod acceptance_0019_stretch_budgets_tester;
#[path = "acceptance_0024_budget_tester.rs"]
mod acceptance_0024_budget_tester;
#[path = "acceptance_0029_tester_budgets.rs"]
mod acceptance_0029_tester_budgets;
#[path = "acceptance_0047_budget_tester.rs"]
mod acceptance_0047_budget_tester;
#[path = "acceptance_0101_budget_tester.rs"]
mod acceptance_0101_budget_tester;
#[path = "acceptance_0103_tester_budgets.rs"]
mod acceptance_0103_tester_budgets;
#[path = "acceptance_0111_budget_tester.rs"]
mod acceptance_0111_budget_tester;
#[path = "acceptance_0112_budget_tester.rs"]
mod acceptance_0112_budget_tester;
#[path = "acceptance_0113_budget_tester.rs"]
mod acceptance_0113_budget_tester;
#[path = "acceptance_0123_tester_budget.rs"]
mod acceptance_0123_tester_budget;
#[path = "acceptance_0124_tester_budget.rs"]
mod acceptance_0124_tester_budget;
#[path = "acceptance_0135_tester_budget.rs"]
mod acceptance_0135_tester_budget;
#[path = "acceptance_0146_budget.rs"]
mod acceptance_0146_budget;
#[path = "acceptance_0152_budget_tester.rs"]
mod acceptance_0152_budget_tester;
#[path = "acceptance_0158_slice6_tester_cost.rs"]
mod acceptance_0158_slice6_tester_cost;
#[path = "acceptance_7v46_budget.rs"]
mod acceptance_7v46_budget;
#[path = "acceptance_bn46_budget_tester.rs"]
mod acceptance_bn46_budget_tester;
#[path = "blob_merge_cpu_time.rs"]
mod blob_merge_cpu_time;
#[path = "boolean_interactivity.rs"]
mod boolean_interactivity;
#[path = "bring_content_in_budget.rs"]
mod bring_content_in_budget;
#[path = "centre_lines_cpu_time.rs"]
mod centre_lines_cpu_time;
#[path = "clip_cpu_time.rs"]
mod clip_cpu_time;
#[path = "clipboard_paste_0175_cpu_time.rs"]
mod clipboard_paste_0175_cpu_time;
#[path = "clone_budget.rs"]
mod clone_budget;
#[path = "cnc_clearing_budget.rs"]
mod cnc_clearing_budget;
#[path = "cnc_flat_budget.rs"]
mod cnc_flat_budget;
#[path = "cnc_flat_frame_budget.rs"]
mod cnc_flat_frame_budget;
#[path = "cnc_material_cpu_time.rs"]
mod cnc_material_cpu_time;
#[path = "cnc_passes_budget.rs"]
mod cnc_passes_budget;
#[path = "codes_cpu_time.rs"]
mod codes_cpu_time;
#[path = "codes_scan_cpu_time.rs"]
mod codes_scan_cpu_time;
#[path = "colour_cmyk_cpu_time.rs"]
mod colour_cmyk_cpu_time;
#[path = "combine_interactivity.rs"]
mod combine_interactivity;
#[path = "compound_node_editing_budget.rs"]
mod compound_node_editing_budget;
#[path = "compound_path_interactivity.rs"]
mod compound_path_interactivity;
#[path = "cut_interactivity.rs"]
mod cut_interactivity;
#[path = "dash_fit_drag_budget.rs"]
mod dash_fit_drag_budget;
#[path = "dimension_frame_budget.rs"]
mod dimension_frame_budget;
#[path = "draw_list_cache_budget.rs"]
mod draw_list_cache_budget;
#[path = "embroidery_format_budget.rs"]
mod embroidery_format_budget;
#[path = "embroidery_import_budget.rs"]
mod embroidery_import_budget;
#[path = "embroidery_lettering_budget.rs"]
mod embroidery_lettering_budget;
#[path = "embroidery_order_budget.rs"]
mod embroidery_order_budget;
#[path = "embroidery_travel_budget.rs"]
mod embroidery_travel_budget;
#[path = "family_effect_budgets.rs"]
mod family_effect_budgets;
#[path = "fixture_jobs_budget.rs"]
mod fixture_jobs_budget;
#[path = "fixture_sets_budget.rs"]
mod fixture_sets_budget;
#[path = "fixtures_budget.rs"]
mod fixtures_budget;
#[path = "font_preview_budget.rs"]
mod font_preview_budget;
#[path = "frame_loop_0140_cpu_time.rs"]
mod frame_loop_0140_cpu_time;
#[path = "frame_phase_cost.rs"]
mod frame_phase_cost;
#[path = "fuse_budget.rs"]
mod fuse_budget;
#[path = "generator_presets_cpu_time.rs"]
mod generator_presets_cpu_time;
#[path = "generators_cpu_time.rs"]
mod generators_cpu_time;
#[path = "gradient_budget.rs"]
mod gradient_budget;
#[path = "grid_budget.rs"]
mod grid_budget;
#[path = "handwriting_crops_cpu_time.rs"]
mod handwriting_crops_cpu_time;
#[path = "history_branch_budgets.rs"]
mod history_branch_budgets;
#[path = "image_copy_budget.rs"]
mod image_copy_budget;
#[path = "into_slot_budget.rs"]
mod into_slot_budget;
#[path = "job_builder_budget.rs"]
mod job_builder_budget;
#[path = "large_project_cpu_time.rs"]
mod large_project_cpu_time;
#[path = "layers_budget.rs"]
mod layers_budget;
#[path = "library_browser_budget.rs"]
mod library_browser_budget;
#[path = "library_fonts_cpu_budget.rs"]
mod library_fonts_cpu_budget;
#[path = "machine_profile_budget.rs"]
mod machine_profile_budget;
#[path = "machine_settings_3q0n_budget.rs"]
mod machine_settings_3q0n_budget;
#[path = "manufacturing_budget.rs"]
mod manufacturing_budget;
#[path = "move_placement_cpu_time.rs"]
mod move_placement_cpu_time;
#[path = "move_versus_edit_budget.rs"]
mod move_versus_edit_budget;
#[path = "multi_object_transform_budgets.rs"]
mod multi_object_transform_budgets;
#[path = "node_axis_lock_0172_cpu_time.rs"]
mod node_axis_lock_0172_cpu_time;
#[path = "node_direction_marks_0172_cpu_time.rs"]
mod node_direction_marks_0172_cpu_time;
#[path = "node_lasso_0175_cpu_time.rs"]
mod node_lasso_0175_cpu_time;
#[path = "node_marquee_interactivity.rs"]
mod node_marquee_interactivity;
#[path = "node_paste_0175_cpu_time.rs"]
mod node_paste_0175_cpu_time;
#[path = "node_round_corners_0172_cpu_time.rs"]
mod node_round_corners_0172_cpu_time;
#[path = "node_simplify_0172_cpu_time.rs"]
mod node_simplify_0172_cpu_time;
#[path = "node_smart_simplify_0172_cpu_time.rs"]
mod node_smart_simplify_0172_cpu_time;
#[path = "open_outlines_interactivity.rs"]
mod open_outlines_interactivity;
#[path = "operation_tools_budget.rs"]
mod operation_tools_budget;
#[path = "operations_budget.rs"]
mod operations_budget;
#[path = "output_budget.rs"]
mod output_budget;
#[path = "page_activation_budget.rs"]
mod page_activation_budget;
#[path = "palettes_cpu_time.rs"]
mod palettes_cpu_time;
#[path = "pen_target_budget.rs"]
mod pen_target_budget;
#[path = "pencil_cpu_time.rs"]
mod pencil_cpu_time;
#[path = "pencil_live_cpu_time.rs"]
mod pencil_live_cpu_time;
#[path = "placement_frame_budget.rs"]
mod placement_frame_budget;
#[path = "plotter_send_budget.rs"]
mod plotter_send_budget;
#[path = "plotter_weeding_budget.rs"]
mod plotter_weeding_budget;
#[path = "project_profile_cpu_time.rs"]
mod project_profile_cpu_time;
#[path = "raster_budget.rs"]
mod raster_budget;
#[path = "raster_session_budget.rs"]
mod raster_session_budget;
#[path = "recovery_export_budget.rs"]
mod recovery_export_budget;
#[path = "scribble_cpu_time.rs"]
mod scribble_cpu_time;
#[path = "segment_bend_budget.rs"]
mod segment_bend_budget;
#[path = "segment_erase_cpu_time.rs"]
mod segment_erase_cpu_time;
#[path = "select_lasso_area_cpu_time.rs"]
mod select_lasso_area_cpu_time;
#[path = "selection_text_cpu_time.rs"]
mod selection_text_cpu_time;
#[path = "series_cpu_time.rs"]
mod series_cpu_time;
#[path = "shape_recognise_cpu_time.rs"]
mod shape_recognise_cpu_time;
#[path = "sketch_instances_cpu_time.rs"]
mod sketch_instances_cpu_time;
#[path = "sketch_kind_drag_budget.rs"]
mod sketch_kind_drag_budget;
#[path = "sketch_pages_budget.rs"]
mod sketch_pages_budget;
#[path = "snapping_performance.rs"]
mod snapping_performance;
#[path = "spiro_cpu_budget.rs"]
mod spiro_cpu_budget;
#[path = "stroke_burn_budget.rs"]
mod stroke_burn_budget;
#[path = "stroke_to_path_budget.rs"]
mod stroke_to_path_budget;
#[path = "style_read_cost.rs"]
mod style_read_cost;
#[path = "svg_export_budget.rs"]
mod svg_export_budget;
#[path = "svg_import_budget.rs"]
mod svg_import_budget;
#[path = "sync_cpu_budget.rs"]
mod sync_cpu_budget;
#[path = "test_grid_materials_budget.rs"]
mod test_grid_materials_budget;
#[path = "text_budget.rs"]
mod text_budget;
#[path = "text_input_cpu_time.rs"]
mod text_input_cpu_time;
#[path = "tiling_budget.rs"]
mod tiling_budget;
#[path = "trace_mask_budget.rs"]
mod trace_mask_budget;
#[path = "trace_view_budget.rs"]
mod trace_view_budget;
#[path = "undo_budgets.rs"]
mod undo_budgets;
#[path = "weld_budget.rs"]
mod weld_budget;
#[path = "workspace_tree_budget.rs"]
mod workspace_tree_budget;
