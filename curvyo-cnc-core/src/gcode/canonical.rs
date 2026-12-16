//! SPIKE (spec bkdk stage 1): a CNC job converted into the canonical program, its tool table and
//! the machine config, written by `machine-formats-core`, and the parity check against today's writer.

use curvyo_library_core::fill;
use machine_formats_core::cnc;
use machine_formats_core::program::{
    Axes, ChangeNumbers, DrillCycle as CanonicalDrill, Instruction, JobMode, JobTool,
    MachineConfig, Mm, MmMin, Positioning, ProbeNumbers, Program,
};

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

/// The drill cycle of the moves `ops` of one Drill: the holes are each hole's first plunge (as
/// `canned.rs` finds them), the expansion the generator's moves.
fn drill(ops: &[Move], cycle: DrillCycle, safe: f64) -> CanonicalDrill {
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
    CanonicalDrill {
        holes: holes.into_iter().map(|(x, y)| (Mm(x), Mm(y))).collect(),
        bottom: Mm(-cycle.depth.get()),
        peck: (cycle.peck.get() > 0.0).then(|| Mm(cycle.peck.get())),
        retract: Mm(PECK_CLEAR_MM),
        reentry: Mm(PECK_REENTRY_MM),
        clear: Mm(safe),
        feed,
        expanded: ops.iter().map(motion).collect(),
    }
}

/// The canonical program of `job` and its tool table: the same for every dialect.
#[must_use]
pub fn to_program(job: &CncJob, header: &GcodeHeader<'_>, rpm: Rpm) -> (Program, Vec<JobTool>) {
    let safe = header.safe.as_mm();
    let first_tool = job.runs.first().map_or(1, |run| run.number);
    let values = [
        ("tool", first_tool.to_string()),
        ("rpm", rpm.get().to_string()),
    ];
    let mut body: Vec<Instruction> = header
        .program
        .header
        .iter()
        .map(|line| Instruction::Verbatim(fill(line, &values)))
        .collect();
    body.push(Instruction::ToolChange {
        tool: number_of(first_tool),
        clear: Mm(safe),
    });
    body.push(Instruction::SpindleOn(rpm.get()));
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
                clear: Mm(safe),
            });
        }
        let m = &job.moves[i];
        if let Some(cycle) = job.drills.get(m.operation).copied().flatten() {
            let end = job.moves[i..]
                .iter()
                .position(|n| n.operation != m.operation)
                .map_or(job.moves.len(), |n| i + n);
            let cycle = drill(&job.moves[i..end], cycle, safe);
            #[cfg(debug_assertions)]
            log_expansion(&cycle);
            body.push(Instruction::Drill(cycle));
            i = end;
        } else {
            body.push(motion(m));
            i += 1;
        }
    }
    body.push(Instruction::SpindleOff);
    body.push(Instruction::Retract(Mm(safe)));
    body.extend(
        header
            .program
            .footer
            .iter()
            .map(|line| Instruction::Verbatim(fill(line, &values))),
    );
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
        home: false,
        positioning: Positioning::Absolute,
        header: header_comments(header, job),
        body,
    };
    (program, tools)
}

/// The machine config of a profile writing `format` with `header`'s change values.
#[must_use]
pub fn config(format: OutputFormat, header: &GcodeHeader<'_>) -> MachineConfig {
    let c = header.change;
    MachineConfig {
        dialect: format.key().to_owned(),
        change: ChangeNumbers {
            change_height: Mm(c.change_height.as_mm()),
            spin_up: c.spin_up.get(),
            probe: c.probe.then(|| ProbeNumbers {
                distance: Mm(c.probe_distance.as_mm()),
                feed: MmMin(c.probe_feed.get()),
                plate: Mm(c.plate.get()),
            }),
        },
        air: None,
        laser_s_max: 0,
    }
}

/// The new path: conversion, then the extracted writer. The text and the line per job move.
#[must_use]
pub fn write_canonical(
    job: &CncJob,
    header: &GcodeHeader<'_>,
    format: OutputFormat,
    rpm: Rpm,
) -> (String, Vec<usize>) {
    let (program, tools) = to_program(job, header, rpm);
    // invariant: every OutputFormat key is a CNC dialect of the formats crate
    let written =
        cnc::write(&program, &tools, &config(format, header)).unwrap_or_else(|e| panic!("{e:?}"));
    // The job's moves are the program's first motions, one each; the end's retract follows.
    let mut lines = written.motion_lines;
    lines.truncate(job.moves.len());
    (written.text, lines)
}

/// Today's writer against the new path for every dialect, text and line map. Panics on the first
/// difference; with `SPIKE_PARITY_LOG` set, appends one line per dialect to that file instead.
#[cfg(debug_assertions)]
pub(super) fn check_parity(job: &CncJob, header: &GcodeHeader<'_>, rpm: Rpm) {
    use std::io::Write as _;
    let log = std::env::var("SPIKE_PARITY_LOG").ok();
    for format in OutputFormat::ALL {
        let mut old_lines = Vec::new();
        let old = super::write(job, header, format, rpm, Some(&mut old_lines), None);
        let (new, new_lines) = write_canonical(job, header, format, rpm);
        let diff = first_difference(&old, &new);
        let lines_equal = old_lines == new_lines;
        let status = match (&diff, lines_equal) {
            (None, true) => "equal".to_owned(),
            (None, false) => "lines-differ".to_owned(),
            (Some(d), _) => format!("text-differs {d}"),
        };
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

/// SPIKE: whether the writer's own expansion of `cycle` equals the generator's moves on the µm
/// grid; logged to `SPIKE_DRILL_LOG` when set.
#[cfg(debug_assertions)]
fn log_expansion(cycle: &CanonicalDrill) {
    use std::io::Write as _;
    let Ok(path) = std::env::var("SPIKE_DRILL_LOG") else {
        return;
    };
    #[allow(clippy::cast_possible_truncation)]
    let grid = |m: &Instruction| -> String {
        let um = |v: Option<Mm>| v.map(|v| (v.0 * 1000.0).round() as i64);
        match m {
            Instruction::Traverse(a) => format!("G0 {:?} {:?} {:?}", um(a.x), um(a.y), um(a.z)),
            Instruction::Feed { to: a, feed, .. } => format!(
                "G1 {:?} {:?} {:?} {:?}",
                um(a.x),
                um(a.y),
                um(a.z),
                feed.map(|f| (f.0 * 1000.0).round() as i64)
            ),
            other => format!("{other:?}"),
        }
    };
    let mine: Vec<String> = cycle.expand().iter().map(grid).collect();
    let all: Vec<String> = cycle.expanded.iter().map(grid).collect();
    // The generator's moves of the Drill start with the link from the head (a lift at the last
    // point): not part of the cycle.
    let lead = all
        .iter()
        .position(|m| mine.first().is_some_and(|f| f == m))
        .unwrap_or(0);
    let theirs = all[lead..].to_vec();
    let status = if mine == theirs {
        format!("equal after {lead} link moves")
    } else {
        let n = mine.iter().zip(&theirs).take_while(|(a, b)| a == b).count();
        format!(
            "differs at {n}: writer {:?} generator {:?} (lengths {} / {})",
            mine.get(n),
            theirs.get(n),
            mine.len(),
            theirs.len()
        )
    };
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = f.write_all(format!("drill {status}\n").as_bytes());
    }
}
