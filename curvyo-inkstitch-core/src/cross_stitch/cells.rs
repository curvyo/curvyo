// SPDX-License-Identifier: GPL-3.0-or-later
// Ported from Ink/Stitch `lib/stitches/utils/cross_stitch.py` (`CrossGeometries._setup_geometry`,
// `_setup_crosses`, `add_cross`; https://github.com/inkstitch/inkstitch); Copyright (c) 2026
// Authors (see git history); changed for Curvyo (see `NOTICE.md`).

//! The cells of a cross stitch grid that an area covers: the grid's squares from the origin, each
//! taken when its covered share reaches the coverage.

use kurbo::Point;

use crate::clip::{area_in_columns, intersect};

/// A cell of the grid by its column and row: its square runs from `(i, j)` to `(i + 1, j + 1)`
/// cells from the origin.
pub(crate) type Cell = (i64, i64);

/// The cells of the grid of side `cell` (from 0, 0) whose share inside the even-odd area of
/// `rings` reaches `coverage` percent (upstream adds 0.0001 to the share), row by row, each row
/// left to right. The area is cut to each row strip once, then per cell (`adrs.md` EM50).
pub(crate) fn covered_cells(rings: &[Vec<Point>], cell: f64, coverage: f64) -> Vec<Cell> {
    let points = || rings.iter().flatten();
    let (Some(min_x), Some(max_x), Some(min_y), Some(max_y)) = (
        points().map(|p| p.x).reduce(f64::min),
        points().map(|p| p.x).reduce(f64::max),
        points().map(|p| p.y).reduce(f64::min),
        points().map(|p| p.y).reduce(f64::max),
    ) else {
        return Vec::new();
    };
    #[allow(clippy::cast_possible_truncation)] // a page's cells
    let index = |v: f64| (v / cell).floor() as i64;
    let full = cell * cell;
    let mut out = Vec::new();
    for j in index(min_y)..=index(max_y) {
        #[allow(clippy::cast_precision_loss)] // a page's cells
        let (y0, y1) = (j as f64 * cell, (j + 1) as f64 * cell);
        let strip = [
            Point::new(min_x - 1.0, y0),
            Point::new(max_x + 1.0, y0),
            Point::new(max_x + 1.0, y1),
            Point::new(min_x - 1.0, y1),
        ];
        let parts = intersect(rings, &strip);
        if parts.is_empty() {
            continue;
        }
        let spans: Vec<(f64, f64)> = parts
            .iter()
            .map(|p| {
                let xs = p.exterior.iter().map(|q| q.x);
                (
                    xs.clone().fold(f64::INFINITY, f64::min),
                    xs.fold(f64::NEG_INFINITY, f64::max),
                )
            })
            .collect();
        for i in index(min_x)..=index(max_x) {
            #[allow(clippy::cast_precision_loss)] // a page's cells
            let (x0, x1) = (i as f64 * cell, (i + 1) as f64 * cell);
            let area: f64 = parts
                .iter()
                .zip(&spans)
                .filter(|(_, s)| s.1 > x0 && s.0 < x1)
                .map(|(p, _)| area_in_columns(p, x0, x1))
                .sum();
            if area > 0.0 && area / full * 100.0 + 0.0001 >= coverage {
                out.push((i, j));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f64, y: f64, w: f64, h: f64) -> Vec<Point> {
        vec![
            Point::new(x, y),
            Point::new(x + w, y),
            Point::new(x + w, y + h),
            Point::new(x, y + h),
        ]
    }

    #[test]
    fn a_square_on_the_grid_covers_its_cells() {
        assert_eq!(
            covered_cells(&[rect(0.0, 0.0, 30.0, 30.0)], 3.0, 50.0).len(),
            100
        );
    }

    #[test]
    fn a_cell_half_inside_is_sewn_at_50_percent_and_not_at_51() {
        // Criterion 150: the area ends half way through the last column of cells.
        let area = [rect(0.0, 0.0, 4.5, 3.0)];
        assert_eq!(covered_cells(&area, 3.0, 50.0), vec![(0, 0), (1, 0)]);
        assert_eq!(covered_cells(&area, 3.0, 51.0), vec![(0, 0)]);
    }
}
