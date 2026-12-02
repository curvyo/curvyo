//! The resolved pattern geometry an operation's items are sewn with (`specs/0160-embroidery`
//! criteria 147, 149 to 151, `adrs.md` EM52): what the builder reads of a motif item, a sett
//! and the grid origin, so the stitch cache sees a change of any of them.

use crate::item_runs::polyline;
use crate::op_patterns::{OpPatterns, PatternMode, SettStripe};
use crate::operation::OpKind;
use crate::plan::ItemOutline;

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

impl PatternInput {
    /// The pattern input of an operation of `kind` with the stored `patterns`, its motif item's
    /// outlines in page mm (`None` when the motif names no item) and the grid origin.
    #[must_use]
    pub fn of(
        kind: OpKind,
        patterns: &OpPatterns,
        motif: Option<&[ItemOutline]>,
        grid_origin: kurbo::Point,
    ) -> Self {
        let lines: Vec<Vec<kurbo::Point>> = motif
            .unwrap_or_default()
            .iter()
            .map(polyline)
            .filter(|l| l.len() >= 2)
            .collect();
        let mut out = Self {
            grid_origin,
            ..Self::default()
        };
        match kind {
            OpKind::PatternStitch => out.motif = lines.into_iter().next(),
            OpKind::Tartan => out.sett.clone_from(&patterns.sett),
            _ if kind.takes_fill_pattern() && !lines.is_empty() => {
                let (lines, size) = normalised(&lines);
                let (x, y) = default_spacing(size);
                out.fill = Some(FillPatternInput {
                    lines,
                    spacing: (
                        patterns.fill.spacing_x.unwrap_or(x),
                        patterns.fill.spacing_y.unwrap_or(y),
                    ),
                    mode: patterns.fill.mode,
                });
            }
            _ => {}
        }
        out
    }
}

/// The length of a motif from its first to its last point, clamped into Repeat length's 1 to
/// 50 mm: what Set motif writes (criterion 147).
#[must_use]
pub fn motif_repeat_length(outlines: &[ItemOutline]) -> Option<f64> {
    let line = outlines.iter().map(polyline).find(|l| l.len() >= 2)?;
    let (first, last) = (line.first()?, line.last()?);
    Some(((first.distance(*last) * 10.0).round() / 10.0).clamp(1.0, 50.0))
}

/// An item outline flattened in mm as the builder reads it; a closed one ends on its start.
#[must_use]
pub fn flattened(outline: &ItemOutline) -> Vec<kurbo::Point> {
    polyline(outline)
}
