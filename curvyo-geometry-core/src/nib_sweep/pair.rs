//! The paths of the two corners of one thin nib edge at a varying nib length (ADR 0095 amendment
//! B3): one fitted path of the edge's midpoint, offset both ways by a cubic of the nib length
//! along each of its pieces, so the two paths always differ by exactly the edge.
//!
//! Where a thin edge folds, its two corners run along nearly the same curve, a few thousandths of
//! a millimetre apart; two corner paths fitted on their own would cross there at random within
//! their fit accuracy, and the rebuild could not map the outline.

use kurbo::{CubicBez, ParamCurve, PathSeg, Point, Vec2};

use super::trajectory::{Centre, Place, strip};
use crate::cubic_fit::fit_piece;

/// The midpoint path is fitted within this (mm) of its points.
const FIT_ACCURACY_MM: f64 = 0.004;
/// Cuts closer than this in a piece's parameter are one.
const CUT_GAP: f64 = 1e-9;

/// The two corner paths of one thin edge, piece by piece on the same parameters as the fitted
/// path of the edge's midpoint.
pub(super) struct Pair {
    mid: Vec<CubicBez>,
    plus: Vec<CubicBez>,
    minus: Vec<CubicBez>,
    half_edge: Vec2,
    /// The thin edge's folds on the joint parameter (piece index plus parameter), sorted.
    folds: Vec<f64>,
}

impl Pair {
    /// The corners `mid + half_edge` and `mid − half_edge` (at nib length 1) through `places`.
    pub(super) fn new(centre: &Centre<'_>, places: &[Place], mid: Vec2, half_edge: Vec2) -> Self {
        let samples: Vec<(Point, f64)> = places
            .iter()
            .map(|p| {
                (
                    centre.corner_at(p.index, p.t, mid),
                    centre.width_at(p.index, p.t),
                )
            })
            .collect();
        let points: Vec<Point> = samples.iter().map(|s| s.0).collect();
        let mut pieces: Vec<CubicBez> = fit_piece(&points, FIT_ACCURACY_MM)
            .segments()
            .map(|segment| segment.to_cubic())
            .collect();
        if pieces.is_empty() {
            let (a, b) = (points[0], points[points.len() - 1]);
            pieces.push(CubicBez::new(
                a,
                a.lerp(b, 1.0 / 3.0),
                a.lerp(b, 2.0 / 3.0),
                b,
            ));
        }
        let mut plus = Vec::with_capacity(pieces.len());
        let mut minus = Vec::with_capacity(pieces.len());
        for piece in &pieces {
            let widths = bernstein(
                [0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0].map(|u| width_near(piece.eval(u), &samples)),
            );
            let shifted = |sign: f64| {
                let at = |p: Point, w: f64| p + half_edge * (sign * w);
                CubicBez::new(
                    at(piece.p0, widths[0]),
                    at(piece.p1, widths[1]),
                    at(piece.p2, widths[2]),
                    at(piece.p3, widths[3]),
                )
            };
            plus.push(shifted(1.0));
            minus.push(shifted(-1.0));
        }
        let mut pair = Self {
            mid: pieces,
            plus,
            minus,
            half_edge,
            folds: Vec::new(),
        };
        pair.find_folds();
        pair
    }

    /// The path of the corner `mid + half_edge`.
    pub(super) fn plus(&self) -> Vec<PathSeg> {
        emit(&self.plus, (0.0, self.end()))
    }

    /// The path of the corner `mid − half_edge`.
    pub(super) fn minus(&self) -> Vec<PathSeg> {
        emit(&self.minus, (0.0, self.end()))
    }

    /// The thin edge's strips, cut where the midpoint path runs along the edge (there
    /// `cross(e, M' + W' e) = cross(e, M')`), so each is one-to-one; the pieces are parts of the
    /// same cubics as [`Self::plus`] and [`Self::minus`].
    pub(super) fn thin_strips(&self) -> Vec<Vec<PathSeg>> {
        let mut bounds = vec![0.0];
        bounds.extend(&self.folds);
        bounds.push(self.end());
        bounds
            .windows(2)
            .map(|w| {
                strip(
                    &emit(&self.plus, (w[0], w[1])),
                    &emit(&self.minus, (w[0], w[1])),
                )
            })
            .collect()
    }

    #[allow(clippy::cast_precision_loss)]
    fn end(&self) -> f64 {
        self.mid.len() as f64
    }

    /// The folds of the thin edge on the pieces' joint parameter.
    fn find_folds(&mut self) {
        for (k, mid) in self.mid.iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let base = k as f64;
            self.folds.extend(
                super::folds::cubic_folds(mid, self.half_edge)
                    .into_iter()
                    .filter(|u| *u > CUT_GAP && *u < 1.0 - CUT_GAP)
                    .map(|u| base + u),
            );
        }
        self.folds.sort_by(f64::total_cmp);
        self.folds.dedup_by(|a, b| (*a - *b).abs() <= CUT_GAP);
    }
}

/// The piece and its parameter at joint parameter `g`.
fn locate(pieces: &[CubicBez], g: f64) -> (usize, f64) {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let k = (g.max(0.0).floor() as usize).min(pieces.len() - 1);
    #[allow(clippy::cast_precision_loss)]
    (k, (g - k as f64).clamp(0.0, 1.0))
}

/// The pieces between joint parameters `a` and `b`, cut at every whole number between.
fn emit(pieces: &[CubicBez], (a, b): (f64, f64)) -> Vec<PathSeg> {
    let mut marks: Vec<f64> = vec![a, b];
    #[allow(clippy::cast_precision_loss)]
    marks.extend(
        (1..pieces.len())
            .map(|k| k as f64)
            .filter(|g| *g > a && *g < b),
    );
    marks.sort_by(f64::total_cmp);
    marks.dedup_by(|x, y| (*x - *y).abs() <= CUT_GAP);
    marks
        .windows(2)
        .map(|w| {
            let (k, u0) = locate(pieces, w[0]);
            #[allow(clippy::cast_precision_loss)]
            let u1 = (w[1] - k as f64).clamp(0.0, 1.0);
            PathSeg::Cubic(pieces[k].subsegment(u0..u1))
        })
        .collect()
}

/// The Bernstein coefficients of the cubic through `values` at 0, 1/3, 2/3 and 1.
fn bernstein([f0, f1, f2, f3]: [f64; 4]) -> [f64; 4] {
    let r1 = 27.0 * f1 - 8.0 * f0 - f3;
    let r2 = 27.0 * f2 - f0 - 8.0 * f3;
    [f0, (2.0 * r1 - r2) / 18.0, (2.0 * r2 - r1) / 18.0, f3]
}

/// The nib length at the point of the sampled midpoint path nearest `point`, interpolated along
/// the nearer of the two sample steps beside the nearest sample.
fn width_near(point: Point, samples: &[(Point, f64)]) -> f64 {
    let nearest = samples
        .iter()
        .enumerate()
        .min_by(|a, b| {
            (a.1.0 - point)
                .hypot2()
                .total_cmp(&(b.1.0 - point).hypot2())
        })
        .map_or(0, |(i, _)| i);
    let along = |i: usize, j: usize| {
        let (a, b) = (samples[i], samples[j]);
        let step = b.0 - a.0;
        let length2 = step.hypot2();
        let f = if length2 > 0.0 {
            ((point - a.0).dot(step) / length2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let at = a.0 + step * f;
        ((at - point).hypot2(), a.1 + (b.1 - a.1) * f)
    };
    let mut best = (f64::MAX, samples[nearest].1);
    if nearest > 0 {
        best = along(nearest - 1, nearest);
    }
    if nearest + 1 < samples.len() {
        let next = along(nearest, nearest + 1);
        if next.0 < best.0 {
            best = next;
        }
    }
    best.1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bernstein_cubic_passes_through_its_values() {
        let values = [0.2, 0.9, 1.4, 2.0];
        let b = bernstein(values);
        let eval = |u: f64| {
            let v = 1.0 - u;
            v * v * v * b[0] + 3.0 * v * v * u * b[1] + 3.0 * v * u * u * b[2] + u * u * u * b[3]
        };
        for (k, value) in values.iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let u = k as f64 / 3.0;
            assert!((eval(u) - value).abs() < 1e-12);
        }
    }
}
