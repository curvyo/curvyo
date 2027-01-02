//! What a laser dialect cannot write of a job or a machine, in the words Export, Send and the Output pick
//! share (`specs/bkdk-canonical-machine-interface` S4-C5, S4-C6, `ux-notes.md` 9.5): one place, so Export and Send agree.

use machine_formats_core::laser::{Lack, Need, PumpDrive, lacks};

use crate::job_moves::{Job, MoveKind};
use crate::job_write::dialect;
use crate::machine_profile::{OutputFormat, ProfileValues};
use crate::machine_profile_addons::{Drive, air_pump};

/// The drive of the machine's Air pump as the dialect rows read it.
fn pump_drive(values: &ProfileValues) -> Option<PumpDrive> {
    air_pump(&values.addons).map(|pump| match pump.drive {
        Drive::Controller => PumpDrive::Analog,
        Drive::Hook => PumpDrive::Marker,
    })
}

/// What `format` cannot write of a machine of `values`, in the pick's order; nothing for GRBL and grblHAL.
/// `outputs` is whether the machine's connector holds outputs (a moved machine, slice 2).
#[must_use]
pub fn format_lacks(values: &ProfileValues, format: OutputFormat, outputs: bool) -> Vec<Lack> {
    let need = Need {
        outputs,
        pump: pump_drive(values),
        air_assist: values.air_assist,
        constant_power: Some(!values.laser_mode),
        homes: false,
    };
    lacks(dialect(format), need)
}

/// What `job` asks of a dialect: [`Need::of_program`] of its program, read from the job itself. The
/// views ask after every edit, and the program of a large picture takes longer to build than a frame has.
fn need_of(job: &Job) -> Need {
    // a move of no block is written only as a travel, as `program_of` keeps it
    let writes_moves = job
        .moves
        .iter()
        .any(|m| m.kind == MoveKind::Travel || m.block < job.blocks.len());
    Need {
        // an operation's outputs are switched by the connector's words, never by the job's program
        outputs: false,
        pump: pump_drive(&job.machine).filter(|_| job.blocks.iter().any(|b| b.flow.is_some())),
        air_assist: job.blocks.iter().any(|b| b.air),
        constant_power: writes_moves.then_some(!job.machine.laser_mode),
        homes: job.start.homes(),
    }
}

/// The sentences of what the dialect of `job`'s machine cannot write of `job`, in the pick's order;
/// empty for GRBL, grblHAL and a job that needs nothing the dialect lacks.
#[must_use]
pub fn job_refusals(job: &Job) -> Vec<String> {
    let format = job.machine.output_format;
    let dialect = dialect(format);
    lacks(dialect, need_of(job))
        .into_iter()
        .map(|lack| sentence(lack, dialect.name()))
        .collect()
}

/// The sentence of `lack`, the controller's name first ("Smoothieware takes no air pump yet").
fn sentence(lack: Lack, name: &str) -> String {
    match lack {
        Lack::Outputs => format!("{name} takes no outputs yet"),
        Lack::AirPump => format!("{name} takes no air pump yet"),
        Lack::AirAssist => format!("{name} has no air assist word yet"),
        Lack::ConstantPower => format!("{name} has no constant power mode (Laser mode off)"),
        Lack::Home => format!("{name} cannot home from a job yet"),
    }
}

/// The sentence of `lack` in `format`'s dialect.
#[must_use]
pub fn lack_sentence(format: OutputFormat, lack: Lack) -> String {
    sentence(lack, dialect(format).name())
}

/// The short form of the pick row's second line ("no air pump yet").
#[must_use]
pub const fn lack_short(lack: Lack) -> &'static str {
    match lack {
        Lack::Outputs => "no outputs yet",
        Lack::AirPump => "no air pump yet",
        Lack::AirAssist => "no air assist yet",
        Lack::ConstantPower => "no constant power",
        Lack::Home => "no homing yet",
    }
}

/// The maximum `S` the dialect of `format` states itself ("1" or "255"); `None` for the rows whose
/// maximum is the controller's or the profile's.
#[must_use]
pub fn stated_max(format: OutputFormat) -> Option<u16> {
    dialect(format).stated_max()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::machine_profile::MachineProfile;

    #[test]
    fn grbl_and_grblhal_lack_nothing_whatever_the_machine_has() {
        let mut values = MachineProfile::generic_laser().values;
        values.laser_mode = false;
        values.air_assist = true;
        for format in [OutputFormat::Grbl, OutputFormat::GrblHal] {
            assert_eq!(format_lacks(&values, format, true), []);
        }
    }

    #[test]
    fn smoothie_lacks_air_assist_and_constant_power_in_the_picks_order() {
        let mut values = MachineProfile::generic_laser().values;
        values.laser_mode = false;
        values.air_assist = true;
        assert_eq!(
            format_lacks(&values, OutputFormat::Smoothie, false),
            [Lack::AirAssist, Lack::ConstantPower]
        );
        assert_eq!(
            lack_sentence(OutputFormat::Smoothie, Lack::AirAssist),
            "Smoothieware has no air assist word yet"
        );
        assert_eq!(format_lacks(&values, OutputFormat::Marlin, false), []);
    }

    #[test]
    fn the_stated_maximum_is_the_tables_own() {
        assert_eq!(stated_max(OutputFormat::Smoothie), Some(1));
        assert_eq!(stated_max(OutputFormat::Marlin), Some(255));
        assert_eq!(stated_max(OutputFormat::FluidNc), None);
        assert_eq!(stated_max(OutputFormat::Grbl), None);
    }
}
