//! The stops of a timed stroke, where the hand slowed into a corner and turned
//! (`specs/0158-pen-display` slice 5 extension; ADR 0095 amendment H1).
//!
//! The tips carry the pen samples' own times. The run is resampled every [`GRID_MS`] by time and
//! its speed read over [`SPEED_SPAN_MS`] on each side, so uneven spacing and coalesced batches
//! give the same profile. A stop is a dip below [`STOP_SPEED_RATIO`] of the stroke's median speed
//! where the path also turns by [`STOP_TURN_DEGREES`] over the corner reach; a dip without a turn
//! is a hesitation, no corner. The first and last [`END_MS`] and corner reach of the ring are not
//! judged: the pen starts from rest and rests at the end (Hold).
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

use curvyo_document_core::Point;

/// The time step the run is resampled at, ms.
pub const GRID_MS: f64 = 4.0;
/// The most grid steps a ring is resampled to (a long pause makes the step coarser).
pub const MAX_GRID: usize = 4000;
/// The speed at a grid step is the run over this many ms before and after it (light smoothing).
pub const SPEED_SPAN_MS: f64 = 16.0;
/// The shortest ring, ms, whose times are judged.
pub const MIN_RING_MS: f64 = 200.0;
/// The start and the end of the ring are not judged for this long, ms.
pub const END_MS: f64 = 60.0;
/// A dip begins below this share of the median speed (a hand slows to 5 to 40 % into a corner;
/// a fast sloppy one only to 60 to 80 %).
pub const STOP_SPEED_RATIO: f64 = 0.5;
/// A dip ends above this share of the median speed.
pub const STOP_RELEASE_RATIO: f64 = 0.7;
/// A stop turns at least this many degrees between the chords one corner reach before and after
/// it (a circle of the same size turns about 9).
pub const STOP_TURN_DEGREES: f64 = 30.0;
/// The speed is smooth when it never falls below this share of the median speed.
pub const SMOOTH_RATIO: f64 = 0.8;
/// A soft dip, the slowing of a fast sloppy corner, begins below this share of the median speed.
pub const SOFT_RATIO: f64 = 0.9;
/// A soft dip ends above this share of the median speed.
pub const SOFT_RELEASE_RATIO: f64 = 0.97;
/// A soft dip turns when it turns by this many degrees more than a circle of the ring's length
/// turns over the corner reach (a fast rounded corner of a polygon turns about 25 in all).
pub const SOFT_TURN_MARGIN_DEGREES: f64 = 10.0;
/// Soft dips that turn and lie within this many corner reaches of each other are one.
pub const SOFT_MERGE_REACHES: f64 = 3.0;
/// More soft dips that turn than this beyond the conic's own ends (none on a circle, two on an
/// ellipse, where the power law slows the hand) are corners enough that it is not sure (a fast
/// rounded octagon is no circle).
pub const SOFT_CORNERS_BEYOND_ENDS: usize = 1;
/// A stop and a fitted corner coincide within this share of the mean side along the outline.
pub const MATCH_SHARE: f64 = 0.2;

/// What a ring's times say about its corners.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Evidence {
    /// The stops, mm along the ring from its start.
    stops: Vec<f64>,
    /// Whether the speed never fell below [`SMOOTH_RATIO`] of its median.
    smooth: bool,
    /// The soft dips that turn, merged within [`SOFT_MERGE_REACHES`].
    soft_corners: usize,
    /// The judged part of the ring, mm along it from its start.
    judged: (f64, f64),
}

/// `tips` and `times_ms` with the pairs that are not finite dropped and the times made
/// non-decreasing (a clock that steps back holds still).
pub(super) fn clean(tips: &[Point], times_ms: &[f64]) -> (Vec<Point>, Vec<f64>) {
    let mut points = Vec::with_capacity(tips.len());
    let mut times: Vec<f64> = Vec::with_capacity(tips.len());
    for (&point, &time) in tips.iter().zip(times_ms) {
        if point.x.is_finite() && point.y.is_finite() && time.is_finite() {
            points.push(point);
            times.push(times.last().map_or(time, |&last: &f64| last.max(time)));
        }
    }
    (points, times)
}

/// The run along `tips` at each tip, mm.
fn cumulative(tips: &[Point]) -> Vec<f64> {
    let mut out = Vec::with_capacity(tips.len());
    let mut along = 0.0;
    for (i, tip) in tips.iter().enumerate() {
        if i > 0 {
            along += libm::hypot(tip.x - tips[i - 1].x, tip.y - tips[i - 1].y);
        }
        out.push(along);
    }
    out
}

/// The run at each step of `step` ms from `times[0]` up to `end`, interpolated in time between
/// the last tips of equal times (a coalesced batch arrives at once).
fn run_by_time(runs: &[f64], times: &[f64], end: f64, step: f64) -> Vec<f64> {
    let mut runs_kept: Vec<f64> = Vec::with_capacity(runs.len());
    let mut times_kept: Vec<f64> = Vec::with_capacity(times.len());
    for (&run, &time) in runs.iter().zip(times) {
        if times_kept.last() == Some(&time) {
            runs_kept.pop();
            times_kept.pop();
        }
        runs_kept.push(run);
        times_kept.push(time);
    }
    let (runs, times) = (runs_kept.as_slice(), times_kept.as_slice());
    // invariant: the ring lasts at most a few hours of ms over a step of at least GRID_MS.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let count = ((end - times[0]) / step).floor() as usize + 1;
    let mut out = Vec::with_capacity(count);
    let mut j = 0;
    for k in 0..count {
        #[allow(clippy::cast_precision_loss)]
        let at = times[0] + step * k as f64;
        while j + 1 < times.len() && times[j + 1] <= at {
            j += 1;
        }
        let run = if j + 1 < times.len() {
            let part = (at - times[j]) / (times[j + 1] - times[j]);
            runs[j] + part * (runs[j + 1] - runs[j])
        } else {
            runs[j]
        };
        out.push(run);
    }
    out
}

/// The speed at each grid step of `step` ms, mm per ms, over [`SPEED_SPAN_MS`] on each side.
fn speeds(grid: &[f64], step: f64) -> Vec<f64> {
    // invariant: the span over the step is a small positive count.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let span = ((SPEED_SPAN_MS / step).round() as usize).max(1);
    let last = grid.len() - 1;
    (0..grid.len())
        .map(|k| {
            let (lo, hi) = (k.saturating_sub(span), (k + span).min(last));
            #[allow(clippy::cast_precision_loss)]
            let time = step * (hi - lo) as f64;
            (grid[hi] - grid[lo]) / time
        })
        .collect()
}

/// The point `run` mm along `tips`.
fn point_at(tips: &[Point], runs: &[f64], run: f64) -> Point {
    let run = run.clamp(0.0, runs[runs.len() - 1]);
    let i = runs.partition_point(|&r| r <= run).clamp(1, runs.len() - 1) - 1;
    let piece = runs[i + 1] - runs[i];
    let part = if piece > 0.0 {
        (run - runs[i]) / piece
    } else {
        0.0
    };
    let (a, b) = (tips[i], tips[i + 1]);
    Point::new(a.x + part * (b.x - a.x), a.y + part * (b.y - a.y))
}

/// The turn, degrees, between the chords `reach` mm before and after `run` mm along `tips`.
fn turn_at(tips: &[Point], runs: &[f64], run: f64, reach: f64) -> f64 {
    let (back, here, ahead) = (
        point_at(tips, runs, run - reach),
        point_at(tips, runs, run),
        point_at(tips, runs, run + reach),
    );
    let (ax, ay) = (here.x - back.x, here.y - back.y);
    let (bx, by) = (ahead.x - here.x, ahead.y - here.y);
    let (la, lb) = (libm::hypot(ax, ay), libm::hypot(bx, by));
    if la <= 0.0 || lb <= 0.0 {
        return 0.0;
    }
    libm::acos(((ax * bx + ay * by) / (la * lb)).clamp(-1.0, 1.0)) * (180.0 / core::f64::consts::PI)
}

/// The dips of `speed` over the judged grid steps `from..to`: the step of the lowest speed of each
/// run below the share `enter` of `cruise`, which ends above the share `release`.
fn dips(
    speed: &[f64],
    (from, to): (usize, usize),
    cruise: f64,
    (enter, release): (f64, f64),
) -> Vec<usize> {
    let mut out = Vec::new();
    let mut lowest: Option<usize> = None;
    for k in from..to {
        match lowest {
            None if speed[k] < enter * cruise => lowest = Some(k),
            Some(low) if speed[k] > release * cruise => {
                out.push(low);
                lowest = None;
            }
            Some(low) if speed[k] < speed[low] => lowest = Some(k),
            _ => {}
        }
    }
    out.extend(lowest);
    out
}

/// How many of the ascending `runs` are left when those within `within` mm of the one before
/// are one.
fn merged(runs: &[f64], within: f64) -> usize {
    let mut count = 0;
    let mut last = f64::NEG_INFINITY;
    for &run in runs {
        if run - last > within {
            count += 1;
        }
        last = run;
    }
    count
}

/// What the times of the ring, the first `ring_length` mm of the cleaned `tips`, say about its
/// corners, with stops turning over `reach` mm; `None` when it is too short to judge.
pub(super) fn evidence(
    tips: &[Point],
    times: &[f64],
    ring_length: f64,
    reach: f64,
) -> Option<Evidence> {
    if tips.len() < 3 || tips.len() != times.len() {
        return None;
    }
    let runs = cumulative(tips);
    let end_tip = runs
        .partition_point(|&r| r < ring_length)
        .min(tips.len() - 1);
    let (start, end) = (times[0], times[end_tip]);
    if end - start < MIN_RING_MS {
        return None;
    }
    #[allow(clippy::cast_precision_loss)]
    let step = GRID_MS.max((end - start) / MAX_GRID as f64);
    let grid = run_by_time(&runs, times, end, step);
    let speed = speeds(&grid, step);
    let judged = |k: usize| {
        #[allow(clippy::cast_precision_loss)]
        let at = step * k as f64;
        at >= END_MS
            && at <= end - start - END_MS
            && (reach..=ring_length - reach).contains(&grid[k])
    };
    let from = (0..grid.len()).find(|&k| judged(k))?;
    let to = (from..grid.len()).take_while(|&k| judged(k)).last()? + 1;
    let mut sorted = speed[from..to].to_vec();
    sorted.sort_by(f64::total_cmp);
    let cruise = sorted[sorted.len() / 2];
    if cruise <= 0.0 {
        return None;
    }
    let turning = |ratios, degrees| {
        dips(&speed, (from, to), cruise, ratios)
            .into_iter()
            .map(|k| grid[k])
            .filter(|&run| turn_at(tips, &runs, run, reach) >= degrees)
            .collect::<Vec<f64>>()
    };
    // A circle as long as the ring turns by twice the half angle of a chord of the reach.
    let radius = ring_length / std::f64::consts::TAU;
    let circle =
        2.0 * (libm::asin((reach / (2.0 * radius)).min(1.0)) * (180.0 / core::f64::consts::PI));
    let soft = turning(
        (SOFT_RATIO, SOFT_RELEASE_RATIO),
        circle + SOFT_TURN_MARGIN_DEGREES,
    );
    Some(Evidence {
        stops: turning((STOP_SPEED_RATIO, STOP_RELEASE_RATIO), STOP_TURN_DEGREES),
        smooth: sorted[0] >= SMOOTH_RATIO * cruise,
        soft_corners: merged(&soft, SOFT_MERGE_REACHES * reach),
        judged: (grid[from], grid[to - 1]),
    })
}

/// Positions along a closed ring, mm from its start.
struct Along {
    runs: Vec<f64>,
    perimeter: f64,
}

impl Along {
    fn of(ring: &[Point]) -> Self {
        let runs = cumulative(ring);
        let (first, last) = (ring[0], ring[ring.len() - 1]);
        let perimeter = runs[runs.len() - 1] + libm::hypot(last.x - first.x, last.y - first.y);
        Self { runs, perimeter }
    }

    /// Where along `ring` the tip nearest `point` lies.
    fn at(&self, ring: &[Point], point: Point) -> f64 {
        let distance = |i: usize| libm::hypot(ring[i].x - point.x, ring[i].y - point.y);
        let nearest = (0..ring.len())
            .min_by(|&i, &j| distance(i).total_cmp(&distance(j)))
            .unwrap_or(0);
        self.runs[nearest]
    }

    /// The distance between two positions around the ring.
    fn apart(&self, a: f64, b: f64) -> f64 {
        let d = (a - b).rem_euclid(self.perimeter);
        d.min(self.perimeter - d)
    }

    /// The tolerance of a match on an outline of `count` corners ([`MATCH_SHARE`] of a side).
    fn tolerance(&self, count: usize) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let count = count.max(1) as f64;
        MATCH_SHARE * self.perimeter / count
    }
}

impl Evidence {
    /// Whether the times show no corner: no stop and a smooth speed.
    pub(super) fn smooth(&self) -> bool {
        self.stops.is_empty() && self.smooth
    }

    /// Whether a conic with `ends` turning ends is not sure: more than
    /// [`SOFT_CORNERS_BEYOND_ENDS`] soft dips beyond them turn.
    pub(super) fn vetoes_a_conic(&self, ends: usize) -> bool {
        self.soft_corners > ends + SOFT_CORNERS_BEYOND_ENDS
    }

    /// The corners of `ring` the geometry finds (`sharp`), and of the `gentle` candidates those
    /// a stop marks, in the order of `gentle` (a subset of which `sharp` is).
    pub(super) fn marked_corners(
        &self,
        ring: &[Point],
        sharp: &[Point],
        gentle: &[Point],
    ) -> Vec<Point> {
        let along = Along::of(ring);
        let tolerance = along.tolerance(gentle.len());
        gentle
            .iter()
            .copied()
            .filter(|corner| {
                sharp.contains(corner)
                    || self
                        .stops
                        .iter()
                        .any(|&stop| along.apart(stop, along.at(ring, *corner)) <= tolerance)
            })
            .collect()
    }

    /// Whether the stops mark the closed outline through `vertices` of `ring`: every stop lies
    /// within [`MATCH_SHARE`] of a side of a vertex along the ring, and every vertex has a stop
    /// but at most one in the unjudged start and end of the ring.
    pub(super) fn marks(&self, ring: &[Point], vertices: &[Point]) -> bool {
        if vertices.len() < 3 || ring.len() < 2 {
            return false;
        }
        let along = Along::of(ring);
        let tolerance = along.tolerance(vertices.len());
        let at: Vec<f64> = vertices.iter().map(|&v| along.at(ring, v)).collect();
        let near = |stop: f64, corner: f64| along.apart(stop, corner) <= tolerance;
        let stops_on_corners = self
            .stops
            .iter()
            .all(|&stop| at.iter().any(|&corner| near(stop, corner)));
        let unjudged = |corner: f64| {
            corner <= self.judged.0 + tolerance || corner >= self.judged.1 - tolerance
        };
        let mut unmarked = 0;
        for &corner in &at {
            if self.stops.iter().any(|&stop| near(stop, corner)) {
                continue;
            }
            if !unjudged(corner) {
                return false;
            }
            unmarked += 1;
        }
        stops_on_corners && unmarked <= 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A square of side 40 walked at `speed(run)` mm/ms, sampled every 4 ms.
    fn square(speed: impl Fn(f64) -> f64) -> (Vec<Point>, Vec<f64>) {
        let corner = |k: usize| match k % 4 {
            0 => (0.0, 0.0),
            1 => (40.0, 0.0),
            2 => (40.0, 40.0),
            _ => (0.0, 40.0),
        };
        let (mut points, mut times) = (Vec::new(), Vec::new());
        let (mut run, mut time) = (20.0_f64, 0.0);
        while run <= 180.0 {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let side = (run / 40.0).floor() as usize;
            let part = run / 40.0 - run.div_euclid(40.0);
            let (a, b) = (corner(side), corner(side + 1));
            points.push(Point::new(
                a.0 + part * (b.0 - a.0),
                a.1 + part * (b.1 - a.1),
            ));
            times.push(time);
            run += speed(run) * 4.0;
            time += 4.0;
        }
        (points, times)
    }

    fn near_corner(run: f64) -> f64 {
        let d = run - (run / 40.0).round() * 40.0;
        d.abs()
    }

    #[test]
    fn a_hand_slowing_into_corners_stops_there_and_an_even_one_does_not() {
        let (points, times) = square(|run| 0.05 + 0.15 * (near_corner(run) / 6.0).min(1.0));
        let found = evidence(&points, &times, 160.0, 3.2).unwrap();
        assert_eq!(found.stops.len(), 4, "{:?}", found.stops);
        for stop in &found.stops {
            assert!(near_corner(stop + 20.0) < 2.0, "{stop}");
        }
        let (points, times) = square(|_| 0.2);
        let even = evidence(&points, &times, 160.0, 3.2).unwrap();
        assert!(even.smooth(), "{even:?}");
    }

    #[test]
    fn a_batch_of_equal_times_and_a_step_back_are_read_in_order() {
        let tips: Vec<Point> = (0..100).map(|i| Point::new(f64::from(i), 0.0)).collect();
        let times: Vec<f64> = (0..100).map(|i| f64::from(i / 4) * 16.0).collect();
        let (points, mut cleaned) = clean(&tips, &times);
        assert_eq!(points.len(), 100);
        cleaned[50] = cleaned[49] - 5.0;
        let (_, again) = clean(&points, &cleaned);
        assert!(again.windows(2).all(|w| w[0] <= w[1]));
        let found = evidence(&points, &times, 99.0, 3.0).unwrap();
        assert!(found.stops.is_empty() && found.smooth, "{found:?}");
    }
}
