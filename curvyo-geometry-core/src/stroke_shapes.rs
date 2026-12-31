//! Recognises a drawn stroke as one primitive within a hand tolerance (`specs/0158-pen-display`
//! slice 5 criteria 3 to 8, 11; ADR 0095 amendment H1).
//!
//! The input is the stroke's tips in document millimetres, in drawing order. An open stroke is
//! tried as a line, then as a circular arc; a closed one (its ends within [`CLOSE_SHARE`] of its
//! length, an overshoot of the start dropped) is cut into corners and tried as a circle, an
//! ellipse, a rectangle, a regular polygon or a five-point star, the simplest first. `None` is
//! "not sure": the stroke stays a path. Every rule is a named constant below (Proposals the
//! fixtures of `tests/stroke_shapes.rs` pin). Pure and deterministic: the same tips give the same
//! answer, however they arrived.
//!
//! With the tips' own times ([`recognise_timed_stroke`]) the stops of the hand (`stops`) are
//! evidence, never a kind on their own: they break a tie between a conic and a cornered kind
//! that both fit, and they admit regular polygons of 7 and 8 corners, which the geometry alone
//! cannot tell from a circle (`tests/stroke_shapes_timed.rs`).
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

mod boxes;
mod closing;
mod conics;
mod guards;
mod open;
mod regular;
mod stops;

use curvyo_document_core::{Angle, Length, Point};

pub use boxes::{StrokeBox, minimum_area_box};

/// The shortest chord of a line, mm (criterion 3).
pub const LINE_MIN_MM: f64 = 10.0;
/// A line's band: this share of its chord, at least [`BAND_FLOOR_MM`] (criterion 3).
pub const LINE_BAND_SHARE: f64 = 0.03;
/// A line's path is at most this many times its chord: a stroke that goes back and forth along
/// one line is no line.
pub const LINE_LENGTH_SHARE: f64 = 1.2;
/// A line, a rectangle and an ellipse within this many degrees of an axis are put on it
/// (criteria 3, 7).
pub const AXIS_SNAP_DEGREES: f64 = 5.0;
/// A stroke is closed when its ends lie within this share of its path length (criterion 4).
pub const CLOSE_SHARE: f64 = 0.15;
/// The shortest longer bounding side of anything recognised, mm (criteria 4, 6).
pub const MIN_SIDE_MM: f64 = 8.0;
/// The smallest band of any kind, mm (criteria 3, 4).
pub const BAND_FLOOR_MM: f64 = 1.0;
/// Every tip lies within this share of the shape's longer side of its outline (criterion 4).
pub const FIT_SHARE: f64 = 0.05;
/// The same for a star (criterion 4).
pub const STAR_FIT_SHARE: f64 = 0.06;
/// The root mean square of the tips' distances is at most this share of the longer side
/// (Proposal beyond criterion 4: a hand's jitter scatters about the outline, a different shape
/// lies off it all along, so a rounded square is no circle).
pub const RMS_SHARE: f64 = 0.015;
/// The smallest root mean square band, mm.
pub const RMS_FLOOR_MM: f64 = 0.3;
/// The corner reach: this share of the longer side, at least [`CORNER_REACH_FLOOR_MM`].
pub const CORNER_REACH_SHARE: f64 = 0.08;
/// The smallest corner reach, mm.
pub const CORNER_REACH_FLOOR_MM: f64 = 2.0;
/// The chords `reach` before and after a corner turn by more than this.
pub const CORNER_TURN_DEGREES: f64 = 40.0;
/// A corner turns over half the reach by at least this share of its turn over the whole reach
/// (a rounded bend or a hand's wobble turns about half as much).
pub const CORNER_SHARPNESS: f64 = 0.7;
/// The area guard: the shape's area and the ring's differ by at most this share of the band
/// times the perimeter (a hand's jitter scatters both ways, a rounded square adds area).
pub const AREA_BAND_SHARE: f64 = 0.5;
/// A conic's ring lacks at most this share of the band times its perimeter from its
/// convex hull (a hand's jitter dents it far less).
pub const DENT_SHARE: f64 = 0.05;
/// The chord across a closed stroke's gap lies within this many bands of the shape.
pub const GAP_BANDS: f64 = 2.0;
/// A circle turns by less than this over the corner reach anywhere (a rounded octagon is no
/// circle).
pub const CIRCLE_TURN_DEGREES: f64 = 30.0;
/// An ellipse's radii differ by at least this many times the root mean square of the tips'
/// distances from it, else it is a rough circle and not sure (an exact ellipse is an ellipse from
/// the circle snap on).
pub const ELLIPSE_FLATNESS_RMS: f64 = 4.0;
/// A conic's corners: an ellipse turns over the corner reach by at most this many degrees more
/// than its fitted outline turns anywhere (a flat ellipse turns sharply at its ends, a lemon more).
pub const CONIC_TURN_MARGIN_DEGREES: f64 = 20.0;
/// An ellipse is symmetric about both its axes: the odd harmonics (one and three turns) of its
/// radial residual are at most this many bands (an egg is no ellipse).
pub const ELLIPSE_SYMMETRY_BANDS: f64 = 0.25;
/// An ellipse's flanks bow: the curvature fitted over the middle [`ELLIPSE_FLANK_SHARE`] of its
/// long sides is at least this share of the fitted ellipse's own (a stadium's flanks are
/// straight).
pub const ELLIPSE_BOW_SHARE: f64 = 0.7;
/// An ellipse's ends bow at most this many times as much as the fitted ellipse's own (a lemon's
/// pointed ends bow more).
pub const ELLIPSE_END_SHARPNESS: f64 = 1.3;
/// The share of an axis about the centre whose flank or end the bow is measured on.
pub const ELLIPSE_FLANK_SHARE: f64 = 0.5;
/// An ellipse's fourfold residual (outside at the diagonals, inside on the axes) is at most
/// this many bands, else it is a rounded rectangle and not sure.
pub const ELLIPSE_SQUARENESS_BANDS: f64 = 0.35;
/// A regular polygon's sides and angles, and a star's radii and spacing, lie within this share
/// of their mean (criterion 5).
pub const REGULAR_SHARE: f64 = 0.15;
/// The fewest and most points of a regular polygon (criterion 5; 4 is a rectangle). Seven and
/// eight are left out: a hand-drawn one cannot be told from a circle reliably, so it stays a path.
pub const POLYGON_POINTS: (usize, usize) = (3, 6);
/// The most points of a regular polygon whose corners the stroke's times mark (a stop at each
/// corner, straight sides); more stay a path.
pub const TIMED_POLYGON_POINTS: usize = 8;
/// A polygon's sides bulge out from its outline by at most this share of the way to its
/// circumcircle (a circle with stops at eight points is no octagon).
pub const SIDE_BULGE_SHARE: f64 = 0.5;
/// A rectangle's fitted sides meet at right angles within this many degrees (a parallelogram
/// skewed by 14 degrees is no rectangle).
pub const RECT_CORNER_DEGREES: f64 = 8.0;
/// Every side of a cornered kind holds at least this many tips away from its corners: from sparse
/// samples (8 tips of an ellipse) no corners are read.
pub const MIN_SIDE_TIPS: usize = 2;
/// The points of a star (criterion 5).
pub const STAR_POINTS: usize = 5;
/// A star's inner to outer radius (criterion 5).
pub const STAR_RATIO: (f64, f64) = (0.3, 0.6);
/// The sweep of an arc, degrees (criterion 5).
pub const ARC_DEGREES: (f64, f64) = (30.0, 330.0);
/// An arc's angles about its centre may go back by this share of its sweep at most.
pub const ARC_MONOTONE_SHARE: f64 = 1.1;
/// An arc bows out from its chord by at least this many line bands (criterion 3's band), so a
/// rough line is never an arc.
pub const ARC_MIN_BOW_BANDS: f64 = 3.0;
/// Sides or radii within this share of each other are made equal: a square, a circle
/// (criterion 7).
pub const SNAP_SHARE: f64 = 0.08;

/// The primitive a drawn stroke is recognised as, in document mm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DrawnShape {
    /// A straight line between two points.
    Line {
        /// The start.
        from: Point,
        /// The end.
        to: Point,
    },
    /// A rectangle turned by `rotation` about its centre.
    Rect {
        /// The centre.
        centre: Point,
        /// The side along `rotation`.
        width: Length,
        /// The other side.
        height: Length,
        /// The turn of the width side from the x axis.
        rotation: Angle,
    },
    /// An ellipse (a circle when `rx == ry`) turned by `rotation`.
    Ellipse {
        /// The centre.
        centre: Point,
        /// The radius along `rotation`.
        rx: Length,
        /// The other radius.
        ry: Length,
        /// The turn of the `rx` axis from the x axis.
        rotation: Angle,
    },
    /// An open circular arc from `start` over `sweep` in the direction of increasing angle.
    Arc {
        /// The centre.
        centre: Point,
        /// The radius.
        radius: Length,
        /// The start angle (Y-down, from the x axis).
        start: Angle,
        /// The sweep, positive.
        sweep: Angle,
    },
    /// A regular polygon of `points` vertices, vertex 0 at `angle` from the centre.
    Polygon {
        /// The centre.
        centre: Point,
        /// The distance of every vertex from the centre.
        radius: Length,
        /// The angle of vertex 0.
        angle: Angle,
        /// The number of vertices.
        points: u32,
    },
    /// A five-point star, outer vertex 0 at `angle`.
    Star {
        /// The centre.
        centre: Point,
        /// The outer radius.
        radius: Length,
        /// The angle of the first outer vertex.
        angle: Angle,
        /// The inner radius over the outer.
        ratio: f64,
    },
}

impl DrawnShape {
    /// The kind's name for the host: `line`, `arc`, `circle`, `ellipse`, `rectangle`,
    /// `polygon` or `star`.
    #[must_use]
    pub fn kind_name(&self) -> &'static str {
        match self {
            Self::Line { .. } => "line",
            Self::Arc { .. } => "arc",
            Self::Ellipse { rx, ry, .. } if rx == ry => "circle",
            Self::Ellipse { .. } => "ellipse",
            Self::Rect { .. } => "rectangle",
            Self::Polygon { .. } => "polygon",
            Self::Star { .. } => "star",
        }
    }
}

/// The primitive `tips` were drawn as, or `None` when the recogniser is not sure (criteria 3 to
/// 6): too small, open and neither a line nor an arc, or closed and no kind within its band.
#[must_use]
pub fn recognise_stroke(tips: &[Point]) -> Option<DrawnShape> {
    recognise(tips, None)
}

/// The primitive `tips` were drawn as, read with the pen samples' own `times_ms` (one per tip,
/// non-decreasing, any clock): as [`recognise_stroke`], the stops of the hand breaking a tie and
/// admitting regular polygons of up to 8 corners (`TIMED_POLYGON_POINTS`). Without one time per
/// tip, it is [`recognise_stroke`].
#[must_use]
pub fn recognise_timed_stroke(tips: &[Point], times_ms: &[f64]) -> Option<DrawnShape> {
    if tips.len() != times_ms.len() {
        return recognise_stroke(tips);
    }
    let (tips, times) = stops::clean(tips, times_ms);
    recognise(&tips, Some(&times))
}

/// The recogniser on `tips`, with their `times` when given (one each, finite).
fn recognise(samples: &[Point], times: Option<&[f64]>) -> Option<DrawnShape> {
    let tips = closing::without_repeats(samples);
    if tips.len() < 2 {
        return None;
    }
    let (width, height) = closing::extent(&tips);
    if width.max(height) < MIN_SIDE_MM {
        return None;
    }
    let length = closing::path_length(&tips);
    match closing::closed_ring(&tips, length) {
        Some(ring) => closed_shape(ring, times.map(|times| (samples, times))),
        None => open::line(&tips, length).or_else(|| open::arc(&tips)),
    }
}

/// The simplest closed kind `ring` passes, by its corners (criterion 6), with the stops of the
/// whole stroke's `timed` tips as evidence when given.
fn closed_shape(ring: &[Point], timed: Option<(&[Point], &[f64])>) -> Option<DrawnShape> {
    let (width, height) = closing::extent(ring);
    let longer = width.max(height);
    if longer < MIN_SIDE_MM || ring.len() < 8 {
        return None;
    }
    let reach = (CORNER_REACH_SHARE * longer).max(CORNER_REACH_FLOOR_MM);
    let evidence = timed
        .and_then(|(tips, times)| stops::evidence(tips, times, closing::path_length(ring), reach));
    let mut corners = closing::ring_corners(ring, reach, CORNER_TURN_DEGREES, CORNER_SHARPNESS);
    if let Some(evidence) = &evidence {
        // A gentler corner counts where a stop marks it (a hand's wobble flattens a turn of 45).
        let gentle = closing::ring_corners(ring, reach, stops::STOP_TURN_DEGREES, CORNER_SHARPNESS);
        corners = evidence.marked_corners(ring, &corners, &gentle);
    }
    let most = if evidence.is_some() {
        TIMED_POLYGON_POINTS
    } else {
        POLYGON_POINTS.1
    };
    let cornered = cornered_shape(ring, &corners, reach, most);
    let conic = conics::closed_conic(ring)
        .filter(|conic| turns_as_a_conic(ring, conic, reach))
        // A fast hand slows a little into each corner of a rounded polygon: no conic is sure.
        .filter(|conic| {
            let round = matches!(*conic, DrawnShape::Ellipse { rx, ry, .. } if rx == ry);
            let ends = if round { 0 } else { 2 };
            !evidence.as_ref().is_some_and(|e| e.vetoes_a_conic(ends))
        });
    let shape = match (cornered, conic) {
        (Some(shape), None) if !needs_stops(&shape) => shape,
        (None, Some(shape)) => shape,
        // A conic and a cornered kind both fit (a small rounded square), or a polygon of 7 or 8
        // corners: the stops decide, or not sure, so a path (never a wrong shape).
        (Some(shape), conic) => timed_choice(&evidence?, ring, shape, conic)?,
        (None, None) => return None,
    };
    // A conic bulges everywhere, so a hand's jitter hardly dents it (straight sides it does).
    let conic = matches!(shape, DrawnShape::Ellipse { .. });
    (guards::bridges_its_gap(ring, &shape) && (!conic || guards::has_no_dent(ring, &shape)))
        .then_some(shape)
}

/// Whether `shape` is a polygon of more corners than [`POLYGON_POINTS`] allows without times.
fn needs_stops(shape: &DrawnShape) -> bool {
    matches!(*shape, DrawnShape::Polygon { points, .. } if points as usize > POLYGON_POINTS.1)
}

/// The cornered `shape` when the stops mark its corners and its sides are straight, else the
/// `conic` when the times show no corner, else not sure.
fn timed_choice(
    evidence: &stops::Evidence,
    ring: &[Point],
    shape: DrawnShape,
    conic: Option<DrawnShape>,
) -> Option<DrawnShape> {
    if evidence.marks(ring, &guards::outline_points(&shape))
        && regular::sides_are_straight(ring, &shape)
    {
        return Some(shape);
    }
    conic.filter(|_| evidence.smooth())
}

/// The rectangle, regular polygon (up to `most` corners) or star the `corners` of `ring` make,
/// when every side holds [`MIN_SIDE_TIPS`] tips (criterion 5).
fn cornered_shape(
    ring: &[Point],
    corners: &[Point],
    reach: f64,
    most: usize,
) -> Option<DrawnShape> {
    if !closing::sides_hold_tips(ring, corners, reach, MIN_SIDE_TIPS) {
        return None;
    }
    match corners.len() {
        4 if regular::four_square_corners(corners) => boxes::rectangle(ring, reach),
        n if n == 2 * STAR_POINTS => regular::star(ring, corners),
        n if n != 4 && (POLYGON_POINTS.0..=most).contains(&n) => regular::polygon(ring, corners),
        _ => None,
    }
}

/// Whether `ring` turns over the corner reach nowhere sharper than the fitted `conic` allows: a
/// circle by less than [`CIRCLE_TURN_DEGREES`] (a rounded octagon is no circle), an ellipse by at
/// most [`CONIC_TURN_MARGIN_DEGREES`] more than its own outline, and at least
/// [`CORNER_TURN_DEGREES`] (a lemon is no ellipse).
fn turns_as_a_conic(ring: &[Point], conic: &DrawnShape, reach: f64) -> bool {
    let limit = match *conic {
        DrawnShape::Ellipse { rx, ry, .. } if rx == ry => CIRCLE_TURN_DEGREES,
        _ => (closing::max_turn(&guards::outline_points(conic), reach)
            * (180.0 / core::f64::consts::PI)
            + CONIC_TURN_MARGIN_DEGREES)
            .max(CORNER_TURN_DEGREES),
    };
    closing::ring_corners(ring, reach, limit, 0.0).is_empty()
}

/// The distance limits of a fit to a shape whose longer side is `longer` mm.
#[derive(Debug, Clone, Copy)]
struct Bands {
    max: f64,
    rms: f64,
}

impl Bands {
    fn of(longer: f64, share: f64) -> Self {
        Self {
            max: (share * longer).max(BAND_FLOOR_MM),
            rms: (RMS_SHARE * longer).max(RMS_FLOOR_MM),
        }
    }

    /// Whether every point lies within the band of the outline `distance` measures and their
    /// root mean square within its own.
    fn hold(self, points: &[Point], distance: impl Fn(Point) -> f64) -> bool {
        let mut sum = 0.0;
        for &point in points {
            let d = distance(point);
            if d.is_nan() || d > self.max {
                return false;
            }
            sum += d * d;
        }
        #[allow(clippy::cast_precision_loss)]
        let mean = sum / points.len().max(1) as f64;
        mean.sqrt() <= self.rms
    }
}

/// Whether a closed shape of `area` and `perimeter` covers the area the ring encloses within
/// `band` along its outline (0088's guard against slivers).
fn area_agrees(ring: &[Point], area: f64, perimeter: f64, band: f64) -> bool {
    (closing::signed_area(ring).abs() - area).abs() <= AREA_BAND_SHARE * band * perimeter
}

/// The distance from `point` to the segment `a`–`b`.
fn segment_distance(point: Point, a: Point, b: Point) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let squared = dx * dx + dy * dy;
    let t = if squared > 0.0 {
        (((point.x - a.x) * dx + (point.y - a.y) * dy) / squared).clamp(0.0, 1.0)
    } else {
        0.0
    };
    libm::hypot(point.x - a.x - t * dx, point.y - a.y - t * dy)
}

/// The distance from `point` to the closed polygon through `vertices`.
fn ring_distance(point: Point, vertices: &[Point]) -> f64 {
    let n = vertices.len();
    (0..n)
        .map(|i| segment_distance(point, vertices[i], vertices[(i + 1) % n]))
        .fold(f64::INFINITY, f64::min)
}

/// `angle` (radians) put on the nearest multiple of `step` from `zero` when within
/// [`AXIS_SNAP_DEGREES`] of it.
fn snapped(angle: f64, zero: f64, step: f64) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    snap_index(angle, zero, step).map_or(angle, |k| zero + k as f64 * step)
}

/// Which multiple of `step` from `zero` `angle` (radians) is put on, when within
/// [`AXIS_SNAP_DEGREES`] of one.
fn snap_index(angle: f64, zero: f64, step: f64) -> Option<i64> {
    let k = ((angle - zero) / step).round();
    let nearest = zero + k * step;
    // invariant: k is a rounded quotient of finite angles, far inside i64.
    #[allow(clippy::cast_possible_truncation)]
    ((angle - nearest).abs() <= AXIS_SNAP_DEGREES * (core::f64::consts::PI / 180.0))
        .then_some(k as i64)
}

#[cfg(test)]
mod tests;
