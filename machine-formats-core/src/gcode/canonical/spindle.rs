//! Translates a canonical spindle job to one mill dialect, written with the config's lines, its
//! change description or changer, plus the job's tool table (ADR 3vpj decision 3, ADR x7wr
//! decision 5, `specs/bkdk-canonical-machine-interface` S1-C10, S1b-C9, S1b-C10).

use std::collections::BTreeMap;

use super::outputs::{Route, resolve};
use super::parse::Parsed;
use super::plan::{JobFacts, PlanError, plan};
use super::program::{Coolant, Instruction, Program};
use super::refusal::{Reason, Refusal};
use super::setup::Setup;
use super::to_cnc::{SpindleJob, to_spindle_job_with};
use super::translate::{Translation, line_for, line_of};
use super::units::{Length, spell};
use super::unsupported::Unsupported;
use crate::gcode::{
    self as g, ChangeNumbers, ChangerPath, Coord, Header, JobTool, Mm, SpindleSection,
};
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
        let Instruction::ToolChange { tool: t, .. } = instruction else {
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

/// The values of the dialect's own change: the section's change height (held at the program's
/// safe height or above, as the app's `ToolChange::clamped` holds it), spin-up and probe fields; a
/// machine nobody set up has the kind's defaults.
fn change_numbers(safe: Mm, section: Option<&SpindleSection>) -> ChangeNumbers {
    let section = section
        .cloned()
        .unwrap_or_else(|| SpindleSection::new(g::Dialect::Grbl));
    let probe = section.probe;
    ChangeNumbers {
        change_height: Mm(section.change_height_mm.get().max(safe.0)),
        spin_up: section.spin_up_s,
        probe: probe.on,
        plate: probe.plate_mm,
        probe_feed: probe.feed_mm_min,
        probe_distance: Mm(probe.distance_mm.get()),
    }
}

/// The word an E6 refusal names.
const CHANGE_SAFE_Z: &str = "(curvyo change_safe_z)";

/// What the program says of its changes (E6, E7), checked against the section: each raise needs
/// a changer with written moves, lies at or above the changer's safe Z and at or below the Z
/// travel's top where it is known. Nothing is clamped.
fn job_facts(
    parsed: &Parsed,
    job: &SpindleJob,
    section: Option<&SpindleSection>,
    z_travel: Option<[Coord; 2]>,
) -> Result<JobFacts, Refusal> {
    let mut facts = JobFacts {
        raised: BTreeMap::new(),
        stock_centre: parsed
            .program
            .stock_centre
            .map(|[x, y]| [um_mm(x.0), um_mm(y.0)]),
    };
    for (&run, &(Length(z), index)) in &job.raised {
        let line = parsed
            .safe_z_lines
            .iter()
            .find(|(i, _)| *i == index)
            .map_or_else(|| line_of(parsed, index), |(_, line)| *line);
        let refuse = |text: String| Refusal::new(line, CHANGE_SAFE_Z, Reason::Config(text));
        let changer = section
            .and_then(|s| s.changer.as_ref())
            .filter(|c| c.path == ChangerPath::Written)
            .ok_or_else(|| {
                refuse("a raised change needs a changer with written moves".to_owned())
            })?;
        let safe = mm_um(changer.safe_z_mm);
        if z < safe {
            return Err(refuse(format!(
                "change safe Z {} is below the changer's safe Z (Z {})",
                spell(z),
                spell(safe)
            )));
        }
        if let Some([low, high]) = z_travel
            && z > mm_um(high)
        {
            return Err(refuse(format!(
                "change safe Z {} is above the Z travel (Z {} to {})",
                spell(z),
                spell(mm_um(low)),
                spell(mm_um(high))
            )));
        }
        facts.raised.insert(run, um_mm(z));
    }
    Ok(facts)
}

/// `um` micrometres as a coordinate.
#[allow(clippy::cast_precision_loss)] // invariant: micrometres far below 2^53
fn um_mm(um: i64) -> Coord {
    // invariant: an integer divided by 1000 is finite
    Coord::new(um as f64 / 1000.0).unwrap_or_else(|| unreachable!())
}

/// The whole micrometres of a coordinate.
#[allow(clippy::cast_possible_truncation)] // invariant: machine coordinates far below 2^53 µm
fn mm_um(mm: Coord) -> i64 {
    (mm.get() * 1000.0).round() as i64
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
    let route = Route {
        mode: program.mode,
        key: dialect.key(),
        pins: dialect.pin_outputs(),
        outputs: setup.config.map_or(&[], |c| c.outputs.as_slice()),
        air_output: None,
        air: None,
    };
    let resolved = resolve(parsed, &route);
    let translated = resolved.first(tools_of(program, setup).and_then(|tools| {
        to_spindle_job_with(program, &tools, safe, &resolved).map(|job| (tools, job))
    }));
    let (tools, job) = match (translated, missing) {
        (Err(u), Some((index, r))) => return Err(if u.index < index { refuse(&u) } else { r }),
        (Err(u), None) => return Err(refuse(&u)),
        (Ok(_), Some((_, r))) => return Err(r),
        (Ok(done), None) => done,
    };
    let section = setup.spindle();
    let facts = job_facts(parsed, &job, section, setup.z_travel)?;
    let planned = section
        .map(|s| plan(s, dialect, &job.program.runs, &facts))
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
        change: change_numbers(safe, section),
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
        hooks: resolved.hooks,
    })
}
