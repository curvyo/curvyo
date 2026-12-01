//! The own tabs of one item in one operation on a laser page (`specs/0139` criteria 5, 6, 11,
//! adrs L3): the register codec of `curvyo_document_core::own_tabs` (`0159` `adrs.md` S3) with
//! the laser's tab width.

use serde_json::Value;

pub use curvyo_document_core::own_tabs::{PathFraction, RecordDamage, below_target, outline_ref};

use curvyo_document_core::own_tabs;

use crate::operation_cut_options::CutLength;

/// One own tab with the laser's width.
pub type OwnTab = own_tabs::OwnTab<CutLength>;

/// The own tabs of one item in one operation with the laser's width.
pub type OwnTabs = own_tabs::OwnTabs<CutLength>;

/// The tabs one leaf (or Cut-out item) runs with in one operation.
pub type LeafTabs = own_tabs::LeafTabs<CutLength>;

/// A stored own width in mm as the laser's tab width (0.10 to 20.00 mm).
#[must_use]
pub fn tab_width_of_mm(mm: f64) -> Option<CutLength> {
    CutLength::tab_of_mm(mm)
}

/// A laser tab width as stored, in mm.
#[must_use]
pub fn tab_width_mm(width: CutLength) -> f64 {
    width.mm()
}

/// Reads a stored `tabs.<key>` register.
///
/// # Errors
/// The damage of a register that does not read.
pub fn read_own_tabs(value: &Value) -> Result<OwnTabs, RecordDamage> {
    own_tabs::read_own_tabs(value, tab_width_of_mm)
}
