//! The Curvyo interaction layer (ADR 0001 §1, §2): pen- and node-tool
//! state machines, hit-testing, selection and command dispatch, as plain
//! state and pure functions (`specs/0002-path-node-editing/adrs.md`).
//!
//! Pure and wasm-compatible (`CLAUDE.md` §6): no filesystem, network,
//! clock, threads or UI. The frontend renders this crate's state and
//! forwards input events into it; it holds no editing logic of its own.
//! Depends on `curvyo-document-core` (the commands these tools dispatch)
//! and `curvyo-geometry-core` (hit-testing a curved segment, subdividing
//! one for an insert) — never on `curvyo-render-core` or the wasm
//! facade (ADR 0011 §3).

#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

pub mod account_app_text;
pub mod account_text;
pub mod address_text;
mod advanced_changed;
mod align_commit;
mod align_labels;
mod align_plan;
mod anchor_id_minter;
mod angle_snap;
mod axis_lock;
mod bar_length;
mod boolean;
mod boolean_groups;
mod break_apart;
mod clone_colours;
mod clone_gesture;
mod clone_marks;
mod clone_panel;
mod close_path;
mod closing_join;
pub mod cloud_access_text;
pub mod cloud_admin_text;
pub mod cloud_find_text;
pub mod cloud_list_text;
pub mod cloud_open_text;
pub mod cloud_qr;
pub mod cloud_recent_text;
pub mod cloud_storage_text;
pub mod cloud_text;
pub mod code_checks;
pub mod code_contrast;
pub mod code_glyphs;
pub mod code_scan_input;
mod code_static_checks;
mod colour_cmyk;
/// The colour history, 24 entries newest first (`0022`, ADR 54aq).
pub mod colour_history;
mod colour_hsv;
mod colour_models;
mod colour_pick;
/// One swatch: a colour with its alpha as four bytes (`0022`).
pub mod colour_swatch;
mod combine;
pub mod connector_cloud_text;
pub mod connector_enrol_text;
mod conversion;
mod cut;
mod cut_pieces;
mod cuttable;
mod dash_text;
pub mod devices_text;
mod display_unit_text;
mod document_fit;
mod document_presets_view;
mod edge_pan;
mod ellipse_tool;
mod stitch_font_check;
mod variable_artwork;
mod width_edit_geometry;
mod width_gesture;
pub use variable_artwork::{
    VariableArtworkError, VariableArtworkLookup, profiled_paths, variable_stroke_artwork,
    verified_variable_stroke_artwork, verified_variable_stroke_artwork_with_tolerance,
};
pub use width_edit_geometry::{width_handle, width_multiplier_at_handle, width_position_at};
pub use width_gesture::{WidthGesture, WidthGesturePart, width_hit};

mod evaluate_path;
mod width_preset;
pub use width_preset::WidthPreset;
mod clip;
mod clip_visible;
mod extensions;
mod face_style_pick;
mod family_key;
mod orbit_view;
pub use orbit_view::{Matrix, OrbitView, Vec3};
mod file_chords;
mod flatten_command;
mod flip;
mod font_library;
mod font_library_file;
mod font_library_sync;
mod font_match;
mod format_form;
mod format_list_view;
mod fracture;
mod glyph_table;
#[cfg(test)]
mod gradient_canvas_tests;
mod gradient_drag;
#[cfg(test)]
mod gradient_follow_tests;
mod gradient_handles;
mod gradient_panel;
mod grid;
mod grid_arrange;
mod group_box;
mod group_entry;
mod group_transform;
mod grouping;
pub mod handwriting;
mod history_branch_text;
mod history_lanes;
mod history_names;
mod history_notice;
mod hit_test;
mod hit_test_object;
mod image_adjust_ai;
mod image_adjust_auto;
mod image_adjust_copy;
mod image_adjust_edit;
mod image_adjust_points;
mod image_adjust_toggle;
mod image_clipboard_text;
mod image_frame;
mod image_import;
mod image_import_text;
mod image_placement;
pub mod key_backup_text;
mod layer_move;
mod layer_rows;
mod lbrn2_import;
mod lbrn2_text;
pub mod library_browser;
mod library_browser_cards;
mod library_browser_fonts;
mod library_browser_guide;
mod library_browser_index;
mod library_browser_items;
mod library_browser_places;
mod library_browser_query;
mod library_browser_sets;
mod library_browser_sets_text;
mod library_browser_tables;
pub mod library_browser_text;
mod library_browser_why;
pub mod library_index;
pub mod library_index_text;
pub mod library_online;
mod library_online_fonts;
mod library_online_icons;
mod library_online_templates;
pub mod library_online_text;
pub mod library_text;
pub mod library_token_text;
pub mod library_tree;
mod page_tree_rows;
mod picture_summary;
pub mod slider_curve;
pub mod slot_drop_text;
mod uniform_map;
pub use page_tree_rows::{FixtureTreeRow, PageTree, PlacedPageRow};
mod clean_up_plan;
mod clipboard_text;
mod corner_round_plan;
mod lasso_line;
mod lasso_polygon;
mod layer_text;
mod linked_clone;
mod marquee;
pub mod membership_return_text;
pub mod membership_text;
mod mirror;
mod mirror_text;
mod modifiers;
mod move_entry;
mod node_copy;
mod node_divide_plan;
mod node_keep_shape_delete;
mod node_lasso;
#[cfg(test)]
mod node_lasso_tool_tests;
mod node_marquee;
mod node_nudge;
mod node_position;
mod node_tab;
mod node_tool;
mod nudge;
mod object_bounds;
mod object_history_text;
mod object_selection;
mod offset_drag;
mod offset_entry;
mod offset_plan;
mod offset_primitive;
mod oriented_box;
mod page_membership;
pub mod pairing_text;
mod panel_content;
mod panel_tabs;
mod param_edit;
mod param_entry;
mod param_handles;
mod paste_rank;
mod paste_source;
mod path_reduce_plan;
mod path_simplify_plan;
mod pattern_cache;
mod pattern_draw;
mod pattern_fields;
mod pattern_output;
mod pen_constraint;
mod pen_entry;
mod pen_entry_text;
mod pen_sample;
mod pen_target;
mod preferences;
mod reverse_plan;
mod small_paths;
pub use evaluate_path::{
    EvaluatePathError, SPIRO_TOLERANCE, evaluate_bspline_nodes, evaluate_object, evaluate_path,
    evaluate_spiro_nodes, solve_spiro_nodes, spiro_shape_nodes, stretch,
};

mod blob_merge;
mod pen_tool;
mod pencil_brush;
mod pencil_edit;
mod pencil_pressure;
mod pencil_tool;
mod scribble;
mod segment_erase;
mod shape_builder;
pub use page_membership::{PageMembership, Reach, page_contents, page_contents_with_artwork};
mod edit_context;
mod edit_context_text;
mod step_scope;
pub use controller_warnings::controller_warnings;
pub use edit_context::{
    ActivePage, ContextKind, ContextPages, DoubleClickTarget, Home, Scope, double_click_target,
    in_context, scope,
};
pub use edit_context_text::{
    NO_DRAWING_PAGE_NOTICE, OutsideHomes, home_row_line, not_editable_notice, out_of_context_line,
    out_of_context_suffix,
};
pub use send_button::{
    SendButton, SendCause, SendLink, SendMachine, connector_speaks, send_button, send_starts,
};
pub use step_scope::{EDIT_STEPS, FREE_STEPS, MOVE_STEPS, StepScope, step_scope};
mod centre_lines_plan;
mod controller_warnings;
mod fuse_plan;
mod kernel_operands;
mod palette_foreign;
/// The `.gpl` text of one palette (`0022` slice 2, ADR 54aq).
pub mod palette_gpl;
mod palette_import;
/// The palettes the extensions provide, as records (`0022` R8, ADR r5pn).
pub mod palette_provided;
/// The text of one palette record and of the active-palette choice file (`0022`, ADR 54aq).
pub mod palette_record;
/// The palette store text and the migration of the format 1 records (`0022` R1, ADR 1v1w).
pub mod palette_store;
mod palette_sync;
/// The maker's palettes on this device (`0022`, ADR 54aq).
pub mod palettes;
pub mod pen_window_place;
mod placement_view;
mod poly_star_tool;
pub mod presence;
/// The maker's generator presets on this device (ADR 0105, `0151` slice 3).
pub mod preset_library;
/// The text of one generator preset record (ADR 0105).
pub mod preset_record;
/// The values a generator preset holds and gives (ADR 0105 decisions 2 and 3).
pub mod preset_values;
mod preview_faces;
mod preview_sample;
pub mod recovery_code_text;
mod recovery_prune;
mod recovery_record;
mod recovery_schedule;
mod recovery_text;
mod rectangle_tool;
mod reference_point;
mod resize_direction;
mod ruler;
mod segment_bend;
mod segment_box;
mod select_bar;
mod select_bar_arc;
mod select_tool;
mod selection;
mod selection_kind;
mod send_button;
mod shape_arc_edit;
mod shape_arc_text;
mod shape_knobs;
mod shape_placement;
mod shape_random_edit;
mod shape_rounded_edit;
mod shape_tool_common;
pub mod share_text;
pub mod sharing_text;
mod skew_entry;
mod skew_math;
mod snapping;
mod speed_pressure;
mod split;
mod stack_plan;
pub mod start_here_text;
pub mod start_over_text;
mod stroke_area;
mod stroke_to_path_plan;
mod style_edit;
mod style_entry;
mod style_panel;
mod style_scope;
mod svg_export;
mod svg_export_gradient;
mod svg_export_leaf;
mod svg_export_marks;
mod svg_export_notices;
mod svg_export_parts;
mod svg_export_pattern;
mod svg_export_pens;
mod svg_export_shapes;
mod svg_export_sketch;
mod svg_export_text;
mod svg_font_match;
mod svg_import;
mod svg_import_arcs;
mod svg_import_clip;
mod svg_import_faces;
mod svg_import_gradient;
mod svg_import_images;
mod svg_import_match;
mod svg_import_pages;
mod svg_import_shadow;
mod svg_import_shapes;
mod svg_import_style;
mod svg_import_text;
mod svg_text;
mod svg_text_align;
mod svg_text_flow;
mod svg_text_glyphs;
mod svg_text_layout;
mod svg_thread;
mod text_box;
mod text_caret;
mod text_convert;
mod text_edit;
mod text_edit_chars;
mod text_layout;
mod text_layout_fields;
mod text_on_path;
mod text_path_caret;
mod text_path_edit;
mod text_recognise_job;
mod text_recognise_plan;
pub mod tiling;
mod trace_adapter;
mod trace_fit;
mod trace_fit_guess;
mod trace_fit_turn;
mod trace_lasso_edit;
mod trace_mask;
mod trace_part_settings;
mod trace_parts;
mod trace_plan;
mod trace_region;
mod trace_region_edit;
mod trace_region_raster;
mod trace_text_notice;
mod trace_words;
mod transform_commit;
mod transform_drag;
mod transform_entry;
mod transform_handle_layout;
mod transform_math;
mod transform_primitive;
mod undo_stack;
mod units;
mod value_scale;
mod viewport;
mod weld_plan;
pub mod window_bridge;
pub mod workspace_rows;
pub mod workspace_share_text;
pub mod workspace_text;
pub mod workspace_tree_text;
mod yielded_handles;

pub use advanced_changed::advanced_changed;
pub use align_commit::{
    AlignInput, AlignOutcome, AlignReference, BoxedUnits, align_page, align_reference,
    align_selection, distribute_page, distribute_reference, distribute_selection, page_object_ids,
    page_object_ids_with_artwork, unit_boxes, unit_boxes_with_artwork,
};
pub use align_labels::distribute_commit_label;
pub use align_plan::{
    AlignAxis, AlignBox, AlignCommand, DistributeMode, align_translations,
    distribute_on_frame_translations, distribute_translations,
};
pub use anchor_id_minter::AnchorIdMinter;
pub use angle_snap::{MAX_SKEW_SNAP_DEG, snap_angle, snap_skew_angle};
pub use bar_length::{BarLength, format_bar_length, parse_bar_length};
pub use boolean::{
    BooleanAvailability, BooleanOp, BooleanPlan, BooleanRefusal, boolean_availability,
    plan_boolean, plan_boolean_grouped,
};
pub use boolean_groups::{UnitDifferencePlan, plan_difference_on_units};
pub use break_apart::{
    BREAK_APART_COMMIT_LABEL, BreakApartPlan, BreakApartRefusal, plan_break_apart,
};
pub use centre_lines_plan::{
    CENTRE_LINES_COMMIT_LABEL, CENTRE_LINES_NODE_LIMIT, CentreDrawing, CentreLinesRefusal,
    CentreSubject, CentreSubjects, INNER_AREA_COLOR, centre_line_subjects, centre_lines_available,
    centre_lines_drawing,
};
pub use clone_colours::spread_colours;
pub use clone_marks::{
    CloneMarks, EdgeChip, MarkForm, MarkFrame, MarkRect, MarkRole, MarkTag, MarkTrace, clone_marks,
};
pub use clone_panel::{
    CloneBlock, OverrideState, clone_block, followers_of, object_name, overrides_line,
    overrides_words, select_clones, select_originals, select_root_originals,
};
pub use close_path::{
    ClosableCounts, ClosePlan, CloseTarget, closable_counts, close_path_set, plan_close_paths,
};
pub use closing_join::{JoinType, resolve_closing_node};
pub use colour_cmyk::{
    CmykProfile, CmykProfileError, MAX_CMYK_PROFILE_BYTES, plain_cmyk, plain_rgb,
};
pub use colour_hsv::{Hsv, hsv_to_rgb, rgb_to_hsv};
pub use colour_models::{
    ColourModel, Field, FieldText, ModelMemory, colour_of, field_text, fields_of,
};
pub use colour_pick::{
    ImagePixelLookup, ImagePixels, PaintTarget, PickedColour, pick_colour, pick_colour_with_artwork,
};
pub use combine::{
    COMBINE_COMMIT_LABEL, CombinePlan, CombineRefusal, PathAvailability, path_availability,
    plan_combine,
};
pub use conversion::{build_primitive_conversions, primitive_as_path};
pub use curvyo_geometry_core::{PATTERN_MAX_PIECES, PATTERN_NOTE_PIECES, PatternError};
pub use curvyo_svg_core::SvgDrawing;
pub use cut::{CUT_COMMIT_LABEL, CutPlan, CutRefusal, MAX_CUT_PIECES, plan_cut};
pub use cuttable::{
    CUTTABLE_CHECK_VERSION, CUTTABLE_SIZE_MM, CUTTABLE_WORD, FontChecks, cuttable_pieces,
    union_pieces,
};
pub use dash_text::{MAX_DASH_NUMBER, MAX_DASH_NUMBERS, dash_text, parse_dash_text};
pub use display_unit_text::{
    content_too_large_message, document_side_message, format_cursor, format_field_length,
    format_size, format_status_length, parse_document_side, parse_length,
};
pub use document_fit::fit_document_to_content;
pub use document_presets_view::{
    PresetEntry, PresetGroupView, PresetsView, orientation_swap, preset_pick_size, presets_view,
};
pub use ellipse_tool::EllipseTool;
pub mod content_problems;
pub mod instance;
pub mod instance_handles;
mod instance_notice;
pub mod instance_preview;
mod instance_resize;
mod instance_scale;
pub mod instance_sketch;
pub mod instance_sketch_handles;
mod instance_sketch_view;
pub mod instance_source;
mod instance_switch;
mod instance_value;
mod instance_view;
pub mod instance_warnings;
pub mod path_box_marks;
pub mod series;
pub mod sketch_dimension_geometry;
pub use axis_lock::Axis;
pub use blob_merge::{BLOB_OVERLAP_MM2, BlobMerge, blob_merge, is_blob_shape};
pub use clean_up_plan::{CleanUpPlan, clean_up_applies, plan_clean_up};
pub use clip::{
    ClipAvailability, ClipMask, NOT_A_CLIP_NOTICE, SetClipNote, clip_area_of, clip_availability,
    clip_follows_geometry, clip_groups_refusal_notice, clip_outlines, pieces_box, pieces_path,
    visible_pieces,
};
pub use clip_visible::{GroupVisible, LeafBox, VisibleMember};
pub use clipboard_text::{
    CLIPBOARD_NOTHING_SELECTED_NOTICE, COPY_NOTHING_ON_CLIPBOARD_NOTICE, PASTE_FAILED_NOTICE,
    PASTE_TOO_BIG_NOTICE, READ_ONLY_GROUP_PASTE_NOTICE, SkippedBy, all_skipped_notice,
    clipboard_skipped_notice, copied_announcement, duplicated_announcement, pasted_announcement,
    target_refusal_notice,
};
pub use clipboard_text::{
    NEW_PATH_PASTED_ANNOUNCEMENT, NODE_COPY_NEED_TWO_NOTICE, NODE_COPY_UNSUPPORTED_NOTICE,
    nodes_copied_announcement, nodes_pasted_announcement, single_nodes_notice,
};
pub use corner_round_plan::{
    CORNER_RADIUS_RANGE_MM, DEFAULT_CORNER_RADIUS_MM, RoundCornersPlan, corner_nodes_selected,
    plan_round_corners,
};
/// The Trace tool's settings schema (criterion 6), passed through for the host.
pub use edge_pan::{
    EDGE_PAN_BAND_PX, EDGE_PAN_MAX_FRAMES, EDGE_PAN_MAX_PX_PER_FRAME, edge_pan_delta,
};
pub use extensions::{
    ExtensionSettings, active_extension_settings, generate_object, manifest, manifests, notice,
    set_active_extension_settings,
};
pub use face_style_pick::{
    Greyed, Pressed, StyleButton, StyleButtons, StylePress, WEIGHT_STEPS, family_target,
    family_tile, italic_target, press_italic, press_weight, style_buttons, weight_target,
};
pub use family_key::family_key;
pub use file_chords::{
    FileCommand, Platform, chord_label, command_tooltip, file_chord, is_import_chord,
};
pub use flatten_command::{FLATTEN_COMMIT_LABEL, plan_flatten};
pub use flip::{FlipAxis, FlipOutcome, flip_selection};
pub use font_library::{
    ALL_ID, BuiltInTag, CheckResult, FAVOURITES_ID, FamilyFacts, FontLibrary, MAX_LIST_KEYS,
    MAX_OWN_TAGS, MAX_TAG_NAME_CHARS, MemberSource, Membership, Override, TagEntry, TagNameError,
    automatic, check_tag_name,
};
pub use font_library_file::{
    FONT_LIBRARY_FORMAT, FontLibraryFileError, MAX_FONT_LIBRARY_BYTES, read_font_library,
    write_font_library,
};
pub use font_library_sync::FontMeta;
pub use font_match::{FaceMatch, FontBlock, ListedFace, match_face};
pub use format_form::{
    FieldError, FormDraft, FormField, FormPrefill, add_prefill, check_format_form, edit_prefill,
    field_error, import_refusal,
};
pub use format_list_view::{FormatGroupView, FormatListView, FormatRowView, format_list_view};
pub use fracture::{FRACTURE_COMMIT_LABEL, plan_fracture};
pub use fuse_plan::{
    FUSE_BRIDGES_PER_ISLAND, FUSE_COMMIT_LABEL, FUSE_MAX_BRIDGES, FUSE_REACH_MM, FUSE_WIDTH_MM,
    FieldRange, FuseMode, FusePlan, FuseRefusal, FuseSettings, plan_fuse,
};
pub use glyph_table::{GlyphGroup, GlyphTable, MAX_GLYPH_QUERY_CHARS, NO_BLOCK, glyph_table};
pub use gradient_drag::GradientDragStart;
pub use gradient_handles::{
    GRADIENT_END_HIT_PX, GRADIENT_LINE_HIT_PX, GRADIENT_STOP_HIT_PX, GradientHandle,
    GradientLayout, gradient_layout,
};
pub use gradient_panel::{GradientPanel, GradientStopRow, gradient_panel, takes_gradient};
pub use grid::{
    GridCandidate, GridFeature, GridLayout, GridLine, GridSnapInput, HeldGrid, grid_layout,
    snap_to_grid,
};
pub use grid_arrange::{arrange_selection_in_grid, grid_translations};
pub use group_box::{
    GroupBoxShape, GroupSelection, group_handles, hit_group_handle, is_drawn_group_handle,
};
pub use group_entry::GroupEntry;
pub use grouping::{
    GroupingAvailability, TOO_DEEP_NOTICE, context_announcement, grouping_availability,
    groups_refusal_notice, selection_announcement,
};
pub use history_branch_text::{
    BRANCH_STATUS_WORD, branch_header_text, branch_lane_name, cloned_notice, more_branches_text,
    went_to_notice,
};
pub use history_lanes::{
    BranchSpan, DRAWN_BRANCHES, Edge, HistoryItem, LineStyle, ListLayout, MAX_LANE, RowLook,
    Segment,
};
pub use history_names::{
    OPERATION_NAMES, RESERVED_LABELS, UNKNOWN_OPERATION_NAME, known_operation_name, operation_name,
};
pub use history_notice::{
    FINISH_PEN_FIRST, NOTHING_FROM_ORIGINAL, OBJECT_TOOL_NOTICE, SELECT_ONE_OBJECT, nothing_notice,
    object_nothing_notice, object_restore_notice, objects_summary, restore_notice, summary_shapes,
};
pub use hit_test::{Hit, hit_test};
pub use hit_test_object::{hit_test_object, hit_test_objects, hit_test_objects_along};
pub use image_adjust_ai::{
    CHECKSUM_TEXT, HOST_UNREACHABLE_TEXT, OUT_OF_DATE_TEXT, STORED_RESULTS_WARN_BYTES,
    WITHDRAWN_TEXT, budget_line, consent_line, downloading_line, megabytes, not_downloaded_line,
    paused_line, ready_line, remove_result, result_refusal, run_label, running_line, storage_line,
    store_result, stored_line, upscale_line,
};
pub use image_adjust_auto::{is_at_start, is_default_adjustments, laser_auto_start};
pub use image_adjust_copy::CopiedAdjustments;
pub use image_adjust_edit::{
    CURVE_ORDER_TEXT, LEVELS_ORDER_TEXT, PICK_INTERVAL_UM, STRENGTH_RANGE_TEXT, add_step,
    add_step_with, crop_range, crop_range_text, edit_field, make_editable, make_editable_notice,
    move_step, move_step_to, pick_preset, pick_preset_for, remove_step, set_dither, set_enabled,
    set_strength, stretch_levels,
};
pub use image_adjust_points::{
    add_curve_point, move_curve_point, remove_curve_point, set_channel_mix, straighten_curve,
};
pub use image_adjust_toggle::{
    background_toggle_pressed, background_toggle_row, set_background_toggle,
};
pub use image_clipboard_text::{
    COPY_NEEDS_NEWER_BROWSER_NOTICE, COPYING_NOTICE, LINK_DROP_NOTICE, NOTHING_TO_PASTE_NOTICE,
    PASTING_NOTICE, copy_failed_notice,
};
pub use image_import::{PlannedImage, plan_image_import};
pub use image_import_text::{
    ANIMATED_NOTICE, BAD_ASSET_NOTICE, DAMAGED_IMAGE_NOTICE, IMAGE_COMMAND_REFUSAL,
    OUT_OF_MEMORY_NOTICE, REDUCED_NOTICE, UNSUPPORTED_FILE_NOTICE, batch_failures_notice,
    failure_notice, failure_reason, fit_notice, image_display_name, importing_notice,
    project_full_reason, size_notice, skipped_notice, truncated_notice,
};
pub use image_placement::{ImagePlacement, ImageTarget, STAGGER_MM, natural_size_mm, place_image};
pub use layer_move::{Reorder, move_refusal_text, reorder_plans, unchanged_text};
pub use layer_rows::{
    Cause, Container, Expansion, FixtureLine, Flags, LayerRow, LayerRows, RowFacts, RowKind,
    RowMark, dimension_row_name, percent, shown_names,
};
pub use layer_text::{
    DUPLICATE_FAILED_NOTICE, NothingToSelect, OpacityTarget, delete_locked_layer_notice,
    deleted_layer_notice, draw_refused_notice, inherited_lines, locked_object_notice,
    moved_announcement, nothing_to_select_notice, objects_count_text, opacity_caption,
    row_accessible_name, row_refusal, row_state_line,
};
pub use lbrn2_import::{
    Lbrn2Import, Lbrn2Machine, Lbrn2Operation, lbrn2_import, lbrn2_refusal_text, shift_nodes,
};
pub use lbrn2_text::lbrn2_faces_needed;
pub use linked_clone::{
    LinkedClonePlan, MAX_REFUSAL_OUTLINES, linked_clone_shown, plan_linked_clone,
};
pub use marquee::{MarqueeMode, objects_in_marquee, units_in_marquee};
pub use mirror_text::{mirror_line, signed_size_text, zero_recovery_notice};
pub use modifiers::Modifiers;
pub use move_entry::MoveEntry;
pub use node_copy::{CopiedNode, NodeCopy, NodeCopyTake, take_node_copy};
pub use node_divide_plan::{DIVIDE_PARTS_RANGE, DividePlan, divide_segment_count, plan_divide};
pub use node_keep_shape_delete::{KEEP_SHAPE_NOTICE_MM, KeepShapeDelete, plan_keep_shape_delete};
pub use node_lasso::{NodeLasso, anchors_in_lasso};
pub use node_marquee::{
    NodeMarquee, anchors_in_box, editing_set_anchors, node_marquee_legend_text,
    nodes_selected_announcement, objects_lasso_legend_text,
};
pub use node_nudge::{NodeNudge, node_nudge, node_positions, nudge_nodes};
pub use node_position::{
    Axis as NodeAxis, TypedPosition, shown as shown_node_position,
    shown_texts as node_position_texts, type_position,
};
pub use node_tab::{TabStep, tab_step};
pub use node_tool::{
    HitTolerances, JoinBlock, LiveNodeDrag, LiveNodeMove, NodeSplitOutcome, NodeTool,
    NodeToolbarState, PointerDownOutcome as NodePointerDownOutcome,
    PointerUpOutcome as NodePointerUpOutcome,
};
pub use nudge::{
    Arrow, CONTINUATION_WINDOW_MS, NudgeEvent, NudgeOutcome, NudgeRun, nudge, nudge_with_artwork,
    selection_centre, selection_centre_with_artwork,
};
pub use object_bounds::{
    content_bounds, object_bounds, object_bounds_with_artwork, object_outline_bounds,
    try_object_outline_bounds,
};
pub use object_history_text::{object_row_name, object_row_summary};
pub use object_selection::{ObjectSelection, SelectionCombine};
pub use offset_drag::{
    CORNER_SIGNS, HANDLE_HIT_RADIUS_PX, drag_distance, handle_positions, offset_box, snap_distance,
};
pub use offset_entry::{
    OFFSET_DEFAULT_MM, OFFSET_MAX_MM, OFFSET_MIN_MM, OffsetDirection, OffsetJoin,
    OffsetResultChoice, OffsetRole, OffsetSide, OffsetSides, OffsetValues, next_offset_join,
    offset_direction_from_code, offset_join_from_code, offset_result_from_code,
};
pub use offset_plan::{
    OffsetItem, OffsetPlan, OffsetRefusal, OffsetRequest, OffsetShape, offset_operands, plan_offset,
};
pub use oriented_box::{OrientedBox, oriented_bounds, oriented_bounds_with_artwork};
pub use panel_content::{PanelContent, panel_body};
pub use panel_tabs::{
    PanelTab, PanelTabEntry, PanelTabs, StyleBlocker, output_tabs, tab_entries, tab_entries_for,
};
pub use param_edit::{
    MAX_INNER_RATIO, MIN_INNER_RATIO, ParamValue, apply_param, clamped_ratio, commit_param_batch,
    value_from_pointer,
};
pub use param_entry::ParamEntry;
pub use param_handles::{
    Corner, HandleTiers, KNOB_DIAMETER_PX, KNOB_INSET_PX, KNOB_PITCH_PX, PARAM_HIT_PX,
    PARAM_MIN_SIDE_PX, ParamHandle, centre_drawn, corner_local_position, handle_tiers, knob_rho,
    param_handles, radius_gain, radius_travel,
};
pub use paste_rank::{PasteRank, paste_rank};
pub use paste_source::{COPY_MARKER_PREFIX, PasteSource, is_copy_marker, pick_paste_source};
pub use path_reduce_plan::{ReducePlan, amount_for_nodes, floor_nodes, removals_for};
pub use path_simplify_plan::{SimplifyInput, SimplifyPlan};
pub use pattern_cache::{PatternCache, PatternState};
pub use pattern_fields::{PatternField, PatternFieldView};
pub use pattern_output::{
    PATTERN_TOLERANCE, PatternSubject, object_pattern_pieces, pattern_convert_plan,
    pattern_subject, piece_style,
};
pub use pen_constraint::constrain_segment;
pub use pen_entry::{LengthNotPositive, PenEntry, PenEntryField, PenEntryNotice, PenEntryPlaced};
pub use pen_entry_text::{
    PEN_ENTRY_GROUP_NAME, PEN_ENTRY_LENGTH_NOT_POSITIVE, PEN_ENTRY_OPENED_SENTENCE,
    pen_entry_added_sentence, pen_entry_label, pen_entry_name, pen_entry_notice, pen_entry_suffix,
};
pub use pen_sample::{
    PEN_BATCH_LIMIT, PEN_SAMPLE_STRIDE, PenBatch, PenBatcher, PenEnd, PenPhase, PenSample,
    Pressure, RawKind, RawPenEvent, RawSource, Tilt, TimeUnwrap, event_age_ms,
};
pub use pen_target::{EndNode, EndNodeIndex, PenTarget, continuation_of, pen_target};
pub use pen_tool::{
    ClosingPreview, Continuation, PenMode, PenTool, PointerUpOutcome as PenPointerUpOutcome,
    PressAction,
};
pub use pencil_brush::{Brush, BrushOutlineError, DrawProfile, brush_outlines};
pub use pencil_edit::{
    CLOSE_RUN_MM, ContinuePlan, DIRECTION_RUN_MM, EditReach, LinePoint, RedrawPlan,
    SMOOTH_JOIN_DEGREES, StrokeStart, classify_start, closes, end_direction, fitted_anchor,
    near_line, path_length, plan_continue, plan_redraw, replaced_stretch, smooth_join,
    stretch_points,
};
pub use pencil_pressure::{
    PencilWidths, PressureCurve, is_usable_pressure, smooth_pressures, smoothed_at,
};
pub use pencil_tool::{
    DEFAULT_NIB_ANGLE_DEGREES, DEFAULT_PENCIL_SMOOTHING_MM, HOLD_CANCEL_RADII, HOLD_GRACE,
    HOLD_RADIUS_PX, HOLD_RING_MIN, HoldStep, HoldWatch, MIN_STROKE_LENGTH_MM, MIN_STROKE_SAMPLES,
    PencilOutcome, PencilSettings, PencilStroke, PencilTool, WidthSource,
};
pub use picture_summary::{SummaryFacts, SummaryOwner, picture_summary};
pub use placement_view::{
    placed_bounds, placed_bounds_with_artwork, placement_map, placement_members,
    placement_members_with_artwork,
};
pub use poly_star_tool::{PolyStarMode, PolyStarSettings, PolygonStarTool};
pub use preferences::{PREFERENCES_FORMAT, Preferences};
pub use preview_faces::{PREVIEW_FACE_BUDGET, PreviewFaces};
pub use preview_sample::{MAX_SAMPLE_CHARS, sample_line};
pub use rectangle_tool::RectangleTool;
pub use reference_point::{
    MARKS_MIN_SIDE_PX, ReferencePoint, hit_mark, mark_hit_radius_px, marks_are_shown,
    shorter_side_px, visible_marks,
};
pub use resize_direction::ResizeDirection;
pub use reverse_plan::{ReversePlan, reverse_plan};
pub use ruler::{
    RulerAxis, RulerDirection, RulerLabel, RulerLayout, RulerMajor, ruler_layout, ruler_layout_in,
};
pub use scribble::{
    SCRIBBLE_LEG_HITS, SCRIBBLE_MAX_OBJECTS, SCRIBBLE_REVERSALS, ScribbleLegs, scribble_hits,
    scribble_legs,
};
pub use segment_bend::{BendResolution, segment_is_bendable};
pub use segment_erase::{ErasePiece, EraseTarget, Removal, erase_target, segment_cuttable};
pub use select_bar::{
    BarPreview, BarValue, ObjectKind, SelectBarState, ids_of_kind, only_dimensions,
    select_bar_state,
};
pub use select_bar_arc::{
    CurveBarState, EllipseBarState, GreyReason, RandomizedBarState, RoundedBarState,
};
pub use select_tool::{
    EntryKey, GestureKind, GestureShape, KeyEntryRefusal, LiveEdit, LiveGesture, MoveEntryMode,
    MoveResolution, PressTarget, SelectDoubleClickOutcome, SelectPointerDownOutcome, SelectTool,
    TransformHandleTolerances, classify_press, classify_press_with_artwork, double_click,
    double_click_in, entry_anchor,
};
pub use selection::NodeSelection;
pub use selection_kind::{object_kind_code, selection_kind_codes};
pub use shape_arc_edit::{
    ARC_SEAM, ArcEnd, arc_angle_from_pointer, arc_capable, curve_capable, curve_from_pointer,
};
pub use shape_arc_text::{
    arc_announcement, arc_readout, curve_announcement, curve_readout, randomized_announcement,
    rounded_announcement, rounded_readout,
};
pub use shape_builder::{BuiltShape, build_shape};
pub use shape_placement::{
    CANCELLED_SENTENCE, Placed, PlacementError, PlacementField, PlacementKind, PlacementNoun,
    ShapePlacement, field_label, field_name, field_suffix, message as placement_message,
    placed_sentence,
};
pub use shape_random_edit::{randomized_capable, with_randomized};
pub use shape_rounded_edit::{
    rounded_capable, rounded_drawn, rounded_from_drag, rounded_from_drag_to,
    rounded_handle_position, rounded_snap_window, rounded_unit_mm, with_rounded,
};
pub use shape_tool_common::{CreateOutcome, CreatePreview};
pub use skew_entry::SkewEntry;
pub use skew_math::{SkewFrame, skew_angle, skew_factor, skew_frame};
pub use small_paths::{SmallPathPlan, SmallPaths};
pub use snapping::{
    AxisProbe, HeldSnap, MarkerLine, PAGE_FRACTIONS, SnapCurve, SnapExclusions, SnapMarker,
    SnapProbe, SnapResult, SnapSettings, SnapState, SnapTarget, SnapTargets, TargetAxis,
    TargetKind, grid_snap_nodes, resolve, resolve_along, resolve_probe_along, resolve_with_grid,
};
pub use speed_pressure::{ZERO_PRESSURE_SPEED_MM_PER_S, speed_pressure_at};
pub use split::{SPLIT_COMMIT_LABEL, SplitPlan, SplitRefusal, plan_split};
pub use stack_plan::{MAX_STACK_PIECES, StackPlan, StackRefusal};
pub use stitch_font_check::{StitchFontCheck, check_stitch_font};
pub use stroke_area::{StrokeAreaError, stroke_area};
pub use stroke_to_path_plan::{
    StrokeToPathPlan, StrokeToPathRefusal, draws_stroke, plan_stroke_to_path,
    plan_stroke_to_path_with_artwork, stroke_to_path_available,
};
pub use style_edit::StyleEditor;
pub use style_entry::{
    HexColour, MAX_STROKE_WIDTH_MM, MarkerSlot, StyleEntryError, StyleField, cap_from_name,
    hex_text, join_from_name, marker_place_from_name, marker_shape_from_name, opacity_from_percent,
    parse_hex, parse_marker_count, parse_opacity_percent, parse_stroke_width,
};
pub use style_panel::{
    DashChoice, DashShown, FillPanel, MarkersPanel, Rgba, StrokePanel, StylePanelState,
    style_panel_state,
};
pub use style_scope::{
    StyleScope, StyleTool, is_single_line_text, object_kind_name, owns_style, skipped_clones,
    skipped_single_line_texts, style_scope, style_scope_in,
};
pub use svg_export::{
    ExportScope, SvgExportOptions, SvgExportOutcome, SvgExportUnsupportedPath, svg_export,
    svg_export_of, svg_export_of_with_artwork,
};
pub use svg_export_notices::{
    NOTHING_SELECTED_NOTICE, SVG_EXPORT_BUSY_OBJECTS, svg_export_busy_notice, svg_export_name,
    svg_export_notice, svg_export_notice_ms,
};
pub use svg_font_match::{GENERIC_CURSIVE, GENERIC_SANS, GENERIC_SERIF, SvgFace, svg_face};
pub use svg_import::{
    SvgImport, SvgPlacement, import_svg_bytes, read_svg_drawing, svg_import, svg_page,
};
pub use svg_import_faces::{SvgFaceNeeds, substitute_face, svg_faces_needed};
pub use svg_import_gradient::gradient_loss_lines;
pub use svg_import_text::{
    FileKind, NEITHER_PROJECT_NOR_SVG, file_kind, import_layer_name, nothing_imported_notice,
    notice_file_name, svg_busy_notice, svg_refusal_text,
};
pub use svg_text_glyphs::{SvgTextGlyphs, svg_text_glyphs};
pub use svg_text_layout::ImportFaces;
pub use text_box::{line_box_contains, line_box_corners, on_path_boxes};
pub use text_caret::{TextEditGeometry, edit_geometry, nearest_boundary};
pub use text_convert::{
    TextRefusal, area_refusal, build_text_conversions, text_path, texts_as_paths, texts_refusal,
};
pub use text_edit::{CaretMove, EditTarget, Finished, InputOutcome, TextEdit, TextInput};
pub use text_layout::{kept_placement, lay_out, layout_options, realigned_placement, text_layout};
pub use text_layout_fields::{
    LayoutChange, LayoutField, LayoutFieldView, LayoutSubject, field_view, parse_field_text,
    set_field, stepped, value_at,
};
pub use text_on_path::{PathPlacement, lay_out_on_path, measure_of};
pub use text_path_caret::{edit_geometry_on_path, nearest_boundary_on_path};
pub use text_path_edit::{
    default_position, dragged_values, ellipse_degrees, ellipse_point, handle_points,
    nearest_outline, nudged_values, position_at_degrees, projected_values, release_placement,
    rotated_position, shift_along, slid_values, snap_stops, stored_vertical_layout,
};
pub use text_recognise_job::{
    AcceptedLine, FaceState, FaceTier, JobStep, NearestFound, RecogniseJob, TIER_CAP, Tiers,
    recognise_tiers,
};
pub use text_recognise_plan::{
    RecogniseSubjects, RecogniseWrite, RecognisedText, plan_recognise_write, recognise_available,
    recognise_subjects,
};
pub use trace_adapter::read_trace_wire;
pub use trace_fit::{
    FIT_PIXEL, FallbackFace, FitLine, FitResult, FitText, STROKE_SCORE, STROKE_SURE_EVERY,
    STROKE_THIN_PX, STROKE_THIN_SHARE, TOLERANCE_PX, TOLERANCE_SHARE, TraceFit, line_tolerance,
};
pub use trace_lasso_edit::{
    LassoDraft, PxCorner, finished as finished_trace_lasso,
    lasso_corner_at as trace_lasso_corner_at, lasso_from_unit as trace_lasso_from_unit,
    lasso_hit as trace_lasso_hit, lasso_to_unit as trace_lasso_to_unit,
    moved_lasso as moved_trace_lasso, with_lasso_corner as with_trace_lasso_corner,
};
pub use trace_mask::{part_operands, part_region, region_operand, region_outline_mm, unit_to_mm};
pub use trace_part_settings::{read_part_settings, without_picked_colours, written_part_settings};
pub use trace_parts::{TracePartArea, TracePartClip, join_trace_parts, trace_part_clips};
pub use trace_plan::{
    TraceColour, TracePlan, TraceTarget, plan_trace, trace_colour_name, trace_colour_style,
    trace_group_name, trace_style,
};
pub use trace_region::{RegionOperand, TraceRegion, TraceRegionError, unclipped_notice};
pub use trace_region_edit::{
    Handle as TraceRegionHandle, PxRect, drawn as drawn_trace_rect,
    handle_at as trace_rect_handle_at, moved as moved_trace_rect, rect_at as trace_rect_at,
    resized as resized_trace_rect,
};
pub use trace_region_raster::{TraceRegionDefaults, trace_region_defaults};
pub use trace_text_notice::{TEXT_FAILED_NOTICE, WarnedText, traced_text_warning};
pub use transform_drag::{
    CornerLinking, CornerRadiusScaling, ParamDragInfo, ScaleModes, StrokeScaling,
};
pub use transform_entry::{
    EntryField, EntryKind, EntryOutcome, InvalidReason, TransformEntry, format_degrees, format_mm,
    parse_entry_number,
};
pub use transform_handle_layout::{
    ALL_EIGHT, EditHandle, HandleSpec, Side, hit_transform_handle, is_corner, is_drawn_handle,
    resize_cursor_angle_degrees, resize_handle_local_position, skew_cursor_angle_degrees,
    transform_handles,
};
pub use transform_math::{
    ExtentSigns, RECOVERED_EXTENT_MM, ResizedBox, ZERO_EXTENT_MM, ZeroRecovery, opposite_direction,
    resize_anchor_local_position, resize_local_box, resize_local_box_with_prior,
    rotate_delta_angle, rotate_delta_for, rotate_pivot, scaled_and_floored, scales_unevenly,
    stroke_or_radius_factor,
};
pub use undo_stack::{SelectionSnapshot, Target as UndoTarget, UndoStack};
pub use uniform_map::map_uniform;
pub use units::{SelectedUnit, Units};
pub use value_scale::{FieldShown, Grid, ValueField, ValueScale};
pub use viewport::{
    DOCUMENT_INSET_PX, PX_PER_MM_AT_100, REVEAL_MARGIN_PX, SavedView, ScreenPx, Viewport, Zoom,
    reveal_pan,
};
pub use weld_plan::{
    WELD_COMMIT_LABEL, WeldAvailability, WeldPlan, WeldRefusal, plan_weld, weld_availability,
};
pub use yielded_handles::YieldedHandles;

mod pages;
pub use pages::PageViewState;

mod sketch;
pub use sketch::{
    SKETCH_EDGE_PICK_PX, SKETCH_POINT_PICK_PX, SketchHit, sketch_handle_hit, sketch_hit,
    sketch_hits, sketch_pick_order, sketch_snap_points,
};

mod sketch_actions;
pub use sketch_actions::{
    SKETCH_ACTIONS, SKETCH_AXIS_X, SKETCH_AXIS_Y, sketch_axis, sketch_relation, sketch_relations,
    sketch_symmetric_about,
};

mod measure_pick;
pub use measure_pick::{MeasurePick, arc_through, measure_pick, pick_node};
mod measure_tool;
pub use measure_tool::{
    AnglePicks, CurveKind, SelectionDimension, angle_picks, angle_sector, free_pick,
    mode_label as measure_mode_label, pick_point, radius_readout, readout_lines,
    selection_dimension, selection_pick, two_point_kind,
};
mod vector_dimension;
pub use vector_dimension::{dimension_geometry, dimension_item, label_point, place_at};
mod dimension_text;
pub use dimension_text::{
    VECTOR_DECIMALS, dimension_speech, dimension_text, length_text, trimmed as trimmed_number,
};
mod dimension_layout;
pub use dimension_layout::{
    DimensionArrow, DimensionGeometry, DimensionItem, DimensionMarks, layout_dimensions,
};

mod sketch_symbol_layout;
pub use sketch_symbol_layout::{
    MoreBadge, SymbolAnchor, SymbolItem, SymbolLayout, SymbolPlacement, TextBox, layout_symbols,
    layout_symbols_around,
};

mod sketch_tool_use;
pub use sketch_tool_use::{SKETCH_RAIL_TOOLS, SketchToolUse, dimension_kind, sketch_tool_use};

mod sketch_marquee;
pub use sketch_marquee::{sketch_marquee, sketch_marquee_placed};

mod sketch_lasso;
pub use sketch_lasso::sketch_lasso;

pub use recovery_prune::{MAX_BYTES as RECOVERY_MAX_BYTES, MAX_COPIES as RECOVERY_MAX_COPIES};
pub use recovery_prune::{PruneCandidate, prune_plan};
pub use recovery_record::{
    RECOVERY_FORMAT, RecordError, RecoveryBase, RecoveryRecord, decode_record, encode_record,
};
pub use recovery_schedule::{Due, INTERVAL_MS, RecoverySchedule};
pub use recovery_text::{
    BLOCK_HEADING as RECOVERY_BLOCK_HEADING, FILE_CHANGED_LINE, LocalTime, Unrestorable,
    WriteFailure, discard_armed_label, discard_label, failure_sentence, help_line, pages_text,
    recovered_name, restore_label, row_label, row_line_two, row_name, row_subject, time_text,
};
