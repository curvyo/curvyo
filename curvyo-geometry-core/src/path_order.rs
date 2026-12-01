//! The run order of flattened machine paths (ADR 0064 §5, `0029` criterion 22, `0159` `adrs.md`
//! PL4): a path runs before every closed path that contains it, then the nearest start to the
//! head goes next, ties by rank, start index and unit index.

use crate::path_nesting::{NestPath, path_parents};
use crate::point_um::PointUm;

/// One unit to order: where it may be entered, its tie-breaking rank and its parent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderUnit {
    /// The points it may be entered at, in tie order; a unit without one never runs and holds
    /// its parent back.
    pub starts: Vec<PointUm>,
    /// The rank that breaks a distance tie (the laser's stacking order and outline index).
    pub rank: (u32, u32),
    /// The innermost closed unit that contains it (see [`path_parents`]).
    pub parent: Option<usize>,
    /// Already run (or run by nothing): never chosen, and it holds no parent back.
    pub done: bool,
}

/// Runs `units` in nearest order from `head`: of the units not done whose children have all
/// run, the one whose start is nearest goes next; the key is the squared distance, the rank, the
/// start's index, the unit's index. `run(unit, start)` emits the unit entered at its start
/// `start` and returns where the head ends (`None` keeps it). Returns where the head stands at
/// the end. The starts are searched in a grid of square cells, which gives the same order as a
/// scan of every start.
pub fn nearest_order(
    units: &[OrderUnit],
    head: PointUm,
    mut run: impl FnMut(usize, usize) -> Option<PointUm>,
) -> PointUm {
    let mut pending = vec![0_usize; units.len()];
    for unit in units.iter().filter(|unit| !unit.done) {
        if let Some(parent) = unit.parent {
            pending[parent] += 1;
        }
    }
    let mut grid = StartGrid::new(units);
    for (index, unit) in units.iter().enumerate() {
        if !unit.done && pending[index] == 0 {
            grid.insert(index, unit);
        }
    }
    let mut head = head;
    for _ in 0..units.len() {
        let Some((_, _, tie, index)) = grid.nearest(units, head) else {
            break;
        };
        grid.remove(index, &units[index]);
        if let Some(parent) = units[index].parent {
            pending[parent] -= 1;
            if pending[parent] == 0 && !units[parent].done {
                grid.insert(parent, &units[parent]);
            }
        }
        head = run(index, tie).unwrap_or(head);
    }
    head
}

/// The ordering key of a start: the squared distance, the rank, the start's and the unit's index.
type StartKey = (i128, (u32, u32), usize, usize);

/// The starts of the units that may run next, bucketed in square cells over the bounds of every
/// start, so the nearest is found from the head's cell outwards.
struct StartGrid {
    min: PointUm,
    cell: i64,
    cols: i64,
    rows: i64,
    /// Per cell, its starts as (unit, start index).
    cells: Vec<Vec<(usize, usize)>>,
}

impl StartGrid {
    /// The cells most a side has, so a grid of few starts stays small.
    const MAX_SIDE: i64 = 1_024;

    fn new(units: &[OrderUnit]) -> Self {
        let mut lo = PointUm::new(i64::MAX, i64::MAX);
        let mut hi = PointUm::new(i64::MIN, i64::MIN);
        let mut count = 0_i64;
        for start in units.iter().filter(|u| !u.done).flat_map(|u| &u.starts) {
            lo = PointUm::new(lo.x.min(start.x), lo.y.min(start.y));
            hi = PointUm::new(hi.x.max(start.x), hi.y.max(start.y));
            count += 1;
        }
        if count == 0 {
            return Self {
                min: PointUm::new(0, 0),
                cell: 1,
                cols: 1,
                rows: 1,
                cells: vec![Vec::new()],
            };
        }
        let (w, h) = (hi.x - lo.x + 1, hi.y - lo.y + 1);
        // About two starts per cell.
        #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
        // invariant: page extents in µm and start counts are far below 2^52
        let side = ((w as f64 * h as f64 / count as f64 * 2.0).sqrt().ceil() as i64).max(1);
        let cell = side
            .max(w.div_euclid(Self::MAX_SIDE) + 1)
            .max(h.div_euclid(Self::MAX_SIDE) + 1);
        let (cols, rows) = (w.div_euclid(cell) + 1, h.div_euclid(cell) + 1);
        #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
        // invariant: both sides are between 1 and MAX_SIDE + 1
        let cells = vec![Vec::new(); (cols * rows) as usize];
        Self {
            min: lo,
            cell,
            cols,
            rows,
            cells,
        }
    }

    /// The cell column and row of `p`, clamped to the grid.
    fn cell_of(&self, p: PointUm) -> (i64, i64) {
        (
            (p.x - self.min.x)
                .div_euclid(self.cell)
                .clamp(0, self.cols - 1),
            (p.y - self.min.y)
                .div_euclid(self.cell)
                .clamp(0, self.rows - 1),
        )
    }

    fn slot(&self, (c, r): (i64, i64)) -> usize {
        #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
        // invariant: c and r lie inside the grid
        let at = (r * self.cols + c) as usize;
        at
    }

    fn insert(&mut self, index: usize, unit: &OrderUnit) {
        for (tie, &start) in unit.starts.iter().enumerate() {
            let at = self.slot(self.cell_of(start));
            self.cells[at].push((index, tie));
        }
    }

    fn remove(&mut self, index: usize, unit: &OrderUnit) {
        for &start in &unit.starts {
            let at = self.slot(self.cell_of(start));
            self.cells[at].retain(|&(u, _)| u != index);
        }
    }

    /// The smallest key of every start in the grid, seen from `head`.
    fn nearest(&self, units: &[OrderUnit], head: PointUm) -> Option<StartKey> {
        let (hc, hr) = self.cell_of(head);
        let mut best: Option<StartKey> = None;
        for k in 0..=self.cols.max(self.rows) {
            let (c0, c1, r0, r1) = (hc - k, hc + k, hr - k, hr + k);
            for r in r0.max(0)..=r1.min(self.rows - 1) {
                let edge_row = r == r0 || r == r1;
                let mut c = c0.max(0);
                while c <= c1.min(self.cols - 1) {
                    for &(index, tie) in &self.cells[self.slot((c, r))] {
                        let unit = &units[index];
                        let key = (
                            head.distance_squared(unit.starts[tie]),
                            unit.rank,
                            tie,
                            index,
                        );
                        if best.is_none_or(|b| key < b) {
                            best = Some(key);
                        }
                    }
                    // Inside rows only the ring's two edge cells are new.
                    c = if edge_row || c == c1 { c + 1 } else { c1 };
                }
            }
            // Every start outside the scanned square lies beyond its nearest open side.
            let mut reach = i64::MAX;
            if c0 > 0 {
                reach = reach.min(head.x - (self.min.x + c0 * self.cell));
            }
            if c1 < self.cols - 1 {
                reach = reach.min(self.min.x + (c1 + 1) * self.cell - head.x);
            }
            if r0 > 0 {
                reach = reach.min(head.y - (self.min.y + r0 * self.cell));
            }
            if r1 < self.rows - 1 {
                reach = reach.min(self.min.y + (r1 + 1) * self.cell - head.y);
            }
            if reach == i64::MAX {
                break;
            }
            if let Some(b) = best
                && b.0 < i128::from(reach.max(0)) * i128::from(reach.max(0))
            {
                break;
            }
        }
        best
    }
}

/// How a path is entered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathEntry {
    /// A closed path from node `n`, in its drawn direction.
    Closed(usize),
    /// An open path, reversed when its end was nearer.
    Open {
        /// Whether it runs from its last point.
        reversed: bool,
    },
}

/// The starts a path may be entered at, in tie order: every node of a closed path, the first
/// then the last point of an open one.
#[must_use]
pub fn path_starts(points: &[PointUm], closed: bool) -> Vec<(PointUm, PathEntry)> {
    if closed {
        return points
            .iter()
            .enumerate()
            .map(|(n, &p)| (p, PathEntry::Closed(n)))
            .collect();
    }
    match (points.first(), points.last()) {
        (Some(&first), Some(&last)) => vec![
            (first, PathEntry::Open { reversed: false }),
            (last, PathEntry::Open { reversed: true }),
        ],
        _ => Vec::new(),
    }
}

/// The points of a path entered by `entry`, in run order; a closed path ends on its start.
#[must_use]
pub fn path_run(points: &[PointUm], entry: PathEntry) -> Vec<PointUm> {
    match entry {
        PathEntry::Closed(n) => {
            let mut path: Vec<PointUm> = points[n..].iter().chain(&points[..n]).copied().collect();
            path.push(points[n]);
            path
        }
        PathEntry::Open { reversed } => {
            let mut path = points.to_vec();
            if reversed {
                path.reverse();
            }
            path
        }
    }
}

/// One path to order with [`order_paths`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderPath {
    /// The points in µm; a closed path does not repeat its first point.
    pub points: Vec<PointUm>,
    /// Whether it is closed.
    pub closed: bool,
    /// The rank that breaks a distance tie.
    pub rank: (u32, u32),
}

/// One ordered path: its index in the input and its points in run order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderedRun {
    /// The path's index in the input.
    pub index: usize,
    /// The points in run order; a closed path ends on its first point.
    pub points: Vec<PointUm>,
}

/// `paths` in run order from `head` (inner first, then nearest start), with where the head ends.
#[must_use]
pub fn order_paths(paths: &[OrderPath], head: PointUm) -> (Vec<OrderedRun>, PointUm) {
    let nest: Vec<NestPath<'_>> = paths
        .iter()
        .map(|p| Some((p.points.as_slice(), p.closed)))
        .collect();
    let parents = path_parents(&nest);
    let entries: Vec<Vec<(PointUm, PathEntry)>> = paths
        .iter()
        .map(|p| path_starts(&p.points, p.closed))
        .collect();
    let units: Vec<OrderUnit> = paths
        .iter()
        .zip(&entries)
        .zip(parents)
        .map(|((path, starts), parent)| OrderUnit {
            starts: starts.iter().map(|s| s.0).collect(),
            rank: path.rank,
            parent,
            done: false,
        })
        .collect();
    let mut out = Vec::new();
    let exit = nearest_order(&units, head, |index, tie| {
        let points = path_run(&paths[index].points, entries[index][tie].1);
        let end = points.last().copied();
        out.push(OrderedRun { index, points });
        end
    });
    (out, exit)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: i64, y: i64, w: i64, h: i64) -> Vec<PointUm> {
        vec![
            PointUm::new(x, y),
            PointUm::new(x + w, y),
            PointUm::new(x + w, y + h),
            PointUm::new(x, y + h),
        ]
    }

    fn closed(points: Vec<PointUm>) -> OrderPath {
        OrderPath {
            points,
            closed: true,
            rank: (0, 0),
        }
    }

    #[test]
    fn inner_paths_run_before_their_outlines_then_the_nearest_start_goes_next() {
        let paths = vec![
            closed(rect(0, 0, 100_000, 100_000)),
            closed(rect(20_000, 20_000, 10_000, 10_000)),
            closed(rect(200_000, 0, 10_000, 10_000)),
        ];
        let (runs, exit) = order_paths(&paths, PointUm::new(0, 0));
        let order: Vec<usize> = runs.iter().map(|r| r.index).collect();
        assert_eq!(order, [1, 0, 2]);
        assert_eq!(runs[0].points[0], PointUm::new(20_000, 20_000));
        assert_eq!(runs[0].points.first(), runs[0].points.last());
        assert_eq!(exit, PointUm::new(200_000, 0));
    }

    /// The scan of every start the grid replaces.
    fn scanned_order(units: &[OrderUnit], head: PointUm) -> Vec<(usize, usize)> {
        let mut pending = vec![0_usize; units.len()];
        for unit in units.iter().filter(|unit| !unit.done) {
            if let Some(parent) = unit.parent {
                pending[parent] += 1;
            }
        }
        let mut done: Vec<bool> = units.iter().map(|unit| unit.done).collect();
        let mut head = head;
        let mut out = Vec::new();
        for _ in 0..units.len() {
            let mut best: Option<StartKey> = None;
            for (index, unit) in units.iter().enumerate() {
                if done[index] || pending[index] > 0 {
                    continue;
                }
                for (tie, &start) in unit.starts.iter().enumerate() {
                    let key = (head.distance_squared(start), unit.rank, tie, index);
                    if best.is_none_or(|b| key < b) {
                        best = Some(key);
                    }
                }
            }
            let Some((_, _, tie, index)) = best else {
                break;
            };
            done[index] = true;
            if let Some(parent) = units[index].parent {
                pending[parent] -= 1;
            }
            out.push((index, tie));
            head = units[index].starts[(tie + 1) % units[index].starts.len()];
        }
        out
    }

    proptest::proptest! {
        #[test]
        fn the_grid_orders_as_a_scan_of_every_start(
            starts in proptest::collection::vec(
                proptest::collection::vec((-50_i64..50, -50_i64..50), 0..4), 1..40),
            scale in proptest::sample::select(vec![1_i64, 1_000, 97_531]),
            head in (-80_i64..80, -80_i64..80),
            parents in proptest::collection::vec(proptest::option::of(0_usize..40), 40),
            done in proptest::collection::vec(proptest::bool::weighted(0.1), 40),
        ) {
            let units: Vec<OrderUnit> = starts
                .iter()
                .enumerate()
                .map(|(i, s)| OrderUnit {
                    starts: s.iter().map(|&(x, y)| PointUm::new(x * scale, y * scale)).collect(),
                    rank: (u32::try_from(i % 3).unwrap(), 0),
                    // A parent after the unit only, so there is no cycle.
                    parent: parents[i].filter(|&p| p > i && p < starts.len()),
                    done: done[i],
                })
                .collect();
            let head = PointUm::new(head.0 * scale, head.1 * scale);
            let mut got = Vec::new();
            nearest_order(&units, head, |index, tie| {
                got.push((index, tie));
                Some(units[index].starts[(tie + 1) % units[index].starts.len()])
            });
            proptest::prop_assert_eq!(got, scanned_order(&units, head));
        }
    }

    #[test]
    fn an_open_path_runs_from_its_nearer_end() {
        let paths = vec![OrderPath {
            points: vec![PointUm::new(10_000, 0), PointUm::new(0, 0)],
            closed: false,
            rank: (0, 0),
        }];
        let (runs, exit) = order_paths(&paths, PointUm::new(0, 0));
        assert_eq!(
            runs[0].points,
            [PointUm::new(0, 0), PointUm::new(10_000, 0)]
        );
        assert_eq!(exit, PointUm::new(10_000, 0));
    }
}
