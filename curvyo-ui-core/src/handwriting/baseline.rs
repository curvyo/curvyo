//! Fits one written line's baseline and writing height H to its body strokes (ADR 0095 W2).
//!
//! The baseline runs through the strokes' anchors: per stroke the highest bottom where the pen,
//! having come down, turns up again or lifts. A descender's bottom is lower than its bowl's, so a
//! "g" anchors on the baseline; the anchors of a line form clusters by height, and the baseline is
//! the highest cluster that weighs at least half as much as the heaviest, which leaves the
//! descender-only letters (a lone "j") and floating strokes out. H is the capital height above
//! that baseline: the median of the strokes' tops that reach the tall band, so that neither a
//! descender nor a single flourish sets it.
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

use curvyo_document_core::{Angle, Point};

/// The baseline's slope is clamped to this many degrees either way.
pub const MAX_SLOPE_DEGREES: f64 = 15.0;
/// The tall band is the tops from this percentile of all tops down to [`CAP_SHARE`] of it.
pub const H_PERCENTILE: f64 = 0.9;
/// See [`H_PERCENTILE`] (Proposal).
pub const CAP_SHARE: f64 = 0.8;
/// A turn counts when the pen comes down and goes up again by this many median heights.
pub const TURN: f64 = 0.2;
/// A stroke anchors at its highest bottom that turns at least this share as far as its farthest.
pub const ANCHOR_SHARE: f64 = 0.25;
/// A stroke anchors at its lowest strong bottom under its highest one by at most this share of
/// the highest one's depth below the stroke's top.
pub const ANCHOR_SPREAD: f64 = 0.9;
/// Anchors whose heights differ by more than this many median heights are separate clusters.
pub const CLUSTER_GAP: f64 = 0.25;
/// The baseline's cluster weighs at least this share of the heaviest cluster.
pub const BASELINE_WEIGHT: f64 = 0.5;
/// Anchors spread over fewer than this many median heights across give a level baseline.
pub const SLOPE_SPAN: f64 = 3.0;
/// Fewer anchors than this give a level baseline (a short word shows no reliable slope).
pub const SLOPE_ANCHORS: usize = 6;

/// The smallest height a set's median is taken as, as a share of its tallest stroke, so that a
/// set of bars and dots still has a scale.
const MEDIAN_FLOOR: f64 = 0.25;
/// Below this horizontal distance (mm) two points give no slope.
const SLOPE_DX_MM: f64 = 1e-6;

/// A written line's baseline: its point at the line's left ink edge and its direction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Baseline {
    /// The baseline's point at the left edge of the line's ink.
    pub origin: Point,
    /// The direction along the line, clockwise on screen from +x.
    pub angle: Angle,
}

impl Baseline {
    /// The unit vector along the baseline.
    #[must_use]
    pub fn along(&self) -> (f64, f64) {
        let a = self.angle.as_radians();
        (libm::cos(a), libm::sin(a))
    }

    /// The baseline's y at document x `x`.
    #[must_use]
    pub fn y_at(&self, x: f64) -> f64 {
        self.origin.y + (x - self.origin.x) * libm::tan(self.angle.as_radians())
    }
}

/// A stroke's anchor: its highest strong bottom and how far the pen came down to it or goes up
/// from it, the larger (its weight).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Anchor {
    pub x: f64,
    pub y: f64,
    pub weight: f64,
}

/// The anchors of a set of strokes grouped by their height across the set's rough slope.
#[derive(Debug, Clone)]
pub(super) struct Clusters {
    /// The rough slope (dy/dx) the heights are taken across.
    pub slope: f64,
    /// Top to bottom: the median height `y - slope * x` and the positions in the set.
    pub groups: Vec<(f64, Vec<usize>)>,
    /// Per position in the set its anchor.
    pub anchors: Vec<Option<Anchor>>,
}

impl Clusters {
    /// The summed weight of group `g`.
    pub fn weight(&self, g: usize) -> f64 {
        self.groups[g]
            .1
            .iter()
            .filter_map(|&k| self.anchors[k].map(|a| a.weight))
            .sum()
    }

    /// The index of the baseline's group: the highest one of two or more anchors weighing at
    /// least [`BASELINE_WEIGHT`] of the heaviest, else the highest one of one anchor so heavy;
    /// `None` without anchors.
    pub fn baseline_group(&self) -> Option<usize> {
        let heaviest =
            (0..self.groups.len()).max_by(|&p, &q| self.weight(p).total_cmp(&self.weight(q)))?;
        let floor = BASELINE_WEIGHT * self.weight(heaviest);
        let heavy = |g: usize| self.weight(g) >= floor;
        (0..self.groups.len())
            .find(|&g| heavy(g) && self.groups[g].1.len() >= 2)
            .or_else(|| (0..self.groups.len()).find(|&g| heavy(g)))
    }
}

/// One line's fit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Fit {
    pub baseline: Baseline,
    /// The writing height H.
    pub h: f64,
    /// The median top above the baseline (about the x-height in a lowercase line).
    pub xh: f64,
}

/// The set's median stroke height, at least [`MEDIAN_FLOOR`] of its tallest.
pub(super) fn median_height(heights: impl Iterator<Item = f64>) -> f64 {
    let mut h: Vec<f64> = heights.collect();
    h.sort_by(f64::total_cmp);
    let tallest = h.last().copied().unwrap_or(0.0);
    h.get(h.len() / 2)
        .copied()
        .unwrap_or(0.0)
        .max(MEDIAN_FLOOR * tallest)
}

#[cfg(test)]
fn height_of(points: &[Point]) -> f64 {
    let (lo, hi) = points
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
            (lo.min(p.y), hi.max(p.y))
        });
    if lo.is_finite() { hi - lo } else { 0.0 }
}

/// The turns of a stroke (y down) by at least `min_turn`: `(is_bottom, point)` in drawing order.
fn turns(points: &[Point], min_turn: f64) -> Vec<(bool, Point)> {
    let mut out = Vec::new();
    let Some(&first) = points.first() else {
        return out;
    };
    let (mut hi, mut lo) = (first, first);
    let mut down: Option<bool> = None;
    for &p in points {
        match down {
            None => {
                if p.y > hi.y {
                    hi = p;
                }
                if p.y < lo.y {
                    lo = p;
                }
                if hi.y - lo.y >= min_turn {
                    let went_down = p.y >= hi.y;
                    out.push((!went_down, if went_down { lo } else { hi }));
                    down = Some(went_down);
                }
            }
            Some(true) if p.y > hi.y => hi = p,
            Some(true) if hi.y - p.y >= min_turn => {
                out.push((true, hi));
                down = Some(false);
                lo = p;
            }
            Some(false) if p.y < lo.y => lo = p,
            Some(false) if p.y - lo.y >= min_turn => {
                out.push((false, lo));
                down = Some(true);
                hi = p;
            }
            Some(_) => {}
        }
    }
    match down {
        Some(true) => out.push((true, hi)),
        Some(false) => out.push((false, lo)),
        None => {}
    }
    out
}

/// The stroke's anchor for turns of at least `min_turn`; `None` for a stroke without a bottom
/// (a dot, a flat bar).
pub(super) fn anchor(points: &[Point], min_turn: f64) -> Option<Anchor> {
    let t = turns(points, min_turn);
    // (kind, anchor): 0 an inner bottom (the pen turns up again), 1 the stroke's end reached
    // going down, 2 its start left going up (a script entry stroke starts mid-body).
    let bottoms: Vec<(u8, Anchor)> = (0..t.len())
        .filter(|&k| t[k].0)
        .map(|k| {
            let p = t[k].1;
            let rise = |n: Option<&(bool, Point)>| n.map(|(_, q)| p.y - q.y);
            let before = k.checked_sub(1).and_then(|i| rise(t.get(i)));
            let after = rise(t.get(k + 1));
            let (rank, weight) = match (before, after) {
                (Some(a), Some(b)) => (0, a.max(b)),
                (Some(a), None) => (1, a),
                (None, Some(a)) => (2, a),
                (None, None) => (2, 0.0),
            };
            let anchor = Anchor {
                x: p.x,
                y: p.y,
                weight,
            };
            (rank, anchor)
        })
        .collect();
    // The pen landing or lifting at the stroke's lowest point (a print stem) witnesses the
    // baseline best; then the inner bottoms; then the other ends.
    let lowest = points.iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max);
    let bottoms: Vec<(u8, Anchor)> = bottoms
        .into_iter()
        .map(|(rank, a)| {
            let at_lowest = rank > 0 && a.y >= lowest - 0.5 * min_turn;
            (if at_lowest { 0 } else { rank + 1 }, a)
        })
        .collect();
    let rank = bottoms
        .iter()
        .filter(|b| b.1.weight > 0.0)
        .map(|b| b.0)
        .min()?;
    let ranked: Vec<Anchor> = bottoms
        .into_iter()
        .filter(|b| b.0 == rank)
        .map(|b| b.1)
        .collect();
    let deepest = ranked.iter().map(|a| a.weight).fold(0.0, f64::max);
    let strong: Vec<Anchor> = ranked
        .into_iter()
        .filter(|a| a.weight >= ANCHOR_SHARE * deepest && a.weight > 0.0)
        .collect();
    let highest = strong.iter().copied().min_by(|p, q| p.y.total_cmp(&q.y))?;
    // The valleys of a script "m" dip less deep than its last foot: the lowest strong bottom
    // close under the highest one, never one as deep as a descender.
    let top = points.iter().map(|p| p.y).fold(f64::INFINITY, f64::min);
    let spread = ANCHOR_SPREAD * (highest.y - top);
    strong
        .into_iter()
        .filter(|a| a.y <= highest.y + spread)
        .max_by(|p, q| p.y.total_cmp(&q.y))
}

/// The anchors of `mains` clustered by height, each weighing its turn in `m`, the set's median
/// stroke height, at most 1.
pub(super) fn clusters(strokes: &[Vec<Point>], mains: &[usize], m: f64) -> Clusters {
    let anchors: Vec<Option<Anchor>> = mains
        .iter()
        .map(|&i| {
            anchor(&strokes[i], TURN * m).map(|a| Anchor {
                weight: (a.weight / m).min(1.0),
                ..a
            })
        })
        .collect();
    // Across the slope of all anchors first; then across the slope of the baseline group found
    // so, or level when that group is too small to show one.
    let points: Vec<(f64, f64)> = anchors.iter().flatten().map(|a| (a.x, a.y)).collect();
    let rough = sloped(&points, m).map_or(0.0, |l| l.1);
    let level = group_by_height(anchors, rough, m);
    let slope = level
        .baseline_group()
        .and_then(|g| {
            let points: Vec<(f64, f64)> = level.groups[g]
                .1
                .iter()
                .filter_map(|&k| level.anchors[k].map(|a| (a.x, a.y)))
                .collect();
            sloped(&points, m)
        })
        .map_or(0.0, |l| l.1);
    group_by_height(level.anchors, slope, m)
}

/// `anchors` grouped by their height `y - slope * x`, a new group at each gap over
/// [`CLUSTER_GAP`] times `m`.
fn group_by_height(anchors: Vec<Option<Anchor>>, slope: f64, m: f64) -> Clusters {
    let mut order: Vec<(f64, usize)> = anchors
        .iter()
        .enumerate()
        .filter_map(|(k, a)| a.map(|a| (a.y - slope * a.x, k)))
        .collect();
    order.sort_by(|p, q| p.0.total_cmp(&q.0));
    let mut groups: Vec<(f64, Vec<usize>)> = Vec::new();
    let mut members: Vec<(f64, usize)> = Vec::new();
    for (k, &(level, at)) in order.iter().enumerate() {
        if k > 0 && level - order[k - 1].0 > CLUSTER_GAP * m {
            groups.push(close_group(&members, CLUSTER_GAP * m));
            members.clear();
        }
        members.push((level, at));
    }
    if !members.is_empty() {
        groups.push(close_group(&members, CLUSTER_GAP * m));
    }
    Clusters {
        slope,
        groups,
        anchors,
    }
}

/// A group's level: the median of its heights, then twice the median of those within `core`
/// of it, so that a few anchors chained on at one end (a foot below the baseline, a flourish
/// of the next line) do not pull it.
fn close_group(members: &[(f64, usize)], core: f64) -> (f64, Vec<usize>) {
    let mut levels: Vec<f64> = members.iter().map(|m| m.0).collect();
    let mut level = median(&mut levels).unwrap_or(0.0);
    for _ in 0..2 {
        let mut near: Vec<f64> = levels
            .iter()
            .copied()
            .filter(|l| (l - level).abs() <= core)
            .collect();
        level = median(&mut near).unwrap_or(level);
    }
    (level, members.iter().map(|m| m.1).collect())
}

/// The baseline, H and median top of the main strokes `mains`; `m` is the median stroke height
/// of the whole set they were grouped from.
pub(super) fn fit(strokes: &[Vec<Point>], mains: &[usize], m: f64) -> Fit {
    let c = clusters(strokes, mains, m);
    let chosen: Vec<(f64, f64)> = c.baseline_group().map_or_else(
        || {
            mains
                .iter()
                .map(|&i| {
                    strokes[i].iter().fold((0.0, f64::NEG_INFINITY), |acc, p| {
                        if p.y > acc.1 { (p.x, p.y) } else { acc }
                    })
                })
                .filter(|p| p.1.is_finite())
                .collect()
        },
        |g| {
            c.groups[g]
                .1
                .iter()
                .filter_map(|&k| c.anchors[k].map(|a| (a.x, a.y)))
                .collect()
        },
    );
    let (intercept, slope) = sloped(&chosen, m).unwrap_or_else(|| {
        let mut ys: Vec<f64> = chosen.iter().map(|p| p.1).collect();
        (median(&mut ys).unwrap_or(0.0), 0.0)
    });
    let angle = libm::atan(slope);
    let (sin, cos) = libm::sincos(angle);
    let base = cos * intercept;
    let mut tops: Vec<f64> = mains
        .iter()
        .filter_map(|&i| {
            let lo = strokes[i]
                .iter()
                .map(|p| -sin * p.x + cos * p.y)
                .fold(f64::INFINITY, f64::min);
            lo.is_finite().then_some(base - lo)
        })
        .collect();
    let h = cap_height(&tops);
    let xh = median(&mut tops).unwrap_or(0.0);
    let left = mains
        .iter()
        .flat_map(|&i| strokes[i].iter().map(|p| p.x))
        .fold(f64::INFINITY, f64::min);
    let left = if left.is_finite() { left } else { 0.0 };
    Fit {
        baseline: Baseline {
            origin: Point::new(left, intercept + slope * left),
            angle: Angle::from_radians(angle),
        },
        h,
        xh,
    }
}

/// The Theil-Sen line through `points` when they are enough to show a slope: at least
/// [`SLOPE_ANCHORS`] of them spread over at least [`SLOPE_SPAN`] times `m` across.
fn sloped(points: &[(f64, f64)], m: f64) -> Option<(f64, f64)> {
    let (x0, x1) = points
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
            (lo.min(p.0), hi.max(p.0))
        });
    (points.len() >= SLOPE_ANCHORS && x1 - x0 >= SLOPE_SPAN * m).then(|| theil_sen(points))
}

/// H from the strokes' `tops` above the baseline: the median of the tops from
/// [`CAP_SHARE`] of their [`H_PERCENTILE`] up; 0 for none.
pub(super) fn cap_height(tops: &[f64]) -> f64 {
    let high = percentile(tops.to_vec());
    let mut tall: Vec<f64> = tops
        .iter()
        .copied()
        .filter(|&t| t >= CAP_SHARE * high)
        .collect();
    median(&mut tall).unwrap_or(0.0).max(0.0)
}

/// The [`H_PERCENTILE`] of `values` by nearest rank; 0 for none.
fn percentile(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    if values.is_empty() {
        return 0.0;
    }
    // invariant: a rank within 1..=len, non-negative.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let rank = ((H_PERCENTILE * values.len() as f64).ceil() as usize).clamp(1, values.len());
    values[rank - 1]
}

/// The Theil-Sen line through `points`: (intercept at x = 0, slope), the slope clamped to
/// [`MAX_SLOPE_DEGREES`].
pub(super) fn theil_sen(points: &[(f64, f64)]) -> (f64, f64) {
    let mut slopes: Vec<f64> = Vec::new();
    for (i, p) in points.iter().enumerate() {
        for q in &points[i + 1..] {
            let dx = q.0 - p.0;
            if dx.abs() > SLOPE_DX_MM {
                slopes.push((q.1 - p.1) / dx);
            }
        }
    }
    let limit = libm::tan(MAX_SLOPE_DEGREES * (core::f64::consts::PI / 180.0));
    let slope = median(&mut slopes).unwrap_or(0.0).clamp(-limit, limit);
    let mut intercepts: Vec<f64> = points.iter().map(|p| p.1 - slope * p.0).collect();
    (median(&mut intercepts).unwrap_or(0.0), slope)
}

/// The median of `values`, the mean of the middle two for an even count.
pub(super) fn median(values: &mut [f64]) -> Option<f64> {
    values.sort_by(f64::total_cmp);
    let n = values.len();
    match n {
        0 => None,
        _ if n % 2 == 1 => Some(values[n / 2]),
        _ => Some(f64::midpoint(values[n / 2 - 1], values[n / 2])),
    }
}

#[cfg(test)]
#[path = "baseline_tests.rs"]
mod tests;
