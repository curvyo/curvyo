//! The height map's grid of cells in tiles over the work area or the stock's box
//! (`specs/0161-cnc-output` criterion 107, `adrs.md` CN44).

use std::sync::Arc;

use curvyo_document_core::Length;

use super::stock_cells::StockCells;
use crate::stock_region::StockRegion;

/// Cells per tile side.
pub const TILE: usize = 64;
/// Cells per tile.
pub(crate) const TILE_CELLS: usize = TILE * TILE;
/// The cell side in mm of [`Grid::for_area`] (the goldens' cell) and the coarsest cell of the
/// cell rule's table (`specs/aavx-cnc-3d-preview-panel` `adrs.md` PV4).
pub const BASE_CELL_MM: f64 = 0.25;
/// The most cells a grid holds (PV4, PV5: 64 MB of `f32` per map); the cell side grows until it
/// holds no more.
pub const MAX_CELLS: usize = 16_000_000;

/// The lowest Z a tool reached over a cell, in mm (0 on top of the material). An `f32` keeps
/// 0.001 mm over ±1,000 mm.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
#[repr(transparent)]
pub struct CellZ(pub(crate) f32);

impl CellZ {
    /// The top of the material, where every cell starts.
    pub const TOP: Self = Self(0.0);

    /// `mm` as a cell's Z.
    #[must_use]
    #[allow(clippy::cast_possible_truncation)] // a Z within the machine travel fits an f32
    pub fn mm(mm: f64) -> Self {
        Self(mm as f32)
    }

    /// The Z in mm.
    #[must_use]
    pub fn get(self) -> f64 {
        f64::from(self.0)
    }

    /// The Z in whole micrometres (what a golden stores).
    #[must_use]
    #[allow(clippy::cast_possible_truncation)] // invariant: within the machine travel
    pub fn um(self) -> i64 {
        (f64::from(self.0) * 1_000.0).round() as i64
    }
}

/// A box of uncut ground in work mm: its front-left and back-right corners.
pub type GroundBox = ((f64, f64), (f64, f64));

/// The cells over an extent: `cols` by `rows` cells of `cell` mm from its front-left corner
/// `origin` (work mm), X right and Y up; with a stock, material lies only on its cells.
#[derive(Debug, Clone, PartialEq)]
pub struct Grid {
    origin: (f64, f64),
    cell: f64,
    cols: usize,
    rows: usize,
    stock: Option<Arc<StockCells>>,
}

/// Cells of side `cell` over `mm`.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // invariant: a finite, positive work area
fn count(mm: f64, cell: f64) -> usize {
    ((mm / cell - 1e-9).ceil().max(1.0)) as usize
}

impl Grid {
    /// The grid over a work area of `width` by `height` mm: cells of 0.25 mm, doubled until it
    /// has at most [`MAX_CELLS`] (criterion 107).
    #[must_use]
    pub fn for_area(width: f64, height: f64) -> Self {
        let (width, height) = (width.max(BASE_CELL_MM), height.max(BASE_CELL_MM));
        let mut cell = BASE_CELL_MM;
        while count(width, cell) * count(height, cell) > MAX_CELLS {
            cell *= 2.0;
        }
        Self::over((0.0, 0.0), (width, height), cell)
    }

    /// The grid of `cell` mm cells over the extent of `width` by `height` mm whose front-left
    /// corner is `origin` (work mm): the stock's bounding box, or the work area from work zero
    /// (`specs/aavx-cnc-3d-preview-panel` `adrs.md` PV4).
    #[must_use]
    pub fn over(origin: (f64, f64), (width, height): (f64, f64), cell: f64) -> Self {
        let (width, height) = (width.max(cell), height.max(cell));
        Self {
            origin,
            cell,
            cols: count(width, cell),
            rows: count(height, cell),
            stock: None,
        }
    }

    /// The grid with material only on the cells whose centres lie inside `region` (work mm,
    /// `specs/5mrn-cnc-stock-on-canvas` `adrs.md` ST6), from Z = 0 down to −`thickness` mm
    /// (criterion 128); every other cell starts at that bottom. A cut may go `into_bed` mm below
    /// it (criterion 126) before it warns.
    #[must_use]
    pub fn with_stock(self, region: &StockRegion, thickness: Length, into_bed: Length) -> Self {
        let (thickness, into_bed) = (thickness.as_mm(), into_bed.as_mm());
        let cells = StockCells::of(&self, region, CellZ::mm(-thickness), -thickness - into_bed);
        Self {
            stock: Some(Arc::new(cells)),
            ..self
        }
    }

    /// The stock's material cells as boxes in work mm from `(x0, y0)` to `(x1, y1)` (a rectangle
    /// is one box, a turned or free outline many), `None` without a stock.
    #[must_use]
    #[allow(clippy::cast_precision_loss)] // exact: far fewer cells than 2^53
    pub fn stock_ground_mm(&self) -> Option<Vec<GroundBox>> {
        self.stock.as_ref().map(|s| {
            let x = |n: usize| self.origin.0 + n as f64 * self.cell;
            let y = |n: usize| self.origin.1 + n as f64 * self.cell;
            s.boxes()
                .into_iter()
                .map(|((c0, c1), (r0, r1))| ((x(c0), y(r0)), (x(c1), y(r1))))
                .collect()
        })
    }

    /// The stock's material cells, `None` without a stock.
    pub(crate) fn stock_cells(&self) -> Option<&StockCells> {
        self.stock.as_deref()
    }

    /// The lowest Z in mm a cut may reach: the stock's bottom minus Into the bed; `None`
    /// without a stock.
    #[must_use]
    pub fn stock_floor(&self) -> Option<f64> {
        self.stock.as_ref().map(|s| s.floor)
    }

    /// Whether cell `(col, row)` starts as material: every cell without a stock, else the
    /// stock's.
    #[must_use]
    pub fn holds_material(&self, col: usize, row: usize) -> bool {
        self.stock.as_ref().is_none_or(|s| s.holds(col, row))
    }

    /// Row `row`'s material cells as column ranges, ends exclusive: the whole row without a
    /// stock.
    #[must_use]
    pub fn material_runs(&self, row: usize) -> Vec<(usize, usize)> {
        match self.stock.as_ref() {
            None if row < self.rows => vec![(0, self.cols)],
            None => Vec::new(),
            Some(s) => s.row(row).to_vec(),
        }
    }

    /// The Z cell `i` of tile `tile` starts at: the top on material, else the stock's bottom.
    pub(crate) fn start_z(&self, tile: usize, i: usize) -> CellZ {
        let Some(stock) = self.stock.as_ref() else {
            return CellZ::TOP;
        };
        let col = (tile % self.tiles_x()) * TILE + i % TILE;
        let row = (tile / self.tiles_x()) * TILE + i / TILE;
        if stock.holds(col, row) {
            CellZ::TOP
        } else {
            stock.bottom
        }
    }

    /// The cell side in mm.
    #[must_use]
    pub const fn cell_mm(&self) -> f64 {
        self.cell
    }

    /// The front-left corner of cell `(0, 0)` in work mm.
    #[must_use]
    pub const fn origin(&self) -> (f64, f64) {
        self.origin
    }

    /// The columns.
    #[must_use]
    pub const fn cols(&self) -> usize {
        self.cols
    }

    /// The rows.
    #[must_use]
    pub const fn rows(&self) -> usize {
        self.rows
    }

    /// The tiles across.
    #[must_use]
    pub const fn tiles_x(&self) -> usize {
        self.cols.div_ceil(TILE)
    }

    /// The tiles up.
    #[must_use]
    pub const fn tiles_y(&self) -> usize {
        self.rows.div_ceil(TILE)
    }

    /// The tiles.
    #[must_use]
    pub const fn tile_count(&self) -> usize {
        self.tiles_x() * self.tiles_y()
    }

    /// The centre of cell `(col, row)` in work mm.
    #[must_use]
    #[allow(clippy::cast_precision_loss)] // exact: far fewer cells than 2^53
    pub fn centre(&self, col: usize, row: usize) -> (f64, f64) {
        (
            self.origin.0 + (col as f64 + 0.5) * self.cell,
            self.origin.1 + (row as f64 + 0.5) * self.cell,
        )
    }

    /// The cell holding the work point `(x, y)`, `None` off the grid.
    #[must_use]
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // checked to lie on the grid
    pub fn cell_at(&self, x: f64, y: f64) -> Option<(usize, usize)> {
        let (c, r) = (
            ((x - self.origin.0) / self.cell).floor(),
            ((y - self.origin.1) / self.cell).floor(),
        );
        #[allow(clippy::cast_precision_loss)] // exact: far fewer cells than 2^53
        let inside = c >= 0.0 && r >= 0.0 && c < self.cols as f64 && r < self.rows as f64;
        inside.then_some((c as usize, r as usize))
    }

    /// The columns whose centres lie within `[lo, hi]` work mm.
    pub(crate) fn cols_within(&self, lo: f64, hi: f64) -> std::ops::Range<usize> {
        self.span(lo - self.origin.0, hi - self.origin.0, self.cols)
    }

    /// The rows whose centres lie within `[lo, hi]` work mm.
    pub(crate) fn rows_within(&self, lo: f64, hi: f64) -> std::ops::Range<usize> {
        self.span(lo - self.origin.1, hi - self.origin.1, self.rows)
    }

    /// The columns or rows whose centres lie within `[lo, hi]` mm from the origin, clamped to `n`.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // clamped to the grid
    fn span(&self, lo: f64, hi: f64, n: usize) -> std::ops::Range<usize> {
        let first = ((lo / self.cell) - 0.5).ceil().max(0.0);
        let last = ((hi / self.cell) - 0.5).floor();
        #[allow(clippy::cast_precision_loss)] // exact: far fewer cells than 2^53
        let last = last.min(n as f64 - 1.0);
        if last < first {
            return 0..0;
        }
        first as usize..last as usize + 1
    }

    /// The tile and the index within it of cell `(col, row)`.
    pub(crate) const fn slot(&self, col: usize, row: usize) -> (usize, usize) {
        let tile = (row / TILE) * self.tiles_x() + col / TILE;
        (tile, (row % TILE) * TILE + col % TILE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c107_for_area_doubles_its_cell_until_the_grid_holds_sixteen_million() {
        let g = Grid::for_area(300.0, 300.0);
        assert_eq!((g.cell_mm(), g.cols(), g.rows()), (0.25, 1_200, 1_200));
        let g = Grid::for_area(1_000.0, 1_000.0);
        assert_eq!((g.cell_mm(), g.cols()), (0.25, 4_000));
        let g = Grid::for_area(2_000.0, 1_500.0);
        assert_eq!(g.cell_mm(), 0.5);
        assert!(g.cols() * g.rows() <= MAX_CELLS);
        let g = Grid::for_area(20.0, 10.1);
        assert_eq!(
            (g.cols(), g.rows(), g.tiles_x(), g.tiles_y()),
            (80, 41, 2, 1)
        );
        assert_eq!(g.cols_within(0.3, 0.9), 1..4);
        assert_eq!(g.cell_at(19.99, 0.0), Some((79, 0)));
        assert_eq!(g.cell_at(20.0, 0.0), None);
    }

    #[test]
    fn c14_a_grid_over_a_stock_box_starts_at_its_corner() {
        // `specs/aavx-cnc-3d-preview-panel` PV4: the extent is the stock's bounding box.
        let g = Grid::over((100.0, 50.0), (20.0, 10.0), 0.05);
        assert_eq!((g.cols(), g.rows(), g.origin()), (400, 200, (100.0, 50.0)));
        assert_eq!(g.cell_at(100.0, 50.0), Some((0, 0)));
        assert_eq!(g.cell_at(99.99, 50.0), None);
        assert_eq!(g.cell_at(119.99, 59.99), Some((399, 199)));
        let (x, y) = g.centre(1, 2);
        assert!((x - 100.075).abs() < 1e-9 && (y - 50.125).abs() < 1e-9);
        assert_eq!(g.cols_within(100.06, 100.2), 1..4);
        assert_eq!(g.rows_within(0.0, 50.06), 0..1);
        let square = crate::stock_region::StockRegion::from_rings(vec![vec![
            curvyo_document_core::Point::new(100.0, 50.0),
            curvyo_document_core::Point::new(120.0, 50.0),
            curvyo_document_core::Point::new(120.0, 60.0),
            curvyo_document_core::Point::new(100.0, 60.0),
        ]])
        .unwrap();
        let g = g.with_stock(
            &square,
            curvyo_document_core::Length::from_mm(2.0),
            curvyo_document_core::Length::from_mm(0.3),
        );
        assert_eq!(
            g.stock_ground_mm().unwrap(),
            [((100.0, 50.0), (120.0, 60.0))]
        );
        assert!(g.holds_material(0, 0) && g.holds_material(399, 199));
    }
}
