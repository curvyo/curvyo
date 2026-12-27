//! The cutting plotter family: one job type that five writers read, each field resolved by the caller (ADR myjw, `specs/bkdk-canonical-machine-interface` S5-C2).

mod cutcutgo;
mod design_space;
mod dxf;
mod gpgl;
mod hpgl;
mod job;

pub use cutcutgo::{cutcutgo_point, write_cutcutgo};
pub use design_space::{CUT_COLOURS, write_design_space};
pub use dxf::{MAX_LAYER_CHARS, write_dxf};
pub use gpgl::{ETX, write_gpgl};
pub use hpgl::{UNITS_PER_MM, write_hpgl};
pub use job::{
    Carriage, Clamp, Cutcutgo, Force, Kind, Mm, Origin, Passes, PlotterJob, PlotterMachine,
    PlotterOperation, PlotterPath, PointUm, Size, Speed, SpeedLevel,
};
