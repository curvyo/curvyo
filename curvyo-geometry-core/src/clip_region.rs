//! The output geometry of a clip group (ADR 0109 §6, `specs/0067-clipping` criteria 15, 18 to 20):
//! the area a chain of clips leaves visible, a closed content cut by it and an open content
//! trimmed by it, all on the boolean kernel's 0.001 mm grid.
//!
//! A clip's area is its nonzero fill region (the document's one fill rule); a chain's area is the
//! intersection of its clips' areas. A closed content cut by an area is exactly the Intersection
//! of `crate::boolean` (criterion 18's oracle); an open content is trimmed into the open pieces
//! that lie inside the area (`i_overlay`'s string clip, as Weld uses it), never closed (criterion
//! 19). An empty result is an empty list, never an error (criterion 20).

use curvyo_document_core::{Point, Tolerance};
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::string::clip::ClipRule;
use i_overlay::string::overlay::StringOverlay;

use crate::Outline;
use crate::boolean::{grid_paths, outline_in_range};
use crate::boolean_cleanup::{cleanup, cleanup_open};
use crate::boolean_grid::{
    GRID_MM, Path64, Paths64, canonical_millimetres, normalize, run, snap_polygon, to_millimetres,
};
use crate::flatten::flatten;

/// The tolerance of every clip computation, in the editor and in every output: the kernel's
/// 0.01 mm (`specs/0067-clipping` criterion 18).
pub const CLIP_TOLERANCE: Tolerance = Tolerance::from_mm(0.01);

/// Keeps the parts of a string inside the area, the boundary included.
const INSIDE: ClipRule = ClipRule {
    invert: false,
    boundary_included: true,
};

/// Why a clip computation refused. Nothing is computed then.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ClipRegionError {
    /// The tolerance leaves no room for the grid: it must exceed two grid pitches (0.002 mm).
    #[error("tolerance too small for the 0.001 mm grid")]
    ToleranceTooSmall,
    /// A coordinate or handle is not finite or lies beyond 10⁷ mm.
    #[error("a coordinate is not finite or out of range")]
    OutOfRange,
}

/// The area a chain of clips leaves visible: closed outlines in the canonical form of
/// [`crate::BooleanResult`] (outer outlines positive, holes negative, painted with the nonzero
/// rule). Empty when the clips share no area or one of them has none.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ClipArea {
    outlines: Vec<Vec<Point>>,
}

impl ClipArea {
    /// The area of `chain`, each entry the outlines of one clip (the nearest first; the order
    /// does not change the result).
    ///
    /// # Errors
    /// [`ClipRegionError`] for a tolerance at or below 0.002 mm or a coordinate out of range.
    pub fn of_chain(
        chain: &[&[Outline<'_>]],
        tolerance: Tolerance,
    ) -> Result<Self, ClipRegionError> {
        let flatten_mm = flatten_tolerance(tolerance)?;
        let mut area: Option<Paths64> = None;
        for clip in chain {
            check_range(clip)?;
            let region = normalize(&grid_paths(clip, flatten_mm));
            area = Some(match area {
                None => region,
                Some(running) => run(OverlayRule::Intersect, &running, &region),
            });
        }
        let outlines = area.map_or_else(Vec::new, |paths| canonical_millimetres(&cleanup(&paths)));
        Ok(Self { outlines })
    }

    /// An area from outlines already in canonical form (a [`ClipArea::outlines`] passed through
    /// another crate), kept as given; they are snapped to the kernel's grid only when a content
    /// is clipped by the area.
    #[must_use]
    pub fn from_outlines(outlines: Vec<Vec<Point>>) -> Self {
        Self { outlines }
    }

    /// The outlines of the area.
    #[must_use]
    pub fn outlines(&self) -> &[Vec<Point>] {
        &self.outlines
    }

    /// Whether `point` (mm) lies inside the area by the nonzero rule over its outlines.
    #[must_use]
    pub fn contains(&self, point: Point) -> bool {
        let mut winding = 0_i32;
        for outline in &self.outlines {
            let n = outline.len();
            for i in 0..n {
                let (a, b) = (outline[i], outline[(i + 1) % n]);
                let cross = (b.x - a.x) * (point.y - a.y) - (point.x - a.x) * (b.y - a.y);
                if a.y <= point.y {
                    if b.y > point.y && cross > 0.0 {
                        winding += 1;
                    }
                } else if b.y <= point.y && cross < 0.0 {
                    winding -= 1;
                }
            }
        }
        winding != 0
    }

    /// Whether the area is empty: nothing of a content clipped by it is visible.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.outlines.is_empty()
    }

    fn grid(&self) -> Paths64 {
        self.outlines.iter().map(|o| snap_polygon(o)).collect()
    }
}

fn flatten_tolerance(tolerance: Tolerance) -> Result<f64, ClipRegionError> {
    let flatten_mm = tolerance.as_mm() - 2.0 * GRID_MM;
    if flatten_mm > 0.0 && flatten_mm.is_finite() {
        Ok(flatten_mm)
    } else {
        Err(ClipRegionError::ToleranceTooSmall)
    }
}

fn check_range(outlines: &[Outline<'_>]) -> Result<(), ClipRegionError> {
    if outlines.iter().all(outline_in_range) {
        Ok(())
    } else {
        Err(ClipRegionError::OutOfRange)
    }
}

/// The region of the closed content `outlines` (painted with the nonzero rule; an open outline is
/// closed by its straight closing line, as a fill closes it) inside `area`: the Intersection of
/// the content and the area, outlines in canonical form, empty when nothing is inside.
///
/// # Errors
/// [`ClipRegionError`] for a tolerance at or below 0.002 mm or a coordinate out of range.
pub fn clip_closed(
    outlines: &[Outline<'_>],
    area: &ClipArea,
    tolerance: Tolerance,
) -> Result<Vec<Vec<Point>>, ClipRegionError> {
    let flatten_mm = flatten_tolerance(tolerance)?;
    check_range(outlines)?;
    if area.is_empty() {
        return Ok(Vec::new());
    }
    let content = normalize(&grid_paths(outlines, flatten_mm));
    let inside = run(OverlayRule::Intersect, &content, &area.grid());
    Ok(canonical_millimetres(&cleanup(&inside)))
}

/// The pieces of the open content `outlines` inside `area`, each an open polyline in mm on the
/// grid (criterion 19); a closed outline is clipped as the string that runs once around it.
/// Empty when nothing is inside.
///
/// # Errors
/// [`ClipRegionError`] for a tolerance at or below 0.002 mm or a coordinate out of range.
pub fn clip_open(
    outlines: &[Outline<'_>],
    area: &ClipArea,
    tolerance: Tolerance,
) -> Result<Vec<Vec<Point>>, ClipRegionError> {
    let flatten_mm = flatten_tolerance(tolerance)?;
    check_range(outlines)?;
    if area.is_empty() {
        return Ok(Vec::new());
    }
    let strings: Vec<Path64> = outlines
        .iter()
        .map(|outline| {
            let mut string = snap_polygon(&flatten(outline.anchors, outline.closed, flatten_mm));
            if outline.closed
                && let Some(&first) = string.first()
            {
                string.push(first);
            }
            string
        })
        .filter(|string| string.len() >= 2)
        .collect();
    if strings.is_empty() {
        return Ok(Vec::new());
    }
    let shape = area.grid();
    let capacity = strings.iter().chain(&shape).map(Vec::len).sum();
    let mut overlay = StringOverlay::<i64>::new(capacity);
    for contour in &shape {
        overlay.add_shape_contour(contour);
    }
    for string in &strings {
        overlay.add_string_path(string);
    }
    let pieces = overlay.clip_string_lines(FillRule::NonZero, INSIDE);
    Ok(joined(pieces)
        .iter()
        .map(cleanup_open)
        .filter(|piece| piece.len() >= 2)
        .map(|piece| piece.iter().map(to_millimetres).collect())
        .collect())
}

/// `pieces` with every piece that starts where the one before it ends appended to it, so a line
/// that stays inside reads as one piece however the clip split it at its own vertices.
fn joined(pieces: Vec<Path64>) -> Vec<Path64> {
    let mut out: Vec<Path64> = Vec::with_capacity(pieces.len());
    for piece in pieces {
        match out.last_mut() {
            Some(last) if last.last() == piece.first() => last.extend(piece.into_iter().skip(1)),
            _ => out.push(piece),
        }
    }
    out
}

#[cfg(test)]
#[path = "clip_region_tests.rs"]
mod tests;
