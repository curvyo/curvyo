//! The Design Space sheet: the work area with the margin the maker's mat leaves around it.

use curvyo_document_core::{DocumentSize, Point};

/// The margin of the Design Space sheet around the work area on every side (0.25 in): the
/// 11.5 in cut area of a 12 in Cricut mat sits this far from the mat's corner (ADR 0098
/// decision 1, `ux-notes.md` C6).
pub const SHEET_MARGIN_MM: f64 = 6.35;

/// The Design Space sheet of a page `work` in size: the work area with the margin around it.
#[must_use]
pub fn design_space_sheet(work: DocumentSize) -> DocumentSize {
    DocumentSize::from_mm(
        work.width.as_mm() + 2.0 * SHEET_MARGIN_MM,
        work.height.as_mm() + 2.0 * SHEET_MARGIN_MM,
    )
}

/// The page point `p` on the Design Space sheet: moved by the margin.
#[must_use]
pub fn page_to_sheet(p: Point) -> Point {
    Point::new(p.x + SHEET_MARGIN_MM, p.y + SHEET_MARGIN_MM)
}
