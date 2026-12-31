//! The region a flat nib covers when it is moved along an open centre line (ADR 0095 amendment
//! B3, `specs/0158-pen-display` slice 4 criteria 2, 3, 7), as closed outlines of curves.
//!
//! The nib is a rectangle `W` long along its axis at the nib angle and [`NIB_THICKNESS`] × `W`
//! across it. The sweep of a convex nib is its start placement plus the strips its four edges
//! sweep; between the folds of an edge (where the edge moves along itself, [`folds`]) each strip is
//! one-to-one, so it is a simple loop: one corner's path forward, the edge, the next corner's path
//! back, the edge ([`trajectory`]). Every loop is wound positively and the `NonZero` union of the
//! loops and the two end placements goes through the stroke kernel's `offset_rebuild`, which maps
//! the surviving rings back onto the exact pieces: crossings, retraced parts and enclosed holes
//! come out as one outline set.

mod crossing_net;
mod folds;
mod pair;
mod trajectory;

use curvyo_document_core::{Angle, Length, Tolerance};
use kurbo::{Line, ParamCurveArea, PathSeg, Point, Vec2};

use crate::boolean::Outline;
use crate::boolean_grid::{GRID_MM, MAX_COORDINATE_MM};
use crate::offset::{OffsetAnchor, OffsetOutlines};
use crate::offset_finish::canonical;
use crate::offset_pieces::segments_between;
use crate::offset_polyline::without_flattening_noise;
use crate::offset_rebuild::{Crossings, FillRule, rebuild};
use crate::{StrokeOutlineError, WidthProfile};
use trajectory::Centre;

/// The nib's thickness across its axis, as a fraction of its length `W` (`0033` Calligraphic).
pub const NIB_THICKNESS: f64 = 0.15;
/// A loop whose area is below this (mm²) covers nothing.
const EMPTY_LOOP_MM2: f64 = 1e-12;

/// Why no nib sweep was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NibSweepError {
    /// The tolerance, a coordinate or the width is out of range, or the sweep covers nothing.
    #[error(transparent)]
    Outline(#[from] StrokeOutlineError),
    /// The centre line has no length.
    #[error("the centre line has no length")]
    ZeroLength,
    /// A closed centre line is not swept (no caller needs it yet).
    #[error("a closed centre line is not swept")]
    Closed,
}

/// The region a nib `width` long (times `profile` on normalised arc length, when given) at
/// `angle` (counter-clockwise on screen from horizontal; the document's y grows down) covers when
/// moved along the open `centre`, as closed outlines in the form of [`OffsetOutlines`] within
/// `tolerance` of the exact sweep.
///
/// # Errors
/// [`NibSweepError`]: a closed centre line, an out-of-range tolerance, width or coordinate, a
/// centre line without length, `Outline(Empty)` when the sweep covers nothing.
pub fn nib_sweep_outline(
    centre: Outline<'_>,
    width: Length,
    profile: Option<&WidthProfile>,
    angle: Angle,
    tolerance: Tolerance,
) -> Result<OffsetOutlines, NibSweepError> {
    if centre.closed {
        return Err(NibSweepError::Closed);
    }
    let flatten_mm = tolerance.as_mm() - 2.0 * GRID_MM;
    if !(flatten_mm > 0.0 && flatten_mm.is_finite()) {
        return Err(StrokeOutlineError::ToleranceTooSmall.into());
    }
    let width_mm = width.as_mm();
    let max_multiplier = profile.map_or(1.0, WidthProfile::max_multiplier);
    let reach = width_mm * max_multiplier;
    let width_ok = reach.is_finite() && width_mm > 0.0 && reach <= MAX_COORDINATE_MM;
    if !width_ok || !in_range(&centre, reach) {
        return Err(StrokeOutlineError::OutOfRange.into());
    }
    let anchors: Vec<(Point, Vec2, Vec2)> = centre
        .anchors
        .iter()
        .map(|(p, hin, hout)| {
            (
                Point::new(p.x, p.y),
                Vec2::new(hin.x, hin.y),
                Vec2::new(hout.x, hout.y),
            )
        })
        .collect();
    let segments = segments_between(&anchors, false);
    let centre = Centre::new(segments, width_mm, profile).ok_or(NibSweepError::ZeroLength)?;
    let nib = Nib::at(angle);
    let mut loops = centre.strip_loops(&nib);
    loops.push(nib.placement(centre.start(), centre.start_width()));
    loops.push(nib.placement(centre.end(), centre.end_width()));
    let loops: Vec<Vec<PathSeg>> = loops.into_iter().filter_map(positive).collect();
    if loops.is_empty() {
        return Err(StrokeOutlineError::Empty.into());
    }
    let rebuilt = rebuild(
        &loops,
        flatten_mm,
        tolerance.as_mm(),
        FillRule::NonZero,
        Crossings::Shallow,
        |rings| without_flattening_noise(rings, flatten_mm),
    );
    if rebuilt.outlines.is_empty() {
        return Err(StrokeOutlineError::Empty.into());
    }
    // A ring the rebuild mapped wrongly would cross; it is written as its polyline (criterion 7).
    let rebuilt = crossing_net::without_crossings(rebuilt);
    let outlines = canonical(&rebuilt.outlines);
    let ok = |p: &OffsetAnchor| {
        p.point.x.abs() <= MAX_COORDINATE_MM && p.point.y.abs() <= MAX_COORDINATE_MM
    };
    if !outlines.iter().flatten().all(ok) {
        return Err(StrokeOutlineError::OutOfRange.into());
    }
    Ok(OffsetOutlines::from_parts(outlines, rebuilt.fallback))
}

/// The nib's corners at `W` = 1, counter-clockwise around the rectangle, and its edges.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Nib {
    pub(crate) corners: [Vec2; 4],
}

impl Nib {
    fn at(angle: Angle) -> Self {
        let theta = angle.as_radians();
        // Counter-clockwise on screen in a y-down document.
        let axis = Vec2::new(libm::cos(theta), -libm::sin(theta));
        let across = Vec2::new(-axis.y, axis.x);
        let (a, c) = (axis * 0.5, across * (NIB_THICKNESS / 2.0));
        Self {
            corners: [a + c, -a + c, -a - c, a - c],
        }
    }

    /// The edge from corner `k` to the next one, at `W` = 1.
    pub(crate) fn edge(&self, k: usize) -> Vec2 {
        self.corners[(k + 1) % 4] - self.corners[k]
    }

    /// The nib placed at `centre` with length `width`, as a loop of four lines.
    fn placement(&self, centre: Point, width: f64) -> Vec<PathSeg> {
        let at = |k: usize| centre + self.corners[k % 4] * width;
        (0..4)
            .map(|k| PathSeg::Line(Line::new(at(k), at(k + 1))))
            .collect()
    }
}

/// `pieces` wound positively, `None` when the loop covers nothing.
fn positive(pieces: Vec<PathSeg>) -> Option<Vec<PathSeg>> {
    let area: f64 = pieces.iter().map(ParamCurveArea::signed_area).sum();
    if !area.is_finite() || area.abs() < EMPTY_LOOP_MM2 {
        return None;
    }
    if area > 0.0 {
        Some(pieces)
    } else {
        Some(pieces.iter().rev().map(PathSeg::reverse).collect())
    }
}

/// Whether every coordinate and handle of `outline`, grown by `reach`, stays within range.
fn in_range(outline: &Outline<'_>, reach: f64) -> bool {
    let ok = |value: f64| value.is_finite() && value.abs() + reach <= MAX_COORDINATE_MM;
    outline.anchors.iter().all(|(p, hin, hout)| {
        [
            p.x,
            p.y,
            p.x + hin.x,
            p.y + hin.y,
            p.x + hout.x,
            p.y + hout.y,
        ]
        .into_iter()
        .all(ok)
    })
}
