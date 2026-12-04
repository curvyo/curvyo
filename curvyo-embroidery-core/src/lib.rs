//! The embroidery extension (ADR 0097 §2, `specs/0160-embroidery`): its manifest, profiles,
//! operations, fabrics, the stitch plan with its summary, the job file writers and the readers of
//! the seven stitch file formats. It receives document data as arguments and never writes.

#![forbid(unsafe_code)]
#![cfg_attr(
    test,
    allow(clippy::unwrap_used, clippy::expect_used, clippy::float_cmp)
)]

mod builtins;
mod dst_write;
mod e_stitch;
mod emit;
mod exp_write;
mod fabric;
mod fabric_apply;
mod fabric_builtins;
mod fabric_file;
mod field;
mod file_frame;
mod fill_area;
mod fill_ends;
mod fill_pattern;
mod glyph_satin;
mod gradient;
mod guide_lines;
mod guided_rows;
mod item_direction;
mod item_runs;
mod jef_hoops;
mod jef_write;
mod job_file;
mod lettering;
mod manifest;
mod manual_stitch;
mod op_patterns;
mod operation;
mod operation_settings;
mod pattern_input;
mod pattern_stitch;
mod pec_thumbnail;
mod pec_write;
mod pes_write;
mod plan;
mod profile;
mod profile_copy;
mod profile_file;
mod read;
mod ripple;
mod satin_rails;
mod sewing_order;
mod stations;
mod stitch;
mod stitch_font_sew;
mod stitch_order;
mod stitch_steps;
mod summary;
mod thread_charts;
mod thread_match;
mod u01_write;
mod vp3_write;
mod xxx_write;
mod zigzag_stitch;

/// This crate's notice: the pyembroidery functions and tables transliterated into it, its pin and
/// its MIT licence text (`NOTICE.md`), compiled in for the app's Licences view
/// (`specs/0160-embroidery` criterion 124, `adrs.md` EM36).
pub const NOTICE: &str = include_str!("../NOTICE.md");

pub use builtins::{BUILTINS, Builtin, DEFAULT_BUILTIN, W6_EU7, builtin};
pub use dst_write::{DstError, Extents, HEADER_BYTES, MAX_STEP, encode_step, extents, write_dst};
pub use emit::TRIM_ABOVE;
pub use exp_write::{EXP_MAX_STEP, write_exp};
pub use fabric::{
    CentiMm, Fabric, FabricValues, MAX_FABRIC_NAME_CHARS, SatinUnderlay, Stabiliser, fabric_name,
};
pub use fabric_apply::{
    FABRIC_REGISTER, KEY_FABRIC_OVERRIDES, PageFabric, apply_fabric, fabric_fields, fabric_line,
    fabric_value, read_overrides, write_overrides,
};
pub use fabric_builtins::{BuiltinFabric, FABRIC_BUILTINS, KNIT, WOVEN_COTTON, builtin_fabric};
pub use fabric_file::{
    FABRIC_FORMAT_VERSION, FabricError, MAX_FABRIC_BYTES, is_fabric_record, merge_fabric_record,
    read_fabric_record, values_valid, write_fabric_record,
};
pub use field::outside_field;
pub use file_frame::{file_to_page, page_to_file};
pub use fill_area::{area_bounds, circular_centre};
pub use guide_lines::{GuideChecks, assign_guides, is_guide};
pub use item_direction::{AutoSide, ClosedStart, closed_start, outline_points};
pub use jef_write::{JEF_MAX_STEP, jef_colours, write_jef};
pub use job_file::{block_names, block_threads, write_job};
pub use manifest::{ADD_PAGE_COMMIT_LABEL, PROCESS_ID, WORD, manifest};
pub use op_patterns::{
    FillPattern, KEY_FILL_PATTERN, KEY_MOTIF, KEY_SETT, OpPatterns, PatternMode, SettStripe,
    default_sett, edit_pattern,
};
pub use operation::{KEY_THREAD, OpKind, ThreadColour};
pub use operation_settings::{
    EmbroiderySettings, Field, RippleDirection, StitchSide, edit_setting,
};
pub use pattern_input::{
    FillPatternInput, PatternInput, default_spacing, flattened, motif_repeat_length, normalised,
};
pub use pec_write::{PEC_MAX_STEP, pec_colours, write_pec};
pub use pes_write::write_pes;
pub use plan::{
    Block, FLATTEN_MM, ItemOutline, ItemSewing, ItemStitches, Lettering, NARROW_SATIN_MM,
    OperationStitches, PlanItem, PlanOperation, StitchPlan, assemble_plan, auto_side, build_plan,
    item_stitches,
};
pub use profile::{
    DST_MAX_STITCH, EmbroideryProfile, EmbroideryValues, MAX_NAME_CHARS, MIN_MAX_STITCH,
    OutputFormat, StitchesPerMin,
};
pub use profile_copy::{CopyRead, EmbroideryCopy, differs, read_copy, resize_anchor, write_copy};
pub use profile_file::{
    MAX_RECORD_BYTES, RECORD_FORMAT_VERSION, RecordError, merge_embroidery_record, read_record,
    write_record,
};
pub use read::{
    DstRead, EmbroideryRead, FALLBACK_THREADS, ImportFormat, ReadBlock, ReadThread, read, read_dst,
};
pub use sewing_order::{
    KEY_ORDER, KEY_TIES, KEY_TRAVEL, KEY_TRIM_AFTER, Order, SewingOrder, TrimAfter,
};
pub use stitch::{Stitch, StitchKind, StitchPoint, TenthMm};
pub use stitch_font_sew::{StitchElement, StitchPart, StitchPath, StitchText, stitch_paths};
pub use summary::{Summary, summarise};
pub use u01_write::{U01_MAX_STEP, write_u01};
pub use vp3_write::{VP3_MAX_JUMP, VP3_MAX_STITCH, write_vp3};
pub use xxx_write::{XXX_MAX_STEP, write_xxx};

pub use curvyo_inkstitch_core::{ContourStrategy, CrossMethod, Mm, Tile, meander_tiles};

use curvyo_extension_core::{Extension, Manifest};

/// The embroidery workbench as a compiled-in extension (ADR 0080 §1): `manifest` only.
#[derive(Debug, Clone, Copy)]
pub struct Embroidery;

/// The one value the registry holds (`curvyo-ui-core/src/extensions.rs`).
pub static EMBROIDERY: Embroidery = Embroidery;

impl Extension for Embroidery {
    fn manifest(&self) -> Manifest {
        manifest()
    }
}
