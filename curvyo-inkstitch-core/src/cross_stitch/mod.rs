// SPDX-License-Identifier: GPL-3.0-or-later
// Ported from Ink/Stitch `lib/stitches/cross_stitch.py` (`cross_stitch`, `_grid_rotate`,
// `_grid_unrotate`, `even_cross_stitch`, `_cycles_to_stitches`) and
// `lib/stitches/cross_stitch_half.py` (`half_cross_stitch`, `cross_stitch_multiple`,
// `_lines_to_stitches`; https://github.com/inkstitch/inkstitch); Copyright (c) 2025, 2026 Authors
// (see git history); changed for Curvyo (see `NOTICE.md`).

//! The cross stitch fill (`specs/0160-embroidery` criterion 150, `adrs.md` EM50): the cells of a
//! square grid from a fixed origin that an area covers, each sewn as a cross; full and upright
//! crosses as one cycle per connected region, half crosses as diagonal rows joined by travel.

mod cells;
mod cycles;

use kurbo::{Point, Vec2};

use crate::running_stitch::bean_stitch;
use crate::tatami_fill::{Shape, TravelEnds, drawn_rows_travel, per_polygon};
use crate::{Angle, Mm};

use cells::{Cell, covered_cells};
use cycles::{Crosses, Key, Shape as CrossShape};

/// How each cell is sewn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossMethod {
    /// Both diagonals (upstream `simple_cross`).
    Full,
    /// One diagonal, from the lower left to the upper right corner (upstream `half_cross` turned
    /// to "/", the method's name, Proposal).
    Half,
    /// A horizontal and a vertical arm through the edge midpoints (upstream `upright_cross`).
    Upright,
}

/// The numbers of a cross stitch fill.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossStitch {
    /// The side of the grid's squares.
    pub cell: Mm,
    /// The grid's turn about its origin.
    pub angle: Angle,
    /// The share of a cell, in percent, the area must cover for the cell to be sewn.
    pub coverage: f64,
    /// How each cell is sewn.
    pub method: CrossMethod,
    /// How many times each arm is sewn (upstream's thread count: twice this for full and upright
    /// crosses, a bean stitch of `repeats - 1` for half crosses).
    pub repeats: u8,
    /// The grid's origin in mm (upstream `canvas_grid_origin` on): neighbouring areas share it.
    pub origin: Point,
}

/// The grid's frame: page mm to grid mm (origin at 0, axes along the grid) and back.
#[derive(Clone, Copy)]
struct Frame {
    origin: Point,
    cos: f64,
    sin: f64,
}

impl Frame {
    fn new(c: &CrossStitch) -> Self {
        let a = c.angle.radians();
        Self {
            origin: c.origin,
            cos: libm::cos(a),
            sin: libm::sin(a),
        }
    }

    fn to_grid(self, p: Point) -> Point {
        let d = p - self.origin;
        Point::new(
            d.x * self.cos + d.y * self.sin,
            -d.x * self.sin + d.y * self.cos,
        )
    }

    fn to_page(self, p: Point) -> Point {
        self.origin
            + Vec2::new(
                p.x * self.cos - p.y * self.sin,
                p.x * self.sin + p.y * self.cos,
            )
    }
}

/// The cross stitch fill of the even-odd area of `rings` (page mm): one needle point list per
/// connected region of full or upright crosses, sewn from the region's cycle (upstream
/// `even_cross_stitch`), or per polygon of half crosses joined by travel. The first region is the
/// one nearest `ends.start`, which the needle starts from.
#[must_use]
pub fn cross_stitch(rings: &[Vec<Point>], c: &CrossStitch, ends: TravelEnds) -> Vec<Vec<Point>> {
    let frame = Frame::new(c);
    let cell = c.cell.get().max(0.1);
    let grid: Vec<Vec<Point>> = rings
        .iter()
        .map(|r| r.iter().map(|&p| frame.to_grid(p)).collect())
        .collect();
    let cells = covered_cells(&grid, cell, c.coverage);
    let start = ends.start.map(|p| frame.to_grid(p));
    let runs = match c.method {
        CrossMethod::Half => half_crosses(
            &cells,
            cell,
            c.repeats,
            (start, ends.end.map(|p| frame.to_grid(p))),
        ),
        CrossMethod::Full => even_crosses(&cells, cell, CrossShape::Diagonal, c.repeats, start),
        CrossMethod::Upright => even_crosses(&cells, cell, CrossShape::Upright, c.repeats, start),
    };
    runs.into_iter()
        .map(|run| run.into_iter().map(|p| frame.to_page(p)).collect())
        .collect()
}

/// The point of `key` in grid mm.
#[allow(clippy::cast_precision_loss)] // half cells of a page
fn point_of(key: Key, cell: f64) -> Point {
    Point::new(key.0 as f64 * cell / 2.0, key.1 as f64 * cell / 2.0)
}

/// Full or upright crosses: one cycle per connected region (upstream `even_cross_stitch` and
/// `_cycles_to_stitches`), the region nearest `start` first and begun at its point nearest it.
fn even_crosses(
    cells: &[Cell],
    cell: f64,
    shape: CrossShape,
    repeats: u8,
    start: Option<Point>,
) -> Vec<Vec<Point>> {
    let mut crosses = Crosses::new(cells, shape, usize::from(repeats.max(1)));
    let mut regions = crosses.regions();
    let half = |p: Point| (p.x * 2.0 / cell, p.y * 2.0 / cell);
    let mut first_start = None;
    if let Some(start) = start {
        let nearest = regions
            .iter()
            .enumerate()
            .filter_map(|(i, r)| crosses.nearest_point(r, half(start)).map(|k| (i, k)))
            .min_by(|a, b| {
                let d = |k: Key| point_of(k, cell).distance(start);
                d(a.1).total_cmp(&d(b.1))
            });
        if let Some((i, k)) = nearest {
            regions.swap(0, i);
            first_start = Some(k);
        }
    }
    let mut out = Vec::new();
    for (n, region) in regions.iter().enumerate() {
        let begin = if n == 0 { first_start } else { None };
        let Some(begin) = begin.or_else(|| crosses.lone_start(region)) else {
            continue;
        };
        let cycle = crosses.cycle(region, begin);
        let mut run: Vec<Point> = Vec::with_capacity(cycle.len());
        for key in cycle {
            let p = point_of(key, cell);
            if run.last() != Some(&p) {
                run.push(p);
            }
        }
        if run.len() >= 2 {
            out.push(run);
        }
    }
    out
}

/// Half crosses (upstream `half_cross_stitch`): the "/" diagonals of neighbouring cells merged
/// into rows, each row a bean stitch of `repeats - 1`, the rows of each polygon of the cells
/// joined by travel along its outline without underpath, from `ends.0` and the last toward
/// `ends.1`.
fn half_crosses(
    cells: &[Cell],
    cell: f64,
    repeats: u8,
    ends: (Option<Point>, Option<Point>),
) -> Vec<Vec<Point>> {
    use std::collections::HashSet;
    if cells.is_empty() {
        return Vec::new();
    }
    let set: HashSet<Cell> = cells.iter().copied().collect();
    let mut rows: Vec<Vec<Point>> = Vec::new();
    for &(i, j) in cells {
        if set.contains(&(i - 1, j + 1)) {
            continue;
        }
        let mut row = vec![point_of((2 * i, 2 * j + 2), cell)];
        let mut k = 0;
        while set.contains(&(i + k, j - k)) {
            row.push(point_of((2 * (i + k) + 2, 2 * (j - k)), cell));
            k += 1;
        }
        let beans = repeats.max(1) - 1;
        rows.push(if beans > 0 {
            bean_stitch(&row, beans)
        } else {
            row
        });
    }
    #[allow(clippy::cast_precision_loss)] // a page's cells
    let boxes: Vec<(Point, Point)> = cells
        .iter()
        .map(|&(i, j)| {
            (
                Point::new(i as f64 * cell, j as f64 * cell),
                Point::new((i + 1) as f64 * cell, (j + 1) as f64 * cell),
            )
        })
        .collect();
    let outline: Vec<Vec<Point>> = crate::clip::union_of_boxes(&boxes)
        .into_iter()
        .flat_map(|p| std::iter::once(p.exterior).chain(p.holes))
        .collect();
    let running = Mm::saturating(cell * std::f64::consts::SQRT_2);
    let ends = TravelEnds {
        start: ends.0,
        end: ends.1,
    };
    per_polygon(&outline, ends, &mut |shape: &Shape, ends| {
        let mine: Vec<Vec<Point>> = rows
            .iter()
            .filter(|r| r.len() >= 2 && shape.contains(r[0].midpoint(r[1])))
            .cloned()
            .collect();
        drawn_rows_travel(
            shape,
            &mine,
            ends,
            running,
            (-std::f64::consts::FRAC_PI_4, false),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(side: f64) -> Vec<Point> {
        vec![
            Point::new(0.0, 0.0),
            Point::new(side, 0.0),
            Point::new(side, side),
            Point::new(0.0, side),
        ]
    }

    fn numbers(method: CrossMethod) -> CrossStitch {
        CrossStitch {
            cell: Mm::new(3.0).unwrap(),
            angle: Angle::from_degrees(0.0).unwrap(),
            coverage: 50.0,
            method,
            repeats: 1,
            origin: Point::ORIGIN,
        }
    }

    fn on_grid(p: Point, step: f64) -> bool {
        let near = |v: f64| (v / step - (v / step).round()).abs() * step < 0.1;
        near(p.x) && near(p.y)
    }

    #[test]
    fn a_square_on_the_grid_sews_every_arm_of_its_hundred_crosses() {
        // Criterion 150: 100 X's, 200 arms, every needle point on the grid (corners, and the
        // centres the needle passes through, upstream's travel under the arms).
        let runs = cross_stitch(
            &[square(30.0)],
            &numbers(CrossMethod::Full),
            TravelEnds::default(),
        );
        assert_eq!(runs.len(), 1, "one region, one cycle");
        let run = &runs[0];
        assert!(run.iter().all(|&p| on_grid(p, 1.5)));
        let has = |a: Point, b: Point| {
            run.windows(2).any(|w| {
                (w[0].distance(a) < 1e-9 && w[1].distance(b) < 1e-9)
                    || (w[0].distance(b) < 1e-9 && w[1].distance(a) < 1e-9)
            })
        };
        let mut arms = 0;
        for i in 0..10 {
            for j in 0..10 {
                let (x, y) = (f64::from(i) * 3.0, f64::from(j) * 3.0);
                arms += usize::from(has(Point::new(x, y), Point::new(x + 3.0, y + 3.0)));
                arms += usize::from(has(Point::new(x + 3.0, y), Point::new(x, y + 3.0)));
            }
        }
        assert_eq!(arms, 200);
    }

    #[test]
    fn half_crosses_sew_one_diagonal_per_cell() {
        let runs = cross_stitch(
            &[square(9.0)],
            &numbers(CrossMethod::Half),
            TravelEnds::default(),
        );
        assert!(!runs.is_empty(), "something is sewn");
        let all: Vec<Point> = runs.concat();
        for i in 0..3 {
            for j in 0..3 {
                let (x, y) = (f64::from(i) * 3.0, f64::from(j) * 3.0);
                let a = Point::new(x, y + 3.0);
                let b = Point::new(x + 3.0, y);
                assert!(
                    all.windows(2).any(|w| {
                        (w[0].distance(a) < 1e-6 && w[1].distance(b) < 1e-6)
                            || (w[0].distance(b) < 1e-6 && w[1].distance(a) < 1e-6)
                    }),
                    "cell {i} {j}"
                );
            }
        }
    }

    #[test]
    fn a_turned_grid_keeps_its_points_on_the_turned_grid() {
        let mut c = numbers(CrossMethod::Upright);
        c.angle = Angle::from_degrees(30.0).unwrap();
        let runs = cross_stitch(&[square(30.0)], &c, TravelEnds::default());
        let frame = Frame::new(&c);
        assert!(!runs.is_empty(), "something is sewn");
        assert!(
            runs.iter()
                .flatten()
                .all(|&p| on_grid(frame.to_grid(p), 1.5))
        );
    }
}
