//! The 2.5D material simulation of a CNC job (`specs/0161-cnc-output` slice 9, `adrs.md` CN44,
//! CN45): the lowest Z each tool reached per cell of the work area.

mod build;
mod checkpoints;
mod grid;
mod job;
mod play;
mod shape;
mod sweep;

pub use build::{MAX_WARNINGS, MapBuild, MapWarning, TICK_VISITS, WARN_TOLERANCE_MM, WarningKind};
pub use checkpoints::{CHECKPOINT_VISITS, COPIES_CAP_BYTES};
pub use grid::{BASE_CELL_MM, CellZ, Grid, HeightMap, MAX_CELLS, TILE, Volume};
pub use job::{MapAt, MapJob, MapSegment, MapTool, segments_of};
pub use play::MapPlay;
pub use shape::ToolShape;
