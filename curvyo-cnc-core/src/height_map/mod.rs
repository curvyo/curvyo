//! The 2.5D material simulation of a CNC job (`specs/0161-cnc-output` slice 9, `adrs.md` CN44,
//! CN45): the lowest Z each tool reached per cell of the work area.

mod build;
mod cell_rule;
mod checkpoints;
mod grid;
mod job;
mod levels;
mod map;
mod play;
mod shape;
mod stock_cells;
mod sweep;
mod walls;

pub use build::{MAX_WARNINGS, MapBuild, MapWarning, TICK_VISITS, WARN_TOLERANCE_MM, WarningKind};
pub use cell_rule::{CELLS_MM, VISIT_CAP, choose_cell, swept_mm2};
pub use checkpoints::{CHECKPOINT_VISITS, COPIES_CAP_BYTES};
pub use grid::{BASE_CELL_MM, CellZ, Grid, MAX_CELLS, TILE};
pub use job::{MapAt, MapJob, MapSegment, MapTool, segments_of};
pub use levels::{
    ATLAS_CELLS, ATLAS_TILES, FLAT_MM, FLAT_STRIDE, Levels, MAX_TRIANGLES, OFF_STOCK, atlas_cells,
    atlas_layers, atlas_texel, atlas_tile, triangles, vertex_cell, vertices_per_side,
};
pub use map::{HeightMap, Volume};
pub use play::MapPlay;
pub use shape::ToolShape;
pub use walls::{Wall, quad_drawn, quad_runs, walls};
