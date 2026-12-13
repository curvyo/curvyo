//! The level of detail per tile of the 3D view (`specs/0161-cnc-output` criteria 119, 121,
//! `adrs.md` CN47): one quad for a flat tile, else the cell grid at a stride, at most
//! [`MAX_TRIANGLES`] in all, and where each vertex reads its cell in the GPU atlas.

use super::grid::{Grid, TILE};
use super::map::HeightMap;

/// The most triangles the surface draws.
pub const MAX_TRIANGLES: usize = 2_000_000;
/// A tile whose cells lie within this of each other is drawn as one quad, mm.
pub const FLAT_MM: f64 = 0.01;
/// Tiles per side of one atlas layer: 2,048 cells (WebGL 2's guaranteed texture size).
pub const ATLAS_TILES: usize = 32;
/// Cells per side of one atlas layer.
pub const ATLAS_CELLS: usize = ATLAS_TILES * TILE;

/// The cell stride of one quad over a whole tile.
pub const FLAT_STRIDE: usize = TILE;

/// The triangles of a tile drawn at `stride` (1, 2, 4, ... 64; 64 is the one quad).
#[must_use]
pub const fn triangles(stride: usize) -> usize {
    let n = TILE / stride;
    2 * n * n
}

/// The vertices per side of a tile at `stride`: its cells at the stride and the first of the
/// next tile, so neighbours of one stride meet without a gap.
#[must_use]
pub const fn vertices_per_side(stride: usize) -> usize {
    TILE / stride + 1
}

/// The cell that vertex `index` of tile `tile` at `stride` reads (row by row from the tile's
/// front-left corner), clamped to the grid's last column and row. The shader does the same.
#[must_use]
pub fn vertex_cell(grid: &Grid, tile: usize, stride: usize, index: usize) -> (usize, usize) {
    let side = vertices_per_side(stride);
    let (i, j) = (index % side, index / side);
    let (tx, ty) = (tile % grid.tiles_x(), tile / grid.tiles_x());
    let col = tx * TILE + i * stride;
    let row = ty * TILE + j * stride;
    let last_col = grid.cols() - 1;
    let last_row = grid.rows() - 1;
    (
        if col < last_col { col } else { last_col },
        if row < last_row { row } else { last_row },
    )
}

/// The atlas value of a cell off the stock: the 3D view draws no top over a quad that reads one
/// (`specs/aavx-cnc-3d-preview-panel` `adrs.md` PV3).
pub const OFF_STOCK: f32 = 1.0e9;

/// Tile `tile`'s cells as the atlas holds them, row by row: each cell's Z in mm, [`OFF_STOCK`]
/// for a cell off the stock (cells beyond the grid's edge as the map holds them).
#[must_use]
pub fn atlas_cells(map: &HeightMap, tile: usize) -> Vec<f32> {
    let grid = map.grid();
    #[allow(clippy::cast_possible_truncation)] // a cell's Z is an f32 already
    let mut out: Vec<f32> = map.tile(tile).iter().map(|z| z.get() as f32).collect();
    if grid.stock_floor().is_none() {
        return out;
    }
    let (tx, ty) = (tile % grid.tiles_x(), tile / grid.tiles_x());
    let (c0, r0) = (tx * TILE, ty * TILE);
    for row in 0..TILE.min(grid.rows().saturating_sub(r0)) {
        let line = &mut out[row * TILE..(row + 1) * TILE];
        let mut at = 0;
        for (a, b) in grid.material_runs(r0 + row) {
            let (a, b) = (a.clamp(c0, c0 + TILE) - c0, b.clamp(c0, c0 + TILE) - c0);
            line[at..a.max(at)].fill(OFF_STOCK);
            at = at.max(b);
        }
        line[at..].fill(OFF_STOCK);
    }
    out
}

/// The atlas layers a grid's tiles take.
#[must_use]
pub fn atlas_layers(grid: &Grid) -> usize {
    grid.tile_count().div_ceil(ATLAS_TILES * ATLAS_TILES)
}

/// Where tile `tile`'s cells start in the atlas: its layer and the texel of its first cell.
#[must_use]
pub const fn atlas_tile(tile: usize) -> (usize, usize, usize) {
    let per_layer = ATLAS_TILES * ATLAS_TILES;
    let slot = tile % per_layer;
    (
        tile / per_layer,
        (slot % ATLAS_TILES) * TILE,
        (slot / ATLAS_TILES) * TILE,
    )
}

/// The atlas layer and texel holding cell `(col, row)`.
#[must_use]
pub fn atlas_texel(grid: &Grid, col: usize, row: usize) -> (usize, usize, usize) {
    let tile = (row / TILE) * grid.tiles_x() + col / TILE;
    let (layer, x, y) = atlas_tile(tile);
    (layer, x + col % TILE, y + row % TILE)
}

/// Each tile's stride, kept up to date with a map's changes.
#[derive(Debug, Clone, PartialEq)]
pub struct Levels {
    grid: Grid,
    /// Per tile, the stamp its range was read at.
    stamps: Vec<u64>,
    /// Per tile, the spread of the cells its vertices read, mm.
    ranges: Vec<f32>,
    strides: Vec<usize>,
}

impl Levels {
    /// The levels of `map`, every range read.
    #[must_use]
    pub fn new(map: &HeightMap) -> Self {
        let mut levels = Self::new_unread(map.grid());
        levels.update(map);
        levels
    }

    /// Levels over `grid` that have read nothing: the next [`Levels::update`] reads every tile.
    #[must_use]
    pub fn new_unread(grid: Grid) -> Self {
        let n = grid.tile_count();
        Self {
            grid,
            stamps: vec![u64::MAX; n],
            ranges: vec![0.0; n],
            strides: vec![FLAT_STRIDE; n],
        }
    }

    /// Reads the tiles of `map` changed since the last call, and every tile whose vertices read
    /// one of them (the tile to its left, below and diagonally), and chooses the strides again.
    /// The changed tiles, in order: the ones to upload.
    pub fn update(&mut self, map: &HeightMap) -> Vec<usize> {
        let g = self.grid.clone();
        let changed: Vec<usize> = (0..g.tile_count())
            .filter(|&t| map.tile_stamp(t) != self.stamps[t])
            .collect();
        if changed.is_empty() {
            return changed;
        }
        let mut reread = vec![false; g.tile_count()];
        for &t in &changed {
            self.stamps[t] = map.tile_stamp(t);
            let (tx, ty) = (t % g.tiles_x(), t / g.tiles_x());
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                if tx >= dx && ty >= dy {
                    reread[(ty - dy) * g.tiles_x() + tx - dx] = true;
                }
            }
        }
        for (t, _) in reread.iter().enumerate().filter(|(_, r)| **r) {
            self.ranges[t] = tile_range(map, t);
        }
        self.choose();
        changed
    }

    /// Strides so the surface stays within [`MAX_TRIANGLES`]: flat tiles one quad, the others
    /// full; while over the bound, the calmest tiles of the finest stride coarsen first.
    fn choose(&mut self) {
        let mut busy: Vec<usize> = Vec::new();
        for (t, &range) in self.ranges.iter().enumerate() {
            if f64::from(range) <= FLAT_MM {
                self.strides[t] = FLAT_STRIDE;
            } else {
                self.strides[t] = 1;
                busy.push(t);
            }
        }
        busy.sort_by(|&a, &b| self.ranges[a].total_cmp(&self.ranges[b]).then(a.cmp(&b)));
        let mut total: usize = self.strides.iter().map(|&s| triangles(s)).sum();
        let mut stride = 1;
        while total > MAX_TRIANGLES && stride < FLAT_STRIDE / 2 {
            for &t in &busy {
                if total <= MAX_TRIANGLES {
                    break;
                }
                if self.strides[t] == stride {
                    total -= triangles(stride) - triangles(stride * 2);
                    self.strides[t] = stride * 2;
                }
            }
            stride *= 2;
        }
    }

    /// Tile `tile`'s stride.
    #[must_use]
    pub fn stride(&self, tile: usize) -> usize {
        self.strides[tile]
    }

    /// The triangles of the whole surface.
    #[must_use]
    pub fn triangles(&self) -> usize {
        self.strides.iter().map(|&s| triangles(s)).sum()
    }

    /// The grid.
    #[must_use]
    pub fn grid(&self) -> Grid {
        self.grid.clone()
    }
}

/// The spread (highest minus lowest) of the cells tile `tile`'s full-grid vertices read.
fn tile_range(map: &HeightMap, tile: usize) -> f32 {
    let g = map.grid();
    let side = vertices_per_side(1);
    let (tx, ty) = (tile % g.tiles_x(), tile / g.tiles_x());
    let touched = |t: Option<usize>| t.is_some_and(|t| map.tile_stamp(t) != 0);
    let right = (tx + 1 < g.tiles_x()).then_some(tile + 1);
    let up = (ty + 1 < g.tiles_y()).then_some(tile + g.tiles_x());
    let corner = right.and(up).map(|u| u + 1);
    if !touched(Some(tile)) && !touched(right) && !touched(up) && !touched(corner) {
        return 0.0;
    }
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for index in 0..side * side {
        let (col, row) = vertex_cell(&g, tile, 1, index);
        let z = map.at(col, row).get();
        lo = lo.min(z);
        hi = hi.max(z);
    }
    #[allow(clippy::cast_possible_truncation)] // a spread within the machine travel
    let spread = (hi - lo) as f32;
    spread
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::height_map::ToolShape;
    use crate::height_map::{MapAt, MapBuild};
    use crate::height_map::{MapJob, MapPlay, MapSegment, MapTool, TICK_VISITS};
    use crate::work::WorkPoint;
    use std::sync::Arc;

    fn map_of(grid: Grid, segments: Vec<MapSegment>) -> HeightMap {
        let tool = MapTool {
            shape: ToolShape::Flat { r: 1.5 },
            step_down: None,
        };
        let job = MapJob::new(grid, vec![tool], segments);
        let mut build = MapBuild::new(Arc::new(job));
        while !build.step(TICK_VISITS) {}
        build.map().clone()
    }

    fn cut(from: (f64, f64), to: (f64, f64), z: f64) -> MapSegment {
        MapSegment {
            from: WorkPoint::mm(from.0, from.1, z),
            to: WorkPoint::mm(to.0, to.1, z),
            rapid: false,
            tool: 0,
            move_index: 0,
            operation: 0,
            drilled: false,
        }
    }

    #[test]
    fn c119_vertices_read_one_cell_each_and_neighbours_share_their_edge() {
        let g = Grid::for_area(40.0, 20.1); // 160 x 81 cells, 3 x 2 tiles
        assert_eq!((g.tiles_x(), g.tiles_y()), (3, 2));
        // Tile 1's first vertex reads the cell after tile 0's last full column.
        assert_eq!(vertex_cell(&g, 1, 1, 0), (64, 0));
        assert_eq!(
            vertex_cell(&g, 0, 1, 64),
            (64, 0),
            "tile 0's last vertex is tile 1's first"
        );
        // Row two of tile 4 (tx 1, ty 1) at stride 2.
        let side = vertices_per_side(2);
        assert_eq!(vertex_cell(&g, 4, 2, side * 2 + 3), (64 + 6, 64 + 4));
        // The last tile's vertices beyond the grid read its last column and row.
        let last = vertices_per_side(1) * vertices_per_side(1) - 1;
        assert_eq!(vertex_cell(&g, 5, 1, last), (159, 80));
        // One quad: the four corners.
        assert_eq!(vertices_per_side(FLAT_STRIDE), 2);
        assert_eq!(vertex_cell(&g, 0, FLAT_STRIDE, 3), (64, 64));
        // Every vertex of every stride reads a cell on the grid.
        for stride in [1, 2, 4, 8, 16, 32, 64] {
            let side = vertices_per_side(stride);
            for tile in 0..g.tile_count() {
                for index in 0..side * side {
                    let (c, r) = vertex_cell(&g, tile, stride, index);
                    assert!(c < g.cols() && r < g.rows());
                }
            }
        }
    }

    #[test]
    fn c119_the_atlas_holds_each_cell_once() {
        let g = Grid::for_area(300.0, 300.0); // 1,200 cells: 19 x 19 tiles
        assert_eq!(atlas_layers(&g), 1);
        assert_eq!(atlas_texel(&g, 0, 0), (0, 0, 0));
        assert_eq!(atlas_texel(&g, 65, 1), (0, 65, 1));
        // Tile 32 (tx 13, ty 1) is slot 32: the atlas's second row of tiles.
        let (c, r) = (13 * 64 + 5, 64 + 7);
        assert_eq!(atlas_texel(&g, c, r), (0, 5, 64 + 7));
        let mut seen = std::collections::HashSet::new();
        for row in (0..g.rows()).step_by(7) {
            for col in (0..g.cols()).step_by(5) {
                let texel = atlas_texel(&g, col, row);
                assert!(texel.1 < ATLAS_CELLS && texel.2 < ATLAS_CELLS);
                assert!(seen.insert(texel));
            }
        }
        // A grid of more than 1,024 tiles takes more layers: 313 x 13 tiles take four.
        let long = Grid::for_area(5_000.0, 200.0);
        assert!(long.tile_count() > 3 * 1_024);
        assert_eq!(atlas_layers(&long), 4);
        assert_eq!(atlas_tile(1_024), (1, 0, 0));
    }

    #[test]
    fn c6_the_atlas_marks_the_cells_off_the_stock() {
        let diamond = crate::stock_region::StockRegion::from_rings(vec![vec![
            curvyo_document_core::Point::new(10.0, 3.0),
            curvyo_document_core::Point::new(17.0, 10.0),
            curvyo_document_core::Point::new(10.0, 17.0),
            curvyo_document_core::Point::new(3.0, 10.0),
        ]])
        .unwrap();
        let g = Grid::for_area(20.0, 20.0).with_stock(
            &diamond,
            curvyo_document_core::Length::from_mm(2.0),
            curvyo_document_core::Length::from_mm(0.3),
        );
        let map = HeightMap::new(g.clone());
        let cells = atlas_cells(&map, 0);
        for row in 0..TILE {
            for col in 0..TILE {
                let want = if g.holds_material(col, row) {
                    0.0
                } else {
                    OFF_STOCK
                };
                assert_eq!(cells[row * TILE + col], want, "({col}, {row})");
            }
        }
        // Without a stock the atlas holds the map as it is.
        let plain = HeightMap::new(Grid::for_area(20.0, 20.0));
        assert!(atlas_cells(&plain, 0).iter().all(|&z| z == 0.0));
    }

    #[test]
    fn c119_flat_tiles_are_one_quad_cut_tiles_the_full_grid() {
        let g = Grid::for_area(64.0, 32.0); // 256 x 128 cells, 4 x 2 tiles
        let map = map_of(g, vec![cut((4.0, 4.0), (10.0, 4.0), -1.0)]);
        let levels = Levels::new(&map);
        assert_eq!(levels.stride(0), 1, "the cut tile");
        for t in 1..8 {
            assert_eq!(levels.stride(t), FLAT_STRIDE, "tile {t}");
        }
        assert_eq!(levels.triangles(), triangles(1) + 7 * 2);
        // A tile cut uniformly within 0.01 mm across all its vertices' cells is one quad.
        let deep = map_of(
            Grid::for_area(16.0, 16.0),
            (0..40)
                .map(|k| {
                    cut(
                        (-2.0, f64::from(k) * 0.5 - 2.0),
                        (18.0, f64::from(k) * 0.5 - 2.0),
                        -2.0,
                    )
                })
                .collect(),
        );
        assert_eq!(Levels::new(&deep).stride(0), FLAT_STRIDE);
    }

    #[test]
    fn c119_a_busy_map_stays_within_two_million_triangles() {
        // 300 x 300 mm: 361 tiles; a groove through every tile row makes all of them busy.
        let g = Grid::for_area(300.0, 300.0);
        let segments = (0..19 * 3)
            .map(|k| {
                let y = f64::from(k) * 16.0 / 3.0 + 2.0;
                cut((0.0, y), (300.0, y), -1.0)
            })
            .collect();
        let map = map_of(g.clone(), segments);
        let levels = Levels::new(&map);
        assert!(361 * triangles(1) > MAX_TRIANGLES);
        assert!(
            levels.triangles() <= MAX_TRIANGLES,
            "{}",
            levels.triangles()
        );
        // Only as coarse as needed: the strides are 1 and 2.
        let strides: std::collections::BTreeSet<usize> =
            (0..g.tile_count()).map(|t| levels.stride(t)).collect();
        assert!(strides.iter().all(|&s| s <= 2), "{strides:?}");
        assert!(levels.triangles() > MAX_TRIANGLES - triangles(1));
    }

    #[test]
    fn c119_play_reports_only_the_changed_tiles_and_their_neighbours_rechoose() {
        let g = Grid::for_area(64.0, 32.0); // 4 x 2 tiles
        let tool = MapTool {
            shape: ToolShape::Flat { r: 1.5 },
            step_down: None,
        };
        let job = MapJob::new(
            g.clone(),
            vec![tool],
            vec![
                cut((4.0, 4.0), (10.0, 4.0), -1.0),
                cut((36.0, 20.0), (40.0, 20.0), -1.0),
            ],
        );
        let mut build = MapBuild::new(Arc::new(job));
        while !build.step(TICK_VISITS) {}
        let mut play = MapPlay::new(g.clone());
        play.go_to(
            &build,
            MapAt {
                segment: 1,
                fraction: 0.0,
            },
        );
        let mut levels = Levels::new(play.map());
        assert!(levels.update(play.map()).is_empty(), "nothing new");
        play.go_to(
            &build,
            MapAt {
                segment: 2,
                fraction: 0.0,
            },
        );
        // The second cut lies in tile (2, 1) = 6; a sweep from a checkpoint may stamp tile 0 again.
        let changed = levels.update(play.map());
        assert!(
            changed.contains(&6) && changed.iter().all(|t| [0, 6].contains(t)),
            "{changed:?}"
        );
        assert_eq!(levels.stride(6), 1);
        assert_eq!(levels, Levels::new(play.map()), "as read afresh");
        // A scrub back restores tile 6 and flattens it again.
        play.go_to(
            &build,
            MapAt {
                segment: 1,
                fraction: 0.0,
            },
        );
        let changed = levels.update(play.map());
        assert!(
            changed.contains(&6) && changed.iter().all(|t| [0, 6].contains(t)),
            "{changed:?}"
        );
        assert_eq!(levels.stride(6), FLAT_STRIDE);
    }
}
