//! Turns a parsed canonical program into one dialect's text, with its line map, plus warnings (ADR g155,
//! ADR 3vpj decision 3, `specs/bkdk-canonical-machine-interface` S1-C10, S1-C13, S1-C14, S1-C18).

use super::outputs::{HookUse, Route, resolve};
use super::parse::{Parsed, Warning};
use super::program::JobMode;
use super::refusal::{Reason, Refusal};
use super::row_refusal;
use super::setup::Setup;
use super::spindle::spindle;
use crate::gcode::{self as g, AirChoice, OutputEntry, OutputTarget};
use crate::laser::{self, AirDrive, AnalogAir, LaserContext, to_laser_program_with};

/// What the controller reports and the machine has, as the translation needs it. A connector
/// passes the controller's own `$30` as `s_max`; [`Facts::default`] is the 1000 of a test or a
/// spindle job, which never reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facts {
    /// The controller's `S` maximum (`$30`): a laser's per mille is scaled to it.
    pub s_max: u16,
    /// How the air pump's flow is written, `None` for a machine without a pump.
    pub air: Option<AirDrive>,
}

impl Default for Facts {
    fn default() -> Self {
        Self {
            s_max: 1000,
            air: None,
        }
    }
}

/// The controller families a connector knows a default dialect for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// GRBL 1.1.
    Grbl,
    /// grblHAL.
    GrblHal,
    /// `LinuxCNC`.
    LinuxCnc,
    /// Smoothieware.
    Smoothie,
    /// Duet / `RepRapFirmware` in CNC mode.
    Duet,
}

/// The dialect key a connector without a machine config uses for `family` and `mode`: the GRBL
/// family's `mill-` and `laser-` keys, `mill-linuxcnc`, `mill-smoothie` and `mill-duet`, `laser-smoothie`, and
/// none for a laser job on `LinuxCNC` or a Duet (spindle jobs only for now).
#[must_use]
pub const fn default_key(mode: JobMode, family: Family) -> Option<&'static str> {
    match (mode, family) {
        (JobMode::Spindle, Family::Grbl) => Some(g::Dialect::Grbl.key()),
        (JobMode::Spindle, Family::GrblHal) => Some(g::Dialect::GrblHal.key()),
        (JobMode::Spindle, Family::LinuxCnc) => Some(g::Dialect::LinuxCnc.key()),
        (JobMode::Laser, Family::Grbl) => Some(laser::Dialect::Grbl.key()),
        (JobMode::Laser, Family::GrblHal) => Some(laser::Dialect::GrblHal.key()),
        (JobMode::Spindle, Family::Smoothie) => Some(g::Dialect::Smoothie.key()),
        (JobMode::Spindle, Family::Duet) => Some(g::Dialect::Duet.key()),
        (JobMode::Laser, Family::Smoothie) => Some(laser::Dialect::Smoothie.key()),
        (JobMode::Laser, Family::LinuxCnc | Family::Duet) => None,
    }
}

/// A translated job.
#[derive(Debug, Clone, PartialEq)]
pub struct Translation {
    /// The dialect text.
    pub text: String,
    /// Per output line, the canonical line of the block it came from, or 0 for a line the
    /// translator added (ADR 3vpj decision 5). The lines of one canned cycle, one change or one
    /// merged raster line name one block.
    pub line_map: Vec<u32>,
    /// The holds of a spindle job's manual changes in file order, empty for a laser job.
    pub holds: Vec<g::WrittenHold>,
    /// The words read and dropped by the parser, with their lines.
    pub warnings: Vec<Warning>,
    /// The hooks the job calls, in file order: what a connector checks against its add-ons.
    pub hooks: Vec<HookUse>,
}

/// [`write_dialect`] with the machine config and the job's tool table (`specs/bkdk` S1b-C9 to
/// S1b-C11): the section of the job's mode gives the header and footer lines, the tool-change
/// description or the changer, the manual pause's probe and a laser's air; a `setup` with no
/// config writes what [`write_dialect`] writes. The caller picks `key` (the section's, or the
/// kind's default).
///
/// # Errors
/// As [`write_dialect`], and what the section cannot write for this job: a changer the dialect
/// cannot use, a tool with no pocket, a plate on the workpiece with no touch point.
pub fn write_dialect(
    parsed: &Parsed,
    key: &str,
    facts: &Facts,
    setup: &Setup<'_>,
) -> Result<Translation, Refusal> {
    let program = &parsed.program;
    let wrong_mode =
        |key: &str| Refusal::new(1, key, Reason::DialectMode(key.to_owned(), program.mode));
    match program.mode {
        JobMode::Spindle => {
            if key.starts_with(laser::KEY_PREFIX) {
                return Err(wrong_mode(key));
            }
            let dialect = g::Dialect::parse(key)
                .ok_or_else(|| Refusal::new(1, key, Reason::UnknownDialect(key.to_owned())))?;
            spindle(parsed, dialect, setup)
        }
        JobMode::Laser => {
            if key.starts_with(g::KEY_PREFIX) {
                return Err(wrong_mode(key));
            }
            let dialect = laser::Dialect::parse(key)
                .ok_or_else(|| Refusal::new(1, key, Reason::UnknownDialect(key.to_owned())))?;
            laser(parsed, dialect, facts, setup)
        }
    }
}

/// The line of the instruction at `index` of the body.
pub(super) fn line_of(parsed: &Parsed, index: usize) -> u32 {
    parsed.lines.get(index).copied().unwrap_or(1)
}

/// The canonical line an origin (instruction index + 1, or 0) names.
pub(super) fn line_for(parsed: &Parsed, origin: u32) -> u32 {
    usize::try_from(origin)
        .ok()
        .and_then(|o| o.checked_sub(1))
        .map_or(0, |index| line_of(parsed, index))
}

/// How the section's air choice is written on `dialect`: `None` for no pump, and for an analog
/// output on a dialect that has none (`laser-grbl` never writes `M67`, the translator note of
/// 2026-12-25); a marker add-on takes percent steps, as an export's does. An `output` choice is
/// the pin or the hook of the config's entry (S2-C8).
fn air_of(
    dialect: laser::Dialect,
    choice: &AirChoice,
    outputs: &[OutputEntry],
) -> Option<AirDrive> {
    match choice {
        AirChoice::None => None,
        AirChoice::Output { output, .. } => {
            let entry = outputs.iter().find(|e| e.output == *output)?;
            match &entry.target {
                OutputTarget::Hook { id, .. } => Some(AirDrive::Marker {
                    id: id.as_str().to_owned(),
                    flow_capable: true,
                }),
                OutputTarget::Pin { number } => dialect.pin_outputs().then(|| AirDrive::Analog {
                    output: number.get(),
                }),
            }
        }
        AirChoice::Analog { output, .. } => match dialect.row().analog_air {
            AnalogAir::Write | AnalogAir::Refuse => Some(AirDrive::Analog {
                output: output.get(),
            }),
            AnalogAir::Drop => None,
        },
        AirChoice::Marker { hook, .. } => Some(AirDrive::Marker {
            id: hook.as_str().to_owned(),
            flow_capable: true,
        }),
    }
}

fn laser(
    parsed: &Parsed,
    dialect: laser::Dialect,
    facts: &Facts,
    setup: &Setup<'_>,
) -> Result<Translation, Refusal> {
    let section = setup.laser();
    let outputs = setup.config.map_or(&[][..], |c| c.outputs.as_slice());
    let air = section.map_or_else(
        || facts.air.clone(),
        |section| air_of(dialect, &section.air, outputs),
    );
    let context = LaserContext {
        max_power: facts.s_max,
        header_lines: section.map(|s| s.header.clone()).unwrap_or_default(),
        footer_lines: section.map(|s| s.footer.clone()).unwrap_or_default(),
        air_pump: air.is_some(),
    };
    let route = Route {
        mode: parsed.program.mode,
        key: dialect.key(),
        pins: dialect.pin_outputs(),
        outputs,
        air_output: section.and_then(|s| match s.air {
            AirChoice::Output { output, .. } => Some(output),
            _ => None,
        }),
        air: air.as_ref(),
    };
    let resolved = resolve(parsed, &route);
    let typed = resolved
        .first(to_laser_program_with(&parsed.program, &context, &resolved))
        .map_err(|u| u.refusal(line_of(parsed, u.index)));
    // the row's own refusal wins a tie and an earlier line: it names the dialect
    let typed = match (row_refusal::first(parsed, dialect, air.as_ref()), typed) {
        (Some(row), Err(other)) if other.line < row.line => return Err(other),
        (Some(row), _) => return Err(row),
        (None, typed) => typed?,
    };
    // the callers' refusals above come first; this one only guards a job the row lacks something for
    let written = laser::write(&typed, dialect, air.as_ref())
        .map_err(|e| Refusal::new(1, "", Reason::DialectCannot(e.to_string())))?;
    // invariant: the writer writes ASCII
    let text = String::from_utf8_lossy(&written.bytes).into_owned();
    let mut line_map = vec![0; text.matches('\n').count()];
    for (span, origin) in written.spans.iter().zip(&typed.origins) {
        let block = line_for(parsed, *origin);
        for line in &mut line_map[span[0] as usize..span[1] as usize] {
            *line = block;
        }
    }
    Ok(Translation {
        text,
        line_map,
        holds: Vec::new(),
        warnings: parsed.warnings.clone(),
        hooks: resolved.hooks,
    })
}
