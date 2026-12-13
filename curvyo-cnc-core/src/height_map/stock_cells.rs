//! The cells of a stock on the height map's grid (`specs/5mrn-cnc-stock-on-canvas` `adrs.md`
//! ST6, `0161` criterion 128): a cell holds material when its centre lies inside the outline.

use super::grid::{CellZ, Grid};
use crate::stock_region::StockRegion;

/// The material cells per row as column ranges, a scanline over the cell centres of each row.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct StockCells {
    /// The first row with a span.
    first_row: usize,
    /// Per row from `first_row`, its column ranges in order.
    spans: Vec<Vec<(usize, usize)>>,
    /// The stock's bottom.
    pub(crate) bottom: CellZ,
    /// The lowest Z in mm a cut may reach.
    pub(crate) floor: f64,
}

/// The X where the row line `y` crosses each edge of `region`, with the edge's direction (+1
/// upward, −1 downward), sorted by X.
fn crossings(region: &StockRegion, y: f64) -> Vec<(f64, i32)> {
    let mut out = Vec::new();
    for ring in region.rings() {
        for (i, &a) in ring.iter().enumerate() {
            let b = ring[(i + 1) % ring.len()];
            let (up, down) = (a.y <= y && b.y > y, b.y <= y && a.y > y);
            if up || down {
                let x = a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x);
                out.push((x, if up { 1 } else { -1 }));
            }
        }
    }
    out.sort_by(|p, q| p.0.total_cmp(&q.0));
    out
}

/// The X ranges inside `region` on the row line `y` by non-zero winding (as
/// [`StockRegion::contains`]).
fn row_ranges(region: &StockRegion, y: f64) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    let mut winding = 0;
    let mut start = 0.0;
    for (x, dir) in crossings(region, y) {
        let before = winding;
        winding += dir;
        if before == 0 && winding != 0 {
            start = x;
        } else if before != 0 && winding == 0 {
            out.push((start, x));
        }
    }
    out
}

impl StockCells {
    /// The cells of `grid` whose centres lie inside `region`.
    pub(crate) fn of(grid: &Grid, region: &StockRegion, bottom: CellZ, floor: f64) -> Self {
        let (lo, hi) = region.bounds();
        let rows = grid.rows_within(lo.y, hi.y);
        let mut spans = Vec::with_capacity(rows.len());
        for row in rows.clone() {
            let y = grid.centre(0, row).1;
            let line: Vec<(usize, usize)> = row_ranges(region, y)
                .into_iter()
                .map(|(x0, x1)| grid.cols_within(x0, x1))
                .filter(|r| !r.is_empty())
                .map(|r| (r.start, r.end))
                .collect();
            spans.push(line);
        }
        Self {
            first_row: rows.start,
            spans,
            bottom,
            floor,
        }
    }

    /// Row `row`'s material column ranges, ends exclusive.
    pub(crate) fn row(&self, row: usize) -> &[(usize, usize)] {
        row.checked_sub(self.first_row)
            .and_then(|r| self.spans.get(r))
            .map_or(&[], Vec::as_slice)
    }

    /// Whether cell `(col, row)` holds material.
    pub(crate) fn holds(&self, col: usize, row: usize) -> bool {
        row.checked_sub(self.first_row)
            .and_then(|r| self.spans.get(r))
            .is_some_and(|line| line.iter().any(|&(c0, c1)| (c0..c1).contains(&col)))
    }

    /// The material cells as boxes of whole cells: rows with the same column ranges in a row
    /// merged, so a rectangle is one box. Each box is its columns and rows, ends exclusive.
    pub(crate) fn boxes(&self) -> Vec<((usize, usize), (usize, usize))> {
        let mut out: Vec<((usize, usize), (usize, usize))> = Vec::new();
        let mut open: Vec<(usize, usize, usize)> = Vec::new();
        for (r, line) in self.spans.iter().enumerate() {
            let row = self.first_row + r;
            let mut next = Vec::with_capacity(line.len());
            for &(c0, c1) in line {
                let start = open
                    .iter()
                    .find(|&&(a, b, _)| a == c0 && b == c1)
                    .map_or(row, |&(_, _, start)| start);
                next.push((c0, c1, start));
            }
            for &(a, b, start) in &open {
                if !next
                    .iter()
                    .any(|&(c0, c1, s)| c0 == a && c1 == b && s == start)
                {
                    out.push(((a, b), (start, row)));
                }
            }
            open = next;
        }
        let end = self.first_row + self.spans.len();
        out.extend(open.into_iter().map(|(a, b, start)| ((a, b), (start, end))));
        out
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]

    use super::*;
    use curvyo_document_core::Point;

    #[test]
    fn c4_a_turned_square_holds_the_cells_inside_it_and_not_its_box_corners() {
        // A diamond: a 10 mm square turned 45 degrees about (10, 10).
        let diamond = StockRegion::from_rings(vec![vec![
            Point::new(10.0, 3.0),
            Point::new(17.0, 10.0),
            Point::new(10.0, 17.0),
            Point::new(3.0, 10.0),
        ]])
        .unwrap();
        let grid = Grid::for_area(20.0, 20.0).with_stock(
            &diamond,
            curvyo_document_core::Length::from_mm(2.0),
            curvyo_document_core::Length::from_mm(0.3),
        );
        let cell = |x: f64, y: f64| grid.cell_at(x, y).unwrap();
        let holds = |x, y| {
            let (c, r) = cell(x, y);
            grid.holds_material(c, r)
        };
        assert!(holds(10.0, 10.0));
        assert!(holds(16.0, 10.0));
        assert!(!holds(4.0, 4.0), "the box's corner is off the diamond");
        assert!(!holds(18.0, 10.0));
        // The ground boxes cover exactly the material cells.
        let cells: usize = grid
            .stock_ground_mm()
            .unwrap()
            .iter()
            .map(|((x0, y0), (x1, y1))| ((x1 - x0) / 0.25 * (y1 - y0) / 0.25).round() as usize)
            .sum();
        let material = (0..grid.rows())
            .flat_map(|r| (0..grid.cols()).map(move |c| (c, r)))
            .filter(|&(c, r)| grid.holds_material(c, r))
            .count();
        assert_eq!(cells, material);
    }

    #[test]
    fn a_rectangle_is_one_ground_box() {
        let square = StockRegion::from_rings(vec![vec![
            Point::new(5.0, 5.0),
            Point::new(15.0, 5.0),
            Point::new(15.0, 15.0),
            Point::new(5.0, 15.0),
        ]])
        .unwrap();
        let grid = Grid::for_area(20.0, 20.0).with_stock(
            &square,
            curvyo_document_core::Length::from_mm(2.0),
            curvyo_document_core::Length::from_mm(0.3),
        );
        assert_eq!(
            grid.stock_ground_mm().unwrap(),
            [((5.0, 5.0), (15.0, 15.0))]
        );
    }
}
