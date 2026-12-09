//! An Adaptive Pocket's walk (`specs/0161-cnc-output` criterion 137, `adrs.md` CN54): steps of a
//! twentieth of the diameter, each turned at most so the path's radius stays at least the tool's,
//! toward the material as far as the engagement allows, and the next start beside the nearest
//! uncut material.

use curvyo_document_core::Point;

use super::cleared_map::ClearedMap;
use super::{ClearPath, WalkCounts, dist, edge_distance, in_region};
use crate::pocket::link_inside;
use std::cell::Cell;

/// Candidate directions tried per step.
const CANDIDATES: u32 = 3;
/// Halvings of the turn between the last direction that cuts too much and the first that does
/// not.
const BISECTIONS: u32 = 4;
/// Start positions tried around an uncut cell.
const START_ANGLES: u32 = 32;
/// A restarted walk of fewer points tries the other milling direction from its end.
const SHORT_WALK: usize = 4;
/// Directions tried for a walk's first step.
const FIRST_ANGLES: u32 = 72;
/// The most steps one item's walk takes before it stops (a guard, far above any pocket).
const MAX_STEPS: usize = 4_000_000;

/// What a walk reads: the material, where the tool centre may go, and its numbers.
pub(crate) struct Walker<'a> {
    /// The uncut material, cut as the walk goes.
    pub(crate) map: ClearedMap,
    /// The tool-centre region two cells in from its edge as a raster (a set bit: inside).
    deep: &'a ClearedMap,
    /// The rings of the region the tool centre may reach (even-odd).
    region: &'a [Vec<Point>],
    /// The tool's radius.
    r: f64,
    /// The engagement aimed at, as a share of the diameter.
    target: f64,
    /// +1 when the material lies to the left of the path in page coordinates (climb), else -1.
    side: f64,
    /// The leading half of the tool's edge: per angle from the direction of travel its cosine,
    /// sine and its share of the engagement.
    edge: Vec<(f64, f64, f64)>,
    /// The work done so far (a cell: the engagement is measured through `&self`).
    pub(crate) counts: Cell<WalkCounts>,
}

/// Angles sampled over the leading half of the tool's edge.
const EDGE_SAMPLES: u32 = 128;

impl<'a> Walker<'a> {
    /// A walker over `map` within `region`, `deep` its raster two cells in.
    pub(crate) fn new(
        map: ClearedMap,
        (deep, region): (&'a ClearedMap, &'a [Vec<Point>]),
        r: f64,
        target: f64,
        side: f64,
    ) -> Self {
        let step = std::f64::consts::PI / f64::from(EDGE_SAMPLES);
        let edge = (0..EDGE_SAMPLES)
            .map(|k| {
                let t = -std::f64::consts::FRAC_PI_2 + (f64::from(k) + 0.5) * step;
                let (c, s) = (libm::cos(t), libm::sin(t));
                (c, s, c * step / 2.0)
            })
            .collect();
        Self {
            map,
            deep,
            region,
            r,
            target,
            side,
            edge,
            counts: Cell::new(WalkCounts::default()),
        }
    }
}

/// How many steps of `delta` turned as far as a tool of radius `r` allows make an eighth of a
/// turn.
fn idle_steps(delta: f64, r: f64) -> u32 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    // invariant: an eighth of a turn over a positive turn per step, about 8
    let n = (std::f64::consts::FRAC_PI_4 / (delta / r)).ceil() as u32;
    n
}

/// `p` moved by `len` in direction `angle`.
fn ahead(p: Point, angle: f64, len: f64) -> Point {
    Point::new(p.x + len * libm::cos(angle), p.y + len * libm::sin(angle))
}

impl Walker<'_> {
    /// Adds to the work counts.
    fn count(&self, add: impl FnOnce(&mut WalkCounts)) {
        let mut counts = self.counts.get();
        add(&mut counts);
        self.counts.set(counts);
    }

    /// Whether the tool centre may stand at `q`.
    fn allowed(&self, q: Point) -> bool {
        self.deep.uncut_at(q) || in_region(self.region, q)
    }

    /// The step length, a twentieth of the diameter.
    fn delta(&self) -> f64 {
        self.r / 10.0
    }

    /// The engagement of a step from `p` in direction `angle`, `None` where the tool centre may
    /// not go: the uncut area the step removes over the step times the diameter, summed over the
    /// leading half of the tool's edge (the crescent is `delta x cos` thick at each angle there).
    fn engagement(&self, p: Point, angle: f64) -> Option<f64> {
        self.count(|c| c.trials += 1);
        let q = ahead(p, angle, self.delta());
        if !self.deep.uncut_at(q) {
            // Near the walls the step is counted cell by cell, every cell the crescent touches:
            // a thin strip there may lie between the edge's samples or in the cells' rounding.
            if !in_region(self.region, q) {
                return None;
            }
            let cell2 = self.map.cell() * self.map.cell();
            if self.map.uncut_ahead(p, q, self.r) == 0 {
                return Some(0.0);
            }
            let pad = self.map.cell() * std::f64::consts::FRAC_1_SQRT_2;
            let area = f64::from(self.map.uncut_ahead_padded(p, q, self.r, pad)) * cell2;
            return Some(area / (self.delta() * 2.0 * self.r));
        }
        let mid = Point::new(f64::midpoint(p.x, q.x), f64::midpoint(p.y, q.y));
        let (c, s) = (libm::cos(angle), libm::sin(angle));
        Some(
            self.edge
                .iter()
                .filter(|(ct, st, _)| {
                    let (dx, dy) = (ct * c - st * s, st * c + ct * s);
                    self.map
                        .uncut_at(Point::new(mid.x + self.r * dx, mid.y + self.r * dy))
                })
                .map(|(_, _, w)| w)
                .sum(),
        )
    }

    /// The direction of the next step from `p` after `angle` and its engagement: the one turned
    /// farthest toward the material that cuts within the engagement; `None` when every
    /// direction in reach cuts more or leaves the region (the walk stops).
    fn turn(&self, p: Point, angle: f64) -> Option<(f64, f64)> {
        self.turn_within(p, angle, self.delta() / self.r)
            .or_else(|| self.turn_within(p, angle, std::f64::consts::FRAC_PI_2))
    }

    /// [`Self::turn`] with directions at most `most` radians from `angle`.
    fn turn_within(&self, p: Point, angle: f64, most: f64) -> Option<(f64, f64)> {
        let at = |k: u32| {
            angle + self.side * most * (1.0 - 2.0 * f64::from(k) / f64::from(CANDIDATES - 1))
        };
        let mut over: Option<f64> = None;
        for k in 0..CANDIDATES {
            let a = at(k);
            match self.engagement(p, a) {
                Some(e) if e <= self.target => {
                    let Some(mut hi) = over else {
                        return Some((a, e));
                    };
                    let (mut lo, mut lo_e) = (a, e);
                    for _ in 0..BISECTIONS {
                        let mid = f64::midpoint(lo, hi);
                        match self.engagement(p, mid) {
                            Some(e) if e <= self.target => (lo, lo_e) = (mid, e),
                            _ => hi = mid,
                        }
                    }
                    return Some((lo, lo_e));
                }
                Some(_) => over = Some(a),
                None => {}
            }
        }
        None
    }

    /// A walk's first step from `p` and its engagement: from the direction along the material
    /// (a quarter turn from the one that meets most of it, the material on the walk's side),
    /// turned toward the material as far as the engagement allows; `None` when no direction
    /// meets material.
    fn first_step(&self, p: Point) -> Option<(f64, f64)> {
        let into = (0..FIRST_ANGLES)
            .filter_map(|k| {
                let a = f64::from(k) * std::f64::consts::TAU / f64::from(FIRST_ANGLES);
                self.engagement(p, a).filter(|e| *e > 0.0).map(|e| (e, a))
            })
            .max_by(|x, y| x.0.total_cmp(&y.0))?
            .1;
        let quarter = std::f64::consts::FRAC_PI_4;
        let along = into - self.side * 2.0 * quarter;
        self.turn_within(p, along + self.side * quarter, quarter)
    }

    /// Walks from `start` until no step cuts: the points, the start included. Steps that cut
    /// nothing turn toward the material, at most an eighth of a turn's worth in a row; the walk's
    /// uncut tail is dropped and never marked cut.
    fn walk(&mut self, start: Point, budget: &mut usize) -> Vec<Point> {
        let mut points = vec![start];
        let Some(first) = self.first_step(start) else {
            return points;
        };
        let idle_most = idle_steps(self.delta(), self.r);
        let (mut p, mut idle, mut cut_to, mut angle) = (start, 0, 1, first.0);
        let mut step = Some(first);
        while *budget > 0
            && idle <= idle_most
            && let Some((next, e)) = step.take().or_else(|| self.turn(p, angle))
        {
            *budget -= 1;
            self.count(|c| c.steps += 1);
            let q = ahead(p, next, self.delta());
            points.push(q);
            if e > 0.0 {
                // The idle steps before it run now too.
                for pair in points[cut_to - 1..].windows(2) {
                    self.map.cut_capsule(pair[0], pair[1], self.r);
                }
                idle = 0;
                cut_to = points.len();
            } else {
                idle += 1;
            }
            (p, angle) = (q, next);
        }
        points.truncate(cut_to);
        points
    }

    /// The tool positions at `reaches` from `u`, [`START_ANGLES`] round each, where the tool
    /// centre may stand, in that order.
    fn around(&self, u: Point, reaches: [f64; 5]) -> impl Iterator<Item = Point> + '_ {
        reaches
            .into_iter()
            .flat_map(move |reach| {
                (0..START_ANGLES).map(move |k| {
                    let phi = f64::from(k) * std::f64::consts::TAU / f64::from(START_ANGLES);
                    ahead(u, phi, reach)
                })
            })
            .filter(|&q| self.allowed(q))
    }

    /// Of `candidates`, the first whose disc meets least material; the first meeting none ends
    /// the search, so most discs are never counted.
    fn least_material(&self, candidates: impl Iterator<Item = Point>) -> Option<Point> {
        let mut best: Option<(u32, Point)> = None;
        for q in candidates {
            let met = self.map.uncut_in_capsule(q, q, self.r);
            if met == 0 {
                return Some(q);
            }
            if best.is_none_or(|(most, _)| met < most) {
                best = Some((met, q));
            }
        }
        best.map(|(_, q)| q)
    }

    /// A start beside the uncut cell `u`: of the allowed tool positions around it, the one
    /// whose disc meets least material (it is plunged, never cut sideways), nearest `from`.
    fn start_near(&self, u: Point, from: Point) -> Option<Point> {
        let reaches = [
            self.r + self.map.cell(),
            self.r,
            0.75 * self.r,
            self.r / 2.0,
            0.0,
        ];
        let mut near: Vec<(f64, Point)> = self
            .around(u, reaches)
            .map(|q| (dist(q, from), q))
            .collect();
        // A stable sort: of equally near positions the first generated stays first.
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        self.least_material(near.into_iter().map(|(_, q)| q))
    }

    /// An allowed tool position whose disc holds the uncut cell `u`, meeting least material.
    fn plunge_over(&self, u: Point) -> Option<Point> {
        let reaches = [
            0.0,
            self.r / 4.0,
            self.r / 2.0,
            self.r - self.map.cell(),
            self.r * (1.0 - 1e-9),
        ];
        self.least_material(self.around(u, reaches))
    }

    /// Whether `u` lies outside the region within half a cell of the tool's reach from it: on
    /// the outer rim of the band the walls' contours sweep.
    fn on_rim(&self, u: Point) -> bool {
        !in_region(self.region, u) && edge_distance(self.region, u) > self.r - self.map.cell() / 2.0
    }

    /// Whether a feed move from `a` to `b` stays in the region and in cleared material (CN54
    /// links).
    pub(crate) fn clear_between(&self, a: Point, b: Point) -> bool {
        link_inside(self.region, a, b) && self.map.uncut_in_capsule(a, b, self.r) == 0
    }

    /// The walks from `start`, then from a start beside the nearest uncut material, until none
    /// is left.
    pub(crate) fn clear(&mut self, start: Point) -> Vec<ClearPath> {
        let mut budget = MAX_STEPS;
        let mut out = vec![ClearPath {
            points: self.walk(start, &mut budget),
            linked: true,
        }];
        let mut end = start;
        while budget > 0 {
            if let Some(last) = out.last().and_then(|p| p.points.last()) {
                end = *last;
            }
            let Some(u) = self.map.nearest_uncut(end) else {
                break;
            };
            budget -= 1;
            if self.on_rim(u) {
                // The walls' contours take the band's outer half cell.
                self.map.cut_disc(u, self.map.cell() / 2.0);
                continue;
            }
            self.count(|c| c.restarts += 1);
            let start = self.start_near(u, end);
            let mut linked = start.is_some_and(|q| self.clear_between(end, q));
            let mut points = start.map_or_else(Vec::new, |q| self.walk(q, &mut budget));
            if let Some(&at) = points.last()
                && points.len() < SHORT_WALK
            {
                // Material only the other direction reaches from here: cut it that way round
                // rather than leave it (permit over refuse).
                self.side = -self.side;
                let more = self.walk(at, &mut budget);
                self.side = -self.side;
                self.count(|c| c.against += more.len().saturating_sub(1));
                points.extend(more.into_iter().skip(1));
            }
            if points.len() < 2 {
                // No walk takes it from here: a plunge over it does (never sideways).
                let Some(q) = self.plunge_over(u) else {
                    // Beyond the tool's reach by the cells' rounding: only that cell is dropped.
                    self.map.cut_disc(u, self.map.cell() / 2.0);
                    continue;
                };
                linked = self.clear_between(end, q);
                points = vec![q];
            }
            // The start's own disc was cut on arrival.
            self.map.cut_disc(points[0], self.r);
            out.push(ClearPath { points, linked });
        }
        out
    }
}
