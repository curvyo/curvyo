//! The canonical program of a laser job (ADR bw87, S1-C13, S1-C15 to S1-C17): its moves become
//! `G0` or `G1` with the power in force, its blocks air assist (`M8`, `M9`) with the air pump's
//! flow marker, a sweep a raster line (E5).

use super::super::program::{LaserBlock, LaserProgram, MoveKind, SweepRun, Um};
use super::AIR_PUMP_ADDON;
use crate::gcode::canonical::{
    Axes, Coolant, Feed, Head, Instruction, JobMode, Length, PerMille, Program, RasterRun,
    clean_comment, head_after, raster_is_line,
};

/// The instructions so far and where the head stands after them.
struct Build {
    body: Vec<Instruction>,
    head: Head,
}

impl Build {
    fn push(&mut self, instruction: Instruction) {
        self.head = head_after(self.head, &instruction);
        self.body.push(instruction);
    }
}

/// The canonical program of `program`: `air_pump` is whether the machine has an air pump, so the
/// blocks' flow is an output change.
#[must_use]
pub fn from_laser_program(program: &LaserProgram, air_pump: bool) -> Program {
    let mut out = Program::new(JobMode::Laser);
    out.relative = program.relative;
    out.header = if let Some(notes) = &program.notes {
        notes.iter().map(|n| clean_comment(n)).collect()
    } else {
        let mut header = vec![
            clean_comment(&program.title),
            clean_comment(&format!("Machine: {}", program.machine_name)),
        ];
        header.extend(
            program
                .blocks
                .iter()
                .enumerate()
                .map(|(i, b)| clean_comment(&format!("{} {}", i + 1, b.name))),
        );
        header
    };
    let origin = if program.relative {
        program.home
    } else {
        Um::default()
    };
    let at = |to: Um| Axes::xy(Length(to.x - origin.x), Length(to.y - origin.y));
    let mut b = Build {
        body: Vec::with_capacity(program.moves.len() + 8),
        head: [0; 3],
    };
    b.push(Instruction::LaserArm {
        dynamic: !program.constant_power,
    });
    let (last, body) = match program.moves.split_last() {
        Some((last, body)) if last.kind == MoveKind::Travel => (Some(last), body),
        _ => (None, program.moves.as_slice()),
    };
    let (mut block, mut air_on) = (None, false);
    for m in body {
        let Some(blk) = program.blocks.get(m.block) else {
            if m.kind == MoveKind::Travel {
                b.push(Instruction::Traverse(at(m.to)));
            }
            continue;
        };
        if block != Some(m.block) {
            block = Some(m.block);
            block_start(&mut b, blk, air_pump, &mut air_on);
        }
        match m.kind {
            MoveKind::Travel => b.push(Instruction::Traverse(at(m.to))),
            MoveKind::Burn { feed, tenths } | MoveKind::Mark { feed, tenths } => {
                b.push(burn(at(m.to), feed, tenths));
            }
            MoveKind::RunOut { feed } => b.push(burn(at(m.to), feed, 0)),
            MoveKind::Z { z, feed } => b.push(burn(Axes::z(Length(z)), feed, 0)),
            MoveKind::Sweep { sweep, feed } => {
                for instruction in sweep_of(program, sweep, feed, origin, b.head) {
                    b.push(instruction);
                }
            }
        }
    }
    b.push(Instruction::SpindleOff);
    if let Some(last) = last {
        b.push(Instruction::Traverse(at(last.to)));
    }
    b.push(Instruction::End);
    out.body = b.body;
    out
}

fn burn(to: Axes, feed: u32, tenths: u16) -> Instruction {
    Instruction::Feed {
        to,
        feed: Some(Feed(i64::from(feed) * 1000)),
        power: Some(PerMille(tenths)),
    }
}

/// The air assist and the pump's flow a block starts with.
fn block_start(b: &mut Build, block: &LaserBlock, air_pump: bool, air_on: &mut bool) {
    if air_pump && let Some(flow) = block.flow {
        b.push(Instruction::Addon {
            id: AIR_PUMP_ADDON.to_owned(),
            value: flow,
        });
    }
    if block.air != *air_on {
        *air_on = block.air;
        b.push(Instruction::Coolant(if block.air {
            Coolant::Flood
        } else {
            Coolant::Off
        }));
    }
}

/// The sweep `sweep` as a raster line when its stretches lie on one line from the head, else as
/// one `G1` per stretch.
fn sweep_of(
    program: &LaserProgram,
    sweep: usize,
    feed: u32,
    origin: Um,
    head: Head,
) -> Vec<Instruction> {
    let runs = program.sweeps.get(sweep).map_or(&[][..], Vec::as_slice);
    if runs.is_empty() {
        return Vec::new();
    }
    let stretches: Vec<RasterRun> = runs
        .iter()
        .map(|r: &SweepRun| RasterRun {
            to: [Length(r.to.x - origin.x), Length(r.to.y - origin.y)],
            power: PerMille(r.tenths),
        })
        .collect();
    if raster_is_line([head[0], head[1]], &stretches) {
        return vec![Instruction::RasterLine {
            feed: Some(Feed(i64::from(feed) * 1000)),
            runs: stretches,
        }];
    }
    stretches
        .iter()
        .map(|r| burn(Axes::xy(r.to[0], r.to[1]), feed, r.power.0))
        .collect()
}
