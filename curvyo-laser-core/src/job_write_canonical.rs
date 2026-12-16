//! SPIKE (spec bkdk stage 1): a laser job converted into the canonical program and machine config,
//! written by `machine-formats-core`, and the parity check against today's GRBL writer.

use curvyo_library_core::fill;
use machine_formats_core::laser;
use machine_formats_core::program::{
    AirDrive, Axes, Instruction, JobMode, LogicalOutput, MachineConfig, Mm, MmMin, PerMille,
    Positioning, Program, RasterRun,
};

use crate::job_input::PointUm;
use crate::job_moves::{Job, MoveKind};
use crate::job_raster_rows::run_power;
use crate::job_write_addon::AirOut;
use crate::operation_settings::Role;

#[allow(clippy::cast_precision_loss)] // exact: µm far below 2^53
fn mm(um: i64) -> Mm {
    Mm(um as f64 / 1000.0)
}

fn xy(job: &Job, page: PointUm) -> Axes {
    let m = job.machine_point(page);
    Axes {
        x: Some(mm(m.x)),
        y: Some(mm(m.y)),
        z: None,
    }
}

fn feed(f: u32) -> MmMin {
    MmMin(f64::from(f))
}

/// The canonical program of `job`.
#[must_use]
pub fn to_program(job: &Job) -> Program {
    let mut header = vec![
        format!("Curvyo job: {}", job.name),
        format!("Machine: {}", job.machine.name),
    ];
    for (index, block) in job.blocks.iter().enumerate() {
        header.push(format!("{} {}", index + 1, block.name));
    }
    let positioning = if job.start.relative() {
        let home = job.machine_point(job.home);
        Positioning::RelativeFrom {
            x: mm(home.x),
            y: mm(home.y),
        }
    } else {
        Positioning::Absolute
    };
    let values = [("s_max", job.machine.max_power.get().to_string())];
    let program = &job.machine.program;
    let mut body: Vec<Instruction> = program
        .header
        .iter()
        .map(|line| Instruction::Verbatim(fill(line, &values)))
        .collect();
    body.push(Instruction::SpindleOff);
    body.push(Instruction::LaserArm {
        dynamic: job.machine.laser_mode,
    });
    let (last, moves) = match job.moves.split_last() {
        Some((last, moves)) if last.kind == MoveKind::Travel => (Some(last), moves),
        _ => (None, job.moves.as_slice()),
    };
    let (mut block_at, mut air_wanted) = (None, false);
    for m in moves {
        let Some(block) = job.blocks.get(m.block) else {
            if m.kind == MoveKind::Travel {
                body.push(Instruction::Traverse(xy(job, m.to)));
            }
            continue;
        };
        if block_at != Some(m.block) {
            block_at = Some(m.block);
            if let Some(flow) = block.flow {
                body.push(Instruction::Output {
                    output: LogicalOutput::AirPump,
                    percent: flow.get(),
                });
            }
        }
        if block.air != air_wanted {
            air_wanted = block.air;
            body.push(Instruction::AirAssist(block.air));
        }
        match m.kind {
            MoveKind::Travel => body.push(Instruction::Traverse(xy(job, m.to))),
            MoveKind::Burn { role, .. } => {
                let numbers = block.of(role);
                body.push(Instruction::Feed {
                    to: xy(job, m.to),
                    feed: Some(feed(numbers.feed.get())),
                    power: Some(PerMille(numbers.power.tenths())),
                });
            }
            MoveKind::Sweep { role, sweep, .. } => {
                let Some(sweep) = job.sweep(sweep) else {
                    continue;
                };
                let numbers = block.of(role);
                let (set, lowest) = (
                    numbers.power.tenths(),
                    block.numbers.options.image.lowest_power_tenths,
                );
                let runs = sweep
                    .runs()
                    .map(|run| {
                        let to = job.machine_point(run.to);
                        RasterRun {
                            x: mm(to.x),
                            y: mm(to.y),
                            power: PerMille(run_power(run.level, set, lowest)),
                        }
                    })
                    .collect();
                body.push(Instruction::RasterLine {
                    feed: feed(numbers.feed.get()),
                    runs,
                });
            }
            MoveKind::RunOut(role) => body.push(Instruction::Feed {
                to: xy(job, m.to),
                feed: Some(feed(block.of(role).feed.get())),
                power: None,
            }),
            MoveKind::Z(z) => body.push(Instruction::Feed {
                to: Axes {
                    x: None,
                    y: None,
                    z: Some(mm(z)),
                },
                feed: Some(feed(block.of(Role::Main).feed.get())),
                power: None,
            }),
        }
    }
    body.push(Instruction::SpindleOff);
    body.push(Instruction::OutputsOff);
    body.push(Instruction::AirAssist(false));
    if let Some(last) = last {
        body.push(Instruction::Traverse(xy(job, last.to)));
    }
    body.extend(
        program
            .footer
            .iter()
            .map(|line| Instruction::Verbatim(fill(line, &values))),
    );
    body.push(Instruction::End);
    Program {
        mode: JobMode::Laser,
        home: job.start.homes(),
        positioning,
        header,
        stock: None,
        body,
    }
}

/// The machine config of `job`'s profile with the air pump written as `air` says.
#[must_use]
pub fn config(job: &Job, air: Option<&AirOut>) -> MachineConfig {
    MachineConfig {
        dialect: match job.machine.output_format {
            crate::machine_profile::OutputFormat::Grbl => "laser-grbl",
            crate::machine_profile::OutputFormat::GrblHal => "laser-grblhal",
        }
        .to_owned(),
        change: None,
        air: air.map(|a| match a {
            AirOut::Analog { output } => AirDrive::Analog {
                output: output.get(),
            },
            AirOut::Marker { id, flow_capable } => AirDrive::Marker {
                id: id.as_str().to_owned(),
                flow_capable: *flow_capable,
            },
        }),
        laser_s_max: job.machine.max_power.get(),
    }
}

/// The new path: conversion, then the extracted writer.
#[must_use]
pub fn write_canonical(job: &Job, air: Option<&AirOut>) -> Vec<u8> {
    // invariant: the laser conversion writes only laser instructions under a laser key
    laser::write(&to_program(job), &config(job, air)).unwrap_or_else(|e| panic!("{e:?}"))
}

/// The frame of `job` (ring `ring` in machine µm, closed by the writer's caller) as a canonical
/// program, written by the formats crate, against today's `old` bytes.
#[cfg(debug_assertions)]
pub(crate) fn check_frame_parity(job: &Job, ring: &[PointUm], feed: u32, old: &[u8]) {
    let relative = job.start.relative();
    let home = job.machine_point(job.home);
    let positioning = if relative {
        Positioning::RelativeFrom {
            x: mm(home.x),
            y: mm(home.y),
        }
    } else {
        Positioning::Absolute
    };
    let back = relative.then_some(home);
    let body = ring
        .iter()
        .copied()
        .chain(ring.first().copied())
        .chain(back)
        .map(|p| Instruction::Feed {
            to: Axes {
                x: Some(mm(p.x)),
                y: Some(mm(p.y)),
                z: None,
            },
            feed: Some(MmMin(f64::from(feed))),
            power: None,
        })
        .collect();
    let program = Program {
        mode: JobMode::Laser,
        home: false,
        positioning,
        header: vec![
            format!("Curvyo frame: {}", job.name),
            format!("Machine: {}", job.machine.name),
        ],
        stock: None,
        body,
    };
    let new = laser::write_frame(&program).unwrap_or_else(|e| panic!("{e:?}"));
    log_or_assert("laser-frame", old, &new);
}

#[cfg(debug_assertions)]
fn log_or_assert(kind: &str, old: &[u8], new: &[u8]) {
    use std::io::Write as _;
    let status = if new == old { "equal" } else { "text-differs" };
    if let Ok(path) = std::env::var("SPIKE_PARITY_LOG") {
        let fp = old.iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, &b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        });
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
        {
            let _ = f.write_all(format!("{kind} - {fp:016x} {status}\n").as_bytes());
        }
    } else {
        assert!(
            status == "equal",
            "SPIKE {kind} parity: {}",
            String::from_utf8_lossy(new)
        );
    }
}

/// Today's writer (`old`, already written) against the new path. Panics on a difference; with
/// `SPIKE_PARITY_LOG` set, appends one line to that file instead.
#[cfg(debug_assertions)]
pub(crate) fn check_parity(job: &Job, air: Option<&AirOut>, old: &[u8]) {
    use std::io::Write as _;
    let new = write_canonical(job, air);
    let status = if new == old {
        "equal".to_owned()
    } else {
        let (a, b) = (String::from_utf8_lossy(old), String::from_utf8_lossy(&new));
        let (a, b): (Vec<&str>, Vec<&str>) = (a.lines().collect(), b.lines().collect());
        let n = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
        format!(
            "text-differs line {}: old {:?} new {:?} (lengths {} / {})",
            n + 1,
            a.get(n),
            b.get(n),
            a.len(),
            b.len()
        )
    };
    if let Ok(path) = std::env::var("SPIKE_PARITY_LOG") {
        let fp = old.iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, &b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        });
        let air = match air {
            None => "none",
            Some(AirOut::Analog { .. }) => "analog",
            Some(AirOut::Marker { .. }) => "marker",
        };
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
        {
            let line = format!("laser {air} {fp:016x} {status}\n");
            let _ = f.write_all(line.as_bytes());
        }
    } else {
        assert!(status == "equal", "SPIKE laser parity: {status}");
    }
}
