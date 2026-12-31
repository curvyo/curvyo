//! The Curvyo geometry kernel (ADR 0003 §1): the narrow slice of
//! operations that need to know what a cubic Bézier is, for
//! `path-node-editing`'s hit-testing — nearest-point-on-segment and de
//! Casteljau subdivision (`specs/0002-path-node-editing/adrs.md`, "the
//! path/node crate boundary").
//!
//! Pure and wasm-compatible (`CLAUDE.md` §6): no filesystem, network,
//! clock, threads or UI. `curvyo-document-core`'s newtypes
//! ([`curvyo_document_core::Point`], [`curvyo_document_core::Vec2`],
//! [`curvyo_document_core::Length`], [`curvyo_document_core::Tolerance`])
//! are this crate's only input/output types besides [`Subdivision`] — no
//! `kurbo` type crosses this crate's public API. `Tolerance` itself lives
//! in `document-core` (ADR 0002 §3 names it there, alongside `Length`), so
//! `curvyo-ui-core`'s hit-testing and this crate's own nearest/subdivide
//! share the exact same type without this crate inventing one.

#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod boolean;
mod boolean_cleanup;
mod boolean_grid;
mod bspline;
mod carve_axis;
mod centre_line;
mod clip_region;
mod convex_hull;
mod corner_round;
mod cubic_fit;
mod curve_chords;
mod curve_contacts;
mod curve_cuts_of;
mod curve_intersections;
mod curve_pairs;
mod curve_settle;
mod dash_fit;
mod dash_sections;
mod direction;
mod flatten;
mod flatten_path;
mod fracture;
mod fuse;
mod interior;
mod lasso_envelope;
mod measured_polyline;
mod medial_axis;
mod nib_sweep;
mod node_cleanup;
mod node_turn;
mod offset;
mod offset_finish;
mod offset_pieces;
mod offset_polyline;
mod offset_rebuild;
mod open_parallel;
mod outline_nesting;
mod outline_refit;
pub mod outline_tabs;
mod outline_touch;
mod path_measure;
mod path_nesting;
mod path_order;
mod path_reduce;
mod path_simplify;
mod pattern;
mod point_fit;
mod point_um;
mod profile_splice;
mod region_contact;
mod run_refit;
mod segment;
mod segment_divide;
mod spiro;
mod spiro_approx;
mod spiro_solver;
mod stack_regions;
mod stroke_dash;
mod stroke_fit;
mod stroke_loops;
mod stroke_markers;
mod stroke_outline;
mod stroke_shapes;
mod variable_stroke;
mod visible_region;
mod weld;
mod weld_lines;
mod width_profile;

pub use boolean::{BooleanError, BooleanOp, BooleanResult, Outline, boolean, signed_area_mm2};
pub use boolean_grid::MAX_COORDINATE_MM;
pub use bspline::{SplineControl, SplineCubic, SplineError, evaluate_bspline};
pub use carve_axis::{CARVE_TOLERANCE_MM, CarveAxis, CarveSample, carve_axis};
pub use centre_line::{
    CentreLines, CentreOptions, CentrePath, CentreRole, CentreSkeleton, CentreStages,
    DEFAULT_JOIN_TIPS, DEFAULT_OPTIMISE, DEFAULT_THICK_PARTS, KeptRegion, StageRuns,
};
pub use clip_region::{CLIP_TOLERANCE, ClipArea, ClipRegionError, clip_closed, clip_open};
pub use convex_hull::convex_hull;
pub use corner_round::{
    MIN_FIT_MM, OutlineRounding, RoundAnchor, RoundedNode, RoundingStats, round_outline,
};
pub use curve_cuts_of::cut_parameters_of;
pub use curve_intersections::{CutParameter, cut_parameters};
pub use curvyo_document_core::Tolerance;
pub use dash_fit::{DashSpan, fitted_dash_pieces, fitted_dash_spans};
pub use direction::direction_of_degrees;
pub use flatten::flatten_outline;
pub use flatten_path::flatten_path;
pub use fracture::{Fracture, fracture_cells};
pub use fuse::{FuseError, Fused, fuse_cut_out, fuse_stencil};
pub use interior::{OutlineTriple, contains_point_in_outlines};
pub use lasso_envelope::LassoEnvelope;
pub use measured_polyline::MeasuredPolyline;
pub use medial_axis::CentreLineError;
pub use nib_sweep::{NIB_THICKNESS, NibSweepError, nib_sweep_outline};
pub use node_cleanup::{CLEAN_UP_MM, KeptNode, OutlineCleanup, clean_outline};
pub use node_turn::{DEFAULT_CORNER_DEGREES, is_corner, node_turn};
pub use offset::{
    OffsetAnchor, OffsetError, OffsetJoin, OffsetOutlines, offset, offset_distance_is_zero,
};
pub use offset_pieces::miter_within_limit;
pub use open_parallel::open_parallel;
pub use outline_nesting::{Nesting, outline_area_mm2, outline_has_area, outline_nesting};
pub use outline_refit::{REFIT_NODE_SPACING, REFIT_TOLERANCE, refit_outlines};
pub use outline_touch::{TOUCH_DISTANCE_MM, touching_outlines};
pub use path_measure::{PathMeasure, PathSample};
pub use path_nesting::{NestPath, path_parents};
pub use path_order::{
    OrderPath, OrderUnit, OrderedRun, PathEntry, nearest_order, order_paths, path_run, path_starts,
};
pub use path_reduce::{ReductionJob, ReductionOptions, ReductionOrder, reduce_order};
pub use path_simplify::{
    Progress, Simplified, SimplifiedNode, SimplifyJob, SimplifyOptions, SimplifyOutline,
    UnchangedReason, simplify_outlines,
};
pub use pattern::{
    PATTERN_MAX_PIECES, PATTERN_MAX_WORK, PATTERN_NOTE_PIECES, PatternError, PatternFrame,
    PatternOutline, PatternPiece, pattern_pieces, pattern_pieces_of,
};
pub use point_fit::{FitError, PointPair, SimilarityFit, fit_similarity};
pub use point_um::{PointUm, mm_of_um, um_of_mm};
pub use profile_splice::{BLEND_MM, KEPT_MM, OldWidths, SpliceSpan, profile_splice};
pub use run_refit::{RunRefit, refit_run};
pub use segment::{
    BentHandles, Subdivision, bend_segment_handles, nearest_point_on_segment, segment_bounds,
    subdivide_at_parameter,
};
pub use segment_divide::{DividedNode, DividedSegment, divide_segment};
pub use spiro::{
    SpiroControl, SpiroCubic, SpiroError, SpiroShape, evaluate_spiro, solve_spiro, spiro_cubics,
};
pub use stack_regions::StackError;
pub use stroke_dash::DashPiece;
pub use stroke_fit::{
    CORNER_DEGREES, ChunkView, FittedStroke, LiveFit, MIN_ACCURACY_MM, SEAM_SPACING_MM, StartPin,
    StrokeSample, fit_stroke,
};
pub use stroke_outline::{StrokeOutlineError, StrokeShape, stroke_outline};
pub use stroke_shapes::{
    DrawnShape, StrokeBox, minimum_area_box, recognise_stroke, recognise_timed_stroke,
};
pub use variable_stroke::{VariableStrokeError, variable_stroke_outline};
pub use visible_region::{Visible, visible_regions};
pub use weld::{Welded, weld};
pub use width_profile::{WidthPoint, WidthProfile};
