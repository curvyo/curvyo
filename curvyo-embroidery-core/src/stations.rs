//! A line measured for stations at equal arc length (`specs/0160-embroidery` criteria 37 and 47,
//! `adrs.md` EM13): each station's point with its side direction, the segment's normal or the
//! bisector at a node.

use kurbo::{Point, Vec2};

/// Two points closer than this (mm) are one, and a station this near a node takes its bisector.
const SAME_MM: f64 = 1e-9;

/// The left normal of `d` on the page (Y down): left of the drawn direction.
fn left(d: Vec2) -> Vec2 {
    let n = Vec2::new(d.y, -d.x);
    let length = n.hypot();
    if length > 0.0 { n / length } else { Vec2::ZERO }
}

/// The side direction at node `i` of `line` (segments `i - 1` and `i`): the bisector of the two
/// segments' normals, the one segment's normal at an open end or a reversal.
fn node_normal(line: &[Point], i: usize, closed: bool) -> Vec2 {
    let last = line.len() - 1;
    let before = if i > 0 {
        Some(line[i] - line[i - 1])
    } else if closed {
        Some(line[last] - line[last - 1])
    } else {
        None
    };
    let after = if i < last {
        Some(line[i + 1] - line[i])
    } else if closed {
        Some(line[1] - line[0])
    } else {
        None
    };
    match (before, after) {
        (Some(a), Some(b)) => {
            let sum = left(a) + left(b);
            if sum.hypot() > SAME_MM {
                sum / sum.hypot()
            } else {
                left(b)
            }
        }
        (Some(d), None) | (None, Some(d)) => left(d),
        (None, None) => Vec2::ZERO,
    }
}

/// A polyline with its repeated points left out and the arc length at each point.
pub(crate) struct Measured {
    points: Vec<Point>,
    along: Vec<f64>,
    closed: bool,
}

impl Measured {
    /// `line` measured; a line that ends on its start (three points or more) is closed.
    pub(crate) fn new(line: &[Point]) -> Self {
        let mut points: Vec<Point> = Vec::with_capacity(line.len());
        for &p in line {
            if points
                .last()
                .is_none_or(|q: &Point| q.distance(p) > SAME_MM)
            {
                points.push(p);
            }
        }
        let closed = points.len() > 2 && points[0].distance(points[points.len() - 1]) <= SAME_MM;
        let mut along = Vec::with_capacity(points.len());
        if !points.is_empty() {
            along.push(0.0);
        }
        for pair in points.windows(2) {
            along.push(along[along.len() - 1] + pair[0].distance(pair[1]));
        }
        Self {
            points,
            along,
            closed,
        }
    }

    /// The distinct points.
    pub(crate) fn points(&self) -> &[Point] {
        &self.points
    }

    /// Whether the line ends on its start.
    pub(crate) const fn closed(&self) -> bool {
        self.closed
    }

    /// The length in mm.
    pub(crate) fn length(&self) -> f64 {
        self.along.last().copied().unwrap_or(0.0)
    }

    /// Which side of a closed line its inside lies on: 1 for the left of the drawn direction, -1
    /// for its right (the page's Y points down); 1 for an open line.
    pub(crate) fn inside(&self) -> f64 {
        if !self.closed {
            return 1.0;
        }
        let twice: f64 = self
            .points
            .windows(2)
            .map(|w| w[0].x * w[1].y - w[1].x * w[0].y)
            .sum();
        if twice > 0.0 { -1.0 } else { 1.0 }
    }

    /// The `steps + 1` stations at k x L / `steps` along the line (k = 0 to `steps`), each with
    /// its unit left normal, on the bisector at a node; the last at the line's end. At least two
    /// distinct points.
    pub(crate) fn stations(&self, steps: usize) -> Vec<(Point, Vec2)> {
        let points = &self.points;
        let along = &self.along;
        let length = self.length();
        let mut out = Vec::with_capacity(steps + 1);
        let mut segment = 0;
        #[allow(clippy::cast_precision_loss)] // invariant: steps is far below 2^52
        for k in 0..=steps {
            let s = length * k as f64 / steps as f64;
            while segment + 2 < points.len() && along[segment + 1] < s - SAME_MM {
                segment += 1;
            }
            let (a, b) = (points[segment], points[segment + 1]);
            let (start, end) = (along[segment], along[segment + 1]);
            out.push(if (s - start).abs() <= SAME_MM {
                (a, node_normal(points, segment, self.closed))
            } else if (end - s).abs() <= SAME_MM {
                (b, node_normal(points, segment + 1, self.closed))
            } else {
                (a + (b - a) * ((s - start) / (end - start)), left(b - a))
            });
        }
        out
    }
}
