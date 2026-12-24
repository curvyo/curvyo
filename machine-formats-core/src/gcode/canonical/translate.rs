//! Turns a parsed canonical program into one dialect's text, with its line map, plus warnings (ADR g155,
//! ADR 3vpj decision 3, `specs/bkdk-canonical-machine-interface` S1-C10, S1-C13, S1-C14, S1-C18).

use super::parse::{Parsed, Warning};
use super::program::{Coolant, Instruction, JobMode, Program};
use super::refusal::{Reason, Refusal};
use super::to_cnc::{Unsupported, to_spindle_job};
use crate::gcode::{self as g, ChangeNumbers, Header, JobTool, Mm};
use crate::laser::{self, AirDrive, LaserContext, to_laser_program};
use crate::units::{PlateMm, ProbeFeedMmMin, Rpm, SpinUpS};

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
}

/// The dialect key a connector without a machine config uses for `family` and `mode`: the GRBL
/// family's `mill-` and `laser-` keys, `LinuxCNC`'s `mill-linuxcnc`, and none for a laser job on
/// `LinuxCNC` (spindle jobs only for now).
#[must_use]
pub const fn default_key(mode: JobMode, family: Family) -> Option<&'static str> {
    match (mode, family) {
        (JobMode::Spindle, Family::Grbl) => Some(g::Dialect::Grbl.key()),
        (JobMode::Spindle, Family::GrblHal) => Some(g::Dialect::GrblHal.key()),
        (JobMode::Spindle, Family::LinuxCnc) => Some(g::Dialect::LinuxCnc.key()),
        (JobMode::Laser, Family::Grbl) => Some(laser::Dialect::Grbl.key()),
        (JobMode::Laser, Family::GrblHal) => Some(laser::Dialect::GrblHal.key()),
        (JobMode::Laser, Family::LinuxCnc) => None,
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
}

/// The text of `parsed` in the dialect `key`, the line each output line comes from, and the
/// parser's warnings.
///
/// # Errors
/// The first [`Refusal`] in the file: a word the dialect lacks, an output the machine does not
/// map, an add-on it does not have, or what the typed writers cannot say yet.
pub fn write_dialect(parsed: &Parsed, key: &str, facts: &Facts) -> Result<Translation, Refusal> {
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
            spindle(parsed, dialect)
        }
        JobMode::Laser => {
            if key.starts_with(g::KEY_PREFIX) {
                return Err(wrong_mode(key));
            }
            let dialect = laser::Dialect::parse(key)
                .ok_or_else(|| Refusal::new(1, key, Reason::UnknownDialect(key.to_owned())))?;
            laser(parsed, dialect, facts)
        }
    }
}

/// The line of the instruction at `index` of the body.
fn line_of(parsed: &Parsed, index: usize) -> u32 {
    parsed.lines.get(index).copied().unwrap_or(1)
}

/// The canonical line an origin (instruction index + 1, or 0) names.
fn line_for(parsed: &Parsed, origin: u32) -> u32 {
    usize::try_from(origin)
        .ok()
        .and_then(|o| o.checked_sub(1))
        .map_or(0, |index| line_of(parsed, index))
}

/// The first instruction a dialect without the word cannot take: its index and refusal.
fn missing_word(parsed: &Parsed, dialect: g::Dialect) -> Option<(usize, Refusal)> {
    let key = dialect.key();
    parsed
        .program
        .body
        .iter()
        .enumerate()
        .find_map(|(index, instruction)| {
            let word = match instruction {
                Instruction::SpindleOn { reverse: true, .. } if !dialect.has_reverse() => "M4",
                Instruction::Coolant(Coolant::Mist) if !dialect.has_coolant() => "M7",
                Instruction::Coolant(Coolant::Flood) if !dialect.has_coolant() => "M8",
                Instruction::Coolant(Coolant::Off) if !dialect.has_coolant() => "M9",
                _ => return None,
            };
            let reason = Reason::NotInDialect(word.to_owned(), key.to_owned());
            Some((index, Refusal::new(line_of(parsed, index), word, reason)))
        })
}

/// The safe height of a program: where its first lift goes. A drill cycle's clear height is the
/// head's own, never this. A program with no lift, or whose first lift is at or below Z0, has
/// none the writer could return to.
fn safe_height(program: &Program) -> Result<Mm, Unsupported> {
    let lift = |instruction: &Instruction| match instruction {
        Instruction::Traverse(to) => to.z.map(|z| z.0),
        _ => None,
    };
    let (index, um) = program
        .body
        .iter()
        .enumerate()
        .find_map(|(index, i)| lift(i).map(|um| (index, um)))
        .ok_or_else(|| Unsupported::new(0, "a program without a G0 Z lift"))?;
    if um <= 0 {
        return Err(Unsupported::new(index, "a first G0 Z at or below Z0"));
    }
    #[allow(clippy::cast_precision_loss)] // invariant: micrometres far below 2^53
    Ok(Mm(um as f64 / 1000.0))
}

/// The job's tools made from its `T<n> M6` blocks: no name, the speed of the next `M3`/`M4` (the
/// last one before, when none follows).
fn tools_of(program: &Program) -> Result<Vec<(usize, JobTool)>, Unsupported> {
    let speed = |instruction: &Instruction| match instruction {
        Instruction::SpindleOn { speed, .. } => Rpm::new(u64::from(speed.0)),
        _ => None,
    };
    let mut tools: Vec<(usize, JobTool)> = Vec::new();
    for (index, instruction) in program.body.iter().enumerate() {
        let Instruction::ToolChange(t) = instruction else {
            continue;
        };
        let number = usize::from(t.0);
        if tools.iter().any(|(n, _)| *n == number) {
            continue;
        }
        let rpm = program.body[index..]
            .iter()
            .find_map(speed)
            .or_else(|| program.body[..index].iter().rev().find_map(speed))
            .ok_or_else(|| Unsupported::new(index, format!("T{number} without M3 S")))?;
        tools.push((
            number,
            JobTool {
                name: String::new(),
                description: format!("T{number}"),
                rpm,
            },
        ));
    }
    Ok(tools)
}

/// The dialect's own change as the generator's defaults write it (the kind's defaults: a manual
/// pause or `T<n> M6`, no probe).
fn change_numbers(safe: Mm) -> ChangeNumbers {
    // invariant: the defaults lie within the ranges of their units
    ChangeNumbers {
        change_height: Mm(30.0_f64.max(safe.0)),
        spin_up: SpinUpS::new(3.0).unwrap_or_else(|| unreachable!()),
        probe: false,
        plate: PlateMm::new(10.0).unwrap_or_else(|| unreachable!()),
        probe_feed: ProbeFeedMmMin::new(50.0).unwrap_or_else(|| unreachable!()),
        probe_distance: Mm(25.0),
    }
}

fn spindle(parsed: &Parsed, dialect: g::Dialect) -> Result<Translation, Refusal> {
    let program = &parsed.program;
    let refuse = |u: &Unsupported| u.refusal(line_of(parsed, u.index));
    let safe = safe_height(program).map_err(|u| refuse(&u))?;
    let missing = missing_word(parsed, dialect);
    // the first refusal in the file wins: the dialect's missing word or what the writer cannot say
    let translated = tools_of(program)
        .and_then(|tools| to_spindle_job(program, &tools, safe).map(|job| (tools, job)));
    let (tools, job) = match (translated, missing) {
        (Err(u), Some((index, r))) => return Err(if u.index < index { refuse(&u) } else { r }),
        (Err(u), None) => return Err(refuse(&u)),
        (Ok(_), Some((_, r))) => return Err(r),
        (Ok(done), None) => done,
    };
    let title = program
        .header
        .first()
        .map_or("Canonical job", String::as_str);
    let tool = tools.first().map_or_else(
        || JobTool {
            name: String::new(),
            description: "not named".to_owned(),
            rpm: job.rpm,
        },
        |(_, tool)| tool.clone(),
    );
    let header = Header {
        title,
        tool: &tool,
        safe,
        change: change_numbers(safe),
        header_lines: &[],
        footer_lines: &[],
    };
    let written = g::write(&job.program, &header, dialect, job.rpm, None);
    let line_map = written
        .line_origins
        .iter()
        .map(|&origin| line_for(parsed, origin))
        .collect();
    Ok(Translation {
        text: written.text,
        line_map,
        holds: written.holds,
        warnings: parsed.warnings.clone(),
    })
}

fn laser(parsed: &Parsed, dialect: laser::Dialect, facts: &Facts) -> Result<Translation, Refusal> {
    let context = LaserContext {
        max_power: facts.s_max,
        homes: false,
        header_lines: Vec::new(),
        footer_lines: Vec::new(),
        air_pump: facts.air.is_some(),
    };
    let typed = to_laser_program(&parsed.program, &context)
        .map_err(|u| u.refusal(line_of(parsed, u.index)))?;
    let written = laser::write(&typed, dialect, facts.air.as_ref());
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
    })
}
