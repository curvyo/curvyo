//! The closed board of the 3D view (`specs/aavx-cnc-3d-preview-panel` criteria 6, 8, `adrs.md`
//! PV3): the top is drawn over the quads whose four cells hold material, and one vertical wall
//! stands under every boundary edge of that top.
//!
//! The lattice's vertex `(col, row)` is cell `(col, row)`'s centre; quad `(c, r)` spans vertices
//! `c..=c + 1` by `r..=r + 1`. A wall's top follows its two vertices' cells (cuts lower it), its
//! bottom is the board's underside; no bottom face is drawn.

use super::grid::Grid;

/// One wall: a vertical quad under the top's boundary edge from vertex `from` to vertex `to`,
/// walked with the drawn top on its left, so the walls of one outline form closed loops.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Wall {
    /// The first vertex.
    pub from: (usize, usize),
    /// The second vertex, one lattice step from the first.
    pub to: (usize, usize),
    /// The outward direction: `(±1, 0)` or `(0, ±1)`.
    pub out: (i8, i8),
}

/// The intersection of two sorted lists of ranges.
fn intersect(a: &[(usize, usize)], b: &[(usize, usize)]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        let (lo, hi) = (a[i].0.max(b[j].0), a[i].1.min(b[j].1));
        if lo < hi {
            out.push((lo, hi));
        }
        if a[i].1 < b[j].1 {
            i += 1;
        } else {
            j += 1;
        }
    }
    out
}

/// The ranges of `a` not in `b`, both sorted.
fn minus(a: &[(usize, usize)], b: &[(usize, usize)]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for &(lo, hi) in a {
        let mut at = lo;
        for &(b0, b1) in b.iter().filter(|r| r.1 > lo && r.0 < hi) {
            if b0 > at {
                out.push((at, b0));
            }
            at = at.max(b1);
        }
        if at < hi {
            out.push((at, hi));
        }
    }
    out
}

/// Per quad row `r` (between cell rows `r` and `r + 1`), the drawn quads' column ranges, ends
/// exclusive: a quad is drawn when its four cells hold material (PV3).
#[must_use]
pub fn quad_runs(grid: &Grid) -> Vec<Vec<(usize, usize)>> {
    let mut below = grid.material_runs(0);
    (0..grid.rows().saturating_sub(1))
        .map(|r| {
            let above = grid.material_runs(r + 1);
            let both = intersect(&below, &above);
            below = above;
            both.into_iter()
                .filter(|&(a, b)| b > a + 1)
                .map(|(a, b)| (a, b - 1))
                .collect()
        })
        .collect()
}

/// Whether quad `(c, r)` of `runs` is drawn.
#[must_use]
pub fn quad_drawn(runs: &[Vec<(usize, usize)>], c: usize, r: usize) -> bool {
    runs.get(r)
        .is_some_and(|line| line.iter().any(|&(a, b)| (a..b).contains(&c)))
}

/// The walls of `grid`'s drawn top: one per boundary edge of its quads (PV3).
#[must_use]
pub fn walls(grid: &Grid) -> Vec<Wall> {
    let runs = quad_runs(grid);
    let mut out = Vec::new();
    let none = Vec::new();
    for (r, line) in runs.iter().enumerate() {
        let before = r.checked_sub(1).map_or(&none, |k| &runs[k]);
        let after = runs.get(r + 1).unwrap_or(&none);
        // The front side (vertex row r), walked toward +X.
        for (a, b) in minus(line, before) {
            out.extend((a..b).map(|c| Wall {
                from: (c, r),
                to: (c + 1, r),
                out: (0, -1),
            }));
        }
        // The back side (vertex row r + 1), walked toward −X.
        for (a, b) in minus(line, after) {
            out.extend((a..b).rev().map(|c| Wall {
                from: (c + 1, r + 1),
                to: (c, r + 1),
                out: (0, 1),
            }));
        }
        // The left and right ends of each run.
        for &(a, b) in line {
            out.push(Wall {
                from: (b, r),
                to: (b, r + 1),
                out: (1, 0),
            });
            out.push(Wall {
                from: (a, r + 1),
                to: (a, r),
                out: (-1, 0),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use std::collections::{HashMap, HashSet};

    use super::*;
    use crate::stock_region::StockRegion;
    use curvyo_document_core::Point;

    fn region(points: &[(f64, f64)]) -> StockRegion {
        StockRegion::from_rings(vec![
            points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
        ])
        .unwrap()
    }

    /// The top's boundary edges found quad by quad: an edge of a drawn quad whose neighbour
    /// across it is not drawn, as an unordered vertex pair.
    fn boundary(grid: &Grid) -> HashSet<[(usize, usize); 2]> {
        let runs = quad_runs(grid);
        let drawn = |c: Option<usize>, r: Option<usize>| match (c, r) {
            (Some(c), Some(r)) => quad_drawn(&runs, c, r),
            _ => false,
        };
        let mut out = HashSet::new();
        for r in 0..runs.len() {
            for c in 0..grid.cols() {
                if !quad_drawn(&runs, c, r) {
                    continue;
                }
                let sides = [
                    (drawn(Some(c), r.checked_sub(1)), (c, r), (c + 1, r)),
                    (drawn(Some(c), Some(r + 1)), (c, r + 1), (c + 1, r + 1)),
                    (drawn(c.checked_sub(1), Some(r)), (c, r), (c, r + 1)),
                    (drawn(Some(c + 1), Some(r)), (c + 1, r), (c + 1, r + 1)),
                ];
                for (next, a, b) in sides {
                    if !next {
                        out.insert(if a < b { [a, b] } else { [b, a] });
                    }
                }
            }
        }
        out
    }

    /// The straight walls: maximal chains of walls with one outward direction, each following
    /// the one before it.
    fn straight_walls(walls: &[Wall]) -> usize {
        let by_from: HashMap<(usize, usize), Vec<&Wall>> =
            walls.iter().fold(HashMap::new(), |mut m, w| {
                m.entry(w.from).or_default().push(w);
                m
            });
        walls
            .iter()
            .filter(|w| {
                // A wall starts a straight wall unless one of the same direction ends where it
                // starts.
                !walls.iter().any(|v| v.to == w.from && v.out == w.out)
            })
            .filter(|w| by_from.contains_key(&w.from))
            .count()
    }

    /// PV3's three checks: the walls' top edges are the top's boundary edges, edge for edge;
    /// every vertex has as many walls arriving as leaving (each wall's side edges pair with its
    /// neighbours', and the bottom loops, the same edges at the underside, are closed).
    fn assert_closed(grid: &Grid) -> Vec<Wall> {
        let walls = walls(grid);
        let tops: HashSet<[(usize, usize); 2]> = walls
            .iter()
            .map(|w| {
                if w.from < w.to {
                    [w.from, w.to]
                } else {
                    [w.to, w.from]
                }
            })
            .collect();
        assert_eq!(tops.len(), walls.len(), "no wall twice");
        assert_eq!(tops, boundary(grid), "the top's boundary is the walls' top");
        let mut degree: HashMap<(usize, usize), i32> = HashMap::new();
        for w in &walls {
            *degree.entry(w.from).or_default() += 1;
            *degree.entry(w.to).or_default() -= 1;
        }
        assert!(degree.values().all(|&d| d == 0), "every loop is closed");
        walls
    }

    #[test]
    fn c6_a_rectangle_stock_has_four_closed_walls() {
        let rect = region(&[(10.0, 10.0), (30.0, 10.0), (30.0, 25.0), (10.0, 25.0)]);
        let grid = Grid::over((10.0, 10.0), (20.0, 15.0), 0.25).with_stock(
            &rect,
            curvyo_document_core::Length::from_mm(18.0),
            curvyo_document_core::Length::from_mm(0.3),
        );
        let walls = assert_closed(&grid);
        assert_eq!(straight_walls(&walls), 4);
        // 79 x 59 quads: their perimeter in lattice steps.
        assert_eq!(walls.len(), 2 * (79 + 59));
    }

    #[test]
    fn c6_a_six_sided_outline_has_six_closed_walls() {
        // An L: 20 x 20 mm less its back-right 10 x 10 mm.
        let l = region(&[
            (0.0, 0.0),
            (20.0, 0.0),
            (20.0, 10.0),
            (10.0, 10.0),
            (10.0, 20.0),
            (0.0, 20.0),
        ]);
        let grid = Grid::over((0.0, 0.0), (20.0, 20.0), 0.5).with_stock(
            &l,
            curvyo_document_core::Length::from_mm(10.0),
            curvyo_document_core::Length::from_mm(0.3),
        );
        let walls = assert_closed(&grid);
        assert_eq!(straight_walls(&walls), 6);
    }

    #[test]
    fn c6_a_turned_outline_and_a_hole_close_too() {
        let diamond = region(&[(10.0, 3.0), (17.0, 10.0), (10.0, 17.0), (3.0, 10.0)]);
        let grid = Grid::over((3.0, 3.0), (14.0, 14.0), 0.25).with_stock(
            &diamond,
            curvyo_document_core::Length::from_mm(5.0),
            curvyo_document_core::Length::from_mm(0.3),
        );
        assert_closed(&grid);
        // A ring: the hole has its own loop, walked the other way round.
        let ring = StockRegion::from_rings(vec![
            [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)]
                .iter()
                .map(|&(x, y)| Point::new(x, y))
                .collect(),
            [(3.0, 3.0), (3.0, 7.0), (7.0, 7.0), (7.0, 3.0)]
                .iter()
                .map(|&(x, y)| Point::new(x, y))
                .collect(),
        ])
        .unwrap();
        let grid = Grid::over((0.0, 0.0), (10.0, 10.0), 0.5).with_stock(
            &ring,
            curvyo_document_core::Length::from_mm(5.0),
            curvyo_document_core::Length::from_mm(0.3),
        );
        let walls = assert_closed(&grid);
        assert_eq!(straight_walls(&walls), 8);
    }

    #[test]
    fn c8_the_slab_without_a_stock_is_closed_on_all_four_sides() {
        let grid = Grid::over((0.0, 0.0), (30.0, 20.0), 0.5);
        let walls = assert_closed(&grid);
        assert_eq!(straight_walls(&walls), 4);
        assert!(walls.iter().any(|w| w.out == (0, -1)) && walls.iter().any(|w| w.out == (0, 1)));
        assert!(walls.iter().any(|w| w.out == (1, 0)) && walls.iter().any(|w| w.out == (-1, 0)));
    }
}
