//! One open document's editing session: the plain-Rust orchestration
//! this crate's `wasm-bindgen` surface is a thin shell around.
//!
//! Deliberately free of any `wasm-bindgen`/`web-sys`/GPU type so it can
//! be exercised by ordinary `cargo test` — "no editing logic of its own"
//! (ADR 0001 §3) describes the `wasm-bindgen` boundary in `lib.rs`, not
//! this module: the logic itself is `curvyo-document-core`'s,
//! `curvyo-ui-core`'s and `curvyo-render-core`'s, and this module's own
//! job is exactly "which tool is active, and where do its inputs and the
//! view transform come from" — nothing a browser is required to answer.
//!
//! `primitive-shapes` adds three shape tools (Rectangle, Ellipse,
//! Polygon/Star) alongside Pen and Node, plus "object to path"
//! (acceptance criteria 1-22). Everything specific to those three tools
//! — tool-options, live preview/readout, decoration input, "object to
//! path" itself — lives in the `shapes` submodule (architect review:
//! this file alone grew past a size that still read as "one
//! responsibility"); it reaches this module's otherwise-private fields
//! because a child module shares its parent's privacy boundary, and its
//! methods join this type's `impl Session` the same way any other
//! `impl` block in the same crate would.

mod align;
#[cfg(test)]
mod align_test_support;
#[cfg(test)]
mod align_tests;
#[cfg(test)]
mod arc_tests;
#[cfg(test)]
mod arrange_grid_tests;
mod artwork_memo;
mod background;
mod background_view;
mod bar_memory;
mod boolean;
#[cfg(test)]
mod box_refit_tests;
mod clean_up;
mod clipboard;
mod clipboard_keys;
#[cfg(test)]
mod clipboard_keys_tests;
mod clips;
mod clone_drop;
mod clone_overrides;
#[cfg(test)]
mod clone_tests;
mod clone_view;
mod clones;
mod close_path;
mod cnc;
#[cfg(test)]
mod connector_stand_in;
mod corner_preview;
#[cfg(test)]
mod node_clipboard_tests;
mod node_divide;
mod node_keep_shape;
#[cfg(test)]
mod node_lasso_tests;
#[cfg(test)]
mod page_drop_tests;
mod path_preview;
mod reverse;
#[cfg(test)]
mod select_lasso_tests;
mod small_paths_preview;
mod smart_preview;
pub use clipboard::SharedClipboard;
#[cfg_attr(not(target_arch = "wasm32"), allow(unused_imports))]
pub use cnc::panel_frame::{Frame3d, LineVertex, WallVertex};
pub use cnc::tool_change::{
    tool_change_failure_json, tool_change_play_line, tool_change_strings_json,
};
#[cfg(test)]
mod boolean_groups_tests;
#[cfg(test)]
mod boolean_preview_tests;
mod colour_memory;
mod colour_model;
mod colour_pick;
#[cfg(test)]
mod colour_pick_tests;
mod colour_view;
mod combine;
mod context;
mod corner_readout;
mod cut;
mod dimension_edit;
mod dimension_nodes;
mod dimension_view;
#[cfg(test)]
mod distribute_tests;
mod document;
mod document_presets;
mod drag_swap;
mod draw;
mod duplicate;
mod edit_context;
#[cfg(test)]
mod edit_context_tests;
mod edit_context_view;
mod embroidery;
mod file_chord;
mod fixtures;
mod flip;
mod formats;
mod fracture;
mod frame;
mod glyph_insert;
mod grid;
#[cfg(test)]
mod grid_tests;
mod group_view;
mod grouping;
#[cfg(test)]
mod grouping_tests;
mod guides;
mod history;
mod history_list;
mod history_preview;
mod history_rows;
mod history_version;
mod image_adjust;
mod image_cache;
mod image_clipboard;
#[cfg(test)]
mod image_clipboard_tests;
mod image_import;
#[cfg(test)]
mod image_import_tests;
mod import_commit;
mod key_table;
mod keys;
mod layers;
mod layers_edit;
mod layers_panel;
#[cfg(test)]
mod layers_panel_tests;
#[cfg(test)]
mod layers_tests;
mod layers_toolbar;
mod lbrn2_import;
#[cfg(test)]
mod lbrn2_import_tests;
mod library_import;
mod palette_files;
mod palette_sources;
mod palettes;
#[cfg(test)]
mod param_copy_tests;
mod preferences;
mod project_colours;
// Used by the wasm32 build's library surface only.
#[allow(unused_imports)]
pub use library_import::ImportOptions;
mod library_preview;
pub use library_preview::PreviewView;
mod library_journal;
mod library_sync;
mod library_sync_kinds;
mod machine_pane;
pub(crate) mod machines;
mod manufacturing;
mod materials;
mod measure;
mod move_entry;
mod move_indicators;
mod navigation;
mod node;
mod node_marquee;
mod node_paste;
mod node_position;
mod node_tab_walk;
mod nudge;
mod object_cache;
mod object_history;
mod object_history_rows;
mod offset;
mod offset_chip;
mod offset_view;
mod open_error;
mod operations;
mod output;
mod output_page;
mod plotter;
mod print_and_cut;
mod print_and_cut_overlay;
mod registration_marks;
mod work_area;
#[cfg_attr(not(target_arch = "wasm32"), allow(unused_imports))] // the wasm bridge takes it
pub use fixtures::{
    AddTarget, ApplyCandidate, FitCue, FixtureJobsView, FixtureKindView, FixtureLabel, FixtureRow,
    FixturesView, GridValues, HolderTargets, JobGroupView, JobKindView, JobRowView, PartRowView,
    PartsView, RoleToggle, RoundValues, SetView, SlotDrop, SlotDropCue, SlotRow, SlotSource,
    SlotTargetRow, SlotTargetsView, TapesView, UnitBox,
};
pub use library_sync::LibraryEdit;
pub use materials::{MaterialWrite, MaterialsView};
#[cfg(target_arch = "wasm32")]
pub use output::shape_of as output_frame_shape;
pub use output::{ExportedJob, OutputGroupView, PlayView, SendView, SentJobFile, send_notice};
pub use test_grid::TestGridView;
mod cut_out_unions;
mod generators;
mod gradient;
mod page_drag;
mod page_tree_panel;
mod pages;
mod pages_json;
mod panel_tabs;
mod pattern;
#[cfg(test)]
mod pattern_tests;
mod pen;
mod place_on;
mod row_drag;
mod sketch_instance;
mod sketch_instance_handles;
mod sketch_knob_entry;
mod sketch_moves;
mod sketch_use;
mod spiro_cache;
mod spiro_objects;
mod stroke_areas;
mod view_cull;
mod width_edit;
mod width_outlines;
mod width_preset;
mod width_transform;
use clone_drop::DropMode;
pub use row_drag::{DropBadge, RowDragAnswer, RowDragSource};
pub use sketch_use::{SketchRowState, SketchUsage};
mod handwriting;
mod memberships;
mod pen_entry;
mod pencil;
mod pencil_blob;
mod pencil_brush;
#[cfg(test)]
mod pencil_brush_tests;
mod pencil_commit;
mod pencil_erase;
mod pencil_hold;
mod pencil_scribble;
mod pencil_shape;
mod pencil_target;
mod placement;
mod placement_view;
mod project;
mod recognise;
#[cfg(test)]
mod recognise_tests;
mod recovery;
#[cfg(test)]
mod recovery_tests;
mod reference_view;
mod refusal;
mod ruler;
mod select;
mod select_bar;
mod select_bar_arc;
mod select_cursor;
mod select_gesture;
mod select_readout;
mod select_view;
mod selection_extent;
mod shapes;
mod sketch;
#[cfg(test)]
pub(crate) mod test_pages;
mod thumbnail;
mod tiling;
mod tiling_handles;
mod tiling_json;
#[cfg(test)]
mod tiling_live_tests;
mod tiling_view;
pub use sketch::{SketchTool, Workbench};
mod centre_lines;
mod centre_lines_bar;
mod centre_lines_draw;
#[cfg(test)]
mod centre_lines_fixture_tests;
#[cfg(test)]
mod centre_lines_tests;
#[cfg(test)]
mod confirmation_tests;
#[cfg(test)]
mod dash_fit_tests;
#[cfg(test)]
mod device_budget_tests;
mod device_facts;
mod device_sync;
#[cfg(test)]
mod device_sync_tests;
mod document_fonts;
#[cfg(test)]
mod document_fonts_tests;
mod fuse;
#[cfg(test)]
mod fuse_tests;
#[cfg(test)]
mod membership_tests;
#[cfg(test)]
mod new_workspace_flow_tests;
#[cfg(test)]
mod peer_feature_tests;
mod pen_layers;
#[cfg(test)]
mod single_line_tests;
mod snapping;
mod snapping_node;
mod split;
mod stroke_to_path;
#[cfg(test)]
mod stroke_to_path_tests;
mod style;
mod style_view;
mod svg_export;
mod svg_import;
mod sync;
#[cfg(test)]
mod sync_acked_tests;
#[cfg(test)]
mod sync_cloud_tests;
mod sync_events;
#[cfg(test)]
mod sync_handover_tests;
mod sync_members;
mod sync_notices;
mod sync_presence;
mod sync_pushes;
mod sync_records;
#[cfg(test)]
mod sync_removal_tests;
mod sync_storage;
#[cfg(test)]
mod sync_storage_tests;
mod sync_stored;
#[cfg(test)]
mod sync_test_support;
#[cfg(test)]
mod sync_tests;
mod sync_view;
mod test_grid;
mod text;
mod text_bar;
mod text_clones;
#[cfg(test)]
mod text_clones_tests;
#[cfg(test)]
mod text_edit_style_tests;
mod text_fonts;
mod text_kerning;
#[cfg(test)]
mod text_kerning_tests;
mod text_layout;
#[cfg(test)]
mod text_layout_tests;
mod text_on_path;
mod text_on_path_canvas;
mod text_on_path_drag;
mod text_on_path_entry;
mod text_on_path_handle_entry;
mod text_on_path_options;
mod text_on_path_pick;
mod text_on_path_set;
#[cfg(test)]
mod text_on_path_tests;
mod text_path;
#[cfg(test)]
mod text_sample_tests;
mod text_style;
#[cfg(test)]
mod text_style_tests;
#[cfg(test)]
mod text_tests;
mod text_writing;
#[cfg(test)]
mod text_writing_tests;
mod tolerances;
mod trace;
mod trace_colours;
#[cfg(test)]
mod trace_colours_tests;
mod trace_draw;
mod trace_mask_input;
mod trace_mask_lasso;
mod trace_mask_overlay;
mod trace_mask_tool;
mod trace_mesh;
mod trace_parts;
#[cfg(test)]
mod trace_parts_tests;
mod trace_pick;
mod trace_region;
#[cfg(test)]
mod trace_region_tests;
#[cfg(test)]
mod trace_shapes_tests;
#[cfg(test)]
mod trace_tests;
mod trace_text;
#[cfg(test)]
mod trace_text_colour_tests;
#[cfg(test)]
mod trace_text_screenshot_tests;
#[cfg(test)]
mod trace_text_tests;
#[cfg(test)]
mod trace_text_turned_tests;
mod trace_text_write;
mod transform_entry;
#[cfg(test)]
mod transport_rule_entries_tests;
#[cfg(test)]
mod view_only_tests;
mod weld;
#[cfg(test)]
mod weld_tests;
mod window_link;
#[cfg(test)]
mod window_link_share_tests;
#[cfg(test)]
mod window_link_tests;
#[cfg(test)]
mod window_link_view_tests;
mod workspace_attach;
mod workspace_background;
mod workspace_channel;
#[cfg(test)]
mod workspace_discard_tests;
mod workspace_files;
#[cfg(test)]
mod workspace_held_tests;
#[cfg(test)]
mod workspace_hold_tests;
mod workspace_known_tagged;
mod workspace_left;
#[cfg(test)]
mod workspace_left_tests;
mod workspace_marks;
mod workspace_notices;
#[cfg(test)]
mod workspace_received_tests;
mod workspace_recent;
#[cfg(test)]
mod workspace_recent_tests;
#[cfg(test)]
mod workspace_refetch_tests;
#[cfg(test)]
mod workspace_removal_tests;
mod workspace_retry;
mod workspace_sends;
mod workspace_snapshot_route;
#[cfg(test)]
mod workspace_stale_tests;
mod workspace_state;
#[cfg(test)]
mod workspace_state_tests;
mod workspace_stuck;
#[cfg(test)]
mod workspace_stuck_tests;
mod workspace_subset;
#[cfg(test)]
mod workspace_subset_tests;
mod workspace_summary;
#[cfg(test)]
mod workspace_summary_tests;
mod workspace_sweep;
mod workspace_sync;
#[cfg(test)]
mod workspace_sync_tests;
mod workspace_tagged;
#[cfg(test)]
mod workspace_tagged_tests;
mod workspace_thumbnails;
#[cfg(test)]
mod workspace_thumbnails_tests;
mod workspace_tree;
#[cfg(test)]
mod workspace_tree_tests;
#[cfg(test)]
mod workspace_unsent_snapshot_tests;
#[cfg(test)]
mod workspace_unwritten_tests;

use curvyo_document_core::{
    Document, DocumentVersion, NodeId, ObjectSnapshot, OpenError, Point, SaveError,
};
use curvyo_ui_core::{
    AnchorIdMinter, EllipseTool, Hit, Modifiers, NodeTool, ObjectSelection, PenTool,
    PolygonStarTool, RectangleTool, SelectTool, StyleEditor, Viewport,
};

pub use align::{align_command_from_code, distribute_from_code};
#[cfg(target_arch = "wasm32")]
pub use background_view::BackgroundView;
pub use boolean::BooleanOutcome;
#[cfg(any(target_arch = "wasm32", test))]
pub use centre_lines::CentreLinesOutcome;
pub use clips::{ClipKind, ClipResult};
#[cfg(target_arch = "wasm32")]
pub use clones::CloneResult;
pub use close_path::{ClosePathOutcome, ClosePathState};
pub use colour_memory::ColourSide;
pub use combine::CombineOutcome;
pub use cut::CutOutcome;
pub use device_facts::{DeviceFacts, OwnState};
pub use document::{DocumentSide, FitOutcome, SizeOutcome};
pub use document_presets::DocumentPresetsRecord;
pub use formats::{FormTexts, FormatEdit};
pub use fracture::StackOutcome;
pub use fuse::{FuseAvailability, FuseOutcome, FuseSessionRefusal};
#[cfg(target_arch = "wasm32")]
pub use grid::GridRecord;
pub use grouping::{GroupingKind, GroupingResult};
#[cfg(target_arch = "wasm32")]
pub use guides::GuideButtonState;
pub use history::HistoryResult;
pub use history_preview::{FAR_PREVIEW_ROWS, HistoryRowPress};
pub use history_rows::{WipeOutcome, WipeState};
pub use history_version::{CloneOutcome, GoToOutcome};
pub use image_cache::FrameImages;
pub use image_clipboard::ImageCopy;
pub use image_import::{ImportOrigin, ImportOutcome};
pub use keys::{EscapeStep, KeyHint, KeyInput, KeyOutcome};
pub use layers_edit::{DropPlace, RowFlag};
pub use layers_panel::{PanelReply, RowPress};
pub use move_indicators::MoveIndicators;
pub use object_history::ObjectWipeOutcome;
pub use offset::{DragStop, OFFSET_COMMIT_LABEL, OffsetOutcome};
pub use offset_view::OffsetView;
pub use palette_files::{GplExport, GplImport};
pub use palettes::{PalettePick, PaletteWrite};
pub use panel_tabs::{PanelTabsRecord, PanelView};
pub use pen::PenJoinNotice;
pub use project::APP_VERSION;
pub use recognise::{RecogniseOutcome, RecognisedLine};
pub use reverse::ReverseOutcome;
pub use select::DoubleClickHint;
pub use snapping::{SnappingSettingsRecord, SnappingToolbarRecord};
pub use split::{BreakApartOutcome, SplitOutcome};
pub use stroke_to_path::StrokeToPathOutcome;
#[cfg(target_arch = "wasm32")]
pub use style_view::StylePanelView;
pub use text_bar::{TextBarView, TextSizeOutcome};
pub use text_layout::LayoutOutcome;
#[cfg(target_arch = "wasm32")]
pub use text_on_path_handle_entry::TextPathEntryView;
pub use text_on_path_options::TextPathView;
pub use text_on_path_pick::TextPathPress;
pub use text_path::ObjectToPathOutcome;
pub use text_style::StyleOutcome;
pub use tiling::TilingStatus;
pub use tiling_handles::circle_handle;
pub use trace::{TraceCreateOutcome, TraceSelection, TraceSource, TraceView};
pub use trace_mask_tool::TraceRegionTool;
pub use trace_pick::TracePickMode;
pub use trace_text_write::TracedText;
pub use weld::WeldOutcome;

#[cfg(target_arch = "wasm32")]
pub use embroidery::EmbroideryImportOutcome;
pub use open_error::map_open_error;
pub use svg_export::SvgExportResult;
#[cfg(target_arch = "wasm32")]
pub use svg_import::SvgImportOutcome;
pub use sync::{SyncSeeds, TransportAction};
pub use sync::{hex, unhex};
pub use window_link::{LinkRole, LinkState};
pub use workspace_recent::{HeldPaths, RecentOpening};
#[cfg(target_arch = "wasm32")]
pub use workspace_subset::HeldStreams;
pub use workspace_summary::MakeVerdict;
pub use workspace_sync::{
    BackgroundItem, BackgroundKind, DocumentPlace, MarkerFiles, PreparedShare, WorkspaceLink,
    WorkspaceWrite,
};
pub use workspace_tree::{DiskAnswer, DiskScan, DiskStep, ListEdit};

// Re-exported only for `wasm_api`'s own `LiveReadout` wrapper (its only
// consumer, and itself `wasm32`-only) — `#[cfg]`-gated the same way so
// a host build does not see an unused public re-export.
#[cfg(target_arch = "wasm32")]
pub use move_entry::MoveEntryView;
#[cfg(target_arch = "wasm32")]
pub use pen_entry::{PenEntryChipView, PenEntryFieldView};
#[cfg(target_arch = "wasm32")]
pub use placement_view::{PlacementChipView, PlacementFieldView};
#[cfg(target_arch = "wasm32")]
pub use shapes::LiveReadout;
#[cfg(target_arch = "wasm32")]
pub use transform_entry::{EntryFieldView, EntryView};

/// The largest pointer coordinate (document millimetres) a tool ever sees.
/// A finite value beyond it — one past `f32` range panics the draw-list
/// tessellator — is clamped to it; real pointer events are nowhere near.
const MAX_POINTER_COORDINATE_MM: f64 = 1e9;

/// `point` with both coordinates clamped to ±[`MAX_POINTER_COORDINATE_MM`],
/// or `None` if either is NaN or infinite. Pointer events come from the
/// host; non-finite values must never reach a tool, where they could turn
/// into a NaN `rotation` or an infinite size in a saved file
/// (`specs/0005-object-transform/adrs.md`: "a drag must never make a file
/// unopenable"), and absurd finite ones must not reach the renderer.
fn sanitized_point(point: Point) -> Option<Point> {
    if !(point.x.is_finite() && point.y.is_finite()) {
        return None;
    }
    let clamp = |v: f64| v.clamp(-MAX_POINTER_COORDINATE_MM, MAX_POINTER_COORDINATE_MM);
    Some(Point::new(clamp(point.x), clamp(point.y)))
}

/// Which tool is active. Exactly one at a time — `specification.md`'s
/// tool rail has six buttons (Select, Pen, Node, Rectangle, Ellipse,
/// Polygon/Star), and switching tools is a single active-tool state,
/// not independent flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    /// The Select tool (acceptance criteria 12-24,
    /// `canvas-navigation-and-selection`) — first in the tool rail, and
    /// the launch default for both `New` and `Open` (acceptance
    /// criterion 13).
    Select,
    /// The pen tool (acceptance criteria 1-5, `path-node-editing`).
    Pen,
    /// The node tool (acceptance criteria 7-14, `path-node-editing`).
    Node,
    /// The rectangle tool (acceptance criteria 1-6).
    Rectangle,
    /// The ellipse/circle tool (acceptance criteria 7-9).
    Ellipse,
    /// The polygon/star tool (acceptance criteria 10-15).
    PolygonStar,
    /// The Offset tool (`specs/0038-path-offset` criteria 1, 2): handles on the selection box,
    /// its options in the Offset bar.
    Offset,
    /// The Text tool (`specs/0074-text-objects` criteria 1 to 10): click and type.
    Text,
    /// The Trace tool (`specs/0025-raster-trace` criteria 1 to 3): key `I` or the Select bar's
    /// Trace button; a press selects, the preview and Create paths act on the selected images.
    Trace,
    /// The Generators tool (`specs/0141-parametric-generators` criterion 1): a click places the
    /// chosen generator's object at the pointer.
    Generators,
    /// The Measure tool (`specs/0070-measure-and-dimension` criteria 1 to 6): key `M`, measures
    /// on the canvas and with Shift leaves a dimension.
    Measure,
    /// The Test grid tool (`specs/0112-test-grid-and-materials` criteria 1, 2): on a laser page
    /// a press places a test grid with the bar's values.
    TestGrid,
    /// The Pencil (`specs/0158-pen-display` slice 1): key `P`, draws from pen samples
    /// ([`Session::pen_samples`]), never from `pointer_*`.
    Pencil,
    /// The QR code tool (`specs/nnm2-qr-code-tool`): key `Q`; the Generators tool's placing with
    /// the code family armed on entry, a press places a code, a drag draws its box.
    QrCode,
}

impl Tool {
    /// Whether the tool places generated objects: the Generators tool and the QR code tool share
    /// one placing, one pending object and one ghost.
    #[must_use]
    pub(crate) fn is_generator(self) -> bool {
        matches!(self, Self::Generators | Self::QrCode)
    }
}

/// One open document's whole editing session.
#[allow(clippy::struct_excessive_bools)] // one flag per independent view or mode switch
pub struct Session {
    document: Document,
    /// The document's Loro peer id, the sender of what it shares (ADR 0031 decision 4).
    peer: u64,
    /// The link of a shared document to its room (`sync.rs`), `None` when not shared.
    sync: Option<Box<sync::SyncLink>>,
    sketch: sketch::SketchState,
    /// The version of the document that the last Save, Save as, Open or New left (`project.rs`).
    saved: DocumentVersion,
    /// The version that went into the bytes of a save whose write has not been reported yet.
    packed: Option<DocumentVersion>,
    /// The size of those bytes, and of the bytes of the last save that was written: the
    /// container without the previews a device adds to its own file (c1 UX pass 5, N23).
    packed_size: Option<u64>,
    saved_size: Option<u64>,
    /// What the recovery copy has been handed (`recovery.rs`).
    recovery: recovery::Handoff,
    /// The recovery codes of this device's group, as the page names them: members of a shared
    /// workspace that are no person and no device (UX review b4a pass 3, m7).
    code_members: Vec<curvyo_crypto_core::MemberId>,
    minter: AnchorIdMinter,
    pen: PenTool,
    node: NodeTool,
    node_spiro_sources: Vec<curvyo_document_core::PathSnapshot>,
    width_edit: Option<width_edit::WidthEditState>,
    rectangle: RectangleTool,
    ellipse: EllipseTool,
    poly_star: PolygonStarTool,
    select: SelectTool,
    select_drag_sources: Vec<curvyo_document_core::ObjectSnapshot>,
    /// Shared across the three shape tools (acceptance criterion 22:
    /// two or more primitives can be selected together) and the Select
    /// tool (`specs/0004-canvas-navigation-and-selection/adrs.md`: "one
    /// object selection, shared by the Select tool and the shape tools").
    selection: ObjectSelection,
    tool: Tool,
    /// The Style panel's drag in flight: the ephemeral override drawn in place
    /// of the stored style, committed once on release
    /// (`specs/0007-stroke-and-fill-styling` criterion 36).
    style: StyleEditor,
    /// The eyedropper (`colour_pick.rs`).
    colour_pick: colour_pick::ColourPick,
    /// The colour block's palettes, history and old colours (`palettes.rs`, `specs/0022`).
    palettes: palettes::PaletteState,
    /// The Picker tab's colour model and the CMYK profile (`specs/0022` R10).
    models: colour_model::ModelState,
    /// The Background block's drag in flight: drawn in place of the stored background,
    /// committed once on release, never in the document (`background.rs`).
    background_preview: Option<curvyo_document_core::DocumentBackground>,
    page_view: curvyo_ui_core::PageViewState,
    /// The document's pages as of one version, so the frame's many questions about the active
    /// page read the document once (`pages.rs`).
    pages_memo: std::cell::RefCell<Option<(DocumentVersion, Vec<curvyo_document_core::Page>)>>,
    page_drag: Option<page_drag::PageDrag>,
    /// The page row dragged onto the canvas (`specs/0099` criterion 8): view state.
    row_drag: Option<row_drag::RowDrag>,
    /// The cloning drop of a Select move onto a laser page (`specs/0100`).
    clone_drops: clone_drop::CloneDropState,
    /// The last active drawing or laser page, for Select clones with every clone on the
    /// pasteboard (`specs/0099` criterion 12).
    last_work_page: Option<String>,
    /// Move versus edit: the cached scope and the last active drawing page (`specs/0106`).
    edit_context: edit_context::EditContext,
    /// The document formats: the built-in list with the maker's file over it
    /// (`formats.rs`).
    formats: curvyo_document_core::FormatLibrary,
    /// Why the maker's formats file could not be read, while it cannot.
    formats_broken: Option<String>,
    /// The Properties panel's active tab (`panel_tabs.rs`).
    panel_tabs: std::cell::Cell<curvyo_ui_core::PanelTabs>,
    /// The tab last used on a page of each kind, by kind key (`specs/0098` criterion 9);
    /// session view state.
    kind_tabs: std::collections::BTreeMap<String, curvyo_ui_core::PanelTab>,
    /// The kind key of the page the open tab belongs to; `None` before an opened file's first
    /// page is read.
    tab_kind: Option<String>,
    /// Pan/zoom view state (ADR 0009 §2: ephemeral — never written to
    /// the document, resets on `New`/`Open`).
    viewport: Viewport,
    /// The canvas element's CSS width, and the px of its right part a side pane lies over
    /// (`specs/0077-font-preview` criterion 2): the viewport is the visible part only.
    canvas_css_width: f64,
    covered_right: f64,
    hovered: Option<Hit>,
    /// The object currently hovered while the Select tool is active —
    /// the Select-tool counterpart to `hovered` above (acceptance criteria
    /// 14, 15's hover box). A creation tool has no hover highlight.
    hovered_object: Option<NodeId>,
    /// The objects of the History row, or the targets of Select original, the pointer or focus
    /// rests on (`history.rs`, `clone_view.rs`): they show the hover box.
    history_hover: Vec<NodeId>,
    /// The Pencil's tool, settings and eraser hover set (`specs/0158-pen-display` slice 1).
    pencil: pencil::PencilState,
    /// The page's clock, Unix ms and the local offset in minutes, for the change times of the
    /// Came from lines (`specs/0137` criterion 7); view state, set by the page.
    clock: std::cell::Cell<(i64, i32)>,
    /// The live pointer position in document space, tracked regardless
    /// of the active tool — the pen tool's rubber-band preview
    /// (`specification.md`'s UX notes) needs it even though it keeps no
    /// hit-test hover state of its own (see [`Session::pointer_hover`]).
    /// `None` before the first move, or once [`Session::pointer_leave`]
    /// says the pointer is off the canvas.
    pointer_position: Option<Point>,
    /// The Node tool's hit test found no node, handle or segment at the pointer, so a press
    /// there would start a node marquee (`specs/0053-node-marquee-selection/` UX notes: the
    /// minus badge with Ctrl held).
    node_hover_on_nothing: bool,
    /// A keyboard Tab walk drew the active node's ring; the next pointer move clears it
    /// (`0172` UX 18.3).
    node_walk_ring: bool,
    /// What the last Delete, keep shape asks the host to say (`0172` UX 19.2).
    node_delete_notice: String,
    /// The polite live region after a node marquee or Ctrl+A ("5 nodes selected."), valid
    /// while the node selection is the one it described (`0053` criterion 24).
    node_announcement: Option<node_marquee::NodeAnnouncement>,
    /// Counts node announcements, so the host speaks a repeated sentence again.
    node_announcement_seq: u32,
    /// The Shift, Ctrl and Alt modifiers' live state, as of the most recent
    /// [`Session::pointer_hover`] or [`Session::modifiers_changed`] call —
    /// the Select tool's resize/rotate live preview needs them at *render*
    /// time (`specs/0005-object-transform/specification.md`'s pivot-swap
    /// modifier; acceptance criteria 5, 17), when `draw_list` has no event
    /// of its own to read them from, and the lasso, the marquee's mode
    /// inversion and the cursor read Alt the same way (`advanced-selection`).
    held: Modifiers,
    /// Every object as the document held it at its current version, read once and shared by every
    /// frame and event until the document changes (`object_cache.rs`). A Select or Node-tool drag
    /// keeps its first read for its whole life (`specs/0009-unified-object-editing` criterion 15).
    object_cache: object_cache::ObjectCache,
    spiro_cache: std::cell::RefCell<spiro_cache::SpiroCache>,
    /// The variable-width outlines, memoised on their exact sources (`width_outlines.rs`).
    width_outlines: std::cell::RefCell<width_outlines::WidthOutlines>,
    /// The stroke areas of laser leaves, memoised on their exact sources (`stroke_areas.rs`).
    stroke_areas: std::cell::RefCell<stroke_areas::StrokeAreas>,
    /// The Cut-out Both contours the Operations view draws, memoised on their shapes
    /// (`cut_out_unions.rs`).
    cut_out_unions: std::cell::RefCell<cut_out_unions::CutOutUnions>,
    /// The group box of the selection over the session's read of the objects (`group_view.rs`).
    group_memo: std::cell::RefCell<group_view::GroupMemo>,
    /// The cull boxes and the artwork of the session's read between frames (`artwork_memo.rs`).
    artwork_memo: std::cell::RefCell<artwork_memo::ArtworkMemo>,
    /// The layers of the plain objects of the last canvas frame: an object unchanged since is
    /// not tessellated again, whatever else the frame draws anew (a drag, a hover, a selection).
    artwork_cache: std::cell::RefCell<curvyo_render_core::ArtworkCache>,
    /// The ghost of the last drag frame (`drag_swap.rs`).
    drag_ghost: std::cell::RefCell<drag_swap::GhostMemo>,
    /// How many times a frame built the Select drag's ghost (a test reads it: with the switch off
    /// the count stays 0, `0175` criterion 22).
    ghost_builds: std::cell::Cell<u64>,
    /// The per-user preferences (`preferences.toml`): loaded by the page, never in the document
    /// (`0175` criteria 15, 19).
    preferences: curvyo_ui_core::Preferences,
    /// The vertices of the last canvas frame: the next frame's list starts with room for them.
    frame_vertices: std::cell::Cell<usize>,
    /// The open Find centre lines bar with its preview (`centre_lines.rs`).
    centre: Option<centre_lines_bar::CentreBar>,
    /// The open Simplify bar's preview (`0172`).
    simplify: Option<path_preview::PathPreview>,
    /// The open Remove small paths bar's preview (`0172`).
    small_paths: Option<small_paths_preview::SmallPreview>,
    /// The open Smart simplify bar's preview (`0172`).
    smart: Option<smart_preview::SmartPreview>,
    /// The open Round corners bar's preview (`0172`).
    corner_round: Option<corner_preview::CornerPreview>,
    /// The values the operation bars reopen with (`0172` criterion 96).
    bar_memory: bar_memory::BarMemory,
    /// `window.devicePixelRatio` as of the last attach or resize, so the
    /// selection box can snap to whole device pixels
    /// (`edit-interaction-polish` criterion 65). Always positive and finite.
    device_pixel_ratio: f64,
    /// Whether the pointer button is down: set by a press, cleared by a
    /// release or [`Session::pointer_cancelled`]. Only the Escape cascade
    /// reads it, to stop at the drag while the button is held
    /// (`specs/0010-edit-interaction-polish/` criterion 49); the key gate reads
    /// each tool's own drag state instead.
    button_down: bool,
    /// The "r 12.0 mm max" notice shown for 1.5 s at a knob after a typed
    /// radius was limited (`specs/0013-rectangle-corner-radii/` criterion 6): a
    /// limit is never silent. The host clears it after the delay
    /// ([`Session::clear_limit_notice`]); a press clears it too.
    limit_notice: Option<shapes::LiveReadout>,
    /// The objects a refused rail command is drawn around (red, hollow, never stored), and
    /// the selection it was refused for: the outline ends with the selection or the tool.
    command_refusal: Option<refusal::RefusalMarks>,
    /// The hollow outline a Shift+click on a Boolean button shows instead of applying it.
    boolean_preview: Option<boolean::BooleanPreview>,
    /// The notice of the last resize or typed size that set an axis to 0.01 mm instead of
    /// 0 (`specs/0056-mirror-and-negative-scale/` criterion 15), until the host takes it.
    transform_notice: Option<&'static str>,
    /// The window's shared clipboard of objects and this session's link to it
    /// (`specs/0175-editing-basics`, ADR 0113).
    clip: clipboard::ClipboardLink,
    /// The announcement of the last resize that mirrored ("Resized. Mirrored left to
    /// right."), until the host takes it (`specs/0056-mirror-and-negative-scale/`).
    transform_announcement: Option<String>,
    /// The sentence a Select lasso release says, taken once by the host (`s4h2` criterion 6).
    lasso_announcement: Option<String>,
    /// The key object of the align and distribute commands (`specs/0061-align-and-
    /// distribute/` criterion 5): the selected unit a Ctrl-click marked, as its unit
    /// id. View state — never in the document, never undoable; forgotten when its unit
    /// leaves the selection or on Escape.
    key_object: Option<NodeId>,
    /// Whether the active page's frame is drawn in the key object's mark: while an align or
    /// distribute button whose reference is the page is hovered or focused
    /// (`specs/0061-align-and-distribute/` UX notes, "Canvas cue"). View state only.
    page_cue: bool,
    /// The Pen's end-node cache and the target of the press in flight (`0034`).
    pen_cue: pen::PenCueState,
    /// The maker's undo and redo stacks of this session (`history.rs`).
    history: history::HistoryState,
    /// The arrow-key nudges of the held press that last moved the selection (`nudge.rs`).
    nudge_run: Option<curvyo_ui_core::NudgeRun>,
    /// The path direction view (`0172` criterion 20): session-only, off at start.
    show_direction: bool,
    /// The groups the maker has entered, outermost first (`grouping.rs`). View state: not saved.
    context: Vec<NodeId>,
    /// The objects and units of the context, kept for as long as the document read they were made
    /// from (`grouping.rs`).
    context_cache: context::ContextCache,
    /// The visible boxes of each clip group, reused across reads (`clips.rs`, ADR 0109 §5).
    clip_boxes: std::cell::RefCell<clips::ClipBoxCache>,
    /// The memo of every shape's pattern pieces (`specs/0071-pattern-fill`, `pattern.rs`).
    patterns: std::cell::RefCell<curvyo_ui_core::PatternCache>,
    /// Why the last pattern commit was refused over a limit, until the host takes it.
    pattern_refusal: Option<curvyo_ui_core::PatternError>,
    /// The Gradient block's and the canvas gradient handles' state (`gradient/`).
    gradient: gradient::GradientState,
    /// How each clone with own placement holds back a change of its original, kept for as long
    /// as the document read it was made for (`clone_view.rs`).
    held_clones: clone_view::HeldCache,
    /// What the last Group or Ungroup said, until the host has taken it (`grouping.rs`).
    grouping_result: Option<grouping::GroupingResult>,
    /// The Print and cut group's chosen sheet (`specs/0121`).
    print_and_cut: print_and_cut::PrintAndCutState,
    /// What a screen reader hears about the context, until the host has taken it.
    context_announcement: Option<String>,
    /// The active layer and the layer notice (`layers.rs`).
    layers: layers::LayerState,
    /// The Layers list's view state (`layers_panel.rs`).
    panel: layers_panel::PanelState,
    /// The Offset tool: its bar's values (session memory), drag and preview
    /// (`specs/0038-path-offset`).
    offset: offset::OffsetTool,
    /// The Measure tool (`specs/0070-measure-and-dimension`).
    measure: measure::MeasureState,
    /// A Select-tool drag of a dimension's text.
    dimension_drag: Option<dimension_view::DimensionDrag>,
    /// A Node-tool drag of an unlinked dimension's kept point: the dimension, the point, where.
    kept_point_drag: Option<(NodeId, usize, Point)>,
    /// The dimensions as the last frame laid them out: the overlay's texts and the hit targets.
    dimension_labels: std::cell::RefCell<Vec<dimension_view::DimensionRecord>>,
    /// Snapping state: the stored settings and the drag in flight (`specs/0060-snapping`).
    snapping: snapping::SnappingState,
    /// The notice of the orphan repair after the Open, until the host has taken it
    /// (`clones.rs`).
    orphan_notice: Option<String>,
    /// The notice of an Open of an SVG that brought in nothing, until the host has taken it
    /// (`svg_import.rs`).
    open_notice: Option<String>,
    unsupported_width_shown: std::cell::Cell<bool>,
    unsupported_width_notice: std::cell::RefCell<Option<String>>,
    /// The working images of the canvas (`image_cache.rs`).
    images: image_cache::ImageCache,
    /// The import being added by the Import button (`image_import.rs`).
    import: Option<image_import::ImportBatch>,
    /// An opened SVG whose texts wait for their faces (`svg_import.rs`).
    pending_open: Option<svg_import::PendingOpen>,
    /// The notice of the last style or opacity edit that left clones with their original's style
    /// alone, until the host has taken it (`clone_overrides.rs`).
    skip_notice: Option<String>,
    /// How many objects the last Delete key removed, for its notice (`clones.rs`).
    deleted_objects: usize,
    /// The DOM chips over the canvas, as the host reported them, which a tag of the clone marks
    /// may not meet (`clone_view.rs`).
    dom_chips: Vec<curvyo_ui_core::MarkRect>,
    /// The click-to-create placement and its press (`placement.rs`).
    placements: placement::PlacementState,
    /// The Pen's typed Length and Angle entry (`pen_entry.rs`).
    pen_entries: pen_entry::PenEntryState,
    /// The listed fonts, the engine's faces and the layout of texts (`text_fonts.rs`).
    fonts: text_fonts::TextFonts,
    /// The Text tool and edit mode (`text.rs`).
    text: text::TextState,
    /// Pick mode and the drags of a text on path (`text_on_path.rs`).
    text_path: text_on_path::TextPathState,
    /// The Trace tool's preview and results (`trace.rs`).
    trace: trace::TraceState,
    /// The groups Create paths wrote and their counts (`trace.rs`).
    traced_groups: trace::TracedGroups,
    /// The Recognise text run and its record of guessed letters (`recognise.rs`).
    recognise: recognise::RecogniseState,
    /// Trace's OCR lines per picture and the font fit of its results (`trace_text.rs`).
    trace_text: trace_text::TraceTextState,
    /// The open tiling bar (`tiling.rs`), `None` while it is closed.
    tiling: Option<tiling::TilingMode>,
    /// The manufacturing workbenches' views, tabs, notice and extension switches
    /// (`manufacturing/`).
    manufacturing: manufacturing::ManufacturingState,
    /// The Machine pane's Settings tab of each profile (`machine_pane/`).
    machine_pane: machine_pane::MachinePane,
    /// The laser operations of the active laser page (`operations/`).
    operations: operations::OperationsState,
    /// The laser fixtures of the active laser page (`fixtures/`, `specs/0102-laser-fixtures`).
    fixtures: fixtures::FixtureState,
    /// The output group, the Toolpath view and the job export (`output/`, `specs/0029`).
    output: output::OutputState,
    /// The Adjustments group's session state (`specs/0135`): the held Strength, the Before and
    /// after pane.
    image_adjust: image_adjust::AdjustState,
    /// The maker's materials, the journal of this session's material steps and the Materials
    /// tab's view state (`materials/`, `specs/0112-test-grid-and-materials`).
    materials: materials::MaterialsState,
    /// The record part of this session's material and machine-set steps (ADR 0055 §9, ADR 0060
    /// §5a), one budget for both.
    library_journal: library_journal::Journal,
    /// The Machines tab's offer to update the pages after an edit (Frage 434 C).
    machines_follow: Option<machines::FollowOffer>,
    /// What the connectors hold of the connected machines' configs, in memory only
    /// (`specs/bkdk-canonical-machine-interface` S1b-C13 to S1b-C19; Frage hcqq B).
    config_links: machines::ConfigLinks,
    /// What the connectors hold of the connected machines' tool tables, in memory only
    /// (`specs/cac8` slice 4, MS21).
    tool_tables: machines::TableLinks,
    /// The device group's library sync (`library_sync.rs`, `specs/0116-library-sync`).
    library: library_sync::LibrarySyncState,
    /// The Test grid tool (`test_grid/`, `specs/0112`).
    test_grid: test_grid::TestGridTool,
    /// The Generators tool (`generators.rs`, `specs/0141`).
    generators: generators::GeneratorsState,
    /// The maker's generator presets (`generators/presets.rs`, `specs/0151` slice 3).
    generator_presets: generators::PresetState,
    /// The preview of a Parameters field being stepped (`sketch_instance.rs`, `specs/0099`).
    instances: sketch_instance::InstanceState,
    /// The knobs of a selected sketch clone (`sketch_instance_handles.rs`, `specs/0099`).
    sketch_knobs: sketch_instance_handles::SketchKnobs,
    /// The link to the other window of this project (`specs/0158-pen-display` slice 2a).
    link: Option<Box<window_link::WindowLink>>,
    /// The Loro peer ids of this device's pen windows, named "Pen window" in History.
    pen_peers: Vec<u64>,
    /// The canvas the pen rail and bar leave free for Fit page (left, top CSS px).
    pen_fit_insets: (f64, f64),
}

impl Session {
    /// A brand-new, empty document (File → New), bound to `peer`.
    #[must_use]
    #[allow(clippy::too_many_lines)] // Builds the session's complete initial state, field by field.
    pub fn new(peer: u64) -> Self {
        let document = Document::new(peer);
        let snapping_value = document.snapping();
        Self {
            saved: document.version(),
            packed: None,
            packed_size: None,
            saved_size: None,
            recovery: recovery::Handoff::default(),
            code_members: Vec::new(),
            document,
            peer,
            sync: None,
            minter: AnchorIdMinter::new(peer),
            pen: PenTool::new(),
            node: NodeTool::new(),
            node_spiro_sources: Vec::new(),
            width_edit: None,
            rectangle: RectangleTool::new(),
            ellipse: EllipseTool::new(),
            poly_star: PolygonStarTool::new(),
            select: SelectTool::new(),
            select_drag_sources: Vec::new(),
            selection: ObjectSelection::new(),
            sketch: sketch::SketchState::default(),
            // Select is the launch default for New and Open alike
            // (acceptance criterion 13; `specs/0004-canvas-navigation-and-
            // selection/adrs.md`: "Select is the launch tool for New and
            // for Open" — matching Inkscape's own default and replacing
            // `path-node-editing`'s provisional Pen default, which that
            // slice's own spec explicitly flagged "revisit once a general
            // selection tool exists").
            tool: Tool::Select,
            style: StyleEditor::default(),
            formats: Self::builtin_formats(),
            formats_broken: None,
            // A new or opened project starts with an empty selection
            // (`specs/0043-properties-tabs/` criterion 5, 11).
            panel_tabs: std::cell::Cell::new(curvyo_ui_core::PanelTabs::new(false)),
            kind_tabs: std::collections::BTreeMap::new(),
            // A new document's only page is a drawing page.
            tab_kind: Some("drawing".to_owned()),
            colour_pick: colour_pick::ColourPick::default(),
            palettes: palettes::PaletteState::default(),
            models: colour_model::ModelState::default(),
            background_preview: None,
            page_view: curvyo_ui_core::PageViewState::default(),
            pages_memo: std::cell::RefCell::default(),
            page_drag: None,
            row_drag: None,
            clone_drops: clone_drop::CloneDropState::default(),
            last_work_page: None,
            edit_context: edit_context::EditContext::default(),
            viewport: Viewport::new(),
            canvas_css_width: 0.0,
            covered_right: 0.0,
            hovered: None,
            hovered_object: None,
            history_hover: Vec::new(),
            pencil: pencil::PencilState::default(),
            clock: std::cell::Cell::new((0, 0)),
            pointer_position: None,
            node_hover_on_nothing: false,
            node_walk_ring: false,
            node_delete_notice: String::new(),
            node_announcement: None,
            node_announcement_seq: 0,
            held: Modifiers::NONE,
            object_cache: object_cache::ObjectCache::default(),
            spiro_cache: std::cell::RefCell::default(),
            width_outlines: std::cell::RefCell::default(),
            stroke_areas: std::cell::RefCell::default(),
            cut_out_unions: std::cell::RefCell::default(),
            group_memo: std::cell::RefCell::default(),
            artwork_memo: std::cell::RefCell::default(),
            artwork_cache: std::cell::RefCell::default(),
            drag_ghost: std::cell::RefCell::default(),
            ghost_builds: std::cell::Cell::new(0),
            preferences: curvyo_ui_core::Preferences::default(),
            frame_vertices: std::cell::Cell::default(),
            centre: None,
            simplify: None,
            small_paths: None,
            smart: None,
            corner_round: None,
            bar_memory: bar_memory::BarMemory::default(),
            device_pixel_ratio: 1.0,
            button_down: false,
            limit_notice: None,
            command_refusal: None,
            boolean_preview: None,
            transform_notice: None,
            clip: clipboard::ClipboardLink::private(),
            transform_announcement: None,
            lasso_announcement: None,
            key_object: None,
            page_cue: false,
            pen_cue: pen::PenCueState::default(),
            history: history::HistoryState::new(),
            nudge_run: None,
            show_direction: false,
            context: Vec::new(),
            context_cache: context::ContextCache::default(),
            clip_boxes: std::cell::RefCell::default(),
            patterns: std::cell::RefCell::default(),
            pattern_refusal: None,
            gradient: gradient::GradientState::default(),
            held_clones: clone_view::HeldCache::default(),
            grouping_result: None,
            print_and_cut: print_and_cut::PrintAndCutState::default(),
            context_announcement: None,
            layers: layers::LayerState::default(),
            panel: layers_panel::PanelState::default(),
            offset: offset::OffsetTool::default(),
            measure: measure::MeasureState::default(),
            dimension_drag: None,
            kept_point_drag: None,
            dimension_labels: std::cell::RefCell::new(Vec::new()),
            snapping: snapping::SnappingState::new(snapping_value),
            orphan_notice: None,
            open_notice: None,
            unsupported_width_shown: std::cell::Cell::new(false),
            unsupported_width_notice: std::cell::RefCell::new(None),
            images: image_cache::ImageCache::default(),
            import: None,
            pending_open: None,
            skip_notice: None,
            deleted_objects: 0,
            dom_chips: Vec::new(),
            placements: placement::PlacementState::default(),
            pen_entries: pen_entry::PenEntryState::default(),
            fonts: text_fonts::TextFonts::default(),
            text: text::TextState::default(),
            text_path: text_on_path::TextPathState::default(),
            trace: trace::TraceState::default(),
            traced_groups: Vec::new(),
            recognise: recognise::RecogniseState::default(),
            trace_text: trace_text::TraceTextState::default(),
            tiling: None,
            manufacturing: manufacturing::ManufacturingState::default(),
            machine_pane: machine_pane::MachinePane::default(),
            operations: operations::OperationsState::default(),
            output: output::OutputState::default(),
            image_adjust: image_adjust::AdjustState::default(),
            fixtures: fixtures::FixtureState::default(),
            materials: materials::MaterialsState::default(),
            library_journal: library_journal::Journal::default(),
            machines_follow: None,
            config_links: machines::ConfigLinks::default(),
            tool_tables: machines::TableLinks::default(),
            library: library_sync::LibrarySyncState::default(),
            test_grid: test_grid::TestGridTool::default(),
            generators: generators::GeneratorsState::default(),
            generator_presets: generators::PresetState::default(),
            instances: sketch_instance::InstanceState::default(),
            sketch_knobs: sketch_instance_handles::SketchKnobs::default(),
            link: None,
            pen_peers: Vec::new(),
            pen_fit_insets: (0.0, 0.0),
        }
    }

    /// Reopens a previously saved `.curvyo` container's bytes (File → Open),
    /// bound to `peer`.
    ///
    /// # Errors
    /// See [`curvyo_document_core::unpack`].
    #[allow(clippy::too_many_lines)] // Reconstructs the session's complete state from one document.
    pub fn open(peer: u64, bytes: &[u8]) -> Result<Self, OpenError> {
        let document = curvyo_document_core::unpack(peer, bytes)?;
        let snapping_value = document.snapping();
        let mut session = Self {
            saved: document.version(),
            packed: None,
            packed_size: None,
            saved_size: None,
            recovery: recovery::Handoff::default(),
            code_members: Vec::new(),
            document,
            peer,
            sync: None,
            minter: AnchorIdMinter::new(peer),
            pen: PenTool::new(),
            node: NodeTool::new(),
            node_spiro_sources: Vec::new(),
            width_edit: None,
            rectangle: RectangleTool::new(),
            ellipse: EllipseTool::new(),
            poly_star: PolygonStarTool::new(),
            select: SelectTool::new(),
            select_drag_sources: Vec::new(),
            selection: ObjectSelection::new(),
            sketch: sketch::SketchState::default(),
            tool: Tool::Select,
            style: StyleEditor::default(),
            formats: Self::builtin_formats(),
            formats_broken: None,
            // A new or opened project starts with an empty selection
            // (`specs/0043-properties-tabs/` criterion 5, 11).
            panel_tabs: std::cell::Cell::new(curvyo_ui_core::PanelTabs::new(false)),
            kind_tabs: std::collections::BTreeMap::new(),
            tab_kind: None,
            colour_pick: colour_pick::ColourPick::default(),
            palettes: palettes::PaletteState::default(),
            models: colour_model::ModelState::default(),
            background_preview: None,
            page_view: curvyo_ui_core::PageViewState::default(),
            pages_memo: std::cell::RefCell::default(),
            page_drag: None,
            row_drag: None,
            clone_drops: clone_drop::CloneDropState::default(),
            last_work_page: None,
            edit_context: edit_context::EditContext::default(),
            viewport: Viewport::new(),
            canvas_css_width: 0.0,
            covered_right: 0.0,
            hovered: None,
            hovered_object: None,
            history_hover: Vec::new(),
            pencil: pencil::PencilState::default(),
            clock: std::cell::Cell::new((0, 0)),
            pointer_position: None,
            node_hover_on_nothing: false,
            node_walk_ring: false,
            node_delete_notice: String::new(),
            node_announcement: None,
            node_announcement_seq: 0,
            held: Modifiers::NONE,
            object_cache: object_cache::ObjectCache::default(),
            spiro_cache: std::cell::RefCell::default(),
            width_outlines: std::cell::RefCell::default(),
            stroke_areas: std::cell::RefCell::default(),
            cut_out_unions: std::cell::RefCell::default(),
            group_memo: std::cell::RefCell::default(),
            artwork_memo: std::cell::RefCell::default(),
            artwork_cache: std::cell::RefCell::default(),
            drag_ghost: std::cell::RefCell::default(),
            ghost_builds: std::cell::Cell::new(0),
            preferences: curvyo_ui_core::Preferences::default(),
            frame_vertices: std::cell::Cell::default(),
            centre: None,
            simplify: None,
            small_paths: None,
            smart: None,
            corner_round: None,
            bar_memory: bar_memory::BarMemory::default(),
            device_pixel_ratio: 1.0,
            button_down: false,
            limit_notice: None,
            command_refusal: None,
            boolean_preview: None,
            transform_notice: None,
            clip: clipboard::ClipboardLink::private(),
            transform_announcement: None,
            lasso_announcement: None,
            key_object: None,
            page_cue: false,
            pen_cue: pen::PenCueState::default(),
            history: history::HistoryState::new(),
            nudge_run: None,
            show_direction: false,
            context: Vec::new(),
            context_cache: context::ContextCache::default(),
            clip_boxes: std::cell::RefCell::default(),
            patterns: std::cell::RefCell::default(),
            pattern_refusal: None,
            gradient: gradient::GradientState::default(),
            held_clones: clone_view::HeldCache::default(),
            grouping_result: None,
            print_and_cut: print_and_cut::PrintAndCutState::default(),
            context_announcement: None,
            layers: layers::LayerState::default(),
            panel: layers_panel::PanelState::default(),
            offset: offset::OffsetTool::default(),
            measure: measure::MeasureState::default(),
            dimension_drag: None,
            kept_point_drag: None,
            dimension_labels: std::cell::RefCell::new(Vec::new()),
            snapping: snapping::SnappingState::new(snapping_value),
            orphan_notice: None,
            open_notice: None,
            unsupported_width_shown: std::cell::Cell::new(false),
            unsupported_width_notice: std::cell::RefCell::new(None),
            images: image_cache::ImageCache::default(),
            import: None,
            pending_open: None,
            skip_notice: None,
            deleted_objects: 0,
            dom_chips: Vec::new(),
            placements: placement::PlacementState::default(),
            pen_entries: pen_entry::PenEntryState::default(),
            fonts: text_fonts::TextFonts::default(),
            text: text::TextState::default(),
            text_path: text_on_path::TextPathState::default(),
            trace: trace::TraceState::default(),
            traced_groups: Vec::new(),
            recognise: recognise::RecogniseState::default(),
            trace_text: trace_text::TraceTextState::default(),
            tiling: None,
            manufacturing: manufacturing::ManufacturingState::default(),
            machine_pane: machine_pane::MachinePane::default(),
            operations: operations::OperationsState::default(),
            output: output::OutputState::default(),
            image_adjust: image_adjust::AdjustState::default(),
            fixtures: fixtures::FixtureState::default(),
            materials: materials::MaterialsState::default(),
            library_journal: library_journal::Journal::default(),
            machines_follow: None,
            config_links: machines::ConfigLinks::default(),
            tool_tables: machines::TableLinks::default(),
            library: library_sync::LibrarySyncState::default(),
            test_grid: test_grid::TestGridTool::default(),
            generators: generators::GeneratorsState::default(),
            generator_presets: generators::PresetState::default(),
            instances: sketch_instance::InstanceState::default(),
            sketch_knobs: sketch_instance_handles::SketchKnobs::default(),
            link: None,
            pen_peers: Vec::new(),
            pen_fit_insets: (0.0, 0.0),
        };
        // An old CNC stock record becomes a stock object (`specs/5mrn-cnc-stock-on-canvas` ST4).
        // A record whose write failed stays as it was (no stock on its page) and the project
        // opens unsaved, so the next open converts it again.
        let migrated = session.migrate_cnc_stock();
        debug_assert!(migrated.is_ok(), "the stock migration: {migrated:?}");
        // A file another tool wrote can hold clones whose original is gone (`0049` criterion 35).
        session.remove_orphans_after_open();
        session.arm_generated_notice();
        // The first page's kind decides the tools (`specs/0098` criterion 8).
        session.sync_workbench();
        session.refresh_document_fonts();
        Ok(session)
    }

    /// Packs the current document into `.curvyo` container bytes. Not for a save: use
    /// [`Session::pack_for_save`], which records the saved version.
    ///
    /// # Errors
    /// See [`curvyo_document_core::pack`].
    pub fn pack(&self, app_version: &str) -> Result<Vec<u8>, SaveError> {
        self.embed_used_fonts();
        curvyo_document_core::pack(&self.document, app_version)
    }

    /// The active tool.
    #[must_use]
    pub const fn tool(&self) -> Tool {
        self.tool
    }

    /// Switches the active tool (`B`/`N`/`R`/`E`/`*` canvas-focus
    /// shortcuts, or the tool rail). Switching away from the pen tool
    /// mid-path does **not** discard it — only Escape or finishing does
    /// (`specification.md`'s pen tool is not itself scoped to stay
    /// active just because another tool was clicked; no acceptance
    /// criterion covers this edge, so the safer, less surprising choice
    /// — not silently losing work — is kept). Likewise, switching away
    /// from a shape tool mid-drag does not discard that drag either —
    /// no acceptance criterion exercises switching tools mid-drag, so
    /// the same conservative stance applies.
    pub fn set_tool(&mut self, tool: Tool) {
        // A view-only document keeps the Select tool (ADR dqvc decision 3).
        let tool = if self.document.is_view_only() {
            Tool::Select
        } else {
            tool
        };
        let before = self.tool;
        if !tool.is_generator() {
            self.generators.replace = None;
            self.end_pending();
        }
        // Entering the Generators tool arms nothing (`0151` slice 1); no last choice is kept.
        if tool == Tool::Generators && self.tool != Tool::Generators {
            self.generators.kind.clear();
            self.end_pending();
        }
        // Another tool cancels an open Find centre lines bar (`0117` UX notes §4).
        if tool != self.tool {
            self.centre_lines_close();
            self.path_preview_close();
        }
        self.end_width_wheel();
        self.width_edit = None;
        // Another tool releases the ink and leaves the Handwriting mode (`0158` slice 6
        // criterion 4).
        if tool != self.tool {
            self.set_pencil_write(false);
        }
        // A tool change closes a gradient entry box and ends the stop selection (`0124`).
        self.gradient.forget_canvas();
        self.end_snapping_drag();
        self.recording_unguarded(|this| {
            // Flushes any pending ratio-slider preview against the
            // selection it was actually previewed against, before anything
            // else can change that selection (architect re-verification: a
            // slider drag released outside the slider element never fires
            // the slider's own `pointerup`/`blur`, so without this the
            // preview would otherwise sit unflushed until some later event
            // commits it against whatever is selected *then* instead).
            this.flush_select_bar_preview();
            this.flush_style_preview();
            this.end_colour_pick();
            this.select.cancel_entry();
            this.select.forget_press();
            this.select.cancel_gesture();
            // Any tool switch, by any route, cancels a placement (`0052` criterion 7), and the
            // armed placement of a job fixture (`0113` criterion 13).
            this.cancel_placement();
            this.end_fixture_placement();
            // And the Pen entry chip (`0072` criterion 22).
            this.cancel_pen_entry();
            // A tool switch ends pick mode without a change (`0080` UX notes §2) and text
            // edit mode as its one step (`0074` criterion 7).
            this.text_path.pick = None;
            this.cancel_text_path_drag();
            this.cancel_text_path_entry();
            this.finish_text_edit_inner();
            // Leaving the Pen ends its path as drawn (a lone node is dropped): no
            // unfinished path stays behind that the Document section's resize would
            // not move (`specs/0015-document-size-and-rulers/` criterion 14a).
            if tool != Tool::Pencil {
                this.pencil_reset();
            }
            if this.tool == Tool::Pen && tool != Tool::Pen {
                if this.curve_pen_blocked() && this.pen_path_open() {
                    this.notice_blocked_curve();
                } else {
                    this.pen.finish(&this.document);
                }
                this.pen.escape();
            }
            // A creation tool starts from an empty selection: no selection box
            // stays behind from the Select tool. Creating a shape then selects
            // the new one (`shape_pointer_up`).
            if matches!(
                tool,
                Tool::Rectangle | Tool::Ellipse | Tool::PolygonStar | Tool::Text
            ) {
                this.selection.clear();
                this.hovered_object = None;
            }
            // Switching tool, by any route, cancels the tiling bar (`0069` criterion 35).
            this.tiling = None;
            if tool != this.tool {
                this.command_refusal = None;
                this.node_announcement = None;
                this.leave_offset_tool();
                this.leave_trace_tool();
                this.measure_reset();
            }
            this.tool = tool;
        });
        // Leaving the QR code tool releases its code.
        if before == Tool::QrCode && tool != Tool::QrCode {
            self.generators.kind.clear();
        }
        // Entering the QR code tool arms the code the session used last, the QR code at first
        // (`specs/nnm2-qr-code-tool` criterion 3).
        if tool == Tool::QrCode && before != Tool::QrCode {
            self.arm_code_family();
        }
    }

    /// The paths the Node and Pen tools work on: those of the entered group, or of the whole
    /// document at the root, compound paths included: every outline contributes its nodes,
    /// handles and segments (`specs/0055-compound-path-node-editing` criterion 1).
    fn paths(&self) -> Vec<curvyo_document_core::PathSnapshot> {
        // A hidden or locked path is no target of the Node tool or the Pen
        // (`specs/0050-layers-and-objects-panel` criteria 19 and 20), nor a path out of context
        // (`specs/0106` criterion 10). A Spiro is edited by its control nodes, while a press
        // picks it by the curve it draws (`specs/0110-pen-modes-variable-stroke` criterion 2).
        let controls = self.spiro_controls();
        self.edit_targets()
            .iter()
            .filter_map(|object| match object {
                // A generated object has no nodes: its parameters are its handles
                // (`specs/0141` UX notes §8).
                ObjectSnapshot::Path(path) if self.document.is_generated(path.id) => None,
                ObjectSnapshot::Path(path) => Some(
                    controls
                        .get(&path.id)
                        .map_or_else(|| path.clone(), Clone::clone),
                ),
                _ => None,
            })
            .collect()
    }

    /// The pointer went down at `point` (document space): one dispatch of a press in its order
    /// of precedence, the active tool last.
    pub fn pointer_down(&mut self, point: Point, shift: bool) {
        // A press changes nothing in a view-only document: no move, draw or nudge.
        if self.document.is_view_only() {
            return;
        }
        self.recording_unguarded(|this| {
            let Some(point) = sanitized_point(point) else {
                return;
            };
            this.clone_drops.escaped = false;
            // A press during a preview only ends it (`specs/0042-history-branches` criterion 18).
            if this.history_preview_takes_press() {
                return;
            }
            // The pen window ignores presses while it waits, is held or reloads (`0158` 2a).
            if this.link_blocks_input() {
                return;
            }
            this.pointer_position = Some(point);
            // The open tiling bar locks canvas selection; a press picks a circle handle only.
            if this.tiling_press(point) {
                return;
            }
            this.held.shift = shift;
            // A press in the frame of a page of another kind only activates it: the tools follow
            // (`specs/0098` criterion 8), and nothing is drawn or started.
            if this.activate_page_of_other_kind_at(point) {
                return;
            }
            if this.link_refuses_sketch_press() {
                return;
            }
            if this.workbench() == Workbench::Sketch {
                if !this.sketch_press_on_drawing(point, shift) {
                    this.sketch_pointer_down(point);
                }
                return;
            }
            if this.press_taken_before_tool(point, shift) {
                return;
            }
            this.button_down = true;
            this.tool_pointer_down(point, shift);
        });
    }

    /// Whether a press at `point` was taken before the active tool (after the page it hits is
    /// activated and the bar previews are flushed): by a colour or trace pick, a fixture
    /// placement, a placement, a text on a path, a page drag, a fixture, a refused layer or a
    /// width handle, in that order.
    fn press_taken_before_tool(&mut self, point: Point, shift: bool) -> bool {
        // A press on another laser page's fixture only activates that page (`0102` crit. 11).
        let page_before = if self.tool == Tool::Select {
            self.active_page().id
        } else {
            String::new()
        };
        self.press_page_view(point);
        self.sync_workbench();

        // Same flush as `set_tool`'s own doc comment explains: a canvas
        // click can change the selection (e.g. selecting a different
        // star) before a pending ratio-slider preview ever gets a
        // chance to commit against the selection it was previewed
        // against, if the mouse was released outside the slider itself.
        self.flush_select_bar_preview();
        self.flush_style_preview();
        // A press on an operation pill's symbol arms or removes it; elsewhere it disarms
        // (`specs/0165` criterion 6).
        if self.pill_press(point) {
            return true;
        }
        // Armed placement of a job fixture drops it and selects nothing (`0113` crit. 13).
        if self.colour_pick_press(point)
            || self.trace_pick_press(point, shift)
            || self.fixture_placement_press(point)
        {
            return true;
        }
        // During a placement a press places or is ignored; it starts no drag (`0052`
        // criteria 4, 5, 22).
        if self.placement().is_some() {
            self.button_down = true;
            let modifiers = Modifiers { shift, ..self.held };
            self.placement_press(point, modifiers);
            return true;
        }
        // Pick mode and the drags of a selected text on path take the press (`0080`).
        if self.text_path_pointer_down(point, shift) {
            self.button_down = true;
            return true;
        }
        if self.page_drag_start(point) {
            return true;
        }
        // The outline of a fixture of the active laser page (`specs/0102` criteria 8 to 11).
        if self.fixture_press(point, &page_before) {
            self.button_down = true;
            return true;
        }
        if self.refuse_drawing_into_layer() {
            self.end_snapping_drag();
            return true;
        }
        if self.width_pointer_down(point) {
            self.button_down = true;
            return true;
        }
        false
    }

    /// The press of the active tool at `point`.
    fn tool_pointer_down(&mut self, point: Point, shift: bool) {
        match self.tool {
            Tool::Select => {
                // Gradient handles win over the shape's own (`specs/0124` criterion 6).
                if !self.gradient_pointer_down(point) && !self.dimension_pointer_down(point, shift)
                {
                    self.select_pointer_down(point, shift);
                }
            }
            Tool::Measure => self.measure_pointer_down(point),
            Tool::Pen => {
                // A frozen entry chip takes the press (`0072` criterion 20).
                if !self.pen_entry_press() {
                    self.pen_pointer_down(point, shift);
                }
            }
            Tool::Node => {
                // While the Find centre lines bar is open a press does nothing, and a press on
                // empty canvas deselects, which cancels (`0117` UX notes §4).
                if self.centre_lines_press(point) || self.path_preview_held() {
                    self.button_down = false;
                    return;
                }
                // A press on an object out of context, or on a move-only selection's box,
                // is the Select tool's (`specs/0106` criterion 10).
                if self.node_press_as_select(point) {
                    self.button_down = false;
                    return;
                }
                if self.kept_point_pointer_down(point) {
                    return;
                }
                let paths = self.node_paths();
                let tolerances = self.hit_tolerances();
                self.node_announcement = None;
                self.node
                    .pointer_down_with_alt(&paths, point, tolerances, shift, self.held.alt);
                self.capture_node_spiro_sources(&paths, point);
                self.begin_node_snapping(point);
            }
            Tool::Rectangle | Tool::Ellipse | Tool::PolygonStar => {
                self.note_shape_press(point);
                self.shape_pointer_down(point);
            }
            Tool::Offset => {
                self.offset_pointer_down(point, shift);
            }
            Tool::Text => self.text_pointer_down(point, shift),
            Tool::Trace => self.trace_pointer_down(point, shift),
            Tool::TestGrid => self.test_grid_pointer_down(point),
            Tool::Generators | Tool::QrCode => self.generators_pointer_down(point, shift),
            // The Pencil draws from pen samples only (ADR 0095 decision 2).
            Tool::Pencil => {}
        }
    }

    /// The pointer moved to `point`. Always records `point` as the live
    /// cursor position — [`Session::draw_list`]'s pen-tool rubber-band
    /// preview needs it (`specification.md`'s UX notes) even though the
    /// pen tool keeps no hit-test hover state of its own. For the node
    /// tool, additionally updates hover state for the hover ring (same
    /// UX notes); for a creation tool, feeds the create-drag in flight
    /// for the live preview (ux-engineer review) and nothing else: no
    /// hover state (`unified-object-editing` criterion 25).
    /// `constrain` is the Ctrl modifier's current state, consulted only
    /// by the rectangle/ellipse tools' create-drag preview (acceptance
    /// criteria 2, 8; `shift` centres the box on the press point,
    /// `shape-creation-from-center`) and — since `object-transform` — by the Select
    /// tool's own live resize/rotate preview, alongside `shift`
    /// (acceptance criteria 5, 7, 16, 17); both are cached
    /// (`held`) so [`Session::draw_list`]
    /// can read their current state with no event of its own.
    pub fn pointer_hover(&mut self, point: Point, shift: bool, constrain: bool) {
        let Some(point) = sanitized_point(point) else {
            return;
        };
        self.pointer_position = Some(point);
        self.node_walk_ring = false;
        if !self.button_down {
            self.pill_hover(Some(point));
        }
        if self.tiling_drag(point) {
            return;
        }
        if self.page_drag_move(point) {
            return;
        }
        self.hovered = None;
        self.hovered_object = None;
        self.held.shift = shift;
        self.held.ctrl = constrain;
        if self.workbench() == Workbench::Sketch {
            if !self.sketch_drawing_hover(point, self.held) {
                self.sketch_pointer_hover(point);
            }
            return;
        }
        if self.colour_pick_move(point) || self.trace_pick_move(point) {
            return;
        }
        if self.text_path_pointer_move(point) {
            return;
        }
        if self.fixture_placement_hover(point) {
            return;
        }
        if (self.tool == Tool::Select && self.fixture_drag_move(point))
            || self.width_pointer_move(point)
        {
            return;
        }
        match self.tool {
            Tool::Select => {
                if !self.gradient_pointer_move(point) && !self.dimension_pointer_move(point) {
                    self.select_hover(point, self.held);
                }
            }
            Tool::Measure => self.measure_pointer_move(point),
            Tool::Node => {
                if self.kept_point_pointer_move(point) {
                    return;
                }
                // A bend or a marquee in flight follows the pointer; no hover test runs during
                // any drag (`0031` criterion 17, `0053` criterion 10).
                let paths = self.node_paths();
                let threshold = self.hit_tolerances().drag_threshold;
                self.node.pointer_moved(&paths, point, shift, threshold);
                self.resolve_node_snapping(point);
                self.node_hover_on_nothing = false;
                if !self.node.drag_in_flight() {
                    self.node_hover_on_nothing = self.node_hit_is_nothing(&paths, point);
                    self.hovered = self.hovered_segment_hit(&paths, point);
                }
            }
            Tool::Rectangle | Tool::Ellipse | Tool::PolygonStar => {
                if self.placement().is_some() {
                    self.placement_follow(point, Modifiers::new(shift, constrain));
                } else {
                    self.shape_pointer_move(point, Modifiers::new(shift, constrain));
                }
            }
            Tool::Offset => {
                self.offset_hover(point);
            }
            Tool::Text => self.text_pointer_move(point),
            Tool::Pen => {
                if self.button_down {
                    self.pen.freehand_move(&mut self.minter, point);
                }
                self.pen_snap_hover(point);
            }
            Tool::Trace => {
                self.trace_mask_drag_move(point);
            }
            Tool::TestGrid => self.test_grid_hover(Some(point)),
            Tool::Generators | Tool::QrCode => self.generators_hover(Some(point)),
            Tool::Pencil => {}
        }
    }

    /// The pointer left the canvas entirely — clears the live cursor
    /// position so the pen tool's rubber-band preview disappears rather
    /// than sticking at the last position inside the canvas.
    pub fn pointer_leave(&mut self) {
        if !self.button_down {
            self.end_snapping_drag();
        }
        self.pointer_position = None;
        self.pill_hover(None);
        self.fixture_placement_leave();
        self.sketch.hover = None;
        if !self.button_down {
            self.sketch.preview = None;
        }
        self.hovered = None;
    }

    /// The document's snapping settings.
    #[must_use]
    pub fn snapping(&self) -> curvyo_document_core::DocumentSnapping {
        self.document.snapping()
    }

    /// Updates the document's snapping settings and the session's cached copy.
    /// Returns whether anything changed.
    pub fn set_snapping(&mut self, snapping: curvyo_document_core::DocumentSnapping) -> bool {
        if self.operation_in_flight() || self.button_down {
            return false;
        }
        let changed = self.recording_unguarded(|this| this.document.set_snapping(snapping));
        if changed {
            self.snapping.update_stored(self.document.snapping());
            self.end_snapping_drag();
        }
        changed
    }

    /// The pointer released at `point`, ending whatever gesture
    /// [`Session::pointer_down`] began. `constrain` is the Ctrl
    /// modifier's state at release — consulted by the rectangle and
    /// ellipse tools (acceptance criteria 2, 8) and, since
    /// `object-transform`, by the Select tool's own resize/rotate commit
    /// alongside `shift` (acceptance criteria 5, 7, 16, 17).
    pub fn pointer_up(&mut self, point: Point, shift: bool, constrain: bool) {
        self.recording_unguarded(|this| {
            this.button_down = false;
            if this.tiling_release_press() {
                return;
            }
            if this.colour_pick_release() || this.trace_pick_release() {
                return;
            }
            if this.text_path_pointer_up() {
                return;
            }
            let Some(point) = sanitized_point(point) else {
                // A release at a non-finite position cannot be committed to
                // anything; cancel the gesture rather than write NaN.
                this.cancel_gesture();
                return;
            };
            this.pointer_position = Some(point);
            this.held.shift = shift;
            this.held.ctrl = constrain;
            if this.width_pointer_up(point) {
                return;
            }
            if this.workbench() == Workbench::Sketch {
                if !this.sketch_drawing_release(point, shift, constrain) {
                    this.sketch_pointer_up(point);
                }
                return;
            }
            if this.page_drag_end(point) {
                return;
            }
            this.pointer_position = Some(point);
            this.held.shift = shift;
            // The release of a drag Escape cancelled does nothing at all.
            if std::mem::take(&mut this.clone_drops.escaped) {
                return;
            }
            if this.fixture_placement_release() {
                return;
            }
            if this.tool == Tool::Select && this.fixture_drag_release(point) {
                return;
            }
            this.release_page_view(point);
            match this.tool {
                Tool::Select => {
                    if !this.gradient_pointer_up() && !this.dimension_pointer_up(point) {
                        this.select_pointer_up(point, shift, constrain);
                    }
                    this.pencil_selection_gesture();
                }
                Tool::Measure => this.measure_pointer_up(point),
                Tool::Pen => {
                    let point = this.pen_handle_point(point, constrain);
                    this.pen_pointer_up(point);
                }
                Tool::Node => {
                    if !this.kept_point_pointer_up(point) {
                        this.node_pointer_up(point, Modifiers::new(shift, constrain));
                    }
                    this.pencil_selection_gesture();
                }
                Tool::Rectangle | Tool::Ellipse | Tool::PolygonStar => {
                    this.shape_pointer_up(point, Modifiers::new(shift, constrain));
                }
                Tool::Offset => {
                    this.offset_pointer_up(point, shift, constrain);
                }
                Tool::Text => this.text_pointer_up(),
                Tool::Trace => {
                    this.trace_mask_release(point, shift, constrain);
                }
                Tool::TestGrid | Tool::Pencil => {}
                Tool::Generators | Tool::QrCode => this.generators_pointer_up(point, shift),
            }
        });
    }

    /// The one double-click dispatch point
    /// (`specs/0004-canvas-navigation-and-selection/adrs.md`: "the host
    /// detects a double-click... and calls `double_click(x, y)`.
    /// `Session` dispatches it"): the pen tool finishes its in-progress
    /// path (acceptance criterion 3), the node tool inserts a node on the
    /// hit segment (acceptance criterion 12, via [`Session::insert_at`]),
    /// the Select tool opens a handle's typed entry, hands a path off to
    /// the Node tool or, on a primitive, changes nothing
    /// (`specs/0009-unified-object-editing/` criteria 31 to 34), and the
    /// creation tools ignore it (the first click of a double-click was an
    /// ordinary press with no movement, which writes nothing). Returns
    /// whether the host should show the edit hint chip (criterion 32). The shorthand of the
    /// tests that predate [`Session::double_click_hint`], which the wasm facade calls.
    pub fn double_click(&mut self, point: Point, shift: bool, ctrl: bool) -> bool {
        self.double_click_hint(point, shift, ctrl) == DoubleClickHint::EditHint
    }

    /// [`Session::double_click`], telling the host which hint to show, if any.
    pub fn double_click_hint(&mut self, point: Point, shift: bool, ctrl: bool) -> DoubleClickHint {
        if self.document.is_view_only() {
            return DoubleClickHint::None;
        }
        if let Some(point) = sanitized_point(point)
            && self.width_select_under(point)
        {
            return DoubleClickHint::WidthEntry;
        }
        if self.tiling.is_some() {
            // On a circle handle: its entry box (`0069` criterion 14).
            if let Some(point) = sanitized_point(point) {
                self.tiling_double_click(point);
            }
            return DoubleClickHint::None;
        }
        self.recording_unguarded(|this| -> DoubleClickHint {
            let Some(point) = sanitized_point(point) else {
                return DoubleClickHint::None;
            };
            // A knob of a selected sketch clone opens its entry chip and wins over Select original
            // (`0099` criterion 25).
            if this.tool == Tool::Select && this.sketch_knob_open_entry(point) {
                return DoubleClickHint::None;
            }
            if this.workbench() == Workbench::Sketch {
                // A drawing object over the sketch page opens its own page (`specs/0106`
                // criterion 16).
                if let Some(hint) = this.sketch_double_click_on_drawing(point) {
                    return hint;
                }
                // A dimension's text opens the entry box there (AC31, AC33).
                this.sketch_edit_dimension_at(point);
                return DoubleClickHint::None;
            }
            // On an out-of-context object the first double-click only makes its page active
            // (`specs/0106` criteria 13 to 16).
            if matches!(
                this.tool,
                Tool::Select | Tool::Node | Tool::Text | Tool::Offset
            ) && let Some(hint) = this.double_click_switch(point)
            {
                return hint;
            }
            // On the position handle of a text on path: its entry box (`0080`, customer
            // 2026-10-24).
            if matches!(this.tool, Tool::Select | Tool::Text) && this.open_text_path_entry_at(point)
            {
                return DoubleClickHint::None;
            }
            // On a selected fixture's handle: its chip (`specs/0102-laser-fixtures` adrs.md
            // §6a.4).
            if this.tool == Tool::Select && this.open_fixture_entry_at_press() {
                return DoubleClickHint::None;
            }
            // On a gradient handle its entry box; on the gradient line a new stop
            // (`specs/0124-gradient-fill` criteria 6, 7).
            if this.tool == Tool::Select && this.gradient_double_click(point) {
                return DoubleClickHint::None;
            }
            match this.tool {
                Tool::Pen => this.finish_pen(),
                Tool::Node => this.insert_at(point),
                Tool::Select => return this.select_double_click(point, shift, ctrl),
                Tool::Offset => return this.offset_double_click(point, shift, ctrl),
                Tool::Text => this.text_double_click(point),
                Tool::Trace => return this.trace_double_click(point),
                Tool::Rectangle
                | Tool::Ellipse
                | Tool::PolygonStar
                | Tool::Measure
                | Tool::TestGrid
                | Tool::Generators
                | Tool::QrCode
                | Tool::Pencil => {}
            }
            DoubleClickHint::None
        })
    }
}

#[cfg(test)]
mod tests {
    use curvyo_document_core::{AnchorKind, Vec2};
    use curvyo_ui_core::NodeToolbarState;

    use super::*;

    /// Acceptance criterion 13: Select, not Pen, is the launch default —
    /// `path-node-editing`'s own Pen default was provisional, explicitly
    /// flagged "revisit once a general selection tool exists".
    #[test]
    fn a_new_session_defaults_to_the_select_tool_on_an_empty_document() {
        let session = Session::new(1);
        assert_eq!(session.tool(), Tool::Select);
        assert_eq!(session.document.object_ids(), Vec::new());
    }

    #[test]
    fn drawing_an_open_path_with_the_pen_tool_then_reading_it_back() {
        let mut session = Session::new(1);
        session.set_tool(Tool::Pen);
        session.pointer_down(Point::new(0.0, 0.0), false);
        session.pointer_up(Point::new(0.0, 0.0), false, false);
        session.pointer_down(Point::new(10.0, 0.0), false);
        session.pointer_up(Point::new(10.0, 0.0), false, false);
        session.finish_pen();

        let paths = session.paths();
        assert_eq!(paths.len(), 1);
        assert!(!paths[0].closed);
    }

    #[test]
    fn escape_discards_the_in_progress_pen_path_only() {
        let mut session = Session::new(1);
        session.set_tool(Tool::Pen);
        session.pointer_down(Point::new(0.0, 0.0), false);
        session.pointer_up(Point::new(0.0, 0.0), false, false);
        session.escape();
        assert_eq!(session.document.object_ids(), Vec::new());
    }

    #[test]
    fn switching_to_the_node_tool_selects_and_edits_a_finished_path() {
        let mut session = Session::new(1);
        session.set_tool(Tool::Pen);
        session.pointer_down(Point::new(0.0, 0.0), false);
        session.pointer_up(Point::new(0.0, 0.0), false, false);
        session.pointer_down(Point::new(10.0, 0.0), false);
        session.pointer_up(Point::new(10.0, 0.0), false, false);
        session.finish_pen();

        session.set_tool(Tool::Node);
        session.pointer_down(Point::new(0.0, 0.0), false);
        session.pointer_up(Point::new(5.0, 5.0), false, false);

        let paths = session.paths();
        assert_eq!(paths[0].anchors[0].point, Point::new(5.0, 5.0));
    }

    #[test]
    fn convert_and_delete_dispatch_only_when_the_node_tool_is_active() {
        let mut session = Session::new(1);
        session.set_tool(Tool::Pen);
        session.pointer_down(Point::new(0.0, 0.0), false);
        session.pointer_up(Point::new(0.0, 0.0), false, false);
        session.pointer_down(Point::new(10.0, 0.0), false);
        session.pointer_up(Point::new(10.0, 0.0), false, false);
        session.finish_pen();

        // Pen tool is still active: these are no-ops.
        session.convert_selected(AnchorKind::Symmetric);
        session.delete_selected();
        assert_eq!(session.paths()[0].anchors.len(), 2);

        session.set_tool(Tool::Node);
        session.pointer_down(Point::new(0.0, 0.0), false);
        session.pointer_up(Point::new(0.0, 0.0), false, false);
        session.convert_selected(AnchorKind::Symmetric);
        assert_eq!(session.paths()[0].anchors[0].kind, AnchorKind::Symmetric);
    }

    #[test]
    fn draw_list_is_empty_for_a_brand_new_document() {
        let session = Session::new(1);
        assert_eq!(session.draw_list().triangles.len(), 0);
    }

    #[test]
    fn draw_list_includes_geometry_once_a_path_exists() {
        let mut session = Session::new(1);
        session.set_tool(Tool::Pen);
        session.pointer_down(Point::new(0.0, 0.0), false);
        session.pointer_up(Point::new(0.0, 0.0), false, false);
        session.pointer_down(Point::new(10.0, 0.0), false);
        session.pointer_up(Point::new(10.0, 0.0), false, false);
        session.finish_pen();
        assert_ne!(session.draw_list().triangles.len(), 0);
    }

    /// The pen tool's in-progress preview (not yet committed) also shows
    /// up in `draw_list`, and tracks the live pointer position via
    /// `pointer_hover` for its rubber-band line.
    #[test]
    fn draw_list_includes_the_pen_tools_in_progress_preview() {
        let mut session = Session::new(1);
        session.set_tool(Tool::Pen);
        let empty = session.draw_list().triangle_count();

        session.pointer_down(Point::new(0.0, 0.0), false);
        session.pointer_up(Point::new(0.0, 0.0), false, false);
        let one_node = session.draw_list().triangle_count();
        assert!(one_node > empty, "the placed node's glyph/hover ring draw");

        session.pointer_hover(Point::new(10.0, 0.0), false, false);
        let with_rubber_band = session.draw_list().triangle_count();
        assert!(
            with_rubber_band > one_node,
            "the rubber-band line to the cursor adds geometry"
        );

        session.pointer_leave();
        let after_leave = session.draw_list().triangle_count();
        assert_eq!(after_leave, one_node, "no cursor, no rubber-band line");
    }

    /// The bug this run fixes: acceptance criterion 2's live
    /// drag-to-curve preview — dragging while placing a new node (mouse
    /// held down, not yet released) must render strictly more than the
    /// plain rubber-band line a hover alone draws, through the actual
    /// `Session::draw_list` path the host calls every frame (not just
    /// `curvyo-render-core`'s own unit test of `build_pen_preview`
    /// directly).
    #[test]
    fn draw_list_shows_the_live_curve_preview_during_a_pen_drag() {
        let mut session = Session::new(1);
        session.set_tool(Tool::Pen);
        session.pointer_down(Point::new(0.0, 0.0), false);
        session.pointer_up(Point::new(0.0, 0.0), false, false);

        // Press down at C and move the cursor without releasing — a drag
        // in flight, same as `pointer_up`'s own AC2 test fixture.
        session.pointer_down(Point::new(10.0, 0.0), false);
        session.pointer_hover(Point::new(10.0, 0.0), false, false);
        let press_with_no_movement_yet = session.draw_list().triangle_count();

        session.pointer_hover(Point::new(13.0, 4.0), false, false);
        let mid_drag = session.draw_list().triangle_count();
        assert!(
            mid_drag > press_with_no_movement_yet,
            "the live curve segment and C's growing handle lines/endpoints must add geometry \
             as the drag moves, not just a static rubber-band line"
        );
    }

    /// The bug this run fixes: acceptance criteria 8/10's "the two
    /// adjoining segments update live during the drag" — dragging a
    /// selected node with the node tool (mouse held down, not yet
    /// released) must already draw the node at its live position,
    /// through the actual `Session::draw_list` path, not only after
    /// `pointer_up` commits it.
    #[test]
    fn draw_list_shows_the_live_node_position_during_a_node_drag() {
        let mut session = Session::new(1);
        session.set_tool(Tool::Pen);
        session.pointer_down(Point::new(0.0, 0.0), false);
        session.pointer_up(Point::new(0.0, 0.0), false, false);
        session.pointer_down(Point::new(10.0, 0.0), false);
        session.pointer_up(Point::new(10.0, 0.0), false, false);
        session.finish_pen();

        session.set_tool(Tool::Node);
        session.pointer_down(Point::new(0.0, 0.0), false);
        session.pointer_hover(Point::new(0.0, 0.0), false, false);
        let press_with_no_movement_yet = session.draw_list();

        session.pointer_hover(Point::new(40.0, 40.0), false, false);
        let mid_drag = session.draw_list();

        // The committed document must not have moved yet — this is a
        // rendering-only preview (ADR 0009 §2: ephemeral, not written).
        assert_eq!(session.paths()[0].anchors[0].point, Point::new(0.0, 0.0));
        assert_ne!(
            mid_drag, press_with_no_movement_yet,
            "the dragged node (and the segment reshaping with it) must draw at its live \
             position mid-drag, not the stale committed one"
        );

        // On release, the commit matches what was just being previewed.
        session.pointer_up(Point::new(40.0, 40.0), false, false);
        assert_eq!(session.paths()[0].anchors[0].point, Point::new(40.0, 40.0));
    }

    /// Same bug, the handle-drag half (acceptance criterion 9): dragging
    /// a selected node's handle must show it (and, for a smooth node, its
    /// mirrored opposite) at the live value mid-drag.
    #[test]
    fn draw_list_shows_the_live_handle_value_during_a_handle_drag() {
        let mut session = Session::new(1);
        session.set_tool(Tool::Pen);
        // AC2: a click-drag places a smooth node with symmetric handles.
        session.pointer_down(Point::new(0.0, 0.0), false);
        session.pointer_up(Point::new(0.0, 0.0), false, false);
        session.pointer_down(Point::new(10.0, 0.0), false);
        session.pointer_up(Point::new(13.0, 4.0), false, false);
        session.finish_pen();

        session.set_tool(Tool::Node);
        // Select the node first — handles are only hittable once selected.
        session.pointer_down(Point::new(10.0, 0.0), false);
        session.pointer_up(Point::new(10.0, 0.0), false, false);
        let selected_not_dragging = session.draw_list();

        // Press on the handle endpoint (anchor + handle_out, (13, 4)) and
        // drag it without releasing.
        session.pointer_down(Point::new(13.0, 4.0), false);
        session.pointer_hover(Point::new(20.0, 8.0), false, false);
        let mid_drag = session.draw_list();

        assert_eq!(
            session.paths()[0].anchors[1].handle_out,
            Vec2::new(3.0, 4.0),
            "not committed yet"
        );
        assert_ne!(
            mid_drag, selected_not_dragging,
            "the dragged handle (and its mirrored opposite) must draw at its live value \
             mid-drag"
        );
    }

    /// Resets `session`'s viewport to an identity-equivalent view (1
    /// screen px per document mm, origin at the document origin) — these
    /// tests were written and pinned against `ViewTransform::
    /// identity()`, back when `Session`'s only view was a bare,
    /// never-defaulted-to-100%-zoom `ViewTransform`. `canvas-navigation-
    /// and-selection` gives `Session` a real `Viewport` defaulting to
    /// 100% zoom (`Zoom::default()`, acceptance criterion 7's `96/25.4`
    /// px/mm) instead, so the exact-pixel-distance reasoning these two
    /// tests pin needs an explicit identity view rather than relying on
    /// the session's own default.
    fn reset_to_identity_view(session: &mut Session) {
        session.viewport = Viewport::new();
        session
            .viewport
            .zoom_about(0.0, 0.0, 1.0 / curvyo_ui_core::PX_PER_MM_AT_100);
    }

    /// Tester verification (PR #20, handles-doubled fix, 2026-10-05):
    /// `HANDLE_TOLERANCE_PX` is 16.0 (was 8.0 before that round; by this
    /// round `POINT_TOLERANCE_PX` is 16.0 too, but was still 8.0 when
    /// this test was written); at the identity view (1 screen px per
    /// document mm, `ViewTransform::identity`) a click 13px from a
    /// selected smooth node's handle endpoint — outside the old 8px
    /// radius, inside the new 16px one — must register as a handle hit.
    /// The click point is also kept far from the anchor itself (~23.8px,
    /// still outside even the now-doubled 16px node tolerance) and from
    /// the segment, so this cannot pass by accidentally hitting
    /// something else.
    #[test]
    fn a_click_13px_from_a_handle_hits_under_the_doubled_tolerance() {
        let mut session = Session::new(1);
        reset_to_identity_view(&mut session);
        session.set_tool(Tool::Pen);
        // A at (0, 0), a plain corner click.
        session.pointer_down(Point::new(0.0, 0.0), false);
        session.pointer_up(Point::new(0.0, 0.0), false, false);
        // B at (50, 0), dragged so its handle_out lands at (50, 20) —
        // a handle endpoint 20px straight up from B.
        session.pointer_down(Point::new(50.0, 0.0), false);
        session.pointer_up(Point::new(50.0, 20.0), false, false);
        session.finish_pen();

        session.set_tool(Tool::Node);
        // Select B first: handles are only hittable on a selected node.
        session.pointer_down(Point::new(50.0, 0.0), false);
        session.pointer_up(Point::new(50.0, 0.0), false, false);

        let b = session.paths()[0].anchors[1].id;
        assert_eq!(
            session.paths()[0].anchors[1].handle_out,
            Vec2::new(0.0, 20.0),
            "handle endpoint is at document (50, 20)"
        );

        // 13px from the handle endpoint (50, 20); ~23.8px from B itself
        // and far from the A-B segment, so only the handle tolerance can
        // explain a hit here.
        session.pointer_hover(Point::new(63.0, 20.0), false, false);
        assert_eq!(
            session.hovered,
            Some(Hit::Handle {
                path: session.paths()[0].id,
                anchor: b,
                slot: curvyo_document_core::HandleSlot::Out,
            }),
            "13px is outside the old 8px handle radius but inside the new 16px one"
        );
    }

    /// Pins the node-size round's own hit-test doubling, the same way
    /// `a_click_13px_from_a_handle_hits_under_the_doubled_tolerance`
    /// pins the earlier handle one: `POINT_TOLERANCE_PX` is 16.0 now
    /// (was 8.0). At the identity view, a click 13px from node A (a
    /// classic 5-12-13 offset) — outside the old 8px radius, inside the
    /// new 16px one — must register as a node hit. B sits far away
    /// (200, 0) so neither it nor the long A-B segment can explain a hit
    /// here; only the node tolerance can.
    #[test]
    fn a_click_13px_from_a_node_hits_under_the_doubled_tolerance() {
        let mut session = Session::new(1);
        reset_to_identity_view(&mut session);
        session.set_tool(Tool::Pen);
        session.pointer_down(Point::new(0.0, 0.0), false);
        session.pointer_up(Point::new(0.0, 0.0), false, false);
        session.pointer_down(Point::new(200.0, 0.0), false);
        session.pointer_up(Point::new(200.0, 0.0), false, false);
        session.finish_pen();

        session.set_tool(Tool::Node);
        let a = session.paths()[0].anchors[0].id;

        // 13px from A (0, 0) — a 5-12-13 offset, well clear of the
        // 200px-long A-B segment and of B itself.
        session.pointer_hover(Point::new(5.0, 12.0), false, false);
        assert_eq!(
            session.hovered,
            Some(Hit::Node {
                path: session.paths()[0].id,
                anchor: a,
            }),
            "13px is outside the old 8px node radius but inside the new 16px one"
        );
    }

    #[test]
    fn pack_then_open_round_trips_a_drawn_path() {
        let mut session = Session::new(1);
        session.set_tool(Tool::Pen);
        session.pointer_down(Point::new(0.0, 0.0), false);
        session.pointer_up(Point::new(0.0, 0.0), false, false);
        session.pointer_down(Point::new(10.0, 0.0), false);
        session.pointer_up(Point::new(10.0, 0.0), false, false);
        session.finish_pen();

        let bytes = session.pack("0.1.0").expect("pack");
        let reopened = Session::open(2, &bytes).expect("open");
        assert_eq!(reopened.paths().len(), 1);
    }

    /// Nothing selected, pen tool active: every toolbar action disabled.
    #[test]
    fn node_toolbar_state_is_all_false_outside_the_node_tool() {
        let session = Session::new(1);
        assert_eq!(session.node_toolbar_state(), NodeToolbarState::default());
    }

    /// A selected node enables delete/convert but not insert/make-line/
    /// make-curve (those need a segment selection).
    #[test]
    fn node_toolbar_state_for_a_selected_node() {
        let mut session = Session::new(1);
        session.set_tool(Tool::Pen);
        session.pointer_down(Point::new(0.0, 0.0), false);
        session.pointer_up(Point::new(0.0, 0.0), false, false);
        session.pointer_down(Point::new(10.0, 0.0), false);
        session.pointer_up(Point::new(10.0, 0.0), false, false);
        session.finish_pen();

        session.set_tool(Tool::Node);
        session.pointer_down(Point::new(0.0, 0.0), false);
        session.pointer_up(Point::new(0.0, 0.0), false, false);

        let state = session.node_toolbar_state();
        assert!(state.can_delete);
        assert!(state.can_convert_to_corner);
        assert!(state.can_convert_to_symmetric);
        assert!(!state.can_insert);
        assert!(!state.can_make_line);
        assert!(!state.can_make_curve);
    }

    /// A selected line segment enables insert and make-curve, not
    /// make-line; `insert_selected` then splits it and clears the
    /// selection.
    #[test]
    fn node_toolbar_state_and_insert_selected_for_a_line_segment() {
        // A long segment: its midpoint sits well outside the 16px/mm
        // point-hit tolerance around either endpoint (2026-10-05: was
        // 8px/mm, doubled alongside the node glyph), so the click below
        // lands on the segment itself rather than being read as a node
        // hit of whichever endpoint happens to be nearest.
        let mut session = Session::new(1);
        session.set_tool(Tool::Pen);
        session.pointer_down(Point::new(0.0, 0.0), false);
        session.pointer_up(Point::new(0.0, 0.0), false, false);
        session.pointer_down(Point::new(100.0, 0.0), false);
        session.pointer_up(Point::new(100.0, 0.0), false, false);
        session.finish_pen();

        session.set_tool(Tool::Node);
        session.pointer_down(Point::new(50.0, 0.0), false);
        session.pointer_up(Point::new(50.0, 0.0), false, false);

        let state = session.node_toolbar_state();
        assert!(state.can_insert);
        assert!(!state.can_make_line, "already a line");
        assert!(state.can_make_curve);
        assert!(!state.can_delete, "a segment, not a node, is selected");

        session.insert_selected();
        assert_eq!(session.paths()[0].anchors.len(), 3);
        // Nothing is selected after the insert; only the counts of `0053` criterion 23 remain.
        assert_eq!(
            session.node_toolbar_state(),
            NodeToolbarState {
                join_block: Some(curvyo_ui_core::JoinBlock::Count(0)),
                total_nodes: 3,
                ..NodeToolbarState::default()
            }
        );
    }

    /// Acceptance criteria 8-11: selecting the two ends of one open path
    /// and triggering Join through the whole `Session` surface closes
    /// it, as one merged node.
    #[test]
    fn join_selected_closes_an_open_path_through_the_session() {
        // Far enough apart that the third click does not land inside the
        // (doubled, 16px/mm at this identity view) close-path tolerance
        // around the first node.
        let mut session = Session::new(1);
        session.set_tool(Tool::Pen);
        session.pointer_down(Point::new(0.0, 0.0), false);
        session.pointer_up(Point::new(0.0, 0.0), false, false);
        session.pointer_down(Point::new(50.0, 0.0), false);
        session.pointer_up(Point::new(50.0, 0.0), false, false);
        session.pointer_down(Point::new(25.0, 50.0), false);
        session.pointer_up(Point::new(25.0, 50.0), false, false);
        session.finish_pen();

        session.set_tool(Tool::Node);
        session.pointer_down(Point::new(0.0, 0.0), false);
        session.pointer_up(Point::new(0.0, 0.0), false, false);
        session.pointer_down(Point::new(25.0, 50.0), true);
        session.pointer_up(Point::new(25.0, 50.0), false, false);
        assert!(session.node_toolbar_state().can_join);

        session.join_selected();

        let paths = session.paths();
        assert_eq!(paths.len(), 1, "still one object, now closed");
        assert!(paths[0].closed);
        assert_eq!(paths[0].anchors.len(), 2);
    }

    /// Acceptance criteria 12-15: splitting an interior node through the
    /// whole `Session` surface produces two objects.
    #[test]
    fn split_selected_on_an_interior_node_through_the_session() {
        let mut session = Session::new(1);
        session.set_tool(Tool::Pen);
        session.pointer_down(Point::new(0.0, 0.0), false);
        session.pointer_up(Point::new(0.0, 0.0), false, false);
        session.pointer_down(Point::new(10.0, 0.0), false);
        session.pointer_up(Point::new(10.0, 0.0), false, false);
        session.pointer_down(Point::new(20.0, 0.0), false);
        session.pointer_up(Point::new(20.0, 0.0), false, false);
        session.finish_pen();

        session.set_tool(Tool::Node);
        session.pointer_down(Point::new(10.0, 0.0), false);
        session.pointer_up(Point::new(10.0, 0.0), false, false);
        assert!(session.node_toolbar_state().can_split);

        session.split_selected();

        assert_eq!(session.paths().len(), 2, "two separate objects now");
        // `edit-interaction-polish` criteria 50 and 52 (superseding `0006`
        // criterion 15): exactly one of the two coincident nodes is selected,
        // so Join (needs two) and Split (needs an interior node) are off.
        let state = session.node_toolbar_state();
        assert!(!state.can_join && !state.can_split);
        assert!(state.can_delete, "one node is selected");
        // A drag from the shared point moves one end only.
        session.pointer_down(Point::new(10.0, 0.0), false);
        session.pointer_up(Point::new(10.0, 8.0), false, false);
        let ends: Vec<Point> = session
            .paths()
            .iter()
            .flat_map(|path| {
                [
                    path.anchors[0].point,
                    path.anchors[path.anchors.len() - 1].point,
                ]
            })
            .filter(|p| (p.x - 10.0).abs() < 1e-9)
            .collect();
        assert_eq!(ends.len(), 2, "both pieces still end at x = 10");
        assert!(ends.contains(&Point::new(10.0, 0.0)));
        assert!(ends.contains(&Point::new(10.0, 8.0)));
    }

    /// `specs/0006-path-merge-split-and-node-types/specification.md`
    /// acceptance criteria 6, 7, 9: the real UI flow, through the whole
    /// `Session` surface — select two *pre-existing*, unrelated path
    /// objects with the Select tool (shift-click, `canvas-navigation-
    /// and-selection`), switch to the Node tool (a rail click / `N`, not
    /// the double-click handoff), click one endpoint and shift-click an
    /// endpoint on the *other* visible path, then Join — merging two
    /// objects that were never touched by Split at all, unlike every
    /// other Join test in this file.
    #[test]
    fn select_two_objects_then_join_their_endpoints_across_paths() {
        let mut session = Session::new(1);
        session.set_tool(Tool::Pen);
        session.pointer_down(Point::new(0.0, 0.0), false);
        session.pointer_up(Point::new(0.0, 0.0), false, false);
        session.pointer_down(Point::new(50.0, 0.0), false);
        session.pointer_up(Point::new(50.0, 0.0), false, false);
        session.finish_pen();

        session.pointer_down(Point::new(0.0, 100.0), false);
        session.pointer_up(Point::new(0.0, 100.0), false, false);
        session.pointer_down(Point::new(50.0, 100.0), false);
        session.pointer_up(Point::new(50.0, 100.0), false, false);
        session.finish_pen();

        assert_eq!(session.paths().len(), 2, "two separate, unrelated objects");

        // Select tool: shift-click selects both objects together
        // (acceptance criterion 17).
        session.set_tool(Tool::Select);
        session.pointer_down(Point::new(0.0, 0.0), false);
        session.pointer_up(Point::new(0.0, 0.0), false, false);
        session.pointer_down(Point::new(0.0, 100.0), true);
        session.pointer_up(Point::new(0.0, 100.0), false, false);

        // Switch to the Node tool via the rail/shortcut, not a double-
        // click — acceptance criterion 6: every selected path object's
        // nodes are visible and editable in this one Node-tool session.
        session.set_tool(Tool::Node);
        let paths = session.paths();
        assert_eq!(paths.len(), 2, "both objects still exist, unmerged so far");

        // Click one endpoint, then shift-click an endpoint on the
        // *other* visible path (acceptance criterion 7).
        session.pointer_down(Point::new(0.0, 0.0), false);
        session.pointer_up(Point::new(0.0, 0.0), false, false);
        session.pointer_down(Point::new(0.0, 100.0), true);
        session.pointer_up(Point::new(0.0, 100.0), false, false);

        assert!(
            session.node_toolbar_state().can_join,
            "two endpoint nodes of two different open path objects: joinable (AC 8, 9)"
        );

        session.join_selected();

        let paths = session.paths();
        assert_eq!(paths.len(), 1, "the two objects merged into one (AC 9)");
        assert_eq!(
            paths[0].anchors.len(),
            3,
            "2 + 2 anchors, minus the merged pair"
        );
        assert!(!paths[0].closed);
    }

    /// `docs/design-system.md`: path nodes are drawn by the Node tool
    /// only — not in Select (or any other) tool, where they used to
    /// appear as grey squares on every path.
    #[test]
    fn path_nodes_are_drawn_only_while_the_node_tool_is_active() {
        let mut session = Session::new(1);
        session.set_tool(Tool::Pen);
        session.pointer_down(Point::new(0.0, 0.0), false);
        session.pointer_up(Point::new(0.0, 0.0), false, false);
        session.pointer_down(Point::new(50.0, 0.0), false);
        session.pointer_up(Point::new(50.0, 0.0), false, false);
        session.finish_pen();

        session.set_tool(Tool::Select);
        assert!(!session.decoration_input().show_nodes);
        let select_triangles = session.draw_list().triangle_count();

        session.set_tool(Tool::Node);
        assert!(session.decoration_input().show_nodes);
        // Two nodes, each outline + fill quad (4 triangles per node).
        assert_eq!(session.draw_list().triangle_count(), select_triangles + 8);
    }

    /// The bug this round fixes: `decoration_input()` used to zip
    /// `selection.nodes()` against `selection.path()`, which is `None`
    /// for a genuine cross-path selection — so neither of two selected
    /// nodes on two different paths ever reached `DecorationInput`, and
    /// neither drew as selected. Confirms both land in `selected_nodes`
    /// now, directly, without rendering a frame.
    #[test]
    fn decoration_input_includes_every_selected_node_across_two_different_paths() {
        let mut session = Session::new(1);
        session.set_tool(Tool::Pen);
        session.pointer_down(Point::new(0.0, 0.0), false);
        session.pointer_up(Point::new(0.0, 0.0), false, false);
        session.pointer_down(Point::new(50.0, 0.0), false);
        session.pointer_up(Point::new(50.0, 0.0), false, false);
        session.finish_pen();
        session.pointer_down(Point::new(0.0, 100.0), false);
        session.pointer_up(Point::new(0.0, 100.0), false, false);
        session.pointer_down(Point::new(50.0, 100.0), false);
        session.pointer_up(Point::new(50.0, 100.0), false, false);
        session.finish_pen();
        let (path_a, path_b) = {
            let paths = session.paths();
            (paths[0].id, paths[1].id)
        };

        session.set_tool(Tool::Node);
        session.pointer_down(Point::new(0.0, 0.0), false);
        session.pointer_up(Point::new(0.0, 0.0), false, false);
        session.pointer_down(Point::new(0.0, 100.0), true);
        session.pointer_up(Point::new(0.0, 100.0), false, false);

        let input = session.decoration_input();
        assert_eq!(input.selected_nodes.len(), 2);
        assert!(input.selected_nodes.iter().any(|&(p, _)| p == path_a));
        assert!(input.selected_nodes.iter().any(|&(p, _)| p == path_b));
    }
}
