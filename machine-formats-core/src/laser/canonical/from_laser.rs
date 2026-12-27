//! The canonical program of a laser job (ADR bw87, S1-C13, S1-C15 to S1-C17): its moves become
//! `G0` or `G1` with the power in force, its blocks air assist (`M8`, `M9`) with the air pump's
//! flow marker, a sweep a raster line (E5).

use super::super::program::{LaserBlock, LaserMove, LaserProgram, MoveKind, SweepRun, Um};
use super::{AIR_PUMP_ADDON, AirWord};
use crate::gcode::canonical::{
    Axes, Coolant, Feed, Head, Instruction, JobMode, Length, Level, OutputWord, PerMille, Program,
    RasterRun, clean_comment, head_after, raster_is_line,
};
use crate::units::MmPerMin;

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

/// The canonical program of `program`: `air` is how the machine's air pump takes its flow, so the
/// blocks' flow is an add-on marker or an output change. Also the indexes in the program's body of the instruction of
/// the job's first move and of its last reference mark, `None` for a job without marks: a client
/// names the marks' span by the lines they start on (`SubmitJobMap.marks`).
#[must_use]
pub fn from_laser_program(program: &LaserProgram, air: AirWord) -> (Program, Option<[usize; 2]>) {
    let mut out = Program::new(JobMode::Laser);
    out.relative = program.relative;
    out.home_first = program.homes;
    out.header = header_of(program);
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
    let mark_end = program.marks.and_then(|_| {
        body.iter()
            .rposition(|m| matches!(m.kind, MoveKind::Mark { .. }))
    });
    let (mut first_move, mut last_mark) = (None, None);
    for (index, m) in body.iter().enumerate() {
        let Some(blk) = program.blocks.get(m.block) else {
            if index == 0 {
                first_move = Some(b.body.len());
            }
            if m.kind == MoveKind::Travel {
                b.push(Instruction::Traverse(at(m.to)));
            }
            continue;
        };
        if block != Some(m.block) {
            block = Some(m.block);
            block_start(&mut b, blk, air, &mut air_on);
        }
        if index == 0 {
            first_move = Some(b.body.len());
        }
        if Some(index) == mark_end {
            last_mark = Some(b.body.len());
        }
        push_move(&mut b, program, m, origin);
    }
    b.push(Instruction::SpindleOff);
    if let Some(last) = last {
        b.push(Instruction::Traverse(at(last.to)));
    }
    b.push(Instruction::End);
    out.body = b.body;
    let marks = first_move.zip(last_mark).map(|(first, last)| [first, last]);
    (out, marks)
}

/// The header comments: the maker's notes when the program has them, else its title, machine and
/// blocks.
fn header_of(program: &LaserProgram) -> Vec<String> {
    if let Some(notes) = &program.notes {
        return notes.iter().map(|n| clean_comment(n)).collect();
    }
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
}

/// The instruction(s) of move `m`, placed against `origin`.
fn push_move(b: &mut Build, program: &LaserProgram, m: &LaserMove, origin: Um) {
    let at = |to: Um| Axes::xy(Length(to.x - origin.x), Length(to.y - origin.y));
    match m.kind {
        MoveKind::Travel => b.push(Instruction::Traverse(at(m.to))),
        MoveKind::Burn { feed, power } | MoveKind::Mark { feed, power } => {
            b.push(burn(at(m.to), feed, power));
        }
        MoveKind::RunOut { feed } => b.push(burn(at(m.to), feed, PerMille(0))),
        MoveKind::Z { z, feed } => b.push(burn(Axes::z(z), feed, PerMille(0))),
        MoveKind::Sweep { sweep, feed } => {
            for instruction in sweep_of(program, sweep, feed, origin, b.head) {
                b.push(instruction);
            }
        }
    }
}

fn burn(to: Axes, feed: MmPerMin, power: PerMille) -> Instruction {
    Instruction::Feed {
        to,
        feed: Some(Feed(i64::from(feed.0) * 1000)),
        power: Some(power),
    }
}

/// The air assist and the pump's flow a block starts with.
fn block_start(b: &mut Build, block: &LaserBlock, air: AirWord, air_on: &mut bool) {
    if let Some(flow) = block.flow {
        match air {
            AirWord::None => {}
            AirWord::Marker => b.push(Instruction::Addon {
                id: AIR_PUMP_ADDON.to_owned(),
                value: flow,
            }),
            // a pin sets its level with the motion (`M67`, laser off), a hook at a standstill (`M68`)
            AirWord::Output { output, on_hook } => b.push(Instruction::Output {
                word: if on_hook {
                    OutputWord::Analog
                } else {
                    OutputWord::AnalogWithMotion
                },
                index: output.get(),
                level: Some(Level(i64::from(flow) * 1000)),
            }),
        }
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
    feed: MmPerMin,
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
            power: r.power,
        })
        .collect();
    if raster_is_line([head[0], head[1]], &stretches) {
        return vec![Instruction::RasterLine {
            feed: Some(Feed(i64::from(feed.0) * 1000)),
            runs: stretches,
        }];
    }
    stretches
        .iter()
        .map(|r| burn(Axes::xy(r.to[0], r.to[1]), feed, r.power))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: i64, y: i64) -> Um {
        Um { x, y }
    }

    fn mv(to: Um, kind: MoveKind, block: usize) -> LaserMove {
        LaserMove { to, kind, block }
    }

    /// A first move that names no block must not drop the marks' span.
    #[test]
    fn a_first_move_without_a_block_keeps_the_marks_span() {
        let mark = MoveKind::Mark {
            feed: MmPerMin(1000),
            power: PerMille(500),
        };
        let program = LaserProgram {
            title: "t".to_owned(),
            machine_name: "m".to_owned(),
            homes: false,
            relative: false,
            constant_power: false,
            max_power: 1000,
            header_lines: Vec::new(),
            footer_lines: Vec::new(),
            home: Um::default(),
            blocks: vec![LaserBlock {
                name: "b".to_owned(),
                air: false,
                flow: None,
                switches: Vec::new(),
            }],
            moves: vec![
                mv(at(1000, 0), MoveKind::Travel, 7),
                mv(at(2000, 0), mark, 0),
                mv(Um::default(), MoveKind::Travel, 0),
            ],
            marks: Some([at(1000, 0), at(2000, 0)]),
            sweeps: Vec::new(),
            notes: None,
            end_switches: Vec::new(),
            origins: Vec::new(),
        };
        let (out, marks) = from_laser_program(&program, AirWord::None);
        // LaserArm, then the block-less travel (the first move), then the mark
        assert_eq!(marks, Some([1, 2]));
        assert!(matches!(out.body[1], Instruction::Traverse(_)));
    }
}
