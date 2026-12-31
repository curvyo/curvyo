// SPDX-License-Identifier: GPL-3.0-or-later
// Ported from Ink/Stitch `lib/stitches/utils/cross_stitch.py` (`Cross`, `UprightCross`,
// `CrossGeometries._classify_points`, `remove_cross`) and `lib/stitches/cross_stitch.py`
// (`_build_connect_subgraphs`, `_build_eulerian_cycles`, `_build_simple_cycles`, `get_corner`;
// https://github.com/inkstitch/inkstitch); Copyright (c) 2025, 2026 Authors (see git history);
// changed for Curvyo (see `NOTICE.md`).

//! The crosses of a cross stitch fill sewn as one cycle per connected region: each cross's own
//! cycle from one of its points, spliced into the region's path where the path passes a point
//! the next cross starts well from, so the needle never jumps inside a region.

use std::collections::{HashMap, VecDeque};

use super::cells::Cell;

/// A point of the grid in half cells: a corner is `(2i, 2j)`, a centre `(2i + 1, 2j + 1)`.
pub(crate) type Key = (i64, i64);

/// The shape of each cross.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shape {
    /// Two diagonals (upstream `Cross`, `simple_cross`).
    Diagonal,
    /// A horizontal and a vertical arm (upstream `UprightCross`, `upright_cross`).
    Upright,
}

/// One cross: its centre and named points, and the points it starts well (`good`) or with a
/// travel back (`bad`) from.
#[derive(Debug, Clone)]
struct Cross {
    centre: Key,
    tl: Key,
    tr: Key,
    br: Key,
    bl: Key,
    ml: Key,
    mt: Key,
    mr: Key,
    mb: Key,
    shape: Shape,
    repeats: usize,
}

impl Cross {
    fn new((i, j): Cell, shape: Shape, repeats: usize) -> Self {
        let (x, y) = (2 * i, 2 * j);
        Self {
            centre: (x + 1, y + 1),
            tl: (x, y),
            tr: (x + 2, y),
            br: (x + 2, y + 2),
            bl: (x, y + 2),
            ml: (x, y + 1),
            mt: (x + 1, y),
            mr: (x + 2, y + 1),
            mb: (x + 1, y + 2),
            shape,
            repeats,
        }
    }

    fn good(&self) -> [Key; 2] {
        match self.shape {
            Shape::Diagonal => [self.tr, self.bl],
            Shape::Upright => [self.mt, self.mb],
        }
    }

    fn bad(&self) -> [Key; 2] {
        match self.shape {
            Shape::Diagonal => [self.tl, self.br],
            Shape::Upright => [self.ml, self.mr],
        }
    }

    fn connections(&self) -> [Key; 4] {
        let [a, b] = self.good();
        let [c, d] = self.bad();
        [a, b, c, d]
    }

    /// The cross sewn from `start` back to it (upstream `cycle_from_point`), `start` left out.
    fn cycle_from(&self, start: Key) -> Vec<Key> {
        let n = self.repeats;
        let pairs = |a: Key, b: Key, k: usize| -> Vec<Key> { [a, b].repeat(k) };
        let (first, cross_arm) = match self.shape {
            Shape::Diagonal => ((self.tl, self.br), (self.tr, self.bl)),
            Shape::Upright => ((self.ml, self.mr), (self.mt, self.mb)),
        };
        let mut out = Vec::new();
        if start == first.0 || start == first.1 {
            // A bad point: its own arm, the other arm, then back by a travel through the centre.
            let other = if start == first.0 { first.1 } else { first.0 };
            out.extend(pairs(other, start, n.saturating_sub(1)));
            out.extend([other, self.centre]);
            let (a, b) = cross_arm;
            out.extend(pairs(a, b, n));
            out.extend([self.centre, start]);
        } else {
            // A good point: through the centre to the first arm, the centre again, the other arm
            // ending back at the start.
            let other = if start == cross_arm.0 {
                cross_arm.1
            } else {
                cross_arm.0
            };
            out.push(self.centre);
            match self.shape {
                Shape::Diagonal if start == self.tr => out.extend(pairs(self.tl, self.br, n)),
                Shape::Diagonal => out.extend(pairs(self.br, self.tl, n)),
                Shape::Upright => out.extend(pairs(self.ml, self.mr, n)),
            }
            out.push(self.centre);
            out.extend(pairs(other, start, n));
        }
        out
    }
}

/// The root of `i` in the union-find `parent`, halving the path.
fn root(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

/// The crosses of `cells` with their point indices (upstream `CrossGeometries`).
pub(crate) struct Crosses {
    list: Vec<Cross>,
    by_good: HashMap<Key, Vec<usize>>,
    by_bad: HashMap<Key, Vec<usize>>,
}

impl Crosses {
    /// The crosses of `cells` in their order, each of `shape`, each arm sewn `repeats` times.
    pub(crate) fn new(cells: &[Cell], shape: Shape, repeats: usize) -> Self {
        let crosses: Vec<Cross> = cells
            .iter()
            .map(|&c| Cross::new(c, shape, repeats.max(1)))
            .collect();
        let mut by_good: HashMap<Key, Vec<usize>> = HashMap::new();
        let mut by_bad: HashMap<Key, Vec<usize>> = HashMap::new();
        for (i, c) in crosses.iter().enumerate() {
            for p in c.good() {
                by_good.entry(p).or_default().push(i);
            }
            for p in c.bad() {
                by_bad.entry(p).or_default().push(i);
            }
        }
        Self {
            list: crosses,
            by_good,
            by_bad,
        }
    }

    fn remove(&mut self, i: usize) {
        for p in self.list[i].good() {
            if let Some(list) = self.by_good.get_mut(&p) {
                list.retain(|&k| k != i);
            }
        }
        for p in self.list[i].bad() {
            if let Some(list) = self.by_bad.get_mut(&p) {
                list.retain(|&k| k != i);
            }
        }
    }

    /// The crosses by connected region (upstream `_build_connect_subgraphs`): crosses sharing a
    /// point are one region; regions in the order of their first cross.
    pub(crate) fn regions(&self) -> Vec<Vec<usize>> {
        let n = self.list.len();
        let mut parent: Vec<usize> = (0..n).collect();
        let mut owner: HashMap<Key, usize> = HashMap::new();
        for (i, c) in self.list.iter().enumerate() {
            for p in c.connections() {
                if let Some(&k) = owner.get(&p) {
                    let (a, b) = (root(&mut parent, i), root(&mut parent, k));
                    let (low, high) = (a.min(b), a.max(b));
                    parent[high] = low;
                } else {
                    owner.insert(p, i);
                }
            }
        }
        let mut regions: Vec<Vec<usize>> = Vec::new();
        let mut index: HashMap<usize, usize> = HashMap::new();
        for i in 0..n {
            let r = root(&mut parent, i);
            let at = *index.entry(r).or_insert_with(|| {
                regions.push(Vec::new());
                regions.len() - 1
            });
            regions[at].push(i);
        }
        regions
    }

    /// The connection point of `region` nearest `point` (half-cell units; upstream `get_corner`).
    pub(crate) fn nearest_point(&self, region: &[usize], point: (f64, f64)) -> Option<Key> {
        #[allow(clippy::cast_precision_loss)] // half cells of a page
        let d = |k: Key| libm::hypot(k.0 as f64 - point.0, k.1 as f64 - point.1);
        region
            .iter()
            .flat_map(|&i| self.list[i].connections())
            .min_by(|&a, &b| d(a).total_cmp(&d(b)))
    }

    /// A start of `region` that belongs to one cross only, so the fill does not begin inside it
    /// (upstream's choice in `_build_eulerian_cycles`).
    pub(crate) fn lone_start(&self, region: &[usize]) -> Option<Key> {
        let count = |p: Key| {
            self.by_good.get(&p).map_or(0, Vec::len) + self.by_bad.get(&p).map_or(0, Vec::len)
        };
        let mut start = None;
        for &i in region {
            let [a, b] = self.list[i].good();
            start = Some(a);
            if count(a) == 1 {
                break;
            }
            start = Some(b);
            if count(b) == 1 {
                break;
            }
        }
        start
    }

    /// The cycle of `region` from `start` (upstream `_build_simple_cycles`): the first cross's
    /// cycle, then every cross met at a good point of the path spliced in where it is met, then
    /// one cross at a bad point, until every cross of the region is in.
    pub(crate) fn cycle(&mut self, region: &[usize], start: Key) -> Vec<Key> {
        let mut left = region.len();
        let first = self
            .by_good
            .get(&start)
            .into_iter()
            .chain(self.by_bad.get(&start))
            .flatten()
            .copied()
            .next();
        let Some(first) = first else {
            return Vec::new();
        };
        let mut path: VecDeque<Key> = self.list[first].cycle_from(start).into();
        self.remove(first);
        left -= 1;
        while left > 0 {
            let before = left;
            let mut next: VecDeque<Key> = VecDeque::with_capacity(path.len());
            while let Some(point) = path.pop_front() {
                next.push_back(point);
                let here: Vec<usize> = self.by_good.get(&point).cloned().unwrap_or_default();
                for cross in here {
                    for &p in self.list[cross].cycle_from(point).iter().rev() {
                        path.push_front(p);
                    }
                    self.remove(cross);
                    left -= 1;
                }
            }
            path = next;
            if left == 0 {
                break;
            }
            let mut next: VecDeque<Key> = VecDeque::with_capacity(path.len());
            while let Some(point) = path.pop_front() {
                next.push_back(point);
                let at = self.by_bad.get(&point).and_then(|l| l.first().copied());
                if let Some(cross) = at {
                    next.extend(self.list[cross].cycle_from(point));
                    next.extend(path.drain(..));
                    self.remove(cross);
                    left -= 1;
                    break;
                }
            }
            path = next;
            if left == before {
                break;
            }
        }
        path.push_front(start);
        path.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cross_from_a_good_corner_sews_both_diagonals_and_returns() {
        let c = Cross::new((0, 0), Shape::Diagonal, 1);
        let cycle = c.cycle_from(c.tr);
        assert_eq!(cycle, vec![c.centre, c.tl, c.br, c.centre, c.bl, c.tr]);
    }

    #[test]
    fn a_row_of_crosses_is_one_cycle_over_every_arm() {
        let cells: Vec<Cell> = (0..4).map(|i| (i, 0)).collect();
        let mut crosses = Crosses::new(&cells, Shape::Diagonal, 1);
        let regions = crosses.regions();
        assert_eq!(regions.len(), 1);
        let start = crosses.lone_start(&regions[0]).unwrap();
        let cycle = crosses.cycle(&regions[0], start);
        assert_eq!(cycle.first(), cycle.last());
        for i in 0..4 {
            let (x, y) = (2 * i, 0);
            let has = |a: Key, b: Key| {
                cycle
                    .windows(2)
                    .any(|w| (w[0], w[1]) == (a, b) || (w[0], w[1]) == (b, a))
            };
            assert!(has((x, y), (x + 2, y + 2)), "cross {i} has its \\ arm");
            assert!(has((x + 2, y), (x, y + 2)), "cross {i} has its / arm");
        }
    }
}
