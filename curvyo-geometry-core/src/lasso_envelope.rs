//! The region a closed freehand line separates from the outside.
//!
//! The envelope of a lasso line (closed back to its first point by a straight edge) is every
//! point that any path to infinity must cross the line to reach: the holes left by overlapping,
//! spiralling or self-crossing loops are inside (`specs/s4h2-select-lasso-area/adrs.md` L8).
//! One boolean pass on the kernel's 0.001 mm grid computes it: a frame around the line minus
//! the line (non-zero fill, OGC output) leaves the outside as one shape, and the holes of that
//! shape are the envelope. The rings come back in the kernel's canonical order, so the result
//! does not depend on which vertex the line started at, and a point test is integer-only, so
//! native and wasm builds agree on every answer.
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

use curvyo_document_core::Point;
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay::{IntOverlayOptions, Overlay, ShapeType};
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::core::solver::Solver;

use crate::boolean_grid::{
    MAX_COORDINATE_MM, Path64, Paths64, Point64, canonical_millimetres, double_area, snap,
    snap_polygon,
};

/// Grid units the frame stands off the line's bounds (1 mm).
const FRAME_MARGIN: i64 = 1000;

/// One envelope ring on the grid with its bounding box.
#[derive(Debug, Clone, PartialEq)]
struct GridRing {
    points: Path64,
    /// `[min_x, max_x, min_y, max_y]`.
    bounds: [i64; 4],
}

/// The envelope of a closed lasso line: its rings (disjoint interiors) and a point test.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LassoEnvelope {
    rings: Vec<Vec<Point>>,
    grid: Vec<GridRing>,
}

impl LassoEnvelope {
    /// The envelope of `line` closed back to its first point. Empty for fewer than three
    /// points, a line with no area (a straight or retraced line), and a point that is not finite
    /// or lies beyond [`MAX_COORDINATE_MM`].
    #[must_use]
    pub fn of(line: &[Point]) -> Self {
        if line.len() < 3
            || line.iter().any(|p| {
                !(p.x.is_finite()
                    && p.y.is_finite()
                    && p.x.abs() <= MAX_COORDINATE_MM
                    && p.y.abs() <= MAX_COORDINATE_MM)
            })
        {
            return Self::default();
        }
        let contour = snap_polygon(line);
        if contour.len() < 3 {
            return Self::default();
        }
        let (mut min_x, mut max_x) = (i64::MAX, i64::MIN);
        let (mut min_y, mut max_y) = (i64::MAX, i64::MIN);
        for p in &contour {
            min_x = min_x.min(p.x);
            max_x = max_x.max(p.x);
            min_y = min_y.min(p.y);
            max_y = max_y.max(p.y);
        }
        let frame: Path64 = vec![
            Point64::new(min_x - FRAME_MARGIN, min_y - FRAME_MARGIN),
            Point64::new(max_x + FRAME_MARGIN, min_y - FRAME_MARGIN),
            Point64::new(max_x + FRAME_MARGIN, max_y + FRAME_MARGIN),
            Point64::new(min_x - FRAME_MARGIN, max_y + FRAME_MARGIN),
        ];
        let mut overlay = Overlay::<i64>::new_custom(
            contour.len() + 4,
            IntOverlayOptions::ogc(),
            Solver::default(),
        );
        overlay.add_contour(&frame, ShapeType::Subject);
        overlay.add_contour(&contour, ShapeType::Clip);
        let shapes = overlay.overlay(OverlayRule::Difference, FillRule::NonZero);
        // The outside is the shape with the largest outer outline (the frame's); its holes are
        // the envelope.
        let Some(outside) = shapes
            .iter()
            .max_by_key(|shape| shape.first().map_or(0, |outer| double_area(outer).abs()))
        else {
            return Self::default();
        };
        let holes: Paths64 = outside.iter().skip(1).cloned().collect();
        let rings = canonical_millimetres(&holes);
        let grid = rings
            .iter()
            .map(|ring| {
                let points: Path64 = ring.iter().map(|&p| snap(p)).collect();
                let bounds = points
                    .iter()
                    .fold([i64::MAX, i64::MIN, i64::MAX, i64::MIN], |b, p| {
                        [b[0].min(p.x), b[1].max(p.x), b[2].min(p.y), b[3].max(p.y)]
                    });
                GridRing { points, bounds }
            })
            .collect();
        Self { rings, grid }
    }

    /// Whether `p` lies in the envelope (a point on a ring counts). The point is snapped to the
    /// grid first; integer arithmetic only.
    #[must_use]
    pub fn contains(&self, p: Point) -> bool {
        if self.grid.is_empty()
            || !(p.x.is_finite()
                && p.y.is_finite()
                && p.x.abs() <= MAX_COORDINATE_MM
                && p.y.abs() <= MAX_COORDINATE_MM)
        {
            return false;
        }
        let q = snap(p);
        self.grid.iter().any(|ring| {
            let [min_x, max_x, min_y, max_y] = ring.bounds;
            q.x >= min_x
                && q.x <= max_x
                && q.y >= min_y
                && q.y <= max_y
                && ring_holds(&ring.points, q)
        })
    }

    /// The rings of the envelope in canonical order (each starts at its smallest vertex), in
    /// millimetres. Their interiors are disjoint, so filling them all fills the envelope once.
    #[must_use]
    pub fn rings(&self) -> &[Vec<Point>] {
        &self.rings
    }

    /// Whether the line encloses no area.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rings.is_empty()
    }
}

/// Non-zero winding of `ring` around `q`, a point on the ring counting as inside.
fn ring_holds(ring: &[Point64], q: Point64) -> bool {
    let cross = |a: Point64, b: Point64| {
        i128::from(b.x - a.x) * i128::from(q.y - a.y)
            - i128::from(q.x - a.x) * i128::from(b.y - a.y)
    };
    let mut winding = 0_i32;
    let Some(&last) = ring.last() else {
        return false;
    };
    let mut a = last;
    for &b in ring {
        let side = cross(a, b);
        if side == 0
            && q.x >= a.x.min(b.x)
            && q.x <= a.x.max(b.x)
            && q.y >= a.y.min(b.y)
            && q.y <= a.y.max(b.y)
        {
            return true;
        }
        if a.y <= q.y {
            if b.y > q.y && side > 0 {
                winding += 1;
            }
        } else if b.y <= q.y && side < 0 {
            winding -= 1;
        }
        a = b;
    }
    winding != 0
}

#[cfg(test)]
#[allow(clippy::cast_precision_loss)]
mod tests {
    use super::*;

    fn pt(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn circle(cx: f64, cy: f64, r: f64, turns: f64, steps: usize) -> Vec<Point> {
        (0..steps)
            .map(|i| {
                let a = turns * std::f64::consts::TAU * i as f64 / steps as f64;
                pt(cx + r * libm::cos(a), cy + r * libm::sin(a))
            })
            .collect()
    }

    /// Three loops of growing radius round one centre, ending near the start.
    fn spiral(steps: usize) -> Vec<Point> {
        (0..steps)
            .map(|i| {
                let t = i as f64 / steps as f64;
                let a = 3.0 * std::f64::consts::TAU * t;
                let r = 10.0 + 30.0 * t;
                pt(r * libm::cos(a), r * libm::sin(a))
            })
            .collect()
    }

    #[test]
    fn a_square_is_its_own_envelope() {
        let e = LassoEnvelope::of(&[pt(0.0, 0.0), pt(10.0, 0.0), pt(10.0, 10.0), pt(0.0, 10.0)]);
        assert!(!e.is_empty());
        assert_eq!(e.rings().len(), 1);
        assert!(e.contains(pt(5.0, 5.0)));
        assert!(e.contains(pt(10.0, 5.0)), "on the ring");
        assert!(!e.contains(pt(10.01, 5.0)));
    }

    #[test]
    fn fewer_than_three_points_and_a_flat_line_enclose_nothing() {
        assert!(LassoEnvelope::of(&[]).is_empty());
        assert!(LassoEnvelope::of(&[pt(0.0, 0.0), pt(5.0, 5.0)]).is_empty());
        assert!(LassoEnvelope::of(&[pt(0.0, 0.0), pt(5.0, 0.0), pt(10.0, 0.0)]).is_empty());
        assert!(LassoEnvelope::of(&[pt(0.0, 0.0), pt(5.0, 0.0), pt(0.0, 0.0)]).is_empty());
        assert!(LassoEnvelope::of(&[pt(f64::NAN, 0.0), pt(1.0, 0.0), pt(0.0, 1.0)]).is_empty());
        assert!(
            !LassoEnvelope::of(&[pt(0.0, 0.0), pt(5.0, 0.0), pt(0.0, 1.0)]).contains(pt(9.0, 9.0))
        );
    }

    #[test]
    fn the_hole_between_overlapping_loops_is_inside() {
        let line = spiral(600);
        let e = LassoEnvelope::of(&line);
        // The centre of the spiral lies in the innermost loop's hole; so does a point in the
        // gap between two loops.
        assert!(e.contains(pt(0.0, 0.0)));
        assert!(e.contains(pt(-24.0, 0.0)));
        assert!(!e.contains(pt(60.0, 0.0)));
    }

    #[test]
    fn a_donut_path_fills_its_middle() {
        let mut line = circle(0.0, 0.0, 30.0, 1.0, 200);
        line.extend(circle(0.0, 0.0, 10.0, 1.0, 100));
        let e = LassoEnvelope::of(&line);
        assert!(e.contains(pt(0.0, 0.0)));
        assert!(e.contains(pt(20.0, 0.0)));
        assert!(!e.contains(pt(40.0, 0.0)));
    }

    #[test]
    fn a_figure_eight_holds_both_lobes() {
        let e = LassoEnvelope::of(&[pt(0.0, 0.0), pt(10.0, 10.0), pt(10.0, 0.0), pt(0.0, 10.0)]);
        assert!(e.contains(pt(2.0, 5.0)));
        assert!(e.contains(pt(8.0, 5.0)));
        assert!(e.contains(pt(5.0, 5.0)), "the crossing");
        assert!(!e.contains(pt(5.0, 9.0)), "the top triangle is outside");
    }

    #[test]
    fn the_start_vertex_does_not_matter() {
        let line = spiral(300);
        let a = LassoEnvelope::of(&line);
        for shift in [1, 37, 150, 299] {
            let mut rotated = line.clone();
            rotated.rotate_left(shift);
            assert_eq!(LassoEnvelope::of(&rotated), a, "shift {shift}");
        }
        let mut reversed = line;
        reversed.reverse();
        assert_eq!(LassoEnvelope::of(&reversed).rings(), a.rings());
    }
}
