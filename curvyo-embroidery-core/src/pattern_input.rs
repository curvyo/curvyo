//! The resolved pattern geometry an operation's items are sewn with (`specs/0160-embroidery`
//! criteria 147, 149 to 151, `adrs.md` EM52): what the builder reads of a motif item, a sett
//! and the grid origin, so the stitch cache sees a change of any of them.

use crate::op_patterns::{PatternMode, SettStripe};

/// A fill's Pattern group with its motif read (criterion 149).
#[derive(Debug, Clone, PartialEq)]
pub struct FillPatternInput {
    /// The motif's outlines flattened in mm, moved so its bounding box starts at 0, 0.
    pub lines: Vec<Vec<kurbo::Point>>,
    /// The step between copies: Spacing X and Y.
    pub spacing: (f64, f64),
    /// Add or Shift.
    pub mode: PatternMode,
}

/// The pattern geometry of one operation, the default for every other kind.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PatternInput {
    /// A Pattern stitch's motif, flattened in mm from its first to its last node; `None` sews as
    /// running stitch (criterion 147).
    pub motif: Option<Vec<kurbo::Point>>,
    /// A fill's pattern, `None` without a motif.
    pub fill: Option<FillPatternInput>,
    /// A Tartan's sett.
    pub sett: Vec<SettStripe>,
    /// The page's origin in page mm: a Cross stitch grid's origin (criterion 150).
    pub grid_origin: kurbo::Point,
}

/// The default spacing of a motif of size `size`: its bounding box plus 2 mm, clamped into the
/// field's 2 to 200 mm (criterion 149).
#[must_use]
pub fn default_spacing(size: (f64, f64)) -> (f64, f64) {
    let one = |v: f64| (v + 2.0).clamp(2.0, 200.0);
    (one(size.0), one(size.1))
}

/// `lines` moved so their joint bounding box starts at 0, 0, with its size.
#[must_use]
pub fn normalised(lines: &[Vec<kurbo::Point>]) -> (Vec<Vec<kurbo::Point>>, (f64, f64)) {
    let points = || lines.iter().flatten();
    let (Some(x0), Some(y0), Some(x1), Some(y1)) = (
        points().map(|p| p.x).reduce(f64::min),
        points().map(|p| p.y).reduce(f64::min),
        points().map(|p| p.x).reduce(f64::max),
        points().map(|p| p.y).reduce(f64::max),
    ) else {
        return (Vec::new(), (0.0, 0.0));
    };
    let shift = kurbo::Vec2::new(x0, y0);
    (
        lines
            .iter()
            .map(|l| l.iter().map(|&p| p - shift).collect())
            .collect(),
        (x1 - x0, y1 - y0),
    )
}
