//! The Curvyo draw-list builder (ADR 0001 §4, ADR 0011 §1): document
//! snapshot + view transform + decoration input → flat draw list,
//! tessellated with `lyon` (`specs/0002-path-node-editing/adrs.md`).
//!
//! Pure and wasm-compatible (`CLAUDE.md` §6): no filesystem, network,
//! clock, threads, UI or GPU access — `curvyo-editor-wasm` owns the
//! `wgpu` device/surface and uploads this crate's output as a vertex
//! buffer, applying the same [`curvyo_document_core::ViewTransform`]
//! uniformly to every vertex. Depends on `curvyo-document-core` only
//! (ADR 0011 §3): it cannot read `curvyo-ui-core`'s selection directly,
//! which is why [`DecorationInput`] exists.

#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod artwork;
mod artwork_cache;
mod carrier_line;
mod centre_line_preview;
mod clip_span;
mod clone_marks;
mod cnc_flat_symbol;
mod color;
mod context_dim;
mod dash;
mod dash_fitted;
mod dash_walk;
mod decorations;
mod direction_marks;
mod document_area;
mod fill;
mod fixture_look;
mod fixture_overlay;
mod glyphs;
mod gradient_fill;
mod grid_lines;
mod group_box;
mod guide_style;
mod handwriting_overlay;
mod head_rings;
mod history_preview;
mod image_layer;
mod job_reference_marker;
mod kind_symbol;
mod line_looks;
mod live_preview;
mod marker_place;
mod markers;
mod marks_overlay;
mod marquee_overlay;
mod move_axes;
mod node_opacity;
mod offset_preview;
mod operation_hatch;
mod operation_look;
mod operation_object;
mod operation_symbol;
mod origin_marker;
mod outline_brush_preview;
mod pen_cue;
mod pen_preview;
mod pencil_cues;
mod pencil_preview;
mod plotter_symbol;
mod reference_box;
mod refusal_outline;
mod select_box;
mod select_decoration;
mod shape_preview;
mod shared_outline;
mod stitch_symbol;
mod stroke;
mod text_edit_overlay;
mod theme;
mod tiling_overlay;
mod toolpath_look;
mod trace_mask_overlay;
mod width_handles;

pub use artwork::{
    build_artwork, build_artwork_clipped, build_artwork_greyed, build_artwork_with_guides,
};
pub use artwork_cache::{ArtworkCache, build_artwork_cached};
pub use carrier_line::{build_carrier_hover, build_carrier_lines, build_carrier_picked};
pub use centre_line_preview::build_centre_line_preview;
pub use clip_span::{ClipMark, ClipPlan};
pub use clone_marks::{CloneTrace, build_clone_marks, build_no_solution_outlines};
pub use color::RgbaColor;
pub use context_dim::{CONTEXT_DIM, dim_outside};
pub use decorations::{DecorationInput, Hovered};
pub use direction_marks::{
    ARROW_CAP, DirectionMarks, DirectionOutline, build_direction_marks, direction_marks,
};
pub use document_area::{
    CheckerGrid, background_at, build_document_area, build_page_areas, build_page_areas_with_grids,
    checker_grid, checker_tone,
};
pub use fill::fill_rings;
pub use fixture_look::{
    BoardLook, FixtureLook, GridLook, PinLook, ScrewLook, SlotLook, SlotOutline, StopLook,
    TapeLook, TickLook, build_fixture_look, build_stock_board,
};
pub use fixture_overlay::{
    build_fixture_box, build_fixture_ghost, build_fixture_preview, build_slot_cue,
};
pub use glyphs::{DrawList, Vertex, push_thick_line, thick_line};
pub use gradient_fill::{
    GradientSpan, STOP_TEXTURE_WIDTH, StopTexel, StopTexture, placed_gradient, stop_texels,
};
pub use grid_lines::{GridStroke, build_grid_lines, grid_ink};
pub use group_box::{GroupBoxKind, GroupDecorationInput};
pub use handwriting_overlay::{
    build_handwriting_guide, build_handwriting_ink, build_handwriting_ring,
};
pub use head_rings::{head_ring, target_ring, target_ring_in};
pub use history_preview::{build_history_preview, build_history_preview_greyed};
pub use image_layer::{ImageQuad, build_unreadable_frame};
pub use job_reference_marker::job_reference_marker;
pub use line_looks::{ENGRAVE_PATTERN_PX, WAVY_WAVE_PX, push_pattern_line, push_wave_line};
pub use live_preview::{build_drag_ghost, build_live_edit_preview};
pub use marks_overlay::{MarkLine, MarkRound, MarkTone, build_marks_overlay};
pub use marquee_overlay::{MarqueeOverlay, build_marquee_overlay};
pub use move_axes::{LockedAxis, MoveAxes, build_move_axes};
pub use node_opacity::{drawn_leaves, drawn_leaves_with, fade_fill, faded};
pub use offset_preview::{
    OffsetCenterState, OffsetHandleState, PreviewAnchor, build_hollow_outlines,
    build_node_reduction_preview, build_offset_center_handle, build_offset_grown_box,
    build_offset_handles, build_offset_preview, build_preview_outline,
};
pub use operation_hatch::{
    HATCH_LINES_PER_OBJECT, flatten, hatch_list, object_polygons, stroke_hatch_list,
};
pub use operation_look::{OperationLook, look_style};
pub use operation_object::{engrave_cell_edge, outer_outlines, restyled};
pub use operation_symbol::{
    CHIP_CAP, CellMark, ChipItem, Glyph, HANDLE_GAP_PX, MarkedCell, PillCell, chips_list,
    chips_list_clear_of, chips_list_marked, pill_cells, pill_width,
};
pub use origin_marker::{ORIGIN_MARKER_MIN_PAGE_PX, build_origin_marker};
pub use outline_brush_preview::{
    PreviewNib, build_nib_marker, build_outline_chunk, build_outline_end,
};
pub use pen_cue::{ClosingCue, PenCue, build_pen_cue};
pub use pen_preview::{CurvePreview, build_curve_pen_preview, build_pen_preview};
pub use pencil_cues::{
    PencilCue, build_hold_ring, build_pencil_cue, build_redraw_veil, build_segment_band,
    dim_draw_list,
};
pub use pencil_preview::{
    PencilChunkDraw, build_pencil_chunk, build_pencil_end_cap, build_pencil_preview,
    build_pencil_rope,
};
pub use reference_box::{ReferenceBoxInput, ReferenceMark};
pub use refusal_outline::build_refusal_outlines;
pub use select_box::{SelectDecorationInput, SelectionBox, build_context_outline};
pub use select_decoration::{TransformDecorationInput, TransformGlyphKind, TransformHandleGlyph};
pub use shape_preview::build_shape_live_preview;
pub use text_edit_overlay::{TextEditOverlay, build_text_edit_overlay};
pub use theme::{
    CANVAS_BG, CHECKER_A, CHECKER_B, GUIDE, OP_CHIP_GROUND, OP_CUT, OP_ENGRAVE_HATCH, OP_INK,
    OP_LANE_LINE, OP_MUTED_INK, PASTEBOARD_BG, PEN_ROPE, PREVIEW_FILL, PREVIEW_NEW,
};
pub use tiling_overlay::{KnobState, TilingCircleGuide, build_tiling_circle};
pub use toolpath_look::{
    MAX_ARROWS, RING_DIAMETER_PX, RING_OFFSET_PX, ToolpathArrow, ToolpathHead, ToolpathLook,
    ToolpathSegment, ToolpathStroke, build_toolpath, toolpath_marks, toolpath_segments,
};
pub use trace_mask_overlay::{
    TraceLassoDraft, TraceMaskOutline, TraceMaskOverlay, TraceMaskSelection,
    build_trace_mask_overlay,
};
pub use width_handles::{WIDTH_DIAMOND_PX, WidthDiamond, build_width_diamonds};

use curvyo_document_core::{PathSnapshot, ViewTransform};

fn screen_px_to_mm(view: ViewTransform, px: f64) -> f64 {
    px / view.scale()
}

/// Builds the Node tool's decorations alone (nodes, handles, hover rings and
/// the selected-segment overlay) for `paths`, drawn over the artwork.
#[must_use]
pub fn build_decorations(
    paths: &[PathSnapshot],
    view: ViewTransform,
    input: &DecorationInput,
) -> DrawList {
    decorations::build(paths, view, input)
}

/// Builds the Select tool's own decoration geometry for this frame: a
/// plain bounding box per selected/hovered object, no shape handles, no
/// path nodes (acceptance criteria 14, 15, 20;
/// `specs/0004-canvas-navigation-and-selection/specification.md`'s "a new,
/// unified 'selected' indicator").
#[must_use]
pub fn build_select_draw_list(view: ViewTransform, input: &SelectDecorationInput) -> DrawList {
    select_box::build(view, input)
}

/// Builds the pale red true bounding box of a move (`specs/0047-transform-polish/` criteria 33
/// to 36): drawn below the blue outlines and the selection box.
#[must_use]
pub fn build_reference_box_draw_list(view: ViewTransform, input: &ReferenceBoxInput) -> DrawList {
    reference_box::build_box(view, input)
}

/// Builds the marks of the nine reference points of the open typed move (criterion 39): drawn
/// above the artwork, the box and the handles.
#[must_use]
pub fn build_reference_marks_draw_list(view: ViewTransform, input: &ReferenceBoxInput) -> DrawList {
    reference_box::build_marks(view, input)
}

/// Builds the group box of a multi-selection with the lighter member boxes
/// under it (`specs/0019-multi-object-transform/` criteria 1 to 8, 13).
#[must_use]
pub fn build_group_draw_list(view: ViewTransform, input: &GroupDecorationInput) -> DrawList {
    group_box::build(view, input)
}

/// Builds the Select tool's own transform-handle overlay for this frame
/// (acceptance criteria 1, 14-17, 22 of `specs/0005-object-transform/
/// specification.md`): the 8 resize + 1 rotate handles of a single
/// selected object, plus the active pivot marker during a drag.
#[must_use]
pub fn build_transform_draw_list(
    view: ViewTransform,
    input: &TransformDecorationInput,
) -> DrawList {
    select_decoration::build_transform_handles(view, input)
}

#[cfg(test)]
mod tests {
    use curvyo_document_core::{AnchorId, Document, NewAnchor, ObjectSnapshot, Point};

    use super::*;

    #[test]
    fn build_artwork_draws_a_path_and_decorations_are_separate() {
        let document = Document::new(1);
        let path = document.create_path(
            &[
                NewAnchor::corner(AnchorId::new(1, 1), Point::new(0.0, 0.0)),
                NewAnchor::corner(AnchorId::new(1, 2), Point::new(20.0, 0.0)),
            ],
            false,
        );
        let snapshot = document.path(path).expect("exists");
        let artwork = build_artwork(
            &[ObjectSnapshot::Path(snapshot.clone())],
            ViewTransform::identity(),
        );
        assert_ne!(artwork.triangles.len(), 0);
        let decorations = build_decorations(
            &[snapshot],
            ViewTransform::identity(),
            &DecorationInput::default(),
        );
        assert_eq!(decorations.triangles.len(), 0, "no nodes unless asked for");
    }

    #[test]
    fn an_empty_document_produces_an_empty_draw_list() {
        let list = build_artwork(&[], ViewTransform::identity());
        assert_eq!(list.triangles.len(), 0);
    }
}

mod snap_marker;
pub use snap_marker::{SnapMarkerSegment, build_snap_marker};

mod dimension_marks;
mod measure_marks;
pub use dimension_marks::{
    DimensionLook, DimensionMarkDrawing, build_dimension_marks, dimension_arrow_outline,
};
pub use measure_marks::{
    build_measure_dots, build_measure_line, build_measure_radius, build_pick_band,
};
mod sketch_overlay;
pub use sketch_overlay::{
    SketchAxisState, SketchPointGlyph, build_sketch_axes, build_sketch_capture_marker,
    build_sketch_lock_guide, build_sketch_overlay, build_sketch_preview, build_sketch_solved,
};
