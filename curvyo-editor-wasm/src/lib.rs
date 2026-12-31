//! The Curvyo wasm editor facade (ADR 0001 §3): binds
//! `curvyo-document-core`, `curvyo-ui-core` and `curvyo-render-core`
//! and owns the `wgpu` device/surface and GPU submission. No editing
//! logic of its own — the private `session` module (its public surface
//! is [`Session`] and [`Tool`]) is a thin orchestration layer over the
//! three crates above, and the private `wasm_api`/`gpu` modules
//! (wasm32-only, public surface `WasmSession`) are a thin
//! `wasm-bindgen`/`wgpu` shell over it.
//!
//! `session` is plain Rust and exercised by ordinary `cargo test` on the
//! host; `wasm_api` and `gpu` only compile for `wasm32` (`Cargo.toml`
//! makes `wgpu`/`wasm-bindgen`/`web-sys` wasm32-only dependencies), so
//! this crate's gate-required `cargo build --target wasm32-unknown-
//! unknown` is what actually type-checks them — there is no browser in
//! this environment to run them in.

#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

pub mod ai_glue;
mod background_writer;
pub mod centre_lines_glue;
pub mod centre_lines_wire;
mod clipboard_glue;
mod device_group_glue;
mod font_archive_glue;
mod font_checks_glue;
mod font_file_glue;
mod font_library_glue;
mod font_preview_glue;
mod recovery_writer;
mod stitch_font_glue;
// The frame generation of `WasmSession`, plain Rust so its unit tests run on the host.
mod cloud_access;
pub mod cloud_list_glue;
#[cfg(test)]
mod cloud_list_glue_tests;
pub mod cloud_recent_glue;
#[cfg(test)]
mod cloud_recent_glue_tests;
#[cfg(any(target_arch = "wasm32", test))]
mod frame_gate;
pub mod licences;
pub mod machine_enrol;
pub mod machine_job;
pub mod machine_room;
#[cfg(test)]
mod machine_room_tests;
mod ocr_pool_glue;
mod pairing_glue;
pub mod safety_notices;
mod scan_job;
pub mod service_tasks;
mod session;
mod store_eviction_glue;
mod trace_analysis_glue;
mod trace_fit_glue;
mod trace_glue;
#[cfg(test)]
mod transport_rule_tests;
mod workspace_glue;
mod workspace_share_builder;
mod workspace_tree_glue;

#[cfg(target_arch = "wasm32")]
mod frame_phases;
#[cfg(target_arch = "wasm32")]
mod gpu;
#[cfg(target_arch = "wasm32")]
mod gpu_gradient_buffer;
#[cfg(target_arch = "wasm32")]
mod gpu_images;
#[cfg(target_arch = "wasm32")]
mod gpu_info;
#[cfg(target_arch = "wasm32")]
mod gpu_mesh3d;
#[cfg(target_arch = "wasm32")]
mod gpu_mesh3d_layout;
mod gpu_mesh3d_shader;
#[cfg(target_arch = "wasm32")]
mod gpu_panel;
#[cfg(target_arch = "wasm32")]
mod gpu_pipeline;
mod gpu_shader;
#[cfg(target_arch = "wasm32")]
mod gpu_stops;
#[cfg(any(target_arch = "wasm32", test))]
mod gpu_variant;
#[cfg(target_arch = "wasm32")]
mod gpu_vertex;
#[cfg(target_arch = "wasm32")]
mod gpu_vertex_upload;
mod recovery_restore_glue;
#[cfg(target_arch = "wasm32")]
mod wasm_account;
#[cfg(target_arch = "wasm32")]
mod wasm_account_app;
#[cfg(target_arch = "wasm32")]
mod wasm_address;
#[cfg(target_arch = "wasm32")]
mod wasm_api;
#[cfg(target_arch = "wasm32")]
mod wasm_background;
#[cfg(target_arch = "wasm32")]
mod wasm_background_writer;
#[cfg(target_arch = "wasm32")]
mod wasm_start_here;
#[cfg(target_arch = "wasm32")]
mod wasm_start_over;
pub use recovery_restore_glue::{RecoveryRestoreGlue, Stage as RestoreStage};
#[cfg(target_arch = "wasm32")]
mod wasm_backup;
#[cfg(target_arch = "wasm32")]
mod wasm_bar_length;
#[cfg(target_arch = "wasm32")]
mod wasm_boolean;
#[cfg(target_arch = "wasm32")]
mod wasm_centre_lines;
#[cfg(target_arch = "wasm32")]
mod wasm_clip;
#[cfg(target_arch = "wasm32")]
mod wasm_clone;
#[cfg(target_arch = "wasm32")]
mod wasm_cloud;
#[cfg(target_arch = "wasm32")]
mod wasm_cloud_access;
#[cfg(target_arch = "wasm32")]
mod wasm_cloud_admin;
#[cfg(target_arch = "wasm32")]
mod wasm_cloud_list;
#[cfg(target_arch = "wasm32")]
mod wasm_cloud_open_text;
#[cfg(target_arch = "wasm32")]
mod wasm_cloud_recent;
#[cfg(target_arch = "wasm32")]
mod wasm_cnc;
#[cfg(target_arch = "wasm32")]
mod wasm_cnc_panel;
#[cfg(target_arch = "wasm32")]
mod wasm_colour_model;
#[cfg(target_arch = "wasm32")]
mod wasm_combine;
#[cfg(target_arch = "wasm32")]
mod wasm_connector_cloud_text;
#[cfg(target_arch = "wasm32")]
mod wasm_connector_log;
#[cfg(target_arch = "wasm32")]
mod wasm_connector_machines;
#[cfg(target_arch = "wasm32")]
mod wasm_connector_text;
#[cfg(target_arch = "wasm32")]
mod wasm_cut;
#[cfg(target_arch = "wasm32")]
mod wasm_devices;
#[cfg(target_arch = "wasm32")]
mod wasm_devices_machines;
#[cfg(target_arch = "wasm32")]
mod wasm_devices_text;
#[cfg(target_arch = "wasm32")]
mod wasm_document;
#[cfg(target_arch = "wasm32")]
mod wasm_edit_context;
#[cfg(target_arch = "wasm32")]
mod wasm_embroidery;
#[cfg(target_arch = "wasm32")]
mod wasm_font_library;
#[cfg(target_arch = "wasm32")]
mod wasm_formats;
#[cfg(target_arch = "wasm32")]
mod wasm_fracture;
#[cfg(target_arch = "wasm32")]
mod wasm_fuse;
#[cfg(target_arch = "wasm32")]
mod wasm_generator_presets;
#[cfg(target_arch = "wasm32")]
mod wasm_generators;
#[cfg(target_arch = "wasm32")]
mod wasm_gradient;
#[cfg(target_arch = "wasm32")]
mod wasm_group;
#[cfg(target_arch = "wasm32")]
mod wasm_handwriting;
#[cfg(target_arch = "wasm32")]
mod wasm_history;
#[cfg(target_arch = "wasm32")]
mod wasm_image_clipboard;
#[cfg(target_arch = "wasm32")]
mod wasm_image_import;
#[cfg(target_arch = "wasm32")]
mod wasm_keys;
#[cfg(target_arch = "wasm32")]
mod wasm_layers;
#[cfg(target_arch = "wasm32")]
mod wasm_library;
#[cfg(target_arch = "wasm32")]
mod wasm_library_browser;
#[cfg(target_arch = "wasm32")]
mod wasm_library_fonts;
#[cfg(target_arch = "wasm32")]
mod wasm_machine_channel;
#[cfg(target_arch = "wasm32")]
mod wasm_machine_pane;
#[cfg(target_arch = "wasm32")]
mod wasm_machines;
#[cfg(target_arch = "wasm32")]
mod wasm_membership;
#[cfg(target_arch = "wasm32")]
mod wasm_membership_text;
#[cfg(target_arch = "wasm32")]
mod wasm_move;
#[cfg(target_arch = "wasm32")]
mod wasm_move_entry;
#[cfg(target_arch = "wasm32")]
mod wasm_navigation;
#[cfg(target_arch = "wasm32")]
mod wasm_node_position;
#[cfg(target_arch = "wasm32")]
mod wasm_node_tool;
#[cfg(target_arch = "wasm32")]
mod wasm_ocr_pool;
#[cfg(target_arch = "wasm32")]
mod wasm_offset;
#[cfg(target_arch = "wasm32")]
mod wasm_pages;
#[cfg(target_arch = "wasm32")]
mod wasm_palettes;
#[cfg(target_arch = "wasm32")]
mod wasm_pattern;
#[cfg(target_arch = "wasm32")]
mod wasm_pen;
#[cfg(target_arch = "wasm32")]
mod wasm_pen_entry;
#[cfg(target_arch = "wasm32")]
mod wasm_pencil;
#[cfg(target_arch = "wasm32")]
mod wasm_pencil_brush;
#[cfg(target_arch = "wasm32")]
mod wasm_pencil_shape;
#[cfg(target_arch = "wasm32")]
mod wasm_plotter;
#[cfg(target_arch = "wasm32")]
mod wasm_preferences;
#[cfg(target_arch = "wasm32")]
mod wasm_print_and_cut;
#[cfg(target_arch = "wasm32")]
mod wasm_probe;
#[cfg(target_arch = "wasm32")]
mod wasm_properties_panel;
#[cfg(target_arch = "wasm32")]
mod wasm_recognise;
#[cfg(target_arch = "wasm32")]
mod wasm_recovery;
#[cfg(target_arch = "wasm32")]
mod wasm_recovery_code;
#[cfg(target_arch = "wasm32")]
mod wasm_recovery_code_words;
#[cfg(target_arch = "wasm32")]
mod wasm_recovery_restore;
#[cfg(target_arch = "wasm32")]
mod wasm_render;
#[cfg(target_arch = "wasm32")]
mod wasm_ruler;
#[cfg(target_arch = "wasm32")]
mod wasm_scan;
#[cfg(target_arch = "wasm32")]
mod wasm_select_bar;
#[cfg(target_arch = "wasm32")]
mod wasm_select_bar_arc;
#[cfg(target_arch = "wasm32")]
mod wasm_select_tool;
#[cfg(target_arch = "wasm32")]
mod wasm_shape_tools;
#[cfg(target_arch = "wasm32")]
mod wasm_slider_curve;
#[cfg(target_arch = "wasm32")]
mod wasm_split;
#[cfg(target_arch = "wasm32")]
mod wasm_storage;
#[cfg(target_arch = "wasm32")]
mod wasm_store_eviction;
#[cfg(target_arch = "wasm32")]
mod wasm_stroke_to_path;
#[cfg(target_arch = "wasm32")]
mod wasm_svg_export;
#[cfg(target_arch = "wasm32")]
mod wasm_svg_import;
#[cfg(target_arch = "wasm32")]
mod wasm_sync;
#[cfg(target_arch = "wasm32")]
mod wasm_text;
#[cfg(target_arch = "wasm32")]
mod wasm_text_layout;
#[cfg(target_arch = "wasm32")]
mod wasm_text_path;
#[cfg(target_arch = "wasm32")]
mod wasm_thumbnail;
#[cfg(target_arch = "wasm32")]
mod wasm_tiling;
#[cfg(target_arch = "wasm32")]
mod wasm_trace;
#[cfg(target_arch = "wasm32")]
mod wasm_trace_mask;
#[cfg(target_arch = "wasm32")]
mod wasm_trace_parts;
#[cfg(target_arch = "wasm32")]
mod wasm_trace_region;
#[cfg(target_arch = "wasm32")]
mod wasm_weld;
#[cfg(target_arch = "wasm32")]
mod wasm_window_link;
#[cfg(target_arch = "wasm32")]
mod wasm_workspace;
#[cfg(target_arch = "wasm32")]
mod wasm_workspace_state;
#[cfg(target_arch = "wasm32")]
mod wasm_workspace_subset;
#[cfg(target_arch = "wasm32")]
mod wasm_workspace_sync;
#[cfg(target_arch = "wasm32")]
mod wasm_workspace_thumbnails;
#[cfg(target_arch = "wasm32")]
mod wasm_workspace_tree;

pub use background_writer::{BackgroundWriter, WRITE_INTERVAL_MS, Waiting, WriteError, Written};
pub use clipboard_glue::{clipboard_notice, encode_rgba_png, paste_rank_code};
pub use device_group_glue::{DeviceGroupGlue, FontArrival, FontChange, FontInput, GroupFiles};
pub use font_archive_glue::FontArchiveGlue;
pub use font_checks_glue::FontChecksGlue;
pub use font_file_glue::{face_preview_path, font_file_faces, synced_name_ok};
pub use font_library_glue::FontLibraryGlue;
pub use font_preview_glue::PreviewFacesGlue;
pub use ocr_pool_glue::{crops_wire, read_crops, read_crops_wire};
pub use pairing_glue::{PairPhase, PairingGlue};
pub use recovery_writer::{PackedCopy, RecoveryWriter, RecoveryWriterError};
pub use scan_job::run_code_scan;
pub use session::PreviewView;
pub use session::SvgExportResult;
pub use session::TraceRegionTool;
pub use session::{
    APP_VERSION, BooleanOutcome, BreakApartOutcome, ClipKind, ClipResult, CloneOutcome,
    ClosePathOutcome, ClosePathState, CombineOutcome, CutOutcome, DocumentPresetsRecord,
    DocumentSide, DoubleClickHint, DropPlace, EscapeStep, FAR_PREVIEW_ROWS, FitOutcome, FormTexts,
    FormatEdit, GoToOutcome, GroupingKind, GroupingResult, HistoryResult, HistoryRowPress, KeyHint,
    KeyInput, KeyOutcome, MoveIndicators, ObjectWipeOutcome, PanelReply, PanelTabsRecord,
    PanelView, PenJoinNotice, ReverseOutcome, RowFlag, RowPress, Session, SharedClipboard,
    SizeOutcome, SnappingSettingsRecord, SnappingToolbarRecord, SplitOutcome, StackOutcome, Tool,
    WipeOutcome, WipeState,
};
pub use session::{
    AddTarget, ApplyCandidate, FitCue, FixtureJobsView, FixtureKindView, FixtureLabel, FixtureRow,
    FixturesView, GridValues, HolderTargets, JobGroupView, JobKindView, JobRowView, PartRowView,
    PartsView, RoleToggle, RoundValues, SetView, SlotDrop, SlotDropCue, SlotRow, SlotSource,
    SlotTargetRow, SlotTargetsView, TapesView, UnitBox,
};
pub use session::{
    BackgroundItem, BackgroundKind, DiskAnswer, DiskScan, DiskStep, DocumentPlace, LinkRole,
    LinkState, ListEdit, MarkerFiles, PreparedShare, SyncSeeds, TransportAction, WorkspaceLink,
    WorkspaceWrite,
};
pub use session::{ColourSide, GplExport, GplImport, PalettePick, PaletteWrite};
pub use session::{DragStop, OFFSET_COMMIT_LABEL, OffsetOutcome, OffsetView};
pub use session::{DropBadge, RowDragAnswer, RowDragSource, SketchRowState, SketchUsage};
pub use session::{ExportedJob, OutputGroupView, PlayView, SendView, SentJobFile, send_notice};
pub use session::{
    FrameImages, FuseAvailability, FuseOutcome, FuseSessionRefusal, ImageCopy, ImportOrigin,
    ImportOutcome, StrokeToPathOutcome, WeldOutcome,
};
pub use session::{LayoutOutcome, ObjectToPathOutcome, StyleOutcome, TextBarView, TextSizeOutcome};
pub use session::{MaterialWrite, MaterialsView, TestGridView};
pub use session::{RecogniseOutcome, RecognisedLine};
pub use session::{TextPathPress, TextPathView};
pub use session::{TilingStatus, circle_handle};
pub use session::{
    TraceCreateOutcome, TracePickMode, TraceSelection, TraceSource, TraceView, TracedText,
};
pub use session::{align_command_from_code, distribute_from_code};
pub use session::{tool_change_failure_json, tool_change_play_line, tool_change_strings_json};
pub use stitch_font_glue::{stitch_folder_zip, stitch_font_check};
pub use trace_analysis_glue::analysis_json as trace_analysis_json;
pub use trace_fit_glue::{FitTextRead, FitWorker, read_fit_result};
pub use trace_glue::{
    hex as trace_hex, ocr_lines_json, read_ocr_lines, recognise_shapes as trace_recognise_shapes,
    trace_colour_settings, trace_mask_region, trace_params_json, trace_presets_json,
    trace_settings,
};
pub use workspace_share_builder::{
    NotAdded, ShareFiles, WorkspaceShareBuilder, restamp_workspace_record,
};

#[cfg(target_arch = "wasm32")]
pub use wasm_api::{WasmSession, init_panic_hook};

pub use session::{SketchTool, Workbench};
pub use workspace_glue::{WorkspaceGlue, workspace_copy_bytes};
pub use workspace_tree_glue::{deleted_json, disk_answer_json, disk_scan, list_edit, stamps};

#[cfg(target_arch = "wasm32")]
mod wasm_fixture_jobs;
#[cfg(target_arch = "wasm32")]
mod wasm_fixture_sets;
#[cfg(target_arch = "wasm32")]
mod wasm_fixtures;
#[cfg(target_arch = "wasm32")]
mod wasm_image_adjust;
#[cfg(target_arch = "wasm32")]
mod wasm_image_ai;
#[cfg(target_arch = "wasm32")]
mod wasm_into_slot;
#[cfg(target_arch = "wasm32")]
mod wasm_machine_profiles;
#[cfg(target_arch = "wasm32")]
mod wasm_manufacturing;
#[cfg(target_arch = "wasm32")]
mod wasm_materials;
#[cfg(target_arch = "wasm32")]
mod wasm_measure;
#[cfg(target_arch = "wasm32")]
mod wasm_operations;
#[cfg(target_arch = "wasm32")]
mod wasm_output;
#[cfg(target_arch = "wasm32")]
mod wasm_sketch;
#[cfg(target_arch = "wasm32")]
mod wasm_test_grid;
