//! The predicates of a closed lasso polygon: even-odd containment, nearness to an edge and
//! whether a chord touches the polygon, shared by the Node lasso and the Select lasso area.
//!
//! The polygon is a list of points closed back to the first by a straight edge. Only `+ - * /`
//! and comparisons are used (no square root, no trigonometry), so native and wasm builds agree
//! on every answer.

use curvyo_document_core::{Point, Tolerance};

/// The bounding box of the line grown by the tolerance: the prefilter of every anchor.
pub(crate) struct Bounds {
    pub(crate) min: Point,
    pub(crate) max: Point,
}

impl Bounds {
    pub(crate) fn contains(&self, p: Point) -> bool {
        p.x >= self.min.x && p.x <= self.max.x && p.y >= self.min.y && p.y <= self.max.y
    }
}

pub(crate) fn line_bounds(line: &[Point], tolerance: Tolerance) -> Option<Bounds> {
    let first = line.first()?;
    if line.iter().any(|p| !(p.x.is_finite() && p.y.is_finite())) {
        return None;
    }
    let grow = tolerance.as_mm().max(0.0);
    let (mut min, mut max) = (*first, *first);
    for p in line {
        min = Point::new(min.x.min(p.x), min.y.min(p.y));
        max = Point::new(max.x.max(p.x), max.y.max(p.y));
    }
    Some(Bounds {
        min: Point::new(min.x - grow, min.y - grow),
        max: Point::new(max.x + grow, max.y + grow),
    })
}

/// The edges of the closed line: each point to the next, the last back to the first.
pub(crate) fn edges(line: &[Point]) -> impl Iterator<Item = (Point, Point)> + '_ {
    let count = line.len();
    (0..count).map(move |i| (line[i], line[(i + 1) % count]))
}

/// Even-odd: a ray to the right of `p` crosses an odd number of edges.
pub(crate) fn crosses_odd(line: &[Point], p: Point) -> bool {
    let mut inside = false;
    for (a, b) in edges(line) {
        if (a.y > p.y) != (b.y > p.y) {
            let x = a.x + (p.y - a.y) * (b.x - a.x) / (b.y - a.y);
            if p.x < x {
                inside = !inside;
            }
        }
    }
    inside
}

/// Whether `p` lies within `tolerance` of an edge of the closed line, compared as squares.
pub(crate) fn on_line(line: &[Point], p: Point, tolerance: Tolerance) -> bool {
    let limit = tolerance.as_mm() * tolerance.as_mm();
    edges(line).any(|(a, b)| distance_squared_to_edge(a, b, p) <= limit)
}

pub(crate) fn distance_squared_to_edge(a: Point, b: Point, p: Point) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let length_squared = dx * dx + dy * dy;
    let t = if length_squared > 0.0 {
        (((p.x - a.x) * dx + (p.y - a.y) * dy) / length_squared).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (cx, cy) = (a.x + t * dx - p.x, a.y + t * dy - p.y);
    cx * cx + cy * cy
}

/// Whether the chord `p` to `q` touches the closed `line`: it crosses an edge, or comes within
/// `tolerance` of one (compared as squares).
pub(crate) fn chord_touches_line(line: &[Point], p: Point, q: Point, tolerance: Tolerance) -> bool {
    edges(line).any(|(a, b)| chords_touch(a, b, p, q, tolerance))
}

/// Whether the segments `a`-`b` and `p`-`q` share a point or come within `tolerance`.
pub(crate) fn chords_touch(a: Point, b: Point, p: Point, q: Point, tolerance: Tolerance) -> bool {
    let side = |o: Point, u: Point, v: Point| (u.x - o.x) * (v.y - o.y) - (u.y - o.y) * (v.x - o.x);
    let (d1, d2) = (side(a, b, p), side(a, b, q));
    let (d3, d4) = (side(p, q, a), side(p, q, b));
    if ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0))
        && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0))
    {
        return true;
    }
    let limit = tolerance.as_mm() * tolerance.as_mm();
    distance_squared_to_edge(a, b, p) <= limit
        || distance_squared_to_edge(a, b, q) <= limit
        || distance_squared_to_edge(p, q, a) <= limit
        || distance_squared_to_edge(p, q, b) <= limit
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOL: Tolerance = Tolerance::from_mm(0.001);

    fn pt(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    #[test]
    fn a_chord_through_an_edge_touches_and_one_apart_does_not() {
        let square = [pt(0.0, 0.0), pt(10.0, 0.0), pt(10.0, 10.0), pt(0.0, 10.0)];
        assert!(chord_touches_line(
            &square,
            pt(5.0, -5.0),
            pt(5.0, 5.0),
            TOL
        ));
        assert!(!chord_touches_line(
            &square,
            pt(3.0, 3.0),
            pt(7.0, 7.0),
            TOL
        ));
        assert!(!chord_touches_line(
            &square,
            pt(20.0, 0.0),
            pt(30.0, 0.0),
            TOL
        ));
    }

    #[test]
    fn a_chord_end_within_the_tolerance_of_an_edge_touches() {
        let square = [pt(0.0, 0.0), pt(10.0, 0.0), pt(10.0, 10.0), pt(0.0, 10.0)];
        assert!(chord_touches_line(
            &square,
            pt(5.0, 5.0),
            pt(5.0, -0.0005),
            TOL
        ));
        assert!(!chord_touches_line(
            &square,
            pt(5.0, 5.0),
            pt(5.0, 0.005),
            TOL
        ));
        // Parallel and 0.0005 apart, overlapping in x.
        assert!(chords_touch(
            pt(0.0, 0.0),
            pt(10.0, 0.0),
            pt(2.0, 0.0005),
            pt(8.0, 0.0005),
            TOL
        ));
        assert!(!chords_touch(
            pt(0.0, 0.0),
            pt(10.0, 0.0),
            pt(2.0, 0.005),
            pt(8.0, 0.005),
            TOL
        ));
    }
}
