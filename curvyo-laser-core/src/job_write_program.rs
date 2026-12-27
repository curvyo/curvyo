//! The typed program of a laser job (`specs/bkdk-canonical-machine-interface` S1-C2): the job's
//! moves placed on the bed, every number of every move resolved from its block, as
//! `machine-formats-core`'s writer reads them.

use machine_formats_core::laser::{
    LaserBlock, LaserMove, LaserProgram, MoveKind, SweepRun, Um, run_power,
};

use machine_formats_core::units::{Length, MmPerMin, PerMille};

use crate::job_input::PointUm;
use crate::job_moves::{Job, Move, MoveKind as Kind};
use crate::machine_profile_addons::FlowPercent;
use crate::operation_settings::Role;

fn um(p: PointUm) -> Um {
    Um::new(p.x, p.y)
}

/// The program of `job`.
#[must_use]
pub fn program_of(job: &Job) -> LaserProgram {
    let program = &job.machine.program;
    let mut sweeps = Vec::new();
    let moves = job
        .moves
        .iter()
        .filter_map(|m| move_of(job, m, &mut sweeps))
        .collect();
    LaserProgram {
        title: format!("Curvyo job: {}", job.name),
        machine_name: job.machine.name.clone(),
        homes: job.start.homes(),
        relative: job.start.relative(),
        constant_power: !job.machine.laser_mode,
        max_power: job.machine.max_power.get(),
        header_lines: program.header.clone(),
        footer_lines: program.footer.clone(),
        home: um(job.machine_point(job.home)),
        blocks: job
            .blocks
            .iter()
            .map(|block| LaserBlock {
                name: block.name.clone(),
                air: block.air,
                flow: block.flow.map(FlowPercent::get),
                switches: Vec::new(),
            })
            .collect(),
        moves,
        marks: job
            .marks
            .map(|centres| centres.map(|c| um(job.machine_point(c)))),
        sweeps,
        notes: None,
        end_switches: Vec::new(),
        origins: Vec::new(),
    }
}

/// The move `m` with its numbers from its block; a move of no block keeps only its place.
fn move_of(job: &Job, m: &Move, sweeps: &mut Vec<Vec<SweepRun>>) -> Option<LaserMove> {
    let to = um(job.machine_point(m.to));
    let Some(block) = job.blocks.get(m.block) else {
        // The old writer skipped such a move unless it was a travel.
        return (m.kind == Kind::Travel).then_some(LaserMove {
            to,
            kind: MoveKind::Travel,
            block: m.block,
        });
    };
    let kind = match m.kind {
        Kind::Travel => MoveKind::Travel,
        Kind::Burn { role, .. } => {
            let numbers = block.of(role);
            MoveKind::Burn {
                feed: MmPerMin(numbers.feed.get()),
                power: PerMille(numbers.power.tenths()),
            }
        }
        Kind::Mark => {
            let numbers = block.of(Role::Main);
            MoveKind::Mark {
                feed: MmPerMin(numbers.feed.get()),
                power: PerMille(numbers.power.tenths()),
            }
        }
        Kind::Sweep { role, sweep, .. } => {
            let numbers = block.of(role);
            let (set, lowest) = (
                PerMille(numbers.power.tenths()),
                PerMille(block.numbers.options.image.lowest_power_tenths),
            );
            // each sweep move gets its own runs, so the power of a run is resolved once
            // invariant: a sweep index of a built job fits a usize
            let source = usize::try_from(sweep).ok().and_then(|k| job.sweeps.get(k));
            sweeps.push(
                source
                    .into_iter()
                    .flat_map(|sweep| sweep.runs())
                    .map(|run| SweepRun {
                        to: um(job.machine_point(run.to)),
                        power: run_power(run.level, set, lowest),
                    })
                    .collect(),
            );
            MoveKind::Sweep {
                sweep: sweeps.len() - 1,
                feed: MmPerMin(numbers.feed.get()),
            }
        }
        Kind::RunOut(role) => MoveKind::RunOut {
            feed: MmPerMin(block.of(role).feed.get()),
        },
        Kind::Z(z) => MoveKind::Z {
            z: Length(z),
            feed: MmPerMin(block.of(Role::Main).feed.get()),
        },
    };
    Some(LaserMove {
        to,
        kind,
        block: m.block,
    })
}
