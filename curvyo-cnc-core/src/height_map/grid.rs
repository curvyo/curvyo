//! The height map's grid of cells in tiles (`specs/0161-cnc-output` criterion 107, `adrs.md`
//! CN44): the lowest Z reached per cell over the work area.

use std::sync::Arc;

use super::stock_cells::StockCells;
use crate::stock_region::StockRegion;

/// Cells per tile side.
pub const TILE: usize = 64;
/// Cells per tile.
pub(crate) const TILE_CELLS: usize = TILE * TILE;
/// The finest cell side in mm.
pub const BASE_CELL_MM: f64 = 0.25;
/// The most cells a work area's grid holds; the cell side doubles until it holds no more.
pub const MAX_CELLS: usize = 4_000_000;

/// The lowest Z a tool reached over a cell, in mm (0 on top of the material). An `f32` keeps
/// 0.001 mm over ±1,000 mm.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
#[repr(transparent)]
pub struct CellZ(f32);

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

/// A volume in mm³.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
pub struct Volume(f64);

impl Volume {
    /// The volume in mm³.
    #[must_use]
    pub const fn mm3(self) -> f64 {
        self.0
    }

    /// The volume in cm³.
    #[must_use]
    pub fn cm3(self) -> f64 {
        self.0 / 1_000.0
    }
}

/// A box of uncut ground in work mm: its front-left and back-right corners.
pub type GroundBox = ((f64, f64), (f64, f64));

/// The cells over a work area: `cols` by `rows` cells of `cell` mm from work zero, X right and
/// Y up; with a stock, material lies only on its cells.
#[derive(Debug, Clone, PartialEq)]
pub struct Grid {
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
        Self {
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
    pub fn with_stock(self, region: &StockRegion, thickness: f64, into_bed: f64) -> Self {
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
            let mm = |n: usize| n as f64 * self.cell;
            s.boxes()
                .into_iter()
                .map(|((c0, c1), (r0, r1))| ((mm(c0), mm(r0)), (mm(c1), mm(r1))))
                .collect()
        })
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
            (col as f64 + 0.5) * self.cell,
            (row as f64 + 0.5) * self.cell,
        )
    }

    /// The cell holding the work point `(x, y)`, `None` off the grid.
    #[must_use]
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // checked to lie on the grid
    pub fn cell_at(&self, x: f64, y: f64) -> Option<(usize, usize)> {
        let (c, r) = ((x / self.cell).floor(), (y / self.cell).floor());
        #[allow(clippy::cast_precision_loss)] // exact: far fewer cells than 2^53
        let inside = c >= 0.0 && r >= 0.0 && c < self.cols as f64 && r < self.rows as f64;
        inside.then_some((c as usize, r as usize))
    }

    /// The columns or rows whose centres lie within `[lo, hi]` mm, clamped to `n`.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // clamped to the grid
    pub(crate) fn span(&self, lo: f64, hi: f64, n: usize) -> std::ops::Range<usize> {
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

/// One tile's cells, row by row, and the stamp of its last change.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Tile {
    pub(crate) z: Box<[CellZ]>,
    pub(crate) changed: u64,
}

impl Tile {
    /// Whether every cell holds the Z it starts at as tile `index` of `grid`.
    pub(crate) fn is_fresh(&self, grid: &Grid, index: usize) -> bool {
        self.z
            .iter()
            .enumerate()
            .all(|(i, &z)| z == grid.start_z(index, i))
    }

    /// Sets every cell to the Z it starts at as tile `index` of `grid`; a tile off the stock
    /// in part is marked changed at stamp 1.
    pub(crate) fn reset(&mut self, grid: &Grid, index: usize) {
        let mut off = false;
        for (i, z) in self.z.iter_mut().enumerate() {
            *z = grid.start_z(index, i);
            off |= *z != CellZ::TOP;
        }
        if off {
            self.changed = self.changed.max(1);
        }
    }
}

/// The lowest Z reached over each cell of a grid.
#[derive(Debug, Clone, PartialEq)]
pub struct HeightMap {
    grid: Grid,
    pub(crate) tiles: Vec<Tile>,
    /// The stamp the next change of a tile takes.
    pub(crate) stamp: u64,
}

impl HeightMap {
    /// Uncut material over `grid`: a tile that holds a cell off the stock starts changed, so
    /// a drawing draws it.
    #[must_use]
    pub fn new(grid: Grid) -> Self {
        let tile = Tile {
            z: vec![CellZ::TOP; TILE_CELLS].into_boxed_slice(),
            changed: 0,
        };
        let mut tiles = vec![tile; grid.tile_count()];
        if grid.stock.is_some() {
            for (index, tile) in tiles.iter_mut().enumerate() {
                tile.reset(&grid, index);
            }
        }
        Self {
            grid,
            tiles,
            stamp: 1,
        }
    }

    /// The grid.
    #[must_use]
    pub fn grid(&self) -> Grid {
        self.grid.clone()
    }

    /// The Z of cell `(col, row)`.
    #[must_use]
    pub fn at(&self, col: usize, row: usize) -> CellZ {
        let (tile, i) = self.grid.slot(col, row);
        self.tiles[tile].z[i]
    }

    /// The Z under the work point `(x, y)`, `None` off the work area or the stock (the depth
    /// readout).
    #[must_use]
    pub fn z_at(&self, x: f64, y: f64) -> Option<CellZ> {
        self.grid
            .cell_at(x, y)
            .filter(|&(c, r)| self.grid.holds_material(c, r))
            .map(|(c, r)| self.at(c, r))
    }

    /// Tile `index`'s cells, row by row (cells beyond the grid's edge stay at the top).
    #[must_use]
    pub fn tile(&self, index: usize) -> &[CellZ] {
        &self.tiles[index].z
    }

    /// The stamp of tile `index`'s last change; 0 while it was never cut. A drawing redraws a
    /// tile whose stamp differs from the one it drew.
    #[must_use]
    pub fn tile_stamp(&self, index: usize) -> u64 {
        self.tiles[index].changed
    }

    /// Whether `other` holds the same grid and every cell the same Z.
    #[must_use]
    pub fn same_cells(&self, other: &Self) -> bool {
        self.grid == other.grid && self.tiles.iter().zip(&other.tiles).all(|(a, b)| a.z == b.z)
    }

    /// The volume removed below the top of the material, down to the stock's bottom; a tile never
    /// cut removes nothing.
    #[must_use]
    pub fn removed(&self) -> Volume {
        let g = &self.grid;
        let mut sum = 0.0_f64;
        for (index, tile) in self.tiles.iter().enumerate() {
            if tile.changed == 0 {
                continue;
            }
            let (tx, ty) = (index % g.tiles_x(), index / g.tiles_x());
            let cols = (g.cols - tx * TILE).min(TILE);
            let rows = (g.rows - ty * TILE).min(TILE);
            match g.stock.as_ref() {
                None => {
                    for row in 0..rows {
                        let line = &tile.z[row * TILE..row * TILE + cols];
                        sum -= line.iter().map(|z| f64::from(z.0.min(0.0))).sum::<f64>();
                    }
                }
                // With a stock only its cells count, down to its bottom (criterion 128).
                Some(stock) => {
                    let bottom = stock.bottom.get();
                    let (c0, r0) = (tx * TILE, ty * TILE);
                    for row in r0..r0 + rows {
                        for col in c0..c0 + cols {
                            if stock.holds(col, row) {
                                sum -= tile.z[(row - r0) * TILE + col - c0]
                                    .get()
                                    .clamp(bottom, 0.0);
                            }
                        }
                    }
                }
            }
        }
        Volume(sum * g.cell * g.cell)
    }

    /// Lowers cell `(tile, i)` to `z` when that is lower; what it held before.
    #[inline]
    pub(crate) fn lower(&mut self, tile: usize, i: usize, z: f32) -> Option<f32> {
        let t = &mut self.tiles[tile];
        let old = t.z[i].0;
        (z < old).then(|| {
            t.z[i] = CellZ(z);
            t.changed = self.stamp;
            old
        })
    }

    /// Starts a new stamp: the tiles changed from here on take it.
    pub(crate) fn next_stamp(&mut self) {
        self.stamp += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c128_material_lies_only_on_the_stock_and_counts_down_to_its_bottom() {
        let square = crate::stock_region::StockRegion::from_rings(vec![vec![
            curvyo_document_core::Point::new(5.0, 5.0),
            curvyo_document_core::Point::new(15.0, 5.0),
            curvyo_document_core::Point::new(15.0, 15.0),
            curvyo_document_core::Point::new(5.0, 15.0),
        ]])
        .unwrap();
        let g = Grid::for_area(20.0, 20.0).with_stock(&square, 2.0, 0.3);
        let mut m = HeightMap::new(g.clone());
        assert_eq!(m.z_at(10.0, 10.0), Some(CellZ::TOP));
        assert_eq!(m.z_at(2.0, 10.0), None);
        assert_eq!(m.at(0, 0), CellZ::mm(-2.0));
        assert_eq!(m.tile_stamp(0), 1);
        assert_eq!(m.removed().mm3(), 0.0);
        // A cell of the stock cut 3 mm deep removes only the 2 mm of the stock.
        let (tile, i) = g.slot(40, 40);
        m.lower(tile, i, -3.0);
        assert!((m.removed().mm3() - 2.0 * 0.25 * 0.25).abs() < 1e-9);
        assert!(!m.tiles[0].is_fresh(&g, 0));
    }

    #[test]
    fn c107_cells_double_until_the_grid_holds_four_million() {
        let g = Grid::for_area(300.0, 300.0);
        assert_eq!((g.cell_mm(), g.cols(), g.rows()), (0.25, 1_200, 1_200));
        let g = Grid::for_area(1_000.0, 1_000.0);
        assert_eq!((g.cell_mm(), g.cols()), (0.5, 2_000));
        let g = Grid::for_area(2_000.0, 1_500.0);
        assert_eq!(g.cell_mm(), 1.0);
        assert!(g.cols() * g.rows() <= MAX_CELLS);
        let g = Grid::for_area(20.0, 10.1);
        assert_eq!(
            (g.cols(), g.rows(), g.tiles_x(), g.tiles_y()),
            (80, 41, 2, 1)
        );
        assert_eq!(g.span(0.3, 0.9, 80), 1..4);
        assert_eq!(g.cell_at(19.99, 0.0), Some((79, 0)));
        assert_eq!(g.cell_at(20.0, 0.0), None);
    }
}
