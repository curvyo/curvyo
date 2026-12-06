//! The rows and pieces of an Engrave block with Optimise ON on one grid (`specs/0174` J5 to J7):
//! every area's spans on the block's common scan grid, swept row by row into pieces of joined
//! spans with an overscan at each piece's ends.

use curvyo_document_core::NodeId;

use crate::job_hatch::{across_range, scan_lines_on};
use crate::job_input::PointUm;
use crate::job_motion::{Motion, acceleration_along, rest_to_rest_seconds};
use crate::job_moves::percent_lead_um;
use crate::job_plan::PlannedPath;
use crate::machine_profile::FeedRate;
use crate::operation_options::Overscan;

/// The longest overscan with Optimise ON in mm (Frage 547 A).
pub const OVERSCAN_CAP_MM: f64 = 10.0;

/// One hatch area of a block: the rings of one outline set of a leaf.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Area {
    /// The leaf.
    pub node: NodeId,
    /// The leaf's stacking order.
    pub stacking: u32,
    /// The set's first outline index.
    pub outline: u32,
    /// The closed rings, flattened in µm.
    pub rings: Vec<Vec<PointUm>>,
}

/// One burn span on the grid: row `k`, along-coordinates `t0 < t1` and its points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct GridSpan {
    /// The row.
    pub k: i64,
    /// Where it starts along the row (µm).
    pub t0: f64,
    /// Where it ends along the row (µm).
    pub t1: f64,
    /// The point at `t0`.
    pub a: PointUm,
    /// The point at `t1`.
    pub b: PointUm,
    /// The area's index.
    pub area: usize,
}

/// The spans of every area at `angle_deg` on the grid whose line 0 lies half an Interval inside
/// the across-range of all of them (J5), per area in row order, each row along the base direction.
pub(crate) fn area_spans(areas: &[Area], interval_um: i64, angle_deg: f64) -> Vec<Vec<GridSpan>> {
    let low = areas
        .iter()
        .filter_map(|area| across_range(&area.rings, angle_deg))
        .map(|(lo, _)| lo)
        .reduce(f64::min);
    let Some(low) = low else {
        return vec![Vec::new(); areas.len()];
    };
    #[allow(clippy::cast_precision_loss)]
    // exact: intervals are far below 2^53 µm
    let anchor = low + interval_um as f64 / 2.0;
    areas
        .iter()
        .enumerate()
        .map(|(index, area)| {
            let Some(scan) = scan_lines_on(&area.rings, interval_um, angle_deg, Some(anchor))
            else {
                return Vec::new();
            };
            scan.lines
                .iter()
                .flat_map(|line| {
                    line.spans.iter().map(|&(t0, t1)| GridSpan {
                        k: line.k,
                        t0,
                        t1,
                        a: scan.point(line.s, t0),
                        b: scan.point(line.s, t1),
                        area: index,
                    })
                })
                .filter(|span| span.a != span.b)
                .collect()
        })
        .collect()
}

/// What decides joins and overscan along one hatch set.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Rules {
    /// The burn feed in mm/s.
    pub v: f64,
    /// The acceleration along the rows in mm/s².
    pub accel: f64,
    /// The rapid speed along the rows in mm/s.
    pub rapid: f64,
    /// The overscan at each end of a piece in µm: the run-up in constant mode, the short lead of
    /// Overscanning in dynamic mode (Frage 556 B).
    pub overscan_um: i64,
    /// Whether gaps may be joined (laser mode on).
    pub join: bool,
    /// Alternate the direction per non-empty row.
    pub bidirectional: bool,
}

impl Rules {
    /// The rules of the rows at `angle_deg` burnt at `feed` on `motion` with `overscan`.
    pub fn of(
        feed: FeedRate,
        motion: &Motion,
        angle_deg: f64,
        bidirectional: bool,
        overscan: Overscan,
    ) -> Self {
        let (dir, _) = crate::job_hatch::scan_frame(angle_deg);
        let accel = acceleration_along(&motion.limits, dir.0, dir.1);
        let v = f64::from(feed.get()) / 60.0;
        Self {
            v,
            accel,
            rapid: motion.limits.rapid_along(dir.0, dir.1) / 60.0,
            overscan_um: if motion.laser_mode {
                round(percent_lead_um(overscan.percent(), feed))
            } else {
                overscan_um(v, accel)
            },
            join: motion.laser_mode,
            bidirectional,
        }
    }

    /// Whether a gap of `gap_um` is run on at the burn feed with the laser off rather than split
    /// into run-out, rapid and run-in (J6): the joined time is not higher than the split time.
    pub fn joins(&self, gap_um: f64) -> bool {
        if !self.join || gap_um < 0.0 {
            return false;
        }
        let gap = gap_um / 1000.0;
        let d = mm(self.overscan_um);
        let split = 2.0 * self.ramp_seconds(d)
            + rest_to_rest_seconds((gap - 2.0 * d).abs(), self.rapid, self.accel);
        gap / self.v <= split
    }

    /// The seconds over an overscan of `d` mm between the feed and rest.
    fn ramp_seconds(&self, d: f64) -> f64 {
        let full = self.v * self.v / (2.0 * self.accel);
        if d >= full {
            self.v / self.accel + (d - full) / self.v
        } else {
            (2.0 * d / self.accel).sqrt()
        }
    }
}

/// The overscan with Optimise ON in constant mode in µm: `min(v² / (2a), 10 mm)` (criterion 20).
pub(crate) fn overscan_um(v_mm_s: f64, accel: f64) -> i64 {
    let mm = (v_mm_s * v_mm_s / (2.0 * accel)).min(OVERSCAN_CAP_MM);
    #[allow(clippy::cast_possible_truncation)]
    // invariant: at most 10 mm in µm
    let um = (mm * 1000.0).round() as i64;
    um
}

/// The paths of `spans` (sorted by row, then along) swept row by row: rows descending with
/// `reversed`, the base direction turned with `flipped` and on every second non-empty row when
/// bidirectional; neighbouring spans of a row joined by [`Rules::joins`].
pub(crate) fn sweep(
    spans: &[GridSpan],
    areas: &[Area],
    rules: &Rules,
    reversed: bool,
    flipped: bool,
) -> Vec<PlannedPath> {
    let mut rows: Vec<&[GridSpan]> = spans.chunk_by(|a, b| a.k == b.k).collect();
    if reversed {
        rows.reverse();
    }
    let mut out = Vec::with_capacity(spans.len());
    for (r, row) in rows.into_iter().enumerate() {
        let back = flipped ^ (rules.bidirectional && r % 2 == 1);
        let mut previous: Option<&GridSpan> = None;
        let mut emit = |span: &GridSpan, gap: Option<f64>| {
            let (from, to) = if back {
                (span.b, span.a)
            } else {
                (span.a, span.b)
            };
            out.push(PlannedPath {
                points: vec![from, to],
                hatch: true,
                node: areas[span.area].node,
                joined: gap.is_some_and(|g| rules.joins(g)),
                overscan_um: Some(rules.overscan_um),
            });
        };
        if back {
            for span in row.iter().rev() {
                emit(span, previous.map(|p| p.t0 - span.t1));
                previous = Some(span);
            }
        } else {
            for span in row {
                emit(span, previous.map(|p| span.t0 - p.t1));
                previous = Some(span);
            }
        }
    }
    out
}

/// The point `length_um` beyond `end` along `from -> end` (no bed clamp: the optimiser's cost).
pub(crate) fn beyond(end: PointUm, from: PointUm, length_um: i64) -> PointUm {
    let (dx, dy) = (as_f64(end.x - from.x), as_f64(end.y - from.y));
    let norm = (dx * dx + dy * dy).sqrt();
    if norm == 0.0 || length_um == 0 {
        return end;
    }
    let length = as_f64(length_um);
    PointUm::new(
        end.x + round(dx / norm * length),
        end.y + round(dy / norm * length),
    )
}

fn mm(um: i64) -> f64 {
    as_f64(um) / 1000.0
}

fn as_f64(um: i64) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    // exact: page coordinates in µm are far below 2^53
    let value = um as f64;
    value
}

fn round(value: f64) -> i64 {
    #[allow(clippy::cast_possible_truncation)]
    // invariant: `as` saturates; overscans are millimetres
    let um = value.round() as i64;
    um
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::job_motion::Limits;
    use crate::machine_profile::Acceleration;

    fn rect(x: i64, y: i64, w: i64, h: i64) -> Vec<PointUm> {
        vec![
            PointUm::new(x, y),
            PointUm::new(x + w, y),
            PointUm::new(x + w, y + h),
            PointUm::new(x, y + h),
        ]
    }

    fn area(n: u32, rings: Vec<Vec<PointUm>>) -> Area {
        Area {
            node: serde_json::from_value(serde_json::json!({"peer": "1", "counter": n})).unwrap(),
            stacking: n,
            outline: 0,
            rings,
        }
    }

    fn motion(ax: u32, laser_mode: bool) -> Motion {
        Motion {
            limits: Limits {
                accel_x: Acceleration::new(u64::from(ax)).unwrap(),
                accel_y: Acceleration::new(1_800).unwrap(),
                rapid_x: FeedRate::new(20_040).unwrap(),
                rapid_y: FeedRate::new(20_040).unwrap(),
            },
            laser_mode,
        }
    }

    fn rules(feed: u32, ax: u32, laser_mode: bool, angle_deg: f64) -> Rules {
        let feed = FeedRate::new(u64::from(feed)).unwrap();
        Rules::of(
            feed,
            &motion(ax, laser_mode),
            angle_deg,
            true,
            Overscan::DEFAULT,
        )
    }

    /// Criterion 20 in constant mode (M3): at F20000 and `a_X` 2000 each end is 10.00 mm, at
    /// F1000 0.07 mm.
    #[test]
    fn the_overscan_is_the_run_up_capped_at_ten_mm_in_constant_mode() {
        let fast = rules(20_000, 2_000, false, 0.0);
        assert_eq!(fast.overscan_um, 10_000);
        let slow = rules(1_000, 2_000, false, 0.0);
        assert_eq!((slow.overscan_um + 5) / 10, 7, "{}", slow.overscan_um);
        // Along Y the Y acceleration counts.
        let y = rules(1_000, 2_000, false, 90.0);
        assert!(y.overscan_um > slow.overscan_um);
    }

    /// Criterion 20 in dynamic mode (M4, Frage 556 B): the short lead of Overscanning, as with
    /// Optimise OFF: 1.111 mm at F20000 and 2 %, proportional to the percent.
    #[test]
    fn the_overscan_is_the_short_lead_in_dynamic_mode() {
        let feed = FeedRate::new(20_000).unwrap();
        let of = |percent| {
            let overscan = Overscan::new(percent).unwrap();
            Rules::of(feed, &motion(2_000, true), 0.0, true, overscan).overscan_um
        };
        assert_eq!(of(2), 1_111);
        assert_eq!(of(4), 2_222);
        assert_eq!(of(0), 0);
        assert_eq!(rules(20_000, 2_000, true, 90.0).overscan_um, 1_111);
    }

    /// J6: at the customer's numbers every short gap is joined; never an overlap, never with
    /// laser mode off; a slow burn next to a fast rapid splits a long gap.
    #[test]
    fn gaps_join_by_the_cost_rule() {
        let fast = rules(20_000, 2_000, true, 0.0);
        assert!(fast.joins(690.0) && fast.joins(5_000.0) && fast.joins(0.0));
        assert!(!fast.joins(-1.0));
        let off = rules(20_000, 2_000, false, 0.0);
        assert!(!off.joins(690.0));
        let slow = rules(1_000, 2_000, true, 0.0);
        assert!(slow.joins(100.0));
        assert!(!slow.joins(20_000.0));
    }

    /// J5, J6: two objects offset against the grid share every row, and one sweep joins across
    /// both; overscan only at piece ends (carried by every path, used by the moves).
    #[test]
    fn offset_objects_share_rows_and_one_sweep_joins_them() {
        let areas = [
            area(0, vec![rect(0, 0, 3_000, 2_000)]),
            area(1, vec![rect(5_000, 37, 3_000, 2_000)]),
        ];
        let per_area = area_spans(&areas, 100, 0.0);
        let mut all: Vec<GridSpan> = per_area.concat();
        all.sort_by(|a, b| a.k.cmp(&b.k).then(a.t0.total_cmp(&b.t0)));
        let ys = |k: i64| -> Vec<i64> { all.iter().filter(|s| s.k == k).map(|s| s.a.y).collect() };
        assert_eq!(ys(5), vec![550, 550]);
        let rules = rules(20_000, 2_000, true, 0.0);
        let paths = sweep(&all, &areas, &rules, false, false);
        // Row 0 (y 50) runs along +X across both objects, the second joined; row 1 runs back.
        assert_eq!(paths[0].points[0], PointUm::new(0, 50));
        assert!(!paths[0].joined && paths[1].joined);
        assert_eq!(paths[1].points[1], PointUm::new(8_000, 50));
        assert_eq!(paths[2].points[0], PointUm::new(8_000, 150));
        assert!(!paths[2].joined && paths[3].joined);
        assert!(paths.iter().all(|p| p.overscan_um == Some(1_111)));
    }

    #[test]
    fn overlapping_spans_start_a_new_piece() {
        let areas = [
            area(0, vec![rect(0, 0, 3_000, 1_000)]),
            area(1, vec![rect(2_000, 0, 3_000, 1_000)]),
        ];
        let mut all: Vec<GridSpan> = area_spans(&areas, 500, 0.0).concat();
        all.sort_by(|a, b| a.k.cmp(&b.k).then(a.t0.total_cmp(&b.t0)));
        let rules = rules(20_000, 2_000, true, 0.0);
        let paths = sweep(&all, &areas, &rules, false, false);
        assert!(paths.iter().all(|p| !p.joined));
    }

    #[test]
    fn beyond_extends_away_from_the_start() {
        let p = beyond(PointUm::new(1_000, 0), PointUm::new(0, 0), 500);
        assert_eq!(p, PointUm::new(1_500, 0));
    }
}
