//! The laser writers: the GRBL-spelled G-code of a laser job (`specs/bkdk-canonical-machine-interface`
//! S1-C2, ADR 0064, ADR g155). A dialect key names one writer: `laser-grbl` and `laser-grblhal`.

mod addon;
mod canonical;
mod grbl;
mod program;

pub use addon::{AirDrive, marker_line};
pub(crate) use canonical::to_laser_program_with;
pub use canonical::{AIR_PUMP_ADDON, AirWord, LaserContext, from_laser_program, to_laser_program};
pub use grbl::{MarkSpan, Written, coordinate, s_value, write_grbl, write_grbl_marked};
pub use program::{
    BlockChange, LaserBlock, LaserMove, LaserProgram, MoveKind, SweepRun, Um, mm_of_um, run_power,
};

/// The prefix of the laser writer's dialect keys.
pub const KEY_PREFIX: &str = "laser-";

/// The laser dialects the writer spells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Dialect {
    /// GRBL 1.1.
    Grbl,
    /// grblHAL.
    GrblHal,
}

impl Dialect {
    /// Every dialect.
    pub const ALL: [Self; 2] = [Self::Grbl, Self::GrblHal];

    /// Whether the controller reads `M62` to `M68` with pin numbers: grblHAL only (S2-C4).
    #[must_use]
    pub const fn pin_outputs(self) -> bool {
        matches!(self, Self::GrblHal)
    }

    /// The key that names this dialect's writer: `laser-grbl`, `laser-grblhal`.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Grbl => "laser-grbl",
            Self::GrblHal => "laser-grblhal",
        }
    }

    /// The dialect a key names; `None` for a key this crate's writers do not know.
    #[must_use]
    pub fn parse(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|dialect| dialect.key() == key)
    }
}

/// The text of `program` in `dialect`, the Air pump's flow lines written as `air` says.
#[must_use]
pub fn write(program: &LaserProgram, dialect: Dialect, air: Option<&AirDrive>) -> Written {
    match dialect {
        Dialect::Grbl | Dialect::GrblHal => write_grbl_marked(program, air),
    }
}
