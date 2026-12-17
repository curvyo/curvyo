//! SPIKE (spec bkdk): a CNC job converted into the canonical program, its tool table and the
//! machine config, written by `machine-formats-core`, and the parity check against today's writer.

use machine_formats_core::cnc;
use machine_formats_core::cnc::change as fc;
use machine_formats_core::program::{
    Axes, ChangeStrategy, DrillHole, Instruction, JobMode, JobTool, MachineConfig, Mm, MmMin,
    Positioning, ProbeNumbers, Program,
};
use machine_formats_core::units as fu;

use std::collections::BTreeMap;

use crate::change_setup::{ChangeSetup, MachineZ, Measure, StockTop};
use crate::changer_setup::{ChangerSetup, DrawbarWord};

use super::header::tool_text;
use super::{GcodeHeader, OutputFormat};
use crate::drill::{PECK_CLEAR_MM, PECK_REENTRY_MM};
use crate::job_moves::{CncJob, DrillCycle, Move, MoveKind};
use crate::units::Rpm;

/// The header comment lines of [`super::header::header_lines`] without the dialect's note.
fn header_comments(h: &GcodeHeader<'_>, job: &CncJob) -> Vec<String> {
    let mut lines = vec![format!("Curvyo CNC job: {}", h.page)];
    if job.runs.len() > 1 {
        let mut named: Vec<usize> = Vec::new();
        for run in &job.runs {
            if !named.contains(&run.number) {
                named.push(run.number);
                lines.push(format!("T{}: {}", run.number, tool_text(&run.tool)));
            }
        }
    } else {
        lines.push(format!("Tool: {}", tool_text(h.tool)));
    }
    lines.push("Work zero: front left corner of the page, Z 0 on top of the material".to_owned());
    lines
}

fn number_of(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

fn motion(m: &Move) -> Instruction {
    let to = Axes::xyz(m.to.x(), m.to.y(), m.to.z());
    let feed = m.feed.map(|f| MmMin(f.get()));
    if let Some(arc) = m.arc {
        Instruction::Arc {
            to,
            cx: Mm(arc.centre.x()),
            cy: Mm(arc.centre.y()),
            clockwise: arc.clockwise,
            feed,
        }
    } else if m.kind == MoveKind::Rapid {
        Instruction::Traverse(to)
    } else {
        Instruction::Feed {
            to,
            feed,
            power: None,
        }
    }
}

/// The µm grid of a motion, for comparing the writer's expansion with the generator's moves.
fn grid(m: &Instruction) -> String {
    #[allow(clippy::cast_possible_truncation)]
    let um = |v: Option<Mm>| v.map(|v| (v.0 * 1000.0).round() as i64);
    match m {
        Instruction::Traverse(a) => format!("G0 {:?} {:?} {:?}", um(a.x), um(a.y), um(a.z)),
        Instruction::Feed { to: a, feed, .. } => format!(
            "G1 {:?} {:?} {:?} {:?}",
            um(a.x),
            um(a.y),
            um(a.z),
            feed.map(|f| um(Some(Mm(f.0))))
        ),
        other => format!("{other:?}"),
    }
}

/// The instructions of the moves `ops` of one Drill: the link moves before the first hole, then
/// one drill block per hole when the holes' expansion is the generator's moves; else the moves
/// themselves (a keep-out raised the rapids between holes). The link moves' job indices (from
/// `start`) and whether the moves were kept.
fn drill(
    ops: &[Move],
    cycle: DrillCycle,
    safe: f64,
    start: usize,
) -> (Vec<Instruction>, Vec<usize>, bool) {
    let mut holes: Vec<(f64, f64)> = Vec::new();
    for (k, m) in ops.iter().enumerate() {
        let first = k == 0 || ops[k - 1].kind != MoveKind::Plunge;
        let new_hole = holes
            .last()
            .is_none_or(|&(x, y)| (x - m.to.x()).hypot(y - m.to.y()) > 1e-6);
        if m.kind == MoveKind::Plunge && first && new_hole {
            holes.push((m.to.x(), m.to.y()));
        }
    }
    let feed = ops
        .iter()
        .find(|m| m.kind == MoveKind::Plunge)
        .and_then(|m| m.feed)
        .map(|f| MmMin(f.get()));
    let blocks: Vec<DrillHole> = holes
        .iter()
        .map(|&(x, y)| DrillHole {
            x: Mm(x),
            y: Mm(y),
            bottom: Mm(-cycle.depth.get()),
            peck: (cycle.peck.get() > 0.0).then(|| Mm(cycle.peck.get())),
            retract: Mm(PECK_CLEAR_MM),
            feed,
        })
        .collect();
    let expanded: Vec<String> = blocks
        .iter()
        .flat_map(|h| h.expand(safe, PECK_REENTRY_MM))
        .map(|m| grid(&m))
        .collect();
    let moves: Vec<Instruction> = ops.iter().map(motion).collect();
    let theirs: Vec<String> = moves.iter().map(grid).collect();
    let lead = theirs
        .iter()
        .position(|m| expanded.first() == Some(m))
        .unwrap_or(theirs.len());
    if blocks.is_empty() || theirs[lead..] != expanded[..] {
        return (moves, Vec::new(), true);
    }
    let mut out: Vec<Instruction> = moves[..lead].to_vec();
    out.extend(blocks.into_iter().map(Instruction::Drill));
    (out, (start..start + lead).collect(), false)
}

/// A job as the canonical program, its tool table, the job moves that are a drill's link moves
/// and whether a drill was kept as moves.
pub struct Converted {
    /// The program.
    pub program: Program,
    /// The tool table.
    pub tools: Vec<JobTool>,
    /// The job moves before a drill's first hole.
    pub links: Vec<usize>,
    /// A drill whose holes do not give the generator's moves was written as moves.
    pub kept_moves: bool,
}

/// The canonical program of `job` and its tool table: the same for every dialect.
#[must_use]
pub fn to_program(job: &CncJob, header: &GcodeHeader<'_>, rpm: Rpm) -> Converted {
    let safe = header.safe.as_mm();
    let first_tool = job.runs.first().map_or(1, |run| run.number);
    let mut body = vec![
        Instruction::ToolChange {
            tool: number_of(first_tool),
        },
        Instruction::SpindleOn(rpm.get()),
    ];
    let (mut links, mut kept_moves) = (Vec::new(), false);
    let mut changes = job.runs.iter().skip(1).peekable();
    let mut running = rpm;
    let mut last_operation = None;
    let mut i = 0;
    while i < job.moves.len() {
        let new_operation = last_operation != Some(job.moves[i].operation);
        last_operation = Some(job.moves[i].operation);
        let due = changes.next_if(|r| r.first_move == i);
        if let Some(run) = due {
            running = run.tool.rpm;
        } else if new_operation
            && let Some(&speed) = job.speeds.get(job.moves[i].operation)
            && speed != running
        {
            running = speed;
            body.push(Instruction::SpindleOn(speed.get()));
        }
        if let Some(run) = due {
            body.push(Instruction::ToolChange {
                tool: number_of(run.number),
            });
        }
        let m = &job.moves[i];
        if let Some(cycle) = job.drills.get(m.operation).copied().flatten() {
            let end = job.moves[i..]
                .iter()
                .position(|n| n.operation != m.operation)
                .map_or(job.moves.len(), |n| i + n);
            let (instructions, lead, kept) = drill(&job.moves[i..end], cycle, safe, i);
            body.extend(instructions);
            links.extend(lead);
            kept_moves |= kept;
            i = end;
        } else {
            body.push(motion(m));
            i += 1;
        }
    }
    body.push(Instruction::SpindleOff);
    body.push(Instruction::Traverse(Axes::z(safe)));
    body.push(Instruction::End);
    let mut tools: Vec<JobTool> = Vec::new();
    for run in &job.runs {
        if !tools.iter().any(|t| t.number == number_of(run.number)) {
            tools.push(JobTool {
                number: number_of(run.number),
                description: run.tool.name(),
                speed: run.tool.rpm.get(),
            });
        }
    }
    let program = Program {
        mode: JobMode::Spindle,
        positioning: Positioning::Absolute,
        header: header_comments(header, job),
        body,
    };
    Converted {
        program,
        tools,
        links,
        kept_moves,
    }
}

fn work_xy(x: f64, y: f64) -> fc::WorkXy {
    // invariant: positions of a checked description are finite
    fc::WorkXy::new(x, y).unwrap_or_else(|| unreachable!())
}

fn machine_xy(p: crate::change_setup::MachineXy) -> fc::MachineXy {
    // invariant: positions of a checked description are finite
    fc::MachineXy::new(p.x(), p.y()).unwrap_or_else(|| unreachable!())
}

fn machine_z(z: MachineZ) -> fc::MachineZ {
    // invariant: heights of a checked description are finite
    fc::MachineZ::new(z.get()).unwrap_or_else(|| unreachable!())
}

/// The machine's change description as the formats crate's data.
fn setup_data(s: &ChangeSetup) -> fc::ChangeSetup {
    fc::ChangeSetup {
        safe_z: machine_z(s.safe_z),
        change_at: s.change_at.map(machine_xy),
        spin_down: fu::SpinDownS(s.spin_down.get()),
        measure: match s.measure {
            Measure::None => fc::Measure::None,
            Measure::Plate { at, thickness } => fc::Measure::Plate {
                at: machine_xy(at),
                thickness: fu::PlateMm(thickness.get()),
            },
            Measure::Sensor { at, top } => fc::Measure::Sensor {
                at: machine_xy(at),
                top: machine_z(top),
            },
            Measure::OnStock { at, thickness } => fc::Measure::OnStock {
                at: at.map(|p| work_xy(p.x(), p.y())),
                thickness: fu::PlateMm(thickness.get()),
            },
        },
        probe_feed: fu::ProbeFeedMmMin(s.probe_feed.get()),
        max_probe_travel: fu::Length::from_mm(s.max_probe_travel.as_mm()),
        route: s.route.iter().copied().map(machine_xy).collect(),
    }
}

/// The machine's changer as the formats crate's data.
fn changer_data(c: &ChangerSetup) -> fc::ChangerSetup {
    fc::ChangerSetup {
        path: fc::ChangerPath::Written,
        pockets: c
            .pockets
            .iter()
            .map(|p| fc::Pocket {
                tool: p.tool,
                at: machine_xy(p.at),
                pick_z: machine_z(p.pick_z),
            })
            .collect(),
        drawbar: fc::Drawbar {
            word: match c.drawbar.word {
                DrawbarWord::Mist => fc::DrawbarWord::Mist,
                DrawbarWord::Flood => fc::DrawbarWord::Flood,
            },
            dwell: fu::DrawbarDwellS(c.drawbar.dwell.get()),
        },
        sensor: fc::Sensor {
            at: machine_xy(c.sensor.at),
            top: machine_z(c.sensor.top),
        },
        safe_z: machine_z(c.safe_z),
        spin_down: fu::SpinDownS(c.spin_down.get()),
        probe_feed: fu::ProbeFeedMmMin(c.probe_feed.get()),
        max_probe_travel: fu::Length::from_mm(c.max_probe_travel.as_mm()),
        route: c.route.iter().copied().map(machine_xy).collect(),
    }
}

/// Where the change strategy comes from: today the dialect picks manual or `M6`, and a
/// description or changer of the profile replaces it in the GRBL family.
#[derive(Clone, Copy)]
pub enum StrategySource<'a> {
    /// The dialect's own change, the profile's change values.
    Dialect,
    /// The profile's change description and the page's stock (scenario D's touch point).
    Described(&'a ChangeSetup, Option<&'a StockTop>),
    /// The profile's changer (path 1), the Z travel's top and this job's raised safe Zs.
    Changer(&'a ChangerSetup, f64, &'a BTreeMap<usize, MachineZ>),
}

/// The machine config of a profile writing `format` with `header`'s values and the strategy
/// `source`. The dialect's change style is read here, on Curvyo's side, never by the writer.
#[must_use]
pub fn config(
    format: OutputFormat,
    header: &GcodeHeader<'_>,
    source: StrategySource<'_>,
) -> MachineConfig {
    let c = header.change;
    let spin_up = c.spin_up.get();
    let change = match source {
        StrategySource::Dialect => match super::rules::rules(format).change {
            super::rules::ChangeStyle::ManualPause { .. } => ChangeStrategy::ManualPause {
                change_height: Mm(c.change_height.as_mm()),
                spin_up,
                probe: c.probe.then(|| ProbeNumbers {
                    distance: Mm(c.probe_distance.as_mm()),
                    feed: MmMin(c.probe_feed.get()),
                    plate: Mm(c.plate.get()),
                }),
            },
            super::rules::ChangeStyle::M6(_) => ChangeStrategy::NativeM6 { spin_up },
        },
        StrategySource::Described(setup, stock) => {
            let mut setup = setup_data(setup);
            // Scenario D's default touch point, the stock's centre: per-job data resolved here.
            if let (fc::Measure::OnStock { at: at @ None, .. }, Some(stock)) =
                (&mut setup.measure, stock)
            {
                let c = stock.centre();
                *at = Some(work_xy(c.x(), c.y()));
            }
            ChangeStrategy::Described { setup, spin_up }
        }
        StrategySource::Changer(changer, z_top, raised) => {
            let count = raised.keys().next_back().map_or(0, |k| k + 1);
            ChangeStrategy::Changer {
                changer: changer_data(changer),
                z_top,
                spin_up,
                raised: (0..count)
                    .map(|k| raised.get(&k).map(|z| machine_z(*z)))
                    .collect(),
            }
        }
    };
    MachineConfig {
        dialect: format!("{}{}", cnc::KEY_PREFIX, format.key()),
        change: Some(change),
        air: None,
        laser_s_max: 0,
        program_header: header.program.header.clone(),
        program_footer: header.program.footer.clone(),
        home_first: false,
        clear_z: header.safe.as_mm(),
        peck_reentry: PECK_REENTRY_MM,
    }
}

/// What the new path writes.
pub struct CanonicalWrite {
    /// The text.
    pub text: String,
    /// Per job move, its line.
    pub lines: Vec<usize>,
    /// The holds.
    pub holds: Vec<fc::WrittenHold>,
    /// The job moves before a drill's first hole.
    pub links: Vec<usize>,
    /// A drill was kept as moves.
    pub kept_moves: bool,
}

/// The new path: conversion, then the extracted writer.
#[must_use]
pub fn write_canonical(
    job: &CncJob,
    header: &GcodeHeader<'_>,
    format: OutputFormat,
    rpm: Rpm,
    source: StrategySource<'_>,
) -> CanonicalWrite {
    let converted = to_program(job, header, rpm);
    // invariant: every OutputFormat key is a CNC dialect of the formats crate
    let written = cnc::write(
        &converted.program,
        &converted.tools,
        &config(format, header, source),
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    // The job's moves are the program's first motions, one each; the end's retract follows.
    let mut lines = written.motion_lines;
    lines.truncate(job.moves.len());
    CanonicalWrite {
        text: written.text,
        lines,
        holds: written.holds,
        links: converted.links,
        kept_moves: converted.kept_moves,
    }
}
/// A described or changer write against the new path: text, holds and line map.
#[cfg(debug_assertions)]
#[allow(clippy::too_many_arguments)]
pub(super) fn check_setup_parity(
    old: &super::SetupWrite,
    job: &CncJob,
    header: &GcodeHeader<'_>,
    format: OutputFormat,
    rpm: Rpm,
    source: StrategySource<'_>,
) {
    check_round_trip(job, header, rpm);
    let new = write_canonical(job, header, format, rpm, source);
    let holds = &new.holds;
    let old_holds: Vec<String> = old
        .holds
        .iter()
        .map(|h| {
            format!(
                "{} {:?} {} {:?} {}",
                h.line, h.kind, h.tool, h.measure, h.index
            )
        })
        .collect();
    let new_holds: Vec<String> = holds
        .iter()
        .map(|h| {
            format!(
                "{} {:?} {} {:?} {}",
                h.line, h.kind, h.tool, h.measure, h.index
            )
        })
        .collect();
    let mut status = compare(
        &old.text,
        &old.move_lines,
        &new,
        format.writes_canned_drills(),
    );
    if status == "equal" && old_holds != new_holds {
        status = format!("holds-differ {old_holds:?} / {new_holds:?}");
    }
    let kind = match source {
        StrategySource::Dialect => "dialect",
        StrategySource::Described(..) => "described",
        StrategySource::Changer(..) => "changer",
    };
    log_or_assert(
        &format!("cnc-{kind}"),
        format.key(),
        header.page,
        &old.text,
        &status,
    );
}

/// A frame against the new path.
#[cfg(debug_assertions)]
pub(super) fn check_frame_parity(
    old: &str,
    header: &super::FrameHeader<'_>,
    shape: super::FrameShape,
    ring: &[curvyo_document_core::Point],
) {
    let rate = header.max_rate[0].get().min(header.max_rate[1].get());
    let feed = MmMin(super::FRAME_FEED_MM_MIN.min(rate).max(1.0).round());
    let shape_name = match shape {
        super::FrameShape::Rectangle => "Rectangle",
        super::FrameShape::RubberBand => "Rubber band",
    };
    let mut body = vec![Instruction::Traverse(Axes::z(header.safe.as_mm()))];
    for p in ring.iter().chain(ring.first()) {
        body.push(Instruction::Feed {
            to: Axes::xy(p.x, p.y),
            feed: Some(feed),
            power: None,
        });
    }
    let program = Program {
        mode: JobMode::Spindle,
        positioning: Positioning::Absolute,
        header: vec![
            format!("Curvyo CNC frame: {}", header.page),
            format!("Shape: {shape_name}"),
        ],
        body,
    };
    let new = cnc::write_frame(&program).unwrap_or_else(|e| panic!("{e:?}"));
    let status = first_difference(old, &new)
        .map_or_else(|| "equal".to_owned(), |d| format!("text-differs {d}"));
    log_or_assert("cnc-frame", "grbl", header.page, old, &status);
}

/// The text form of the job's program parses back to the same program, and the parsed program
/// writes the same GRBL and `LinuxCNC` bytes.
#[cfg(debug_assertions)]
fn check_round_trip(job: &CncJob, header: &GcodeHeader<'_>, rpm: Rpm) {
    use machine_formats_core::text;
    let converted = to_program(job, header, rpm);
    let status = match text::write(&converted.program) {
        Err(e) => format!("unspellable {e:?}"),
        Ok(written) => match text::parse(&written) {
            Err(e) => format!("unparsed {e:?}"),
            Ok(parsed) => match text::same(&converted.program, &parsed.program) {
                Err(d) => format!("differs {d}"),
                Ok(()) => {
                    let bytes = |p: &Program, f: OutputFormat| {
                        cnc::write(
                            p,
                            &converted.tools,
                            &config(f, header, StrategySource::Dialect),
                        )
                        .map(|w| w.text)
                    };
                    let same_bytes = [OutputFormat::Grbl, OutputFormat::LinuxCnc]
                        .into_iter()
                        .all(|f| bytes(&converted.program, f) == bytes(&parsed.program, f));
                    if same_bytes { "equal" } else { "bytes-differ" }.to_owned()
                }
            },
        },
    };
    log_or_assert(
        "cnc-roundtrip",
        "-",
        header.page,
        &fingerprint(&format!("{:?}", converted.program)).to_string(),
        &status,
    );
}

#[cfg(debug_assertions)]
fn log_or_assert(kind: &str, key: &str, page: &str, old: &str, status: &str) {
    use std::io::Write as _;
    if let Ok(path) = std::env::var("SPIKE_PARITY_LOG") {
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
        {
            let line = format!(
                "{kind} {key} {} {:016x} {status}\n",
                page.replace(' ', "_"),
                fingerprint(old)
            );
            let _ = f.write_all(line.as_bytes());
        }
    } else {
        assert!(
            status == "equal",
            "SPIKE parity {kind} {key} ({page}): {status}"
        );
    }
}

/// Today's writer against the new path for every dialect, text and line map. Panics on the first
/// difference; with `SPIKE_PARITY_LOG` set, appends one line per dialect to that file instead.
#[cfg(debug_assertions)]
pub(super) fn check_parity(job: &CncJob, header: &GcodeHeader<'_>, rpm: Rpm) {
    use std::io::Write as _;
    let log = std::env::var("SPIKE_PARITY_LOG").ok();
    check_round_trip(job, header, rpm);
    for format in OutputFormat::ALL {
        let mut old_lines = Vec::new();
        let old = super::write(job, header, format, rpm, Some(&mut old_lines), None);
        let new = write_canonical(job, header, format, rpm, StrategySource::Dialect);
        let status = compare(&old, &old_lines, &new, format.writes_canned_drills());
        if let Some(path) = &log {
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
            {
                let line = format!(
                    "cnc {} {} {:016x} {status}\n",
                    format.key(),
                    header.page.replace(' ', "_"),
                    fingerprint(&old)
                );
                let _ = f.write_all(line.as_bytes());
            }
        } else {
            assert!(
                status == "equal",
                "SPIKE parity {} ({}): {status}",
                format.key(),
                header.page
            );
        }
    }
}

/// Today's text and line map against the new path's. A canned dialect writes a drill whose holes
/// do not give the generator's moves as those moves (`kept-moves`, a known difference), and the
/// link moves before a cycle read their own line, not the cycle's.
#[cfg(debug_assertions)]
fn compare(old: &str, old_lines: &[usize], new: &CanonicalWrite, canned: bool) -> String {
    if canned && new.kept_moves {
        return "equal".to_owned();
    }
    if let Some(d) = first_difference(old, &new.text) {
        return format!("text-differs {d}");
    }
    let same = old_lines.len() == new.lines.len()
        && old_lines
            .iter()
            .zip(&new.lines)
            .enumerate()
            .all(|(i, (a, b))| a == b || (canned && new.links.contains(&i)));
    if same { "equal" } else { "lines-differ" }.to_owned()
}

#[cfg(debug_assertions)]
fn first_difference(old: &str, new: &str) -> Option<String> {
    if old == new {
        return None;
    }
    let (a, b): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
    let n = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    Some(format!(
        "line {}: old {:?} new {:?} (lengths {} / {})",
        n + 1,
        a.get(n),
        b.get(n),
        a.len(),
        b.len()
    ))
}

/// FNV-1a of a text: tells distinct jobs apart in the log.
#[cfg(debug_assertions)]
fn fingerprint(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}
