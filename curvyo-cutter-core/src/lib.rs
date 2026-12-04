//! The cutting plotter extension (ADR 0097 §2, `specs/0159-cutting-plotter`): its manifest,
//! profiles, operations, job and writers (Design Space SVG, HPGL, GPGL, DXF, `CutcutGo`). It
//! receives document data as arguments and never writes.

#![forbid(unsafe_code)]
#![cfg_attr(
    test,
    allow(clippy::unwrap_used, clippy::expect_used, clippy::float_cmp)
)]

mod builtins;
mod clamps;
mod cut_area;
mod cut_depth;
mod cutcutgo;
mod gcode_text;
mod job;
mod job_assemble;
mod knife_path;
mod manifest;
mod material;
mod material_file;
mod material_link;
mod numbers;
mod operation;
mod operation_options;
mod option_range;
mod perforate;
mod picks;
mod play;
mod profile;
mod profile_copy;
mod profile_file;
mod test_cut;
mod tools;
mod weeding;
mod weeding_options;
mod write_cutcutgo;
mod write_dxf;
mod write_gpgl;
mod write_hpgl;
mod write_svg;

pub use builtins::{
    BROTHER_SCANNCUT_SDX, BUILTINS, Builtin, CRICUT_MAKER_3, CRICUT_MAKER_CUTCUTGO,
    DEFAULT_BUILTIN, GENERIC_HPGL_CUTTER, GRAPHTEC_CE6000_60_PLUS, SILHOUETTE_CAMEO_4,
    SILHOUETTE_CAMEO_5, SILHOUETTE_PORTRAIT_3, builtin,
};
pub use clamps::{Clamp, ClampTool, ToolChange, ToolPlan};
pub use curvyo_library_core::{NamedArea, WorkArea};
pub use cut_area::{CUT_AREA_TOLERANCE_MM, Rect, outside_cut_area};
pub use cut_depth::{CutDepth, Depth, KEY_DEPTH, KEY_THROUGH_PRESSURE, THROUGH_Z_UM};
pub use gcode_text::MAX_LINE;
pub use job::{
    CutterJob, FLATTEN_MM, ItemOutline, ItemPath, JobItem, JobMove, JobOperation, Lengths,
    MoveKind, OperationRun, PathOperation, RunPath, build_job, item_paths, order_job,
};
pub use knife_path::{TURN_ABOVE_DEG, knife_path};
pub use manifest::{ADD_PAGE_COMMIT_LABEL, PROCESS_ID, WORD, manifest};
pub use material::{
    CutTest, CutterMaterial, CutterSet, MATERIAL_TEXT_CHARS, MachineTie, MaterialSpeed,
    MaterialTool, SetSource, Thickness, design_space_setting, edit_set, material_name,
    operation_tool, thickness_of,
};
pub use material_file::{
    MATERIAL_FORMAT_VERSION, MAX_MATERIAL_BYTES, MaterialError, is_cutter_material_record,
    merge_cutter_material_record, read_material_record, write_material_record,
};
pub use material_link::{KEY_MATERIAL, MaterialLink, SeenSet, linked_settings};
pub use numbers::{Passes, PressurePct, SpeedMmS};
pub use operation::{
    CutterSettings, Field, KEY_PASSES, KEY_PRESSURE, KEY_SPEED, OpKind, edit_setting,
};
pub use operation_options::{
    BLADE_OFFSET, CUT_LENGTH, DashLengths, GAP_LENGTH, Hundredths, KEY_BLADE_OFFSET,
    KEY_CUT_LENGTH, KEY_GAP_LENGTH, KEY_OVERCUT, KEY_TOOL, Knife, OVERCUT, OptionRange,
    PathOptions, ScoreTool,
};
pub use perforate::dashes;
pub use picks::{Blade, Carriage, FoilSize, KEY_BLADE, KEY_CARRIAGE, KEY_SIZE};
pub use play::PlayAxis;
pub use profile::{
    CutcutgoSettings, CutterProfile, CutterValues, ForceRange, GpglSettings, MAX_NAME_CHARS,
    OriginCorner, OutputFormat,
};
pub use profile_copy::{CopyRead, CutterCopy, differs, read_copy, resize_anchor, write_copy};
pub use profile_file::{
    MAX_RECORD_BYTES, RECORD_FORMAT_VERSION, RecordError, merge_cutter_record, read_record,
    write_record,
};
pub use test_cut::{
    CELL_GAP_MM, CELL_MM, TEST_CUT_KIND, TRIANGLE_MM, TestCutFields, TestMark, cell_operations,
    cell_shapes, test_cut_size,
};
pub use tools::{Tool, kind_offered, legacy_tools, missing_text, missing_tool, offered};
pub use weeding::{MIN_WEED_PIECE_UM, WeedPaths, weed_paths};
pub use weeding_options::{
    KEY_WEEDING_BOX, KEY_WEEDING_DIRECTION, KEY_WEEDING_GAP, KEY_WEEDING_LINES, KEY_WEEDING_MARGIN,
    KEY_WEEDING_SPACING, WEEDING_GAP, WEEDING_MARGIN, WEEDING_SPACING, WeedDirection, Weeding,
};
pub use write_cutcutgo::{cutcutgo_point, write_cutcutgo};
pub use write_dxf::{MAX_LAYER_CHARS, write_dxf};
pub use write_gpgl::{ETX, write_gpgl};
pub use write_hpgl::{PlotterUnit, UNITS_PER_MM, plotter_units, units_of, write_hpgl};
pub use write_svg::{CUT_COLOURS, SHEET_MARGIN_MM, design_space_sheet, page_to_sheet, write_svg};

use curvyo_extension_core::{Extension, Manifest};

/// The cutting plotter workbench as a compiled-in extension (ADR 0080 §1): `manifest` only.
#[derive(Debug, Clone, Copy)]
pub struct Cutter;

/// The one value the registry holds (`curvyo-ui-core/src/extensions.rs`).
pub static CUTTER: Cutter = Cutter;

impl Extension for Cutter {
    fn manifest(&self) -> Manifest {
        manifest()
    }
}
