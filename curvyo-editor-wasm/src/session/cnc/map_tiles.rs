//! The height map drawn under the Toolpath view (`specs/0161-cnc-output` criterion 106,
//! `ux-notes.md` 24.2): each tile's cut cells as row runs of one ramp step in page mm, read at a
//! power-of-2 stride so a drawn cell is at least one device pixel (`specs/aavx-cnc-3d-preview-panel`
//! PV7), held per tile and redrawn only when the tile or the stride changed.

use std::cell::RefCell;

use curvyo_cnc_core::height_map::{CellZ, HeightMap, TILE};
use curvyo_document_core::Point;
use curvyo_render_core::{DrawList, RgbaColor, Vertex};

/// `--toolbar-bg`: uncut material.
pub(in crate::session) const UNCUT: RgbaColor = RgbaColor::opaque(0xDC, 0xDC, 0xE0);
/// `--depth-shallow`: the shallowest cut.
const SHALLOW: [u8; 3] = [0xBC, 0xBC, 0xC0];
/// `--depth-deep`: the deepest cell of the finished job.
const DEEP: [u8; 3] = [0x83, 0x83, 0x87];
/// The steps of the ramp.
const STEPS: f64 = 32.0;
/// A cell lowered by less than this is drawn as uncut, in mm.
const CUT_MM: f64 = 0.000_5;

/// What the held tiles were drawn for: the map's source, the page corner and height, the
/// deepest cell.
#[derive(Debug, Clone, Copy, PartialEq)]
struct TileKey {
    source: usize,
    stride: usize,
    origin: (u64, u64),
    height: u64,
    deepest: u64,
}

/// What the tiles were drawn for, and per tile its stamp and list.
type Drawn = (Option<TileKey>, Vec<(u64, DrawList)>);

/// The tiles as last drawn.
#[derive(Debug, Default)]
pub(in crate::session) struct MapTiles(RefCell<Drawn>);

/// The ramp colour of step `k` of [`STEPS`].
fn step_colour(k: u32) -> RgbaColor {
    let f = f64::from(k) / STEPS;
    let mix = |a: u8, b: u8| {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        // invariant: a mix of two bytes stays a byte
        let v = (f64::from(a) + (f64::from(b) - f64::from(a)) * f).round() as u8;
        v
    };
    RgbaColor::opaque(
        mix(SHALLOW[0], DEEP[0]),
        mix(SHALLOW[1], DEEP[1]),
        mix(SHALLOW[2], DEEP[2]),
    )
}

/// The ramp step of a cell at `z` with the deepest cell at `deepest` (< 0); `None` uncut.
fn step_of(z: CellZ, deepest: f64) -> Option<u32> {
    let z = z.get();
    if z > -CUT_MM {
        return None;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    // invariant: clamped to 0..=STEPS
    let k = ((z / deepest).clamp(0.0, 1.0) * STEPS).round() as u32;
    Some(k)
}

/// Pushes the rectangle `x0..x1` by `y0..y1` (page mm) in `colour`.
fn quad(list: &mut DrawList, (x0, x1): (f64, f64), (y0, y1): (f64, f64), color: RgbaColor) {
    let v = |x, y| Vertex {
        position: Point::new(x, y),
        color,
    };
    list.triangles.extend_from_slice(&[
        v(x0, y0),
        v(x1, y0),
        v(x1, y1),
        v(x0, y0),
        v(x1, y1),
        v(x0, y1),
    ]);
}

/// The power-of-2 cell stride (1 to a tile) at which a cell of `cell` mm is at least one device
/// pixel at `device_px_per_mm` (PV7).
pub(in crate::session) fn stride_for(cell: f64, device_px_per_mm: f64) -> usize {
    let mut stride = 1;
    #[allow(clippy::cast_precision_loss)] // at most a tile
    while stride < TILE && cell * stride as f64 * device_px_per_mm < 1.0 {
        stride *= 2;
    }
    stride
}

/// Tile `index` of `map` drawn at `stride`: its cut cells' row runs of one step, page mm from the
/// page's corner `origin` on a page `height` high (work Y up, page Y down); each run reads every
/// `stride`-th cell of every `stride`-th row.
fn draw_tile(
    map: &HeightMap,
    index: usize,
    (origin, height): (Point, f64),
    deepest: f64,
    stride: usize,
) -> DrawList {
    let mut list = DrawList::default();
    let grid = map.grid();
    let cells = map.tile(index);
    let (tx, ty) = (index % grid.tiles_x(), index / grid.tiles_x());
    let cols = (grid.cols() - tx * TILE).min(TILE);
    let rows = (grid.rows() - ty * TILE).min(TILE);
    let side = grid.cell_mm();
    let (gx, gy) = grid.origin();
    #[allow(clippy::cast_precision_loss)] // exact: far fewer cells than 2^53
    let at = |n: usize| n as f64 * side;
    let right = gx + at(grid.cols());
    let top = gy + at(grid.rows());
    for row in (0..rows).step_by(stride) {
        let line = &cells[row * TILE..row * TILE + cols];
        let r = ty * TILE + row;
        let y0 = origin.y + height - (gy + at(r + stride)).min(top).min(height);
        let y1 = origin.y + height - (gy + at(r));
        let mut c = 0;
        // Off the stock the work area stays plain (`specs/0161-cnc-output` UX 26.3).
        let step = |c: usize| {
            grid.holds_material(tx * TILE + c, r)
                .then(|| step_of(line[c], deepest))
                .flatten()
        };
        while c < cols {
            let Some(k) = step(c) else {
                c += stride;
                continue;
            };
            let start = c;
            while c < cols && step(c) == Some(k) {
                c += stride;
            }
            let x0 = origin.x + gx + at(tx * TILE + start);
            let x1 = origin.x + (gx + at(tx * TILE + c)).min(right);
            quad(&mut list, (x0, x1), (y0, y1), step_colour(k));
        }
    }
    list
}

impl MapTiles {
    /// Appends `map` (source `source`, deepest cell `deepest`) to `list` over the work area of
    /// `size` mm at page corner `origin`, seen at `device_px_per_mm`: the uncut ground, then every
    /// tile, a tile redrawn only when it or the stride changed.
    pub(in crate::session) fn append(
        &self,
        map: &HeightMap,
        source: usize,
        deepest: CellZ,
        (origin, size, device_px_per_mm): (Point, (f64, f64), f64),
        list: &mut DrawList,
    ) {
        let (width, height) = size;
        // The uncut ground: the work area, with a stock only its cells, along a turned or free
        // outline too (criterion 128, `specs/5mrn-cnc-stock-on-canvas` criterion 6).
        let ground = map
            .grid()
            .stock_ground_mm()
            .unwrap_or_else(|| vec![((0.0, 0.0), (width, height))]);
        for ((x0, y0), (x1, y1)) in ground {
            quad(
                list,
                (origin.x + x0, origin.x + x1.min(width)),
                (origin.y + height - y1.min(height), origin.y + height - y0),
                UNCUT,
            );
        }
        let deepest = deepest.get().min(-CUT_MM);
        let stride = stride_for(map.grid().cell_mm(), device_px_per_mm);
        let key = TileKey {
            source,
            stride,
            origin: (origin.x.to_bits(), origin.y.to_bits()),
            height: height.to_bits(),
            deepest: deepest.to_bits(),
        };
        let mut held = self.0.borrow_mut();
        let (held_key, tiles) = &mut *held;
        let count = map.grid().tile_count();
        if *held_key != Some(key) || tiles.len() != count {
            *held_key = Some(key);
            *tiles = vec![(u64::MAX, DrawList::default()); count];
        }
        let total: usize = tiles.iter().map(|(_, l)| l.triangles.len()).sum();
        list.triangles.reserve(total);
        for (index, (stamp, tile)) in tiles.iter_mut().enumerate() {
            let now = map.tile_stamp(index);
            if *stamp != now {
                *stamp = now;
                *tile = if now == 0 {
                    DrawList::default()
                } else {
                    draw_tile(map, index, (origin, height), deepest, stride)
                };
            }
            list.triangles.extend_from_slice(&tile.triangles);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ramp_runs_from_shallow_to_deep() {
        assert_eq!(step_colour(0), RgbaColor::opaque(0xBC, 0xBC, 0xC0));
        assert_eq!(step_colour(32), RgbaColor::opaque(0x83, 0x83, 0x87));
        assert_eq!(step_of(CellZ::mm(-0.0001), -3.0), None);
        assert_eq!(step_of(CellZ::mm(-3.0), -3.0), Some(32));
        assert_eq!(step_of(CellZ::mm(-1.5), -3.0), Some(16));
    }

    #[test]
    fn c15_the_2d_map_reads_cells_at_a_stride_of_at_least_a_device_pixel() {
        // `specs/aavx-cnc-3d-preview-panel` PV7: 0.05 mm cells at 4 device px per mm are a fifth
        // of a pixel; every fourth cell is 0.8, every eighth 1.6 px.
        assert_eq!(stride_for(0.05, 4.0), 8);
        assert_eq!(stride_for(0.05, 20.0), 1);
        assert_eq!(stride_for(0.25, 4.0), 1);
        assert_eq!(stride_for(0.05, 0.001), TILE);
    }
}
