//! The lowest Z a tool reached per cell of a grid, tile by tile (`specs/0161-cnc-output`
//! criterion 107, `adrs.md` CN44).

use super::grid::{CellZ, Grid, TILE, TILE_CELLS};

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
        if grid.stock_cells().is_some() {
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
            let cols = (g.cols() - tx * TILE).min(TILE);
            let rows = (g.rows() - ty * TILE).min(TILE);
            match g.stock_cells() {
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
        Volume(sum * g.cell_mm() * g.cell_mm())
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
        let g = Grid::for_area(20.0, 20.0).with_stock(
            &square,
            curvyo_document_core::Length::from_mm(2.0),
            curvyo_document_core::Length::from_mm(0.3),
        );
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
}
