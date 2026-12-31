//! Which commit labels a move-only selection may write (`specs/0106-move-versus-edit` criteria 5
//! and 9, `adrs.md` decision 3); a label in no list is an edit.

/// The move commands of criterion 5: they change where a whole object is (position, matrix,
/// removal), never what it is.
pub const MOVE_STEPS: &[&str] = &[
    // `specs/0121-print-and-cut`: Apply and Reset placement write a placement's matrix only.
    "apply_print_and_cut",
    "reset_print_and_cut",
    "translate_objects",
    "duplicate_objects",
    "linked_clone",
    "place_on_page",
    "place_linked_clones",
    "place_page",
    "delete_objects",
    // `specs/0158-pen-display` slice 1 criterion 12: the eraser end removes whole objects.
    "erase",
    // `specs/0158-pen-display` slice 5 criterion 27: a scribble removes whole objects.
    "scribble_delete",
    "delete_placement",
    "resize_path",
    "resize_rect",
    "resize_ellipse",
    "resize_star_frame",
    "set_rect_bounds",
    "set_ellipse_frame",
    "set_star_frame",
    "transform_resize",
    "rotate_object",
    "transform_rotate",
    "skew_path",
    "transform_skew",
    "transform_objects",
    "flip_horizontal",
    "flip_vertical",
    "align_left",
    "align_centre_h",
    "align_right",
    "align_top",
    "align_centre_v",
    "align_bottom",
    "distribute_h",
    "distribute_v",
    "align_left_page",
    "align_centre_h_page",
    "align_right_page",
    "align_top_page",
    "align_centre_v_page",
    "align_bottom_page",
    "distribute_h_page",
    "distribute_v_page",
    "arrange_grid",
    // `specs/0102-laser-fixtures` adrs.md section 4: the placed page or clone dropped into a slot.
    "move_to_slot",
    // A Spiro path's placement matrix (ADR 0053): where it is, not what it is.
    "set_spiro_transform",
];

/// The commands that are not about the selected objects: pages, manufacturing, profiles and
/// fixtures, creation and import, the Layers eye and lock, layers, document settings, history
/// versions, and the sketch commands, which only run on the active sketch page.
pub const FREE_STEPS: &[&str] = &[
    "add_page",
    "delete_page",
    "rename_page",
    "resize_page",
    "move_page",
    "reorder_pages",
    "add_manufacturing",
    "delete_manufacturing",
    "set_work_area",
    "add_sketch_page",
    "add_output_page",
    "add_plotter_page",
    "add_embroidery_page",
    "add_cnc_page",
    // `specs/0159` criteria 61, 62: a test cut creates and rebuilds its own cells.
    "add_test_cut",
    "edit_test_cut",
    "delete_fixture",
    "set_fixture_visible",
    "set_fixture_params",
    // `specs/0102-laser-fixtures` adrs.md section 4: fixture commands are free (they only write
    // the manufacturing's fixture nodes, never the selected objects).
    "add_grid",
    "add_holder",
    "add_clamp",
    "add_stop",
    "add_screw",
    "resize_fixture",
    "set_grid_spacing",
    "set_grid_major",
    "set_tape_edge",
    "set_grid_origin",
    "set_grid_padding",
    "rename_slot",
    "set_slot_shape",
    "set_slot_position",
    "set_slot_size",
    "set_fixtures_snap_on",
    "set_fixtures_snap_off",
    "rename_fixture",
    "set_fixture_active",
    "set_fixture_inactive",
    "move_fixture",
    "rotate_fixture",
    "add_slot",
    "remove_slot",
    "set_slot",
    // `specs/0113-fixture-sets-and-pins`: set, job fixture and Apply commands write only the
    // manufacturing's set and fixture nodes.
    "add_fixture_set",
    "rename_fixture_set",
    "remove_fixture_set",
    "move_fixture_set",
    "set_fixture_set_on_page",
    "set_fixture_set_off_page",
    "add_fixture",
    "add_job_fixture",
    "lock_fixture",
    "unlock_fixture",
    "lock_fixture_set",
    "unlock_fixture_set",
    "apply_page_fixtures",
    // `specs/0103-fixture-jobs` adrs.md section 7: job commands write only fixture job nodes.
    "add_fixture_job",
    "rename_fixture_job",
    "delete_fixture_job",
    "set_fixture_job_show_on",
    "set_fixture_job_show_off",
    "set_fixture_job_output_on",
    "set_fixture_job_output_off",
    "move_fixture_job",
    "assign_fixture_target",
    "remove_fixture_target",
    // `specs/0101-laser-operations`: operations write only the manufacturing's operation nodes,
    // never the selected objects, so an assignment of a read-only inner object is allowed.
    "add_operation",
    "assign_to_operation",
    "remove_from_operation",
    // `specs/0147-rounded-box` criterion 15: Detach part copies the box's operations and keys a
    // part on the copies; Attach part removes the keys. No object is written.
    "detach_part",
    "attach_part",
    "rename_operation",
    "set_operation_show",
    "set_operation_output",
    "set_operation_margin",
    "delete_operation",
    "move_operation",
    "cuts_last_on",
    "cuts_last_off",
    // `specs/0028-material-test-library` adrs.md section 7: a test grid is made and rebuilt from
    // the Operations tab, never from the selected objects' own handles; settings and material
    // edits write operation nodes and the root marker only.
    "add_test_grid",
    "edit_test_grid",
    "use_material",
    "use_material_all",
    "use_own_numbers_all",
    "use_pick",
    "use_own_numbers",
    "edit_operation_settings",
    "reset_to_material",
    "scale_power",
    "scale_all",
    "edit_air_flow",
    "edit_output",
    "edit_material",
    "rename_material",
    "delete_material",
    "remove_missing_items",
    // `specs/0139`: tabs are records of an operation node, never the objects' geometry.
    "add_tab",
    "move_tab",
    "delete_tab",
    "tab_width",
    "own_tabs",
    "operations_tabs",
    "own_path_options",
    "operations_path_options",
    "move_start_point",
    "automatic_start",
    "direction",
    // `specs/0160` criterion 108: a fill's End marker is a record of an operation node.
    "move_end_point",
    "automatic_end",
    // `specs/0166`: an own Burns is a record of an operation node.
    "own_burn",
    "operations_burn",
    // `specs/0160` criterion 84: an own Circular centre is a record of an operation node.
    "move_centre",
    "reset_centre",
    // `specs/0112-test-grid-and-materials`: the grid writes its group and its derived operations
    // from the tool bar and the Materials tab, never through the selected objects' handles; the
    // material steps write the root marker only.
    "place_test_grid",
    "add_material",
    "add_material_set",
    "delete_material_set",
    "judge_test",
    "unmark_pick",
    "edit_test_note",
    "set_test_photo",
    "crop_test_photo",
    "remove_test_photo",
    "delete_test",
    "pick_profile",
    "reset_profile",
    "save_as_profile",
    "edit_profile_name",
    "edit_origin_corner",
    "edit_max_feed",
    "edit_max_power",
    "edit_default_power",
    "edit_default_speed",
    // The work-area pick of a plotter or embroidery page (lead decision 2026-11-28).
    "pick_work_area",
    "update_pages",
    "edit_machine",
    "add_machine",
    "duplicate_machine",
    "rename_machine",
    "delete_machine",
    "edit_embroidery_speed",
    // `specs/0161-cnc-output`: the CNC page's tools and machine fields.
    "add_tool",
    "edit_tool",
    "remove_tool",
    "use_cnc_material",
    "cnc_safe_range",
    // `specs/0161-cnc-output` slice 11: the page's stock.
    "cnc_stock",
    "edit_cnc_stock",
    "save_tool_to_library",
    "group_by_tool",
    "raise_over_fixtures",
    "cnc_tool_order",
    "edit_z_travel",
    "edit_spindle_max",
    "edit_safe_height",
    "edit_default_pressure",
    "edit_max_speed",
    "edit_laser_mode",
    "motorised_z_on",
    "motorised_z_off",
    // `specs/0029-laser-job-preview-and-output`: the page's machine copy, its output registers and
    // the export step write the manufacturing, its fixture jobs and operations only.
    "air_assist_on",
    "air_assist_off",
    "use_machine_size",
    "take_from_machine",
    "set_fixture_material",
    "set_start_machine_origin",
    "set_start_head_position",
    "set_start_home_then_origin",
    "set_start_user_origin",
    "set_start_stored_point",
    "set_start_point",
    "set_anchor_top_left",
    "set_anchor_top_centre",
    "set_anchor_top_right",
    "set_anchor_left_middle",
    "set_anchor_centre",
    "set_anchor_right_middle",
    "set_anchor_bottom_left",
    "set_anchor_bottom_centre",
    "set_anchor_bottom_right",
    "set_anchor_none",
    // `specs/0118` slice 2d: the profile copy's focus pulse.
    "focus_pulse_on",
    "focus_pulse_off",
    "edit_pulse_power",
    "edit_pulse_length",
    // `specs/qg91-machine-heads`: the page picks its head.
    "pick_head",
    "set_user_origin",
    "type_user_origin",
    "add_page_point",
    "store_page_point",
    "rename_page_point",
    "set_page_point",
    "delete_page_point",
    "use_fixture_point",
    "reference_marks_on",
    "reference_marks_off",
    "move_reference_mark",
    "export_job",
    "send_job",
    "add_sketch",
    "edit_sketch",
    "place_sketch_clone",
    "convert_sketch_page",
    "delete_sketch_page",
    // `specs/0137-document-library`: an import adds new objects (and a page) only.
    "import_page",
    "import_elements",
    // `specs/0175-editing-basics`: a paste creates objects, as an import does.
    "paste",
    // `specs/0175-editing-basics`: nodes pasted as a new object create one, as a paste does.
    "paste_as_new_object",
    // `specs/0154-library-into-slots` (ADR 0088 decision 5): a copy put into a slot, a fill, and
    // the replace that removes a slot's content first.
    "put_into_slot",
    "place_page_into_slot",
    "replace_slot_content",
    "fill_slots",
    // `specs/0138-template-library`: loading a template and importing an icon add new objects only.
    "load_online_template",
    "import_icon",
    "create_path",
    // `specs/0158-pen-display` slice 1: a Pencil stroke adds a new path only.
    "pencil_stroke",
    // `specs/0158-pen-display` slice 4: an outline-brush stroke adds a shape (with Blob it
    // replaces the shapes under the stroke, never the selection's).
    "calligraphy_stroke",
    "marker_stroke",
    // `specs/0158-pen-display` slice 5 criterion 1: the stroke just drawn becomes a shape.
    "convert_to_shape",
    // `specs/0158-pen-display` slice 6 criterion 12: the ink just written becomes a text.
    "handwriting_to_text",
    "create_rect",
    "create_ellipse",
    "create_polygon",
    "create_star",
    "add_generated",
    "change_parameter",
    "convert_generated",
    // `specs/0170-qr-studio` slice 5: the series steps are parameter edits and a convert, as above.
    "change_series",
    "load_series_table",
    "reload_series_table",
    "convert_series",
    "add_text",
    "create_dimension",
    // `specs/0121-print-and-cut`: marks are created, the measures live on the laser page.
    "insert_registration_marks",
    "add_registration_mark",
    "print_and_cut_measure",
    "print_and_cut_tolerance",
    "go_to_version",
    "clone_version",
    "remove_orphan_clones",
    "resize_document",
    "fit_document_to_content",
    "set_display_unit",
    "set_document_background",
    "set_document_snapping",
    "set_page_grid",
    "import_svg",
    "import_embroidery",
    "import_lbrn2",
    "import_image",
    "import_images",
    "import",
    "paste_image",
    "set_node_visible",
    "set_node_locked",
    "new_layer",
    "delete_layer",
    "load_template",
];

/// The edit commands of criterion 9 that have a label today. Any label in none of the three lists
/// is an edit as well (Proposal: unknown future commands default to guarded).
pub const EDIT_STEPS: &[&str] = &[
    // `specs/0175-editing-basics` criterion 33: nodes pasted into an existing path.
    "paste_nodes",
    // `specs/0073-parameter-handle-clone`: a parameter handle drag or entry written to a copy.
    "copy_with_corner_radius",
    "copy_with_inner_ratio",
    "copy_with_arc",
    "copy_with_curve",
    "copy_with_rounding",
    // `specs/0154-library-into-slots`: the fit written to a fragment's private copy (a scale and
    // a turn of what it holds), never a step of the open document.
    "uniform_map",
    // `specs/0099-sketch-pages` revision 2026-11-19: Expose on the sketch and the Parameters row of
    // a clone change what the selected objects are.
    "expose_parameter",
    "unexpose_parameter",
    "change_exposed_parameter",
    "reset_parameter",
    "reset_parameters",
    "own_parameters",
    "link_parameters",
    "unlink_parameters",
    // `specs/0121-print-and-cut`: Size and Line width of the selected marks object.
    "registration_mark_size",
    "convert_sketch_to_path",
    "extend_path",
    "connect_paths",
    "close_path",
    // `specs/0158-pen-display` slice 3: a Pencil stroke that continues or redraws the edit target.
    "continue_stroke",
    "redraw_stroke",
    "replace_stretch",
    "edit_text",
    "change_font",
    "change_text_size",
    "change_text_alignment",
    "change_letter_spacing",
    "change_word_spacing",
    "change_line_spacing",
    "change_character_rotation",
    "change_writing_mode",
    "change_glyph_orientation",
    "change_taper",
    "change_kerning",
    "put_text_on_path",
    "put_text_on_paths",
    "release_from_path",
    "change_text_side",
    "change_line_on_path",
    "move_text_on_path",
    "change_text_on_path",
    "change_distance_on_path",
    "mirror_text_on_path",
    "flip_letters",
    "clear_kerning",
    "change_char_rotation",
    "clear_char_rotation",
    "unlink_clone",
    "own_placement",
    "follow_placement",
    "own_style",
    "original_style",
    "spread_colours",
    "set_point_count",
    "set_inner_ratio",
    "set_corner_radius",
    "set_corner_radii",
    "set_ellipse_arc",
    "set_curve",
    "set_rounded",
    "set_randomized",
    "reroll_seed",
    "set_curve_kind",
    "set_width_point",
    "remove_width_point",
    "reset_width_profile",
    "set_width_profile",
    "convert_curve_to_bezier",
    "convert_to_paths",
    "edit_style",
    "move_anchors",
    "set_handle",
    "convert_anchor_kind",
    "insert_anchor",
    "delete_anchors",
    "set_segment_line",
    "set_segment_curve",
    "bend_segment",
    "join_endpoints",
    "reverse_paths",
    "simplify_paths",
    "smart_simplify",
    "remove_small_paths",
    "clean_up_paths",
    "insert_nodes",
    "round_corners",
    "chamfer_corners",
    "delete_keep_shape",
    "split_at_anchor",
    "boolean_union",
    "boolean_difference",
    "boolean_intersection",
    "boolean_exclusion",
    "boolean_reverse_difference",
    "combine_paths",
    "split",
    "break_apart",
    "cut_at_crossings",
    "fracture",
    "flatten",
    "weld",
    "fuse",
    "stroke_to_path",
    "centre_lines",
    "convert_pattern",
    "fill_pattern",
    "pattern_generator_hatch",
    "pattern_generator_crosshatch",
    "pattern_generator_grid",
    "pattern_generator_dots",
    "pattern_generator_honeycomb",
    "pattern_generator_brick_wall",
    "pattern_generator_leaf_forest",
    "pattern_generator_sea_waves",
    "pattern_generator_waves",
    "pattern_generator_interpolation_waves",
    "pattern_spacing",
    "pattern_angle",
    "pattern_second_angle",
    "pattern_diameter",
    "pattern_cell_size",
    "pattern_wall",
    "pattern_width",
    "pattern_height",
    "pattern_joint",
    "pattern_leaf_size",
    "pattern_size_jitter",
    "pattern_rotation_jitter",
    "pattern_density",
    "pattern_scale_radius",
    "pattern_rings",
    "pattern_ring_spacing",
    "pattern_wavelength",
    "pattern_amplitude",
    "pattern_lines_count",
    "pattern_margin",
    "pattern_mode_lines",
    "pattern_mode_shapes",
    "pattern_seed",
    "pattern_whole_pieces",
    // `specs/0124-gradient-fill` criterion 18.
    "fill_gradient",
    "gradient_linear",
    "gradient_radial",
    "edit_gradient",
    "add_gradient_stop",
    "remove_gradient_stop",
    "reverse_gradient",
    // `specs/0135-image-optimisation`: the adjustments are what the picture is.
    "edit_adjustments",
    "restore_original",
    "paste_adjustments",
    "follow_original",
    // Slice 3: a Run stores the AI step's result on the picture.
    "run_remove_background",
    "run_upscale",
    "run_ai_denoise",
    "trace_image",
    // `specs/0114-image-trace-mask`: the Trace tool's mask commands, as Create paths.
    "draw_trace_rectangle",
    "draw_trace_lasso",
    "move_trace_region",
    "resize_trace_region",
    "move_trace_lasso_corner",
    "delete_trace_region",
    "clear_trace_mask",
    "trace_mask_inside",
    "trace_mask_outside",
    "add_trace_part",
    "remove_trace_part",
    "edit_trace_settings",
    "recognise_text",
    "offset_path",
    "group",
    "ungroup",
    "set_clip",
    "release_clip",
    "rename_node",
    "set_node_opacity",
    "move_nodes",
    "set_guide",
    "move_dimension",
    "edit_dimension_nodes",
    "convert_dimension",
    "tile",
    "edit_tiling",
    "release_tiling",
    // `specs/5mrn-cnc-stock-on-canvas` ST5: the selected object becomes or stops being the stock.
    "convert_to_stock",
    "release_stock",
    "edit_stock_thickness",
    "edit_stock_into_bed",
];

/// What a commit label is to a move-only selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepScope {
    /// A move command: allowed for any selection.
    Move,
    /// Not about the selection: allowed for any selection.
    Free,
    /// An edit command: refused for a move-only selection.
    Edit,
}

/// The scope of `label`; [`StepScope::Edit`] for a label in no list.
#[must_use]
pub fn step_scope(label: &str) -> StepScope {
    if MOVE_STEPS.contains(&label) {
        StepScope::Move
    } else if FREE_STEPS.contains(&label) {
        StepScope::Free
    } else {
        StepScope::Edit
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history_names::OPERATION_NAMES;

    /// Criterion 9's guard: every command label is classified in exactly one list, and the lists
    /// name no label the history does not know.
    #[test]
    fn every_command_label_is_classified_once() {
        for (label, _) in OPERATION_NAMES {
            let lists = [MOVE_STEPS, FREE_STEPS, EDIT_STEPS]
                .iter()
                .filter(|list| list.contains(label))
                .count();
            assert_eq!(lists, 1, "{label} is in {lists} lists");
        }
        let known: Vec<&str> = OPERATION_NAMES.iter().map(|(label, _)| *label).collect();
        for label in MOVE_STEPS.iter().chain(FREE_STEPS).chain(EDIT_STEPS) {
            assert!(known.contains(label), "{label} is no command label");
        }
    }

    #[test]
    fn criterion_five_moves_are_moves_and_unknown_labels_are_edits() {
        for label in [
            "translate_objects",
            "arrange_grid",
            "delete_objects",
            "place_page",
        ] {
            assert_eq!(step_scope(label), StepScope::Move);
        }
        for label in ["move_nodes", "group", "edit_style", "unlink_clone"] {
            assert_eq!(step_scope(label), StepScope::Edit);
        }
        assert_eq!(step_scope("set_node_visible"), StepScope::Free);
        assert_eq!(step_scope("a_future_command"), StepScope::Edit);
    }
}
