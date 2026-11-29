//! Where a nib edge's sweep folds (ADR 0095 amendment B3): the places at which the edge moves
//! along itself, `cross(e, C'(t) + W'(t) u_k) = 0`.
//!
//! At a constant nib length this is the quadratic `cross(e, C'(t))` per segment, solved exactly;
//! else sign changes of the corner's motion across the edge between the stations of the arc
//! tables are refined by bisection.

use kurbo::{CubicBez, PathSeg, Vec2, common::solve_quadratic};

use super::Nib;
use super::trajectory::{Centre, Place};

/// Bisection steps of a varying fold: below 1e-12 of the parameter.
const BISECTIONS: u32 = 40;
/// The half step of the central difference of a corner's motion.
const DIFFERENCE_STEP: f64 = 1e-6;

/// The roots of `cross(e, C'(t))` for the two edge directions (the other two edges are their
/// negatives); a line has none.
pub(super) fn constant_folds(segment: &PathSeg, nib: &Nib) -> Vec<f64> {
    let PathSeg::Cubic(c) = segment else {
        return Vec::new();
    };
    let mut out = cubic_folds(c, nib.edge(0));
    out.extend(cubic_folds(c, nib.edge(1)));
    out
}

/// The parameters in `[0, 1]` at which `cubic` runs along `edge`: the roots of
/// `cross(edge, C'(t))`.
pub(super) fn cubic_folds(c: &CubicBez, edge: Vec2) -> Vec<f64> {
    let (a, b, d) = (c.p1 - c.p0, c.p2 - c.p1, c.p3 - c.p2);
    // C'(t) / 3 = a + 2 (b - a) t + (a - 2 b + d) t².
    let c0 = edge.cross(a);
    let c1 = 2.0 * edge.cross(b - a);
    let c2 = edge.cross(a - b * 2.0 + d);
    solve_quadratic(c0, c1, c2)
        .into_iter()
        .filter(|t| (0.0..=1.0).contains(t))
        .collect()
}

/// The folds of every edge of `nib` at a varying length: sign changes of each corner's motion
/// across its edge between the `stations`, refined by bisection inside a segment, at the junction
/// between two.
pub(super) fn varying_folds(centre: &Centre<'_>, stations: &[Place], nib: &Nib) -> Vec<Place> {
    let mut out = Vec::new();
    // The long edges 0 and 2 only: the thin edges' corners are fitted as one pair (`pair`).
    for k in [0, 2] {
        let (corner, edge) = (nib.corners[k], nib.edge(k));
        let motion = |a: &Place, b: &Place| {
            edge.cross(
                centre.corner_at(b.index, b.t, corner) - centre.corner_at(a.index, a.t, corner),
            )
        };
        let mut previous: Option<(usize, f64)> = None;
        for m in 0..stations.len() - 1 {
            let value = motion(&stations[m], &stations[m + 1]);
            if let Some((p, before)) = previous
                && value * before < 0.0
            {
                out.push(refine(centre, stations, (p, m), corner, edge));
            }
            if value != 0.0 {
                previous = Some((m, value));
            }
        }
    }
    out
}

/// The fold between the intervals `p` and `m` of the stations.
fn refine(
    centre: &Centre<'_>,
    stations: &[Place],
    (p, m): (usize, usize),
    corner: Vec2,
    edge: Vec2,
) -> Place {
    let index = stations[m + 1].index;
    if stations[p].index != index || stations[p + 1].index != index {
        return stations[m];
    }
    let across = |t: f64| {
        let (a, b) = (
            (t - DIFFERENCE_STEP).max(0.0),
            (t + DIFFERENCE_STEP).min(1.0),
        );
        edge.cross(centre.corner_at(index, b, corner) - centre.corner_at(index, a, corner))
    };
    let mid = |i: usize| f64::midpoint(stations[i].t, stations[i + 1].t);
    let (low, high) = (mid(p), mid(m));
    let t = bisect(&across, (low, across(low)), (high, across(high)));
    Place {
        index,
        t,
        s: centre.arc_at(index, t),
    }
}

/// The zero of `f` between `low` and `high`, whose values have opposite signs.
fn bisect(f: &impl Fn(f64) -> f64, mut low: (f64, f64), mut high: (f64, f64)) -> f64 {
    for _ in 0..BISECTIONS {
        let t = f64::midpoint(low.0, high.0);
        let value = f(t);
        if value == 0.0 {
            return t;
        }
        if value * low.1 < 0.0 {
            high = (t, value);
        } else {
            low = (t, value);
        }
    }
    f64::midpoint(low.0, high.0)
}
