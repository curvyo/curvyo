//! The CNC milling extension (ADR 0097 §2, `specs/0161-cnc-output`): its manifest, profiles,
//! tools, the Profile (with tabs), Pocket, Drill and V-carve toolpaths, the job's moves, its
//! checks, the arc fit, the G-code writer of every dialect and the material simulation. It receives document data as
//! arguments and never writes.

#![forbid(unsafe_code)]
#![cfg_attr(
    test,
    allow(clippy::unwrap_used, clippy::expect_used, clippy::float_cmp)
)]

mod arc_fit;
mod bore;
mod builtins;
mod chamfer;
mod chamfer_options;
mod change_route;
mod change_sequence;
mod change_setup;
mod change_setup_file;
mod changer_file;
mod changer_sequence;
mod changer_setup;
mod checks;
mod clearing;
mod cutter_checks;
mod dogbone;
mod drill;
mod entry;
mod face;
mod flat_options;
mod gcode;
mod generator_units;
pub mod height_map;
mod item_form;
mod job;
mod job_moves;
mod job_passes;
mod job_pocket;
mod job_reference_marks;
mod keep_out;
mod machine_config;
mod machine_db_profile;
pub mod machine_read;
mod manifest;
mod material;
mod material_calc;
mod material_feeds;
mod material_file;
mod material_starters;
mod operation;
mod operation_options;
mod operation_options_read;
mod operation_options_write;
mod operation_passes;
mod pocket;
mod pocket_options;
mod pocket_passes;
mod pocket_units;
pub mod probe_cycle;
mod profile;
mod profile_copy;
mod profile_file;
mod profile_tabs;
mod profile_toolpath;
mod raise_over;
mod stock;
mod stock_legacy;
mod stock_region;
mod tool_builtins;
mod tool_change;
mod tool_feeds;
mod tool_file;
mod tool_kind;
mod tool_runs;
mod tools;
mod units {
    //! The units the writers read live in `machine-formats-core`; the generator's own are `generator_units`.
    pub use crate::generator_units::{
        AccelMmS2, AngleDeg, ChamferWidth, CuttingLength, CuttingSpeed, EngagementPct,
        FeedPerTooth, Flutes, LeaveMm, PocketOffset, SafeRange, SpacingPct, Span, StepDown,
        StepOverPct, TabCount, TabHeight, TabWidth, TipMm, ToolDiameter,
    };
    pub use machine_formats_core::units::{
        Depth, DrawbarDwellS, FeedMmMin, Peck, PlateMm, ProbeFeedMmMin, Rpm, SpinDownS, SpinUpS,
    };
}
mod vcarve;
mod vcarve_options;
mod work;

pub use arc_fit::{ArcFits, fit_arcs, fit_arcs_held};
pub use bore::{BoreRings, bore_item};
pub use builtins::{BUILTINS, Builtin, DEFAULT_BUILTIN, GENERIC_GRBL_ROUTER, builtin};
pub use chamfer::chamfer_item;
pub use chamfer_options::width_limit;
pub use change_route::{
    FlagKind, Leg, LegFlag, LegKind, Obstacle, RouteCheck, TOP_CLEARANCE_MM, check as route_check,
    legs as change_legs, raised_safe_z,
};
pub use change_sequence::{
    Actor, Approach, ChangeSequence, HoldKind, Occasion, ProbeLine, Step, StepKind, sequence,
};
pub use change_setup::{
    ChangeSetup, DEFAULT_SPIN_DOWN_S, MachineTravel, MachineXy, MachineZ, Measure, Scenario,
    SetupError, StockTop, WorkXy, default_travel,
};
pub use change_setup_file::{read_setup, scenario_key, write_setup};
pub use changer_file::{path_key, read_changer, write_changer};
pub use changer_sequence::{ChangerSequence, ChangerStep, changer_sequence};
pub use changer_setup::{
    ChangerError, ChangerPath, ChangerSetup, Drawbar, DrawbarWord, POCKET_GAP_MM, Pocket, Sensor,
};
pub use checks::{
    EDGE_TOLERANCE_MM, covered_paths_text, deeper_than_bit_text, gone_text, into_bed_mm,
    into_bed_text, into_edge_text, larger_holes_text, needs_ball_text, outside_page, outside_stock,
    outside_stock_text, outside_work_area, passes_line, plunge_line, skip_text, uncut_middle_text,
};
pub use clearing::{
    ClearPath, ClearPlan, Cleared, Clearing, Helix, Pattern, WalkCounts, pocket_area, pocket_item,
};
pub use cutter_checks::{
    centre_cut_line, cutting_length_line, flute_form_line, grouped, spindle_range_line,
};
pub use dogbone::{SlotRings, dogbone_item};
pub use drill::{DrillPoint, LARGER_TOLERANCE_MM, PECK_CLEAR_MM, PECK_REENTRY_MM, drill_point};
pub use entry::{Entry, HalfTurn, RampAngle, helix, helix_turns, ramp_legs};
pub use face::{Raster, RasterSpan, face_item, work_area_item};
pub use flat_options::{Area, FlatOptions, RasterAngle, Style};
pub use gcode::{
    CHORD_TOLERANCE, CanonicalJob, ChangeSource, FRAME_FEED_MM_MIN, FrameHeader, FrameShape,
    GcodeHeader, JobData, MAX_LINE, OutputFormat, OutputPair, PassStart, SetupWrite, WrittenHold,
    canonical_data, canonical_job_mapped, canonical_job_mapped_outputs, canonical_pass_starts,
    change_plan_changer, change_plan_described, frame_outline, move_lines, number, pass_starts,
    write_canonical, write_frame, write_gcode, write_gcode_changer, write_gcode_changer_raised,
    write_gcode_changer_within, write_gcode_setup, written,
};
pub use item_form::{
    Circle, FORM_TOLERANCE_MM, MIN_POLYGON_SIDES, Rectangle, circle, rectangle, regular_polygon,
    round_form,
};
pub use job::{
    JobOperation, OperationLoops, build_job, build_job_flat, item_loops, job_from_loops,
};
pub use job_moves::arc_length;
pub use job_moves::{ArcTo, CncJob, DrillCycle, JobMarks, Move, MoveKind, OperationReport, Skip};
pub use job_reference_marks::{
    NoMarks, REFERENCE_MARKS_FIELD, ReferenceMarks, SPOT_DEPTH_MM, Site, cutting_bounds,
    page_um_of, with_marks,
};
pub use keep_out::{
    ABOVE_MM, Clearance, CrossKind, Crossing, KeepOut, LegArc, Level, MAX_HEIGHT_MM, PathLeg,
    Reach, SIDE_MARGIN_MM, TOLERANCE_MM, Tolerance, Top, Xyz, crossings, default_height,
    grow_polygon,
};
pub use machine_config::{config_from_profile, profile_with_config};
pub use machine_db_profile::{output_format_of, pick_state, profile_from};
pub use manifest::{ADD_PAGE_COMMIT_LABEL, PROCESS_ID, WORD, manifest};
pub use material::{CncMaterial, MATERIAL_COPY_FIELD, MAX_NOTE_CHARS, SAFE_RANGE_FIELD};
pub use material_calc::{
    Calculated, FZ_BAND_HIGH_PER_MILLE, FZ_BAND_LOW_PER_MILLE, FzWindow, MachineLimits, PLUNGE_PCT,
    Reason, calculate, default_step_down, fz_nm_text, fz_text, fz_window, reason_text, vc_text,
};
pub use material_feeds::{NumberSource, PageMaterial, ToolNumbers, numbers_for, operation_numbers};
pub use material_file::{
    MATERIAL_FORMAT_VERSION, MAX_MATERIAL_BYTES, MaterialError, is_cnc_material_record,
    merge_cnc_material_record, read_cnc_material_record, write_cnc_material_record,
};
pub use material_starters::{STARTER_IDS, STARTER_SOURCE, is_starter, starter, starters};
pub use operation::{Direction, OpKind, PROFILE_KIND, Side};
pub use operation_options::{
    DEFAULT_DEPTH_MM, DEFAULT_PECK_MM, KIND_DEPTH_MM, OperationSettings, first_tool_for,
};
pub use pocket::{PocketRings, clear_band, pocket_band, pocket_rings};
pub use pocket_options::{
    DEFAULT_ENGAGEMENT_PCT, DEFAULT_SPACING_PCT, DEFAULT_STEP_OVER_PCT, PocketOptions,
};
pub use pocket_passes::{MAX_PASS_NAME_CHARS, MAX_PASSES, PassKind, PocketPass, pass_name};
pub use pocket_units::{
    PassOperation, PassUnit, edge_item, into_edge, pass_operations, pass_units,
};
pub use profile::{CncProfile, CncValues, JUNCTION_DEVIATION_MM, MAX_NAME_CHARS};
pub use profile_copy::{CncCopy, CopyRead, differs, read_copy, resize_anchor, write_copy};
pub use profile_file::{
    MAX_RECORD_BYTES, RECORD_FORMAT_VERSION, ReadSets, RecordError, WriteSets, merge_cnc_record,
    read_record, write_record,
};
pub use profile_tabs::{
    OwnMillTabs, ProfileTabs, TabLift, cut_pieces, lift_stretches, measured_outline, outline_spans,
    place_tabs, placed_text, tab_count_for,
};
pub use profile_toolpath::{
    BAND_TOLERANCE_MM, FLATTEN_TOLERANCE_MM, ItemLoops, ItemOutline, OFFSET_TOLERANCE_MM, ToolLoop,
    band_of_pieces, band_rings, band_rings_of_width, profile_loops,
};
pub use raise_over::{RaiseOver, raise_over_fixtures, toolpath_legs};
pub use stock::{
    DEFAULT_INTO_BED_MM, DEFAULT_THICKNESS_MM, MAX_INTO_BED_MM, MIN_THICKNESS_MM,
    STOCK_OBJECT_FIELD, Stock, StockRead, StockRegister, typed_into_bed, typed_thickness,
};
pub use stock_legacy::{LEGACY_STOCK_FIELD, LegacyStock};
pub use stock_region::StockRegion;
pub use tool_builtins::{BUILTIN_TOOL_IDS, builtin_tool, builtin_tools, is_builtin_tool};
pub use tool_change::{
    DEFAULT_CHANGE_HEIGHT_MM, DEFAULT_SPIN_UP_S, REMOVE_CLIP, ToolChange, change_text,
    stick_out_text,
};
pub use tool_feeds::{
    DEFAULT_MATERIAL, FeedRow, MAX_FEED_ROWS, MAX_TOOL_NAME_CHARS, material_names, no_feeds_text,
    tool_name,
};
pub use tool_file::{
    LibraryTool, MAX_TOOL_BYTES, TOOL_FORMAT_VERSION, TOOLS_DIR, ToolError, merge_tool_record,
    read_tool_record, write_tool_record,
};
pub use tool_runs::{
    GROUP_BY_TOOL_FIELD, TOOL_ORDER_FIELD, ToolRun, grouped_order, renumber, run_order, tool_order,
    tool_runs,
};
pub use tools::{
    DEFAULT_TOOL_ID, FluteForm, MATERIAL_FIELD, TOOLS_FIELD, Tool, ToolKind, read_tools,
    write_tools,
};
pub use units::{
    AccelMmS2, AngleDeg, ChamferWidth, CuttingLength, CuttingSpeed, Depth, DrawbarDwellS,
    EngagementPct, FeedMmMin, FeedPerTooth, Flutes, LeaveMm, Peck, PlateMm, PocketOffset,
    ProbeFeedMmMin, Rpm, SafeRange, SpacingPct, Span, SpinDownS, SpinUpS, StepDown, StepOverPct,
    TabCount, TabHeight, TabWidth, TipMm, ToolDiameter,
};
pub use vcarve::{CarvePath, CarvePoint, VCarve, capped_radius, vcarve};
pub use work::{WorkPoint, page_to_work, work_to_page};

use curvyo_extension_core::{Extension, Manifest};

/// The CNC milling workbench as a compiled-in extension (ADR 0080 §1): `manifest` only.
#[derive(Debug, Clone, Copy)]
pub struct Cnc;

/// The one value the registry holds (`curvyo-ui-core/src/extensions.rs`).
pub static CNC: Cnc = Cnc;

impl Extension for Cnc {
    fn manifest(&self) -> Manifest {
        manifest()
    }
}
