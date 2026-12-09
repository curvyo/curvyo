//! How a Pocket clears one item (`specs/0161-cnc-output` criteria 136 to 150, `adrs.md` CN51,
//! CN53): the item's area offset by the Pocket's Offset, then cleared in Rings, by an Adaptive
//! walk or by Plunge holes with their finish.

mod adaptive;
mod adaptive_walk;
mod cleared_map;
mod plunge;
mod plunge_finish;

use curvyo_document_core::{Length, Point, Tolerance};
use curvyo_geometry_core::{OffsetJoin, Outline, offset};

use crate::pocket::{inside_ring, pocket_rings};
use crate::profile_toolpath::{
    FLATTEN_TOLERANCE_MM, ItemLoops, ItemOutline, OFFSET_TOLERANCE_MM, oriented, polyline, triples,
};

/// The tolerance of the Pocket's Offset of its area, in mm (CN53).
const AREA_TOLERANCE_MM: f64 = 0.01;

/// How a Pocket clears its area (criterion 136).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Clearing {
    /// Offset rings from the outside in (criterion 36).
    #[default]
    Rings,
    /// Paths that keep the tool's engagement at most a share of its diameter (criterion 137).
    Adaptive,
    /// Holes plunged on a grid, then a finish of what remains (criteria 138, 139).
    Plunge,
}

impl Clearing {
    /// Its stored key.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Rings => "rings",
            Self::Adaptive => "adaptive",
            Self::Plunge => "plunge",
        }
    }

    /// The clearing stored as `key`.
    #[must_use]
    pub fn parse(key: &str) -> Option<Self> {
        [Self::Rings, Self::Adaptive, Self::Plunge]
            .into_iter()
            .find(|c| c.key() == key)
    }
}

/// How a Plunge Pocket's holes are laid out (criterion 138).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Pattern {
    /// Rows and columns.
    #[default]
    Grid,
    /// Every second row shifted by half a step.
    Staggered,
}

impl Pattern {
    /// Its stored key.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Grid => "grid",
            Self::Staggered => "staggered",
        }
    }

    /// The pattern stored as `key`.
    #[must_use]
    pub fn parse(key: &str) -> Option<Self> {
        [Self::Grid, Self::Staggered]
            .into_iter()
            .find(|p| p.key() == key)
    }
}

/// What a Pocket's clearing of one item is made from, in mm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClearPlan {
    /// How it clears.
    pub clearing: Clearing,
    /// The tool's radius.
    pub radius: f64,
    /// The step-over between Rings' rings (and a Plunge's finish rings).
    pub step: f64,
    /// The signed offset of the area (criterion 147).
    pub offset: f64,
    /// What is left on walls (and a Rings' or Adaptive's floor), or a Plunge's holes' distance
    /// from them.
    pub leave: f64,
    /// An Adaptive's engagement as a share of the diameter (0.05 to 0.5).
    pub engagement: f64,
    /// A Plunge's grid step.
    pub spacing: f64,
    /// A Plunge's layout.
    pub pattern: Pattern,
    /// Whether a Plunge finishes what its holes leave.
    pub finish: bool,
    /// Whether the cuts run climb (`true`) or conventional, for the Adaptive walk's side.
    pub climb: bool,
}

/// One feed path of a cleared item, at each level.
#[derive(Debug, Clone, PartialEq)]
pub struct ClearPath {
    /// The tool-centre points in page mm.
    pub points: Vec<Point>,
    /// Whether the tool reaches its start from the path before at depth (a feed move inside
    /// cleared material); else it retracts and plunges.
    pub linked: bool,
}

/// An Adaptive's entry: a helix down about `centre` of radius `radius` (0: a straight plunge).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Helix {
    /// Its centre in page mm.
    pub centre: Point,
    /// Its radius in mm.
    pub radius: f64,
}

/// How much work an Adaptive walk did (reported by the budget test, criterion 146); zero for a
/// Plunge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WalkCounts {
    /// Steps taken.
    pub steps: usize,
    /// Walks started beside uncut material after the first.
    pub restarts: usize,
    /// Directions whose engagement was measured.
    pub trials: usize,
    /// Steps kept from walks run the other milling direction round (each a twentieth of the
    /// diameter).
    pub against: usize,
}

/// What Adaptive or Plunge makes of one item.
#[derive(Debug, Clone, PartialEq)]
pub struct Cleared {
    /// A Plunge's hole centres, in no particular order (the job orders them).
    pub holes: Vec<Point>,
    /// An Adaptive's entry at each level.
    pub entry: Option<Helix>,
    /// The feed paths in run order, cut at each level.
    pub paths: Vec<ClearPath>,
    /// The rings bounding the region the tool centre may reach (even-odd), for the band.
    pub clear: Vec<Vec<Point>>,
    /// The largest engagement the cuts meet, in whole percent of the diameter (a Plunge's
    /// finish, criterion 140).
    pub engagement_pct: u32,
    /// An Adaptive walk's work.
    pub walk: WalkCounts,
}

/// The item's outlines offset by `distance` mm (positive grows the area) with round joins;
/// `None` when nothing is left.
pub(crate) fn offset_area(outlines: &[ItemOutline], distance: f64) -> Option<Vec<ItemOutline>> {
    let anchors = oriented(outlines);
    let operand: Vec<Outline<'_>> = anchors.iter().map(|a| Outline::new(a, true)).collect();
    let result = offset(
        &operand,
        Length::from_mm(distance),
        OffsetJoin::Round,
        Tolerance::from_mm(AREA_TOLERANCE_MM),
    )
    .ok()?;
    let out: Vec<ItemOutline> = result
        .outlines()
        .iter()
        .map(|o| ItemOutline {
            anchors: triples(o),
            closed: true,
        })
        .collect();
    (!out.is_empty()).then_some(out)
}

/// The flattened rings of `outlines` offset by `-distance` mm: the region a tool centre of that
/// radius may reach; empty when nothing is left.
pub(crate) fn inset_rings(outlines: &[ItemOutline], distance: f64) -> Vec<Vec<Point>> {
    let anchors = oriented(outlines);
    let operand: Vec<Outline<'_>> = anchors.iter().map(|a| Outline::new(a, true)).collect();
    offset(
        &operand,
        Length::from_mm(-distance),
        OffsetJoin::Round,
        Tolerance::from_mm(OFFSET_TOLERANCE_MM),
    )
    .map(|result| {
        result
            .outlines()
            .iter()
            .map(|o| polyline(&triples(o), true, FLATTEN_TOLERANCE_MM))
            .filter(|p| p.len() > 2)
            .collect()
    })
    .unwrap_or_default()
}

/// The distance between `a` and `b`, from `libm` so wasm and native agree bit for bit (CN52).
pub(crate) fn dist(a: Point, b: Point) -> f64 {
    libm::hypot(b.x - a.x, b.y - a.y)
}

/// Whether `p` lies in the region of `rings` (even-odd).
pub(crate) fn in_region(rings: &[Vec<Point>], p: Point) -> bool {
    rings.iter().filter(|r| inside_ring(r, p)).count() % 2 == 1
}

/// The distance from `p` to the nearest edge of `rings`.
pub(crate) fn edge_distance(rings: &[Vec<Point>], p: Point) -> f64 {
    adaptive::to_edges(rings, p)
}

/// The bounding box of `rings`, `None` when they are empty.
pub(crate) fn bounds(rings: &[Vec<Point>]) -> Option<(Point, Point)> {
    let mut points = rings.iter().flatten();
    let first = *points.next()?;
    Some(points.fold((first, first), |(lo, hi), p| {
        (
            Point::new(lo.x.min(p.x), lo.y.min(p.y)),
            Point::new(hi.x.max(p.x), hi.y.max(p.y)),
        )
    }))
}

/// The area a Pocket of `plan` clears on the item of `outlines` (criterion 147, CN53): the
/// outlines themselves at Offset 0 (so the guard is byte-identical), else offset; `None` when the
/// offset leaves nothing.
#[must_use]
pub fn pocket_area(outlines: &[ItemOutline], offset_mm: f64) -> Option<Vec<ItemOutline>> {
    if offset_mm.abs() < 1e-9 {
        return Some(outlines.to_vec());
    }
    offset_area(outlines, offset_mm)
}

/// What a Pocket of `plan` makes of the item of `outlines` (criteria 36, 136 to 139, 147): Open
/// path for an open outline, Gone when the Offset leaves nothing, else the Rings' rings, the
/// Adaptive walk or the Plunge holes with their finish on the offset area.
#[must_use]
pub fn pocket_item(outlines: &[ItemOutline], plan: &ClearPlan) -> ItemLoops {
    if outlines.iter().any(|o| !o.closed) {
        return ItemLoops::OpenPath;
    }
    let Some(area) = pocket_area(outlines, plan.offset) else {
        return ItemLoops::Gone;
    };
    match plan.clearing {
        Clearing::Rings => pocket_rings(&area, plan.radius + plan.leave, plan.step),
        Clearing::Adaptive => adaptive::adaptive(&area, plan),
        Clearing::Plunge => plunge::plunge(&area, plan),
    }
}

#[cfg(test)]
mod tests;
