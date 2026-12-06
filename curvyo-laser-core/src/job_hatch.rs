//! The scan lines of one Engrave area (ADR 0064 §6; criteria 14, 15): lines Interval apart at the
//! Scan angle, the first half an Interval inside the area's box, cut to the area by the nonzero
//! rule over all its rings.

use curvyo_geometry_core::direction_of_degrees;

use crate::job_input::PointUm;

/// One burn span of a scan line, from `0` to `1` along the line's base direction.
pub type Span = (PointUm, PointUm);

/// The spans of each scan line of one area, lines in order across the area, spans in the base
/// direction along each line. Empty lines are left out.
pub type HatchLines = Vec<Vec<Span>>;

/// The scan lines of the area bounded by `rings` (each a closed polygon, the closing edge
/// implicit) at `interval_um` apart and `angle_deg` (0: along the page's X axis; positive turns
/// counter-clockwise as seen on the page). Intersections are computed in f64 from the integer
/// points and rounded to µm at once (ADR 0064 §2).
#[must_use]
pub fn hatch(rings: &[Vec<PointUm>], interval_um: i64, angle_deg: f64) -> HatchLines {
    let Some(scan) = scan_lines(rings, interval_um, angle_deg) else {
        return Vec::new();
    };
    scan.lines
        .iter()
        .filter_map(|line| {
            let spans = line
                .spans
                .iter()
                .map(|&(t0, t1)| (scan.point(line.s, t0), scan.point(line.s, t1)))
                .filter(|(a, b)| a != b)
                .collect::<Vec<_>>();
            (!spans.is_empty()).then_some(spans)
        })
        .collect()
}

/// The scan frame of an area: the lines' direction and normal on the page, and each line's
/// inside spans along it. The one inside test of the hatch and the raster dot grid (ADR 0068 §2).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ScanLines {
    /// The unit direction along the lines, in page coordinates (Y down).
    pub dir: (f64, f64),
    /// The unit normal across the lines.
    pub normal: (f64, f64),
    /// The smallest and largest along-coordinate of the rings' points, in µm.
    pub along: (f64, f64),
    /// The lines with at least one crossing, in order across the area.
    pub lines: Vec<ScanLine>,
}

/// One scan line of [`ScanLines`].
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ScanLine {
    /// Its index from the first line, half an Interval inside the area's box.
    pub k: i64,
    /// Its across-coordinate in µm.
    pub s: f64,
    /// Its inside spans `(t0, t1)` along it, in increasing order, in µm.
    pub spans: Vec<(f64, f64)>,
}

impl ScanLines {
    /// The page point at across-coordinate `s` and along-coordinate `t`, rounded to µm.
    pub fn point(&self, s: f64, t: f64) -> PointUm {
        PointUm::new(
            round_um(s * self.normal.0 + t * self.dir.0),
            round_um(s * self.normal.1 + t * self.dir.1),
        )
    }
}

/// The scan frame of `angle_deg` (the hatch's: positive turns counter-clockwise as seen).
pub(crate) fn scan_frame(angle_deg: f64) -> ((f64, f64), (f64, f64)) {
    // The page's Y grows down, so a counter-clockwise turn as seen is a negative Y component.
    let turn = direction_of_degrees(angle_deg);
    let dir = (turn.x, -turn.y);
    (dir, (-dir.1, dir.0))
}

/// The scan lines of the area bounded by `rings` (see [`hatch`]), `None` when no line falls
/// inside its box.
pub(crate) fn scan_lines(
    rings: &[Vec<PointUm>],
    interval_um: i64,
    angle_deg: f64,
) -> Option<ScanLines> {
    scan_lines_on(rings, interval_um, angle_deg, None)
}

/// The smallest and largest across-coordinate of `rings` at `angle_deg`, in µm (`None` without
/// an edge that crosses a scan line).
pub(crate) fn across_range(rings: &[Vec<PointUm>], angle_deg: f64) -> Option<(f64, f64)> {
    let (dir, normal) = scan_frame(angle_deg);
    scan_edges(rings, dir, normal)
        .iter()
        .fold(None, |range: Option<(f64, f64)>, edge| {
            let (a, b) = (edge.s0.min(edge.s1), edge.s0.max(edge.s1));
            Some(range.map_or((a, b), |(lo, hi)| (lo.min(a), hi.max(b))))
        })
}

/// [`scan_lines`] on the grid whose line 0 lies at across-coordinate `anchor` (`specs/0174` J5:
/// one grid for every area of a block, `k` counted from that line); `None` puts line 0 half an
/// Interval inside this area's own box, as [`hatch`] does. Each line's position is
/// `anchor + k × Interval`, the same bits in every area.
pub(crate) fn scan_lines_on(
    rings: &[Vec<PointUm>],
    interval_um: i64,
    angle_deg: f64,
    anchor: Option<f64>,
) -> Option<ScanLines> {
    if interval_um <= 0 {
        return None;
    }
    let (dir, normal) = scan_frame(angle_deg);
    let edges = scan_edges(rings, dir, normal);
    let (low, high) = edges.iter().fold(None, |range: Option<(f64, f64)>, edge| {
        let (a, b) = (edge.s0.min(edge.s1), edge.s0.max(edge.s1));
        Some(range.map_or((a, b), |(lo, hi)| (lo.min(a), hi.max(b))))
    })?;
    let along = edges
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), edge| {
            (lo.min(edge.t0).min(edge.t1), hi.max(edge.t0).max(edge.t1))
        });
    let step = as_f64(interval_um);
    let grid = match anchor {
        None => Grid {
            base: low + step / 2.0,
            k0: 0,
        },
        Some(base) => Grid {
            base,
            k0: index_at_or_after(base, low, step),
        },
    };
    let first = grid.at(0, step);
    if first > high {
        return None;
    }
    let count = line_count(first, high, step);
    let mut crossings: Vec<Vec<(f64, i32)>> = vec![Vec::new(); count];
    for edge in &edges {
        edge.cross(grid, step, count, &mut crossings);
    }
    let lines = (0_usize..)
        .zip(crossings)
        .filter_map(|(k, mut list)| {
            let s = grid.at(k, step);
            list.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            let spans = spans_of(&list);
            let k = i64::try_from(grid.k0 + k).unwrap_or(i64::MAX);
            (!spans.is_empty()).then_some(ScanLine { k, s, spans })
        })
        .collect();
    Some(ScanLines {
        dir,
        normal,
        along,
        lines,
    })
}

/// The lines of one area: line `k` of the area is line `k0 + k` of the grid at `base`.
#[derive(Debug, Clone, Copy)]
struct Grid {
    base: f64,
    k0: usize,
}

impl Grid {
    /// The across-coordinate of the area's line `k`.
    fn at(self, k: usize, step: f64) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        // exact: line counts are far below 2^53
        let n = (self.k0 + k) as f64;
        self.base + n * step
    }
}

/// The edges of `rings` (each closed, at least three points) in the scan frame of `dir` and
/// `normal`, without the edges along a scan line.
fn scan_edges(rings: &[Vec<PointUm>], dir: (f64, f64), normal: (f64, f64)) -> Vec<Edge> {
    let along = |p: PointUm| as_f64(p.x) * dir.0 + as_f64(p.y) * dir.1;
    let across = |p: PointUm| as_f64(p.x) * normal.0 + as_f64(p.y) * normal.1;
    rings
        .iter()
        .filter(|ring| ring.len() >= 3)
        .flat_map(|ring| {
            ring.iter()
                .zip(ring.iter().cycle().skip(1))
                .map(|(&a, &b)| Edge {
                    s0: across(a),
                    s1: across(b),
                    t0: along(a),
                    t1: along(b),
                })
        })
        // exact: an edge along a scan line crosses none, by the half-open rule
        .filter(|edge| {
            #[allow(clippy::float_cmp)]
            let crosses = edge.s0 != edge.s1;
            crosses
        })
        .collect()
}

/// One polygon edge in the scan frame: `s` across the lines, `t` along them.
struct Edge {
    s0: f64,
    s1: f64,
    t0: f64,
    t1: f64,
}

impl Edge {
    /// Adds this edge's crossing with every line of `grid` it spans, by the half-open rule
    /// (`min <= s < max`), with its winding (+1 when `s` rises).
    fn cross(&self, grid: Grid, step: f64, count: usize, crossings: &mut [Vec<(f64, i32)>]) {
        let (lo, hi) = (self.s0.min(self.s1), self.s0.max(self.s1));
        let from = index_at_or_after(grid.at(0, step), lo, step).saturating_sub(1);
        let wind = if self.s1 > self.s0 { 1 } else { -1 };
        for (k, line) in crossings.iter_mut().enumerate().take(count).skip(from) {
            let s = grid.at(k, step);
            if s >= hi {
                break;
            }
            if s < lo {
                continue;
            }
            let t = self.t0 + (s - self.s0) / (self.s1 - self.s0) * (self.t1 - self.t0);
            line.push((t, wind));
        }
    }
}

/// The spans of one line where the winding number is not zero, from its sorted crossings.
fn spans_of(crossings: &[(f64, i32)]) -> Vec<(f64, f64)> {
    let mut spans = Vec::new();
    let mut winding = 0;
    let mut start = 0.0;
    for &(t, wind) in crossings {
        let before = winding;
        winding += wind;
        if before == 0 && winding != 0 {
            start = t;
        } else if before != 0 && winding == 0 {
            spans.push((start, t));
        }
    }
    spans
}

/// The number of lines from `first` to `high` inclusive at `step`.
fn line_count(first: f64, high: f64, step: f64) -> usize {
    let n = ((high - first) / step).floor();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    // invariant: `first <= high`, so `n >= 0`; `as` saturates for absurd ranges
    let n = n as usize;
    n + 1
}

/// The first line index whose position is at or after `s`.
fn index_at_or_after(first: f64, s: f64, step: f64) -> usize {
    let k = ((s - first) / step).ceil().max(0.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    // invariant: `k >= 0`; `as` saturates
    let k = k as usize;
    k
}

fn as_f64(um: i64) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    // exact: page coordinates in µm are far below 2^53
    let value = um as f64;
    value
}

fn round_um(value: f64) -> i64 {
    #[allow(clippy::cast_possible_truncation)]
    // invariant: `as` saturates; values are page coordinates in µm
    let um = value.round() as i64;
    um
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x: i64, y: i64, side: i64) -> Vec<PointUm> {
        vec![
            PointUm::new(x, y),
            PointUm::new(x + side, y),
            PointUm::new(x + side, y + side),
            PointUm::new(x, y + side),
        ]
    }

    #[test]
    fn lines_at_zero_degrees_run_along_x_half_an_interval_inside() {
        let lines = hatch(&[square(0, 0, 10_000)], 1_000, 0.0);
        assert_eq!(lines.len(), 10);
        assert_eq!(
            lines[0],
            vec![(PointUm::new(0, 500), PointUm::new(10_000, 500))]
        );
        assert_eq!(lines[9][0].0.y, 9_500);
        assert!(lines.iter().all(|line| line.len() == 1));
    }

    #[test]
    fn a_hole_stays_empty_and_its_line_gets_two_spans() {
        // The inner square runs the other way: a hole by the nonzero rule.
        let mut hole = square(4_000, 4_000, 2_000);
        hole.reverse();
        let lines = hatch(&[square(0, 0, 10_000), hole], 1_000, 0.0);
        let through = &lines[4];
        assert_eq!(through[0].0.y, 4_500);
        assert_eq!(
            through,
            &vec![
                (PointUm::new(0, 4_500), PointUm::new(4_000, 4_500)),
                (PointUm::new(6_000, 4_500), PointUm::new(10_000, 4_500)),
            ]
        );
    }

    #[test]
    fn an_island_drawn_the_same_way_is_filled_by_nonzero() {
        let lines = hatch(
            &[square(0, 0, 10_000), square(4_000, 4_000, 2_000)],
            1_000,
            0.0,
        );
        assert!(lines.iter().all(|line| line.len() == 1));
    }

    #[test]
    fn ninety_degrees_runs_lines_along_y() {
        let lines = hatch(&[square(0, 0, 10_000)], 2_500, 90.0);
        assert_eq!(lines.len(), 4);
        for line in &lines {
            assert_eq!(line[0].0.x, line[0].1.x, "vertical");
        }
    }

    #[test]
    fn positive_angles_turn_counter_clockwise_as_seen() {
        let lines = hatch(&[square(0, 0, 10_000)], 1_000, 45.0);
        let (a, b) = lines[lines.len() / 2][0];
        // Along +X and up the page (Y decreasing).
        assert!(b.x > a.x && b.y < a.y, "{a:?} {b:?}");
    }

    #[test]
    fn a_narrow_area_or_no_interval_gives_no_line() {
        assert_eq!(hatch(&[square(0, 0, 400)], 1_000, 0.0).len(), 0);
        assert_eq!(hatch(&[square(0, 0, 10_000)], 0, 0.0).len(), 0);
        assert_eq!(hatch(&[], 1_000, 0.0).len(), 0);
    }

    /// `specs/0174` J5: on a common anchor two areas offset against the Interval share each
    /// line's position to the bit; without one each starts half an Interval inside its box.
    #[test]
    fn an_anchored_grid_puts_lines_of_offset_areas_on_one_row() {
        let a = square(0, 0, 10_000);
        let b = square(20_000, 637, 10_000);
        let low = across_range(&[a.clone(), b.clone()], 0.0).unwrap().0;
        let anchor = Some(low + 500.0);
        let la = scan_lines_on(std::slice::from_ref(&a), 1_000, 0.0, anchor).unwrap();
        let lb = scan_lines_on(std::slice::from_ref(&b), 1_000, 0.0, anchor).unwrap();
        assert_eq!(la.lines[0].k, 0);
        assert_eq!(
            lb.lines[0].k, 1,
            "line 0 at 500 lies outside b's box from 637"
        );
        let row = |l: &ScanLines, k: i64| l.lines.iter().find(|x| x.k == k).unwrap().s.to_bits();
        for k in 1..10 {
            assert_eq!(row(&la, k), row(&lb, k));
        }
        assert_eq!(
            scan_lines_on(std::slice::from_ref(&a), 1_000, 0.0, None),
            scan_lines(&[a], 1_000, 0.0)
        );
        let own = scan_lines(&[b], 1_000, 0.0).unwrap();
        assert!((own.lines[0].s - 1_137.0).abs() < 1e-9);
    }

    #[test]
    fn hatching_is_deterministic() {
        let ring = vec![
            PointUm::new(0, 0),
            PointUm::new(7_331, 1_002),
            PointUm::new(5_000, 9_999),
        ];
        assert_eq!(
            hatch(std::slice::from_ref(&ring), 333, 17.5),
            hatch(&[ring], 333, 17.5)
        );
    }
}
