//! SPIKE (spec bkdk stage 1): a CNC job converted into the canonical program, its tool table and
//! the machine config, written by `machine-formats-core`, and the parity check against today's writer.

use curvyo_library_core::fill;
use machine_formats_core::cnc;
use machine_formats_core::cnc::change as fc;
use machine_formats_core::program::{
    Axes, ChangeStrategy, DrillCycle as CanonicalDrill, Instruction, JobMode, JobTool,
    MachineConfig, Mm, MmMin, Positioning, ProbeNumbers, Program,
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
pub fn to_program(
    job: &CncJob,
    header: &GcodeHeader<'_>,
    rpm: Rpm,
    raised: &BTreeMap<usize, MachineZ>,
    stock: Option<&StockTop>,
) -> (Program, Vec<JobTool>) {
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
        raise: None,
    });
    let mut change_index = 0;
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
                raise: raised.get(&change_index).map(|z| Mm(z.get())),
            });
            change_index += 1;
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
        stock: stock.map(|s| fc::StockTop {
            min: work_xy(s.min.x(), s.min.y()),
            max: work_xy(s.max.x(), s.max.y()),
        }),
        body,
    };
    (program, tools)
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
    /// The profile's change description.
    Described(&'a ChangeSetup),
    /// The profile's changer (path 1) and the Z travel's top.
    Changer(&'a ChangerSetup, f64),
}

/// The machine config of a profile writing `format` with `header`'s change values and the
/// strategy `source`. The dialect's change style is read here, on Curvyo's side, never by
/// the writer.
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
        StrategySource::Described(setup) => ChangeStrategy::Described {
            setup: setup_data(setup),
            spin_up,
        },
        StrategySource::Changer(changer, z_top) => ChangeStrategy::Changer {
            changer: changer_data(changer),
            z_top,
            spin_up,
        },
    };
    MachineConfig {
        dialect: format!("{}{}", cnc::KEY_PREFIX, format.key()),
        change: Some(change),
        air: None,
        laser_s_max: 0,
    }
}

/// What the new path writes: the text, the line per job move and the holds.
pub type CanonicalWrite = (String, Vec<usize>, Vec<fc::WrittenHold>);

/// The new path: conversion, then the extracted writer.
#[must_use]
pub fn write_canonical(
    job: &CncJob,
    header: &GcodeHeader<'_>,
    format: OutputFormat,
    rpm: Rpm,
    source: StrategySource<'_>,
    raised: &BTreeMap<usize, MachineZ>,
    stock: Option<&StockTop>,
) -> CanonicalWrite {
    let (program, tools) = to_program(job, header, rpm, raised, stock);
    // invariant: every OutputFormat key is a CNC dialect of the formats crate
    let written = cnc::write(&program, &tools, &config(format, header, source))
        .unwrap_or_else(|e| panic!("{e:?}"));
    // The job's moves are the program's first motions, one each; the end's retract follows.
    let mut lines = written.motion_lines;
    lines.truncate(job.moves.len());
    (written.text, lines, written.holds)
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
    raised: &BTreeMap<usize, MachineZ>,
    stock: Option<&StockTop>,
) {
    let (text, lines, holds) = write_canonical(job, header, format, rpm, source, raised, stock);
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
    let status = match (
        first_difference(&old.text, &text),
        old.move_lines == lines,
        old_holds == new_holds,
    ) {
        (None, true, true) => "equal".to_owned(),
        (Some(d), _, _) => format!("text-differs {d}"),
        (None, false, _) => "lines-differ".to_owned(),
        (None, true, false) => format!("holds-differ {old_holds:?} / {new_holds:?}"),
    };
    let kind = match source {
        StrategySource::Dialect => "dialect",
        StrategySource::Described(_) => "described",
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
    let mut body = vec![Instruction::Retract(Mm(header.safe.as_mm()))];
    for p in ring.iter().chain(ring.first()) {
        body.push(Instruction::Feed {
            to: Axes::xy(p.x, p.y),
            feed: Some(feed),
            power: None,
        });
    }
    let program = Program {
        mode: JobMode::Spindle,
        home: false,
        positioning: Positioning::Absolute,
        header: vec![
            format!("Curvyo CNC frame: {}", header.page),
            format!("Shape: {shape_name}"),
        ],
        stock: None,
        body,
    };
    let new = cnc::write_frame(&program).unwrap_or_else(|e| panic!("{e:?}"));
    let status = first_difference(old, &new)
        .map_or_else(|| "equal".to_owned(), |d| format!("text-differs {d}"));
    log_or_assert("cnc-frame", "grbl", header.page, old, &status);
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
    for format in OutputFormat::ALL {
        let mut old_lines = Vec::new();
        let old = super::write(job, header, format, rpm, Some(&mut old_lines), None);
        let (new, new_lines, _) = write_canonical(
            job,
            header,
            format,
            rpm,
            StrategySource::Dialect,
            &BTreeMap::new(),
            None,
        );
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
