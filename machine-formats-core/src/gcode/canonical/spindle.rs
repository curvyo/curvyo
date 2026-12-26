//! Translates a canonical spindle job to one mill dialect, written with the config's lines, its
//! change description or changer, plus the job's tool table (ADR 3vpj decision 3, ADR x7wr
//! decision 5, `specs/bkdk-canonical-machine-interface` S1-C10, S1b-C9, S1b-C10).

use super::parse::Parsed;
use super::plan::{PlanError, plan};
use super::program::{Coolant, Instruction, Program};
use super::refusal::{Reason, Refusal};
use super::setup::Setup;
use super::to_cnc::{Unsupported, to_spindle_job};
use super::translate::{Translation, line_for, line_of};
use crate::gcode::{self as g, ChangeNumbers, Header, JobTool, Mm, PauseProbe};
use crate::units::Rpm;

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

/// The job's tools made from its `T<n> M6` blocks: named by the job's tool table (`T<n>` for a
/// tool it does not list), the speed of the next `M3`/`M4` (the last one before, when none
/// follows).
fn tools_of(program: &Program, setup: &Setup<'_>) -> Result<Vec<(usize, JobTool)>, Unsupported> {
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
        let entry = setup.tool(number);
        tools.push((
            number,
            JobTool {
                name: entry.and_then(|e| e.name.clone()).unwrap_or_default(),
                description: entry
                    .and_then(|e| e.description.clone())
                    .unwrap_or_else(|| format!("T{number}")),
                rpm,
            },
        ));
    }
    Ok(tools)
}

/// The values of the dialect's own change: the section's probe fields, and the kind's defaults
/// for what the config does not hold (the change height and the spin-up stay the profile's).
fn change_numbers(safe: Mm, probe: PauseProbe) -> ChangeNumbers {
    use crate::units::SpinUpS;
    ChangeNumbers {
        change_height: Mm(crate::gcode::DEFAULT_CHANGE_HEIGHT_MM.max(safe.0)),
        // invariant: the default lies within the unit's range
        spin_up: SpinUpS::new(crate::gcode::DEFAULT_SPIN_UP_S).unwrap_or_else(|| unreachable!()),
        probe: probe.on,
        plate: probe.plate_mm,
        probe_feed: probe.feed_mm_min,
        probe_distance: Mm(probe.distance_mm.get()),
    }
}

/// The refusal of a plan that cannot be made: on the line of the change that needs it.
fn plan_refusal(parsed: &Parsed, runs: &[g::ToolRun], origins: &[u32], e: PlanError) -> Refusal {
    let run = e
        .run
        .filter(|i| *i < runs.len())
        .or((!runs.is_empty()).then_some(0));
    let line = run
        .and_then(|i| origins.get(i))
        .map_or(1, |origin| line_for(parsed, *origin));
    let word = run.map_or(String::new(), |i| format!("T{} M6", runs[i].number));
    Refusal::new(line, word, Reason::Config(e.text))
}

pub(super) fn spindle(
    parsed: &Parsed,
    dialect: g::Dialect,
    setup: &Setup<'_>,
) -> Result<Translation, Refusal> {
    let program = &parsed.program;
    let refuse = |u: &Unsupported| u.refusal(line_of(parsed, u.index));
    let safe = safe_height(program).map_err(|u| refuse(&u))?;
    let missing = missing_word(parsed, dialect);
    // the first refusal in the file wins: the dialect's missing word or what the writer cannot say
    let translated = tools_of(program, setup)
        .and_then(|tools| to_spindle_job(program, &tools, safe).map(|job| (tools, job)));
    let (tools, job) = match (translated, missing) {
        (Err(u), Some((index, r))) => return Err(if u.index < index { refuse(&u) } else { r }),
        (Err(u), None) => return Err(refuse(&u)),
        (Ok(_), Some((_, r))) => return Err(r),
        (Ok(done), None) => done,
    };
    let section = setup.spindle();
    let planned = section
        .map(|s| plan(s, dialect, &job.program.runs))
        .transpose()
        .map_err(|e| plan_refusal(parsed, &job.program.runs, &job.program.origins.runs, e))?
        .flatten();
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
        change: change_numbers(safe, section.map(|s| s.probe).unwrap_or_default()),
        header_lines: section.map_or(&[], |s| s.header.as_slice()),
        footer_lines: section.map_or(&[], |s| s.footer.as_slice()),
    };
    let written = g::write(&job.program, &header, dialect, job.rpm, planned.as_ref());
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
