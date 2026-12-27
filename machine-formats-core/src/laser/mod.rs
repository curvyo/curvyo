//! The laser writers: the G-code of a laser job in one dialect's spelling (`specs/bkdk-canonical-machine-interface`
//! S1-C2, S4-C1, ADR 0064, ADR g155, ADR zy8h). A dialect key names one row of the dialect table: `laser-grbl`,
//! `laser-grblhal`, `laser-smoothie`, `laser-fluidnc` and `laser-marlin`.

mod addon;
mod canonical;
mod dialects;
mod lacks;
mod numbers;
mod program;
mod writer;

pub use addon::{AirDrive, marker_line};
pub(crate) use canonical::to_laser_program_with;
pub use canonical::{AIR_PUMP_ADDON, AirWord, LaserContext, from_laser_program, to_laser_program};
pub(crate) use dialects::AnalogAir;
pub use dialects::Dialect;
pub use lacks::{CannotWrite, Lack, Need, PumpDrive, lacks};
pub use numbers::{coordinate, s_value};
pub use program::{
    BlockChange, LaserBlock, LaserMove, LaserProgram, MoveKind, SweepRun, Um, mm_of_um, run_power,
};
pub use writer::{MarkSpan, Written};

/// The prefix of the laser writer's dialect keys.
pub const KEY_PREFIX: &str = "laser-";

/// The text of `program` in `dialect`, the Air pump's flow lines written as `air` says.
///
/// # Errors
/// [`CannotWrite`] when the dialect's row lacks something the job needs (constant power, a home word, air
/// assist, outputs or the pump's drive): the writer never turns constant power into dynamic or drops a word.
pub fn write(
    program: &LaserProgram,
    dialect: Dialect,
    air: Option<&AirDrive>,
) -> Result<Written, CannotWrite> {
    let need = Need::of_program(program, air.map(PumpDrive::of_air));
    let lacking = lacks(dialect, need);
    if !lacking.is_empty() {
        return Err(CannotWrite {
            dialect: dialect.name(),
            lacks: lacking,
        });
    }
    Ok(writer::write_marked(program, dialect, air))
}
