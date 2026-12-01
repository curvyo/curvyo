//! A flattened machine path in µm measured by its arc length (`specs/0159-cutting-plotter`
//! `adrs.md` S2), shared by the laser's tabs and the plotter's dashes and knife path.

use crate::point_um::PointUm;

/// A flattened outline in µm with the arc length at each vertex.
#[derive(Debug, Clone, PartialEq)]
pub struct MeasuredPolyline {
    points: Vec<PointUm>,
    /// The arc length at each vertex, and for a closed outline at its return to the first.
    at: Vec<f64>,
    closed: bool,
}

fn as_f64(um: i64) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    // exact: page coordinates in µm are far below 2^53
    let value = um as f64;
    value
}

fn segment(a: PointUm, b: PointUm) -> f64 {
    let (dx, dy) = (as_f64(b.x - a.x), as_f64(b.y - a.y));
    // `sqrt`, not `hypot`: correctly rounded on every target (ADR 0064).
    (dx * dx + dy * dy).sqrt()
}

impl MeasuredPolyline {
    /// The outline `points` (a closed one does not repeat its first point).
    #[must_use]
    pub fn new(points: Vec<PointUm>, closed: bool) -> Self {
        let mut at = Vec::with_capacity(points.len() + 1);
        let mut sum = 0.0;
        at.push(0.0);
        for pair in points.windows(2) {
            sum += segment(pair[0], pair[1]);
            at.push(sum);
        }
        if closed && let (Some(&last), Some(&first)) = (points.last(), points.first()) {
            sum += segment(last, first);
            at.push(sum);
        }
        Self { points, at, closed }
    }

    /// The points.
    #[must_use]
    pub fn points(&self) -> &[PointUm] {
        &self.points
    }

    /// Whether it is closed.
    #[must_use]
    pub const fn closed(&self) -> bool {
        self.closed
    }

    /// Its length in µm.
    #[must_use]
    pub fn length(&self) -> f64 {
        self.at.last().copied().unwrap_or(0.0)
    }

    /// The arc length at each vertex (the nodes a handle snaps to).
    #[must_use]
    pub fn vertex_arcs(&self) -> &[f64] {
        &self.at[..self.points.len()]
    }

    /// `arc` on the outline: wrapped on a closed one, clamped on an open one.
    #[must_use]
    pub fn wrap(&self, arc: f64) -> f64 {
        let length = self.length();
        if length <= 0.0 {
            return 0.0;
        }
        if self.closed {
            arc.rem_euclid(length)
        } else {
            arc.clamp(0.0, length)
        }
    }

    /// The vertex `i` with the closing return to the first point as index `len`.
    fn vertex(&self, i: usize) -> PointUm {
        self.points[i % self.points.len()]
    }

    /// The segment that holds `arc` (wrapped) and the arc at its start.
    fn segment_at(&self, arc: f64) -> usize {
        let arc = self.wrap(arc);
        let last = self.at.len().saturating_sub(2);
        match self.at.binary_search_by(|v| v.total_cmp(&arc)) {
            Ok(i) => i.min(last),
            Err(i) => i.saturating_sub(1).min(last),
        }
    }

    /// The point at `arc` (wrapped) in µm, unrounded.
    #[must_use]
    pub fn point_at(&self, arc: f64) -> (f64, f64) {
        if self.points.len() < 2 {
            return self
                .points
                .first()
                .map_or((0.0, 0.0), |p| (as_f64(p.x), as_f64(p.y)));
        }
        let arc = self.wrap(arc);
        let i = self.segment_at(arc);
        let (a, b) = (self.vertex(i), self.vertex(i + 1));
        let span = self.at[i + 1] - self.at[i];
        let t = if span > 0.0 {
            ((arc - self.at[i]) / span).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (
            as_f64(a.x) + (as_f64(b.x) - as_f64(a.x)) * t,
            as_f64(a.y) + (as_f64(b.y) - as_f64(a.y)) * t,
        )
    }

    /// The point at `arc` rounded to µm.
    #[must_use]
    pub fn point_um(&self, arc: f64) -> PointUm {
        let (x, y) = self.point_at(arc);
        PointUm::new(round(x), round(y))
    }

    /// The unit direction of the outline at `arc` (the segment leaving it).
    #[must_use]
    pub fn tangent_at(&self, arc: f64) -> (f64, f64) {
        if self.points.len() < 2 {
            return (1.0, 0.0);
        }
        let i = self.segment_at(arc);
        let (a, b) = (self.vertex(i), self.vertex(i + 1));
        let (dx, dy) = (as_f64(b.x - a.x), as_f64(b.y - a.y));
        let norm = (dx * dx + dy * dy).sqrt();
        if norm > 0.0 {
            (dx / norm, dy / norm)
        } else {
            (1.0, 0.0)
        }
    }

    /// The unit direction of the outline arriving at `arc` (the segment that ends there; at a
    /// closed outline's first point, its closing segment), for a lead-out (criterion 14).
    #[must_use]
    pub fn tangent_before(&self, arc: f64) -> (f64, f64) {
        if self.points.len() < 2 {
            return (1.0, 0.0);
        }
        let mut arc = self.wrap(arc);
        if self.closed && arc <= 0.0 {
            arc = self.length();
        }
        let last = self.at.len().saturating_sub(2);
        let i = self
            .at
            .partition_point(|&v| v < arc)
            .saturating_sub(1)
            .min(last);
        let (a, b) = (self.vertex(i), self.vertex(i + 1));
        let (dx, dy) = (as_f64(b.x - a.x), as_f64(b.y - a.y));
        let norm = (dx * dx + dy * dy).sqrt();
        if norm > 0.0 {
            (dx / norm, dy / norm)
        } else {
            (1.0, 0.0)
        }
    }

    /// The arc of the point of the outline nearest to `p` (µm) and its squared distance.
    #[must_use]
    #[allow(clippy::many_single_char_names)] // the usual names of a projection onto a segment
    pub fn nearest(&self, p: (f64, f64)) -> (f64, f64) {
        let mut best = (0.0, f64::INFINITY);
        let segments = self.at.len().saturating_sub(1);
        for i in 0..segments {
            let (a, b) = (self.vertex(i), self.vertex(i + 1));
            let (ax, ay) = (as_f64(a.x), as_f64(a.y));
            let (dx, dy) = (as_f64(b.x) - ax, as_f64(b.y) - ay);
            let len2 = dx * dx + dy * dy;
            let t = if len2 > 0.0 {
                (((p.0 - ax) * dx + (p.1 - ay) * dy) / len2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let (x, y) = (ax + dx * t, ay + dy * t);
            let d2 = (x - p.0) * (x - p.0) + (y - p.1) * (y - p.1);
            if d2 < best.1 {
                best = (self.at[i] + (self.at[i + 1] - self.at[i]) * t, d2);
            }
        }
        (self.wrap(best.0), best.1)
    }
}

fn round(value: f64) -> i64 {
    #[allow(clippy::cast_possible_truncation)]
    // invariant: `as` saturates; page coordinates are far inside the range
    let um = value.round() as i64;
    um
}
