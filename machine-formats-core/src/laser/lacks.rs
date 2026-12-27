//! What a laser job needs that a dialect's row cannot say, as facts (`specs/bkdk-canonical-machine-interface` S4-C5,
//! S4-C6); the app's words for them live in `curvyo-laser-core` (ADR g155).

use super::dialects::Dialect;
use super::program::{BlockChange, LaserProgram};

/// How the Air pump is driven, as far as a dialect's row cares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PumpDrive {
    /// An analog output of the controller (`M67 E Q`).
    Analog,
    /// A connector's add-on hook (a marker line).
    Marker,
}

/// What a job or a machine asks of the dialect.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Need {
    /// The job switches an output.
    pub outputs: bool,
    /// The Air pump the job drives.
    pub pump: Option<PumpDrive>,
    /// The job runs with air assist.
    pub air_assist: bool,
    /// `Some(true)` for constant power, `Some(false)` for dynamic power, `None` for no burn.
    pub constant_power: Option<bool>,
    /// The job homes first.
    pub homes: bool,
}

impl Need {
    /// What `program` asks of a dialect; `pump` is the drive of the machine's Air pump (none without one).
    #[must_use]
    pub fn of_program(program: &LaserProgram, pump: Option<PumpDrive>) -> Self {
        let burns = !program.moves.is_empty();
        let switches =
            |changes: &[BlockChange]| changes.iter().any(|c| matches!(c, BlockChange::Output(_)));
        Self {
            outputs: program.blocks.iter().any(|b| switches(&b.switches))
                || switches(&program.end_switches),
            pump: pump.filter(|_| program.blocks.iter().any(|b| b.flow.is_some())),
            air_assist: program.blocks.iter().any(|b| b.air),
            constant_power: burns.then_some(program.constant_power),
            homes: program.homes,
        }
    }
}

/// One thing a dialect cannot write, in the order the pick names them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lack {
    /// An output switch.
    Outputs,
    /// The Air pump.
    AirPump,
    /// Air assist.
    AirAssist,
    /// Constant power (`M3`).
    ConstantPower,
    /// Homing first.
    Home,
}

impl Lack {
    /// The lack in plain words, as the pick names it.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::Outputs => "output switches",
            Self::AirPump => "the air pump",
            Self::AirAssist => "air assist",
            Self::ConstantPower => "constant power",
            Self::Home => "homing first",
        }
    }
}

/// A job `laser::write` was given that the dialect's row cannot say: the caller should have refused it first
/// (`lacks`), so nothing is written silently differently (no constant power turned dynamic, no dropped home or air word).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{dialect} cannot write this job: {}", .lacks.iter().map(|l| l.words()).collect::<Vec<_>>().join(", "))]
pub struct CannotWrite {
    /// The controller's name.
    pub dialect: &'static str,
    /// What it cannot write, in the pick's order.
    pub lacks: Vec<Lack>,
}

impl PumpDrive {
    /// The drive an `AirDrive` of a job file stands for.
    #[must_use]
    pub const fn of_air(air: &super::AirDrive) -> Self {
        match air {
            super::AirDrive::Analog { .. } => Self::Analog,
            super::AirDrive::Marker { .. } => Self::Marker,
        }
    }
}

/// What `dialect` cannot write of `need`, in the pick's order.
#[must_use]
pub fn lacks(dialect: Dialect, need: Need) -> Vec<Lack> {
    let row = dialect.row();
    let mut out = Vec::new();
    if need.outputs && !row.takes_outputs() {
        out.push(Lack::Outputs);
    }
    let pump_lacks = match need.pump {
        None => false,
        Some(PumpDrive::Analog) => row.refuses_analog_air(),
        Some(PumpDrive::Marker) => !row.hooks,
    };
    if pump_lacks {
        out.push(Lack::AirPump);
    }
    if need.air_assist && !row.can_air() {
        out.push(Lack::AirAssist);
    }
    // Every table has the dynamic mode (a table with no beam word is dynamic by itself); a table
    // without a constant mode is refused by name when the job asks for it (S4-C6).
    if need.constant_power == Some(true) && !row.can_constant() {
        out.push(Lack::ConstantPower);
    }
    if need.homes && !row.can_home() {
        out.push(Lack::Home);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cannot_write_names_the_dialect_and_the_lacks_in_words() {
        let e = CannotWrite {
            dialect: "Marlin",
            lacks: vec![Lack::ConstantPower, Lack::Home],
        };
        assert_eq!(
            e.to_string(),
            "Marlin cannot write this job: constant power, homing first"
        );
    }

    const ALL: Need = Need {
        outputs: true,
        pump: Some(PumpDrive::Marker),
        air_assist: true,
        constant_power: Some(true),
        homes: true,
    };

    #[test]
    fn grbl_family_lacks_nothing_a_grbl_job_asks() {
        assert_eq!(lacks(Dialect::Grbl, ALL), []);
        assert_eq!(lacks(Dialect::GrblHal, ALL), []);
    }

    #[test]
    fn smoothie_names_every_lack_in_the_picks_order() {
        assert_eq!(
            lacks(Dialect::Smoothie, ALL),
            [
                Lack::Outputs,
                Lack::AirPump,
                Lack::AirAssist,
                Lack::ConstantPower,
                Lack::Home
            ]
        );
    }

    #[test]
    fn fluidnc_refuses_only_the_analog_pump_and_marlin_the_hook_and_outputs() {
        let analog = Need {
            pump: Some(PumpDrive::Analog),
            ..Need::default()
        };
        assert_eq!(lacks(Dialect::FluidNc, analog), [Lack::AirPump]);
        assert_eq!(lacks(Dialect::FluidNc, ALL), []);
        assert_eq!(lacks(Dialect::Marlin, ALL), [Lack::Outputs, Lack::AirPump]);
        assert_eq!(lacks(Dialect::Marlin, Need::default()), []);
    }

    #[test]
    fn grbl_drops_an_analog_pump_as_before() {
        let analog = Need {
            pump: Some(PumpDrive::Analog),
            ..Need::default()
        };
        assert_eq!(lacks(Dialect::Grbl, analog), []);
    }
}
