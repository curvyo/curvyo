//! The canonical RS274/NGC text (`specs/bkdk-canonical-machine-interface`, ADR bw87): the typed
//! program, its text, its parser, its refusals. The grammar is the ADR's; extensions E1 to E5
//! are declared there and nowhere else.

mod block;
mod expand;
mod from_cnc;
mod lex;
mod outputs;
mod parse;
mod plan;
mod program;
mod raster;
mod refusal;
mod row_refusal;
mod setup;
mod spindle;
mod to_cnc;
mod translate;
mod units;
mod unsupported;
mod write;

pub use expand::peck_depths;
pub use from_cnc::{JobData, from_spindle_job_mapped};
pub use outputs::HookUse;
pub(crate) use outputs::{Action, Resolved};
pub use parse::{Parsed, Warning, parse};
pub(crate) use program::head_after;
pub use program::{
    Axes, Coolant, DrillHole, Head, Instruction, JobMode, OutputWord, Program, RasterRun,
};
pub(crate) use raster::raster_is_line;
pub use refusal::{Reader, Reason, Refusal};
pub use setup::{Setup, ToolEntry};
pub(crate) use to_cnc::unsupported;
pub use to_cnc::{SpindleJob, to_spindle_job};
pub use translate::{Facts, Family, Translation, default_key, write_dialect};
pub(crate) use units::whole_of;
pub use units::{Dwell, Feed, Length, Level, PerMille, Speed, ToolNo};
pub use units::{parse_grid, spell};
pub use unsupported::Unsupported;
pub(crate) use write::clean_comment;
pub use write::{Written, write};

/// The version of the canonical form, the `<v>` of the E1 line (ADR bw87 decision 7).
pub const VERSION: u32 = 2;

/// The markers' spellings (ADR bw87): the only places the product word is written. E6 to E8 are
/// canonical 2 (note of 2026-12-26).
pub(super) const CANONICAL_MARKER: &str = "(curvyo canonical";
pub(super) const RASTER_MARKER: &str = "(curvyo raster";
pub(super) const ADDON_MARKER: &str = "(curvyo addon";
pub(super) const CHANGE_SAFE_Z_MARKER: &str = "(curvyo change_safe_z";
pub(super) const STOCK_CENTRE_MARKER: &str = "(curvyo stock_centre";
pub(super) const HOME_MARKER: &str = "(curvyo home)";

/// The word every marker starts with after its parenthesis.
pub(super) fn marker_word() -> &'static str {
    CANONICAL_MARKER
        .trim_start_matches('(')
        .split(' ')
        .next()
        .unwrap_or("")
}
