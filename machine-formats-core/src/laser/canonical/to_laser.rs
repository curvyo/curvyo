//! The typed laser program of a canonical laser job (ADR bw87, S1-C6, S1-C13): its blocks start
//! where the air assist or the pump's flow change, the header comments are the job's notes.

use super::super::program::{
    BlockChange, LaserBlock, LaserMove, LaserProgram, MoveKind, SweepRun, Um,
};
use super::{AIR_PUMP_ADDON, LaserContext};
use crate::gcode::Switch;
use crate::gcode::canonical::{Action, Resolved, unsupported};
use crate::gcode::canonical::{
    Axes, Coolant, Feed, Head, Instruction, JobMode, Length, Program, Unsupported, whole_of,
};
use crate::units::MmPerMin;

/// The typed laser program of `program`.
///
/// # Errors
/// [`Unsupported`] for an instruction the GRBL writer cannot write yet, and for an output the
/// machine does not map (slice 1 maps the air pump's flow, output 0, where the machine has one).
pub fn to_laser_program(
    program: &Program,
    context: &LaserContext,
) -> Result<LaserProgram, Unsupported> {
    to_laser_program_with(program, context, &Resolved::none())
}

/// [`to_laser_program`] with the output changes `resolved` (S2-C3, S2-C4, S2-C8): a switch is
/// written before the next block's first move, laser off, or after the last block.
///
/// # Errors
/// As [`to_laser_program`].
pub(crate) fn to_laser_program_with(
    program: &Program,
    context: &LaserContext,
    resolved: &Resolved,
) -> Result<LaserProgram, Unsupported> {
    if program.mode != JobMode::Laser {
        return Err(Unsupported::new(0, "a spindle job on a laser dialect"));
    }
    let mut r = Reverse {
        out: LaserProgram {
            title: program.header.first().cloned().unwrap_or_default(),
            machine_name: String::new(),
            homes: program.home_first,
            relative: program.relative,
            constant_power: true,
            max_power: context.max_power,
            header_lines: context.header_lines.clone(),
            footer_lines: context.footer_lines.clone(),
            home: Um::default(),
            blocks: Vec::new(),
            moves: Vec::new(),
            marks: None,
            sweeps: Vec::new(),
            notes: Some(program.header.clone()),
            end_switches: Vec::new(),
            origins: Vec::new(),
        },
        context,
        resolved,
        pending: Vec::new(),
        head: [0; 3],
        armed: false,
        air: false,
        flow: None,
        flow_open: false,
        fresh: true,
    };
    let skip = split_end(&program.body)?;
    for (index, instruction) in program.body.iter().enumerate() {
        if !skip.contains(&index) {
            r.instruction(index, instruction)?;
        }
    }
    if !r.armed {
        return Err(Unsupported::new(0, "a laser job without M3 S0 or M4 S0"));
    }
    r.out.end_switches = std::mem::take(&mut r.pending);
    if let (true, Some(flow)) = (r.flow_open, r.flow) {
        // the pump's last change has no block after it: it is written with the end
        r.out.end_switches.insert(0, BlockChange::Flow(flow));
    }
    Ok(r.out)
}

/// The indexes of the end the writer writes itself, `M2` and the `M5` before the one travel that
/// may follow it; comments between them stay.
fn split_end(body: &[Instruction]) -> Result<Vec<usize>, Unsupported> {
    let comment = |i: usize| matches!(body[i], Instruction::Comment(_));
    let mut skip = Vec::new();
    let mut end = body.len();
    while end > 0 && comment(end - 1) {
        end -= 1;
    }
    if end > 0 && matches!(body[end - 1], Instruction::End) {
        skip.push(end - 1);
        end -= 1;
    }
    let Some(off) = body[..end]
        .iter()
        .rposition(|i| matches!(i, Instruction::SpindleOff))
    else {
        return Ok(skip);
    };
    let after = &body[off + 1..end];
    let travels = after
        .iter()
        .filter(|i| matches!(i, Instruction::Traverse(_)))
        .count();
    let only = after
        .iter()
        .all(|i| matches!(i, Instruction::Traverse(_) | Instruction::Comment(_)));
    if travels > 1
        || !only
        || body[..off]
            .iter()
            .any(|i| matches!(i, Instruction::SpindleOff))
    {
        return Err(Unsupported::new(off, "M5 inside the job"));
    }
    skip.push(off);
    Ok(skip)
}

#[allow(clippy::struct_excessive_bools)]
// four independent states of the job being read
struct Reverse<'a> {
    out: LaserProgram,
    context: &'a LaserContext,
    resolved: &'a Resolved,
    /// The switches the next block starts with.
    pending: Vec<BlockChange>,
    head: Head,
    armed: bool,
    air: bool,
    flow: Option<u8>,
    /// Whether `flow` changed since the last block started, so no block carries it yet.
    flow_open: bool,
    /// Whether the next move starts a block.
    fresh: bool,
}

impl Reverse<'_> {
    fn block(&mut self) -> usize {
        if self.fresh || self.out.blocks.is_empty() {
            let switches = std::mem::take(&mut self.pending);
            self.out.blocks.push(LaserBlock {
                name: String::new(),
                air: self.air,
                flow: self.flow,
                switches,
            });
            // a flow written after a switch of the same stop is the last one the next block carries
            if let Some(BlockChange::Flow(flow)) = self.out.blocks.last().and_then(|b| {
                b.switches
                    .iter()
                    .rfind(|s| matches!(s, BlockChange::Flow(_)))
            }) {
                self.flow = Some(*flow);
            }
            self.flow_open = false;
            self.fresh = false;
        }
        self.out.blocks.len() - 1
    }

    fn push(&mut self, index: usize, m: LaserMove) {
        self.out
            .origins
            .push(u32::try_from(index + 1).unwrap_or(u32::MAX));
        self.out.moves.push(m);
    }

    fn target(&self, index: usize, to: Axes) -> Result<Um, Unsupported> {
        if to.z.is_some() {
            return Err(Unsupported::new(index, "Z in a laser move"));
        }
        let pick = |k: usize, v: Option<Length>| v.map_or(self.head[k], |v| v.0);
        Ok(Um::new(pick(0, to.x), pick(1, to.y)))
    }

    fn feed_of(index: usize, feed: Option<Feed>) -> Result<MmPerMin, Unsupported> {
        feed.and_then(|f| u32::try_from(whole_of(f.0)).ok())
            .map(MmPerMin)
            .ok_or_else(|| Unsupported::new(index, "a move without F"))
    }

    fn instruction(&mut self, index: usize, instruction: &Instruction) -> Result<(), Unsupported> {
        match instruction {
            Instruction::Comment(_) => return Ok(()),
            Instruction::LaserArm { dynamic } => {
                if self.armed || !self.out.moves.is_empty() {
                    return Err(Unsupported::new(index, "M3 or M4 inside the job"));
                }
                self.armed = true;
                self.out.constant_power = !dynamic;
            }
            Instruction::Coolant(Coolant::Flood) => self.set_air(true),
            Instruction::Coolant(Coolant::Off) => self.set_air(false),
            Instruction::Dwell(_) if self.resolved.skips(index) => {}
            Instruction::Addon { .. } | Instruction::Output { .. } => {
                self.output(index, instruction)?;
            }
            Instruction::Traverse(to) => {
                let at = self.target(index, *to)?;
                let block = self.block();
                self.push(
                    index,
                    LaserMove {
                        to: at,
                        kind: MoveKind::Travel,
                        block,
                    },
                );
                self.head = [at.x, at.y, self.head[2]];
            }
            Instruction::Feed {
                to,
                feed,
                power: Some(power),
            } => {
                let feed = Self::feed_of(index, *feed)?;
                let block = self.block();
                if to.x.is_none() && to.y.is_none() {
                    let z = to.z.map_or(self.head[2], |z| z.0);
                    self.push(
                        index,
                        LaserMove {
                            to: Um::new(self.head[0], self.head[1]),
                            kind: MoveKind::Z { z: Length(z), feed },
                            block,
                        },
                    );
                    self.head[2] = z;
                } else {
                    let at = self.target(index, *to)?;
                    let kind = if power.0 == 0 {
                        MoveKind::RunOut { feed }
                    } else {
                        MoveKind::Burn {
                            feed,
                            power: *power,
                        }
                    };
                    self.push(
                        index,
                        LaserMove {
                            to: at,
                            kind,
                            block,
                        },
                    );
                    self.head = [at.x, at.y, self.head[2]];
                }
            }
            Instruction::RasterLine { feed, runs } => {
                let feed = Self::feed_of(index, *feed)?;
                let block = self.block();
                let sweep: Vec<SweepRun> = runs
                    .iter()
                    .map(|r| SweepRun {
                        to: Um::new(r.to[0].0, r.to[1].0),
                        power: r.power,
                    })
                    .collect();
                let to = sweep.last().map_or(Um::default(), |r| r.to);
                self.out.sweeps.push(sweep);
                let sweep = self.out.sweeps.len() - 1;
                self.push(
                    index,
                    LaserMove {
                        to,
                        kind: MoveKind::Sweep { sweep, feed },
                        block,
                    },
                );
                self.head = [to.x, to.y, self.head[2]];
            }
            Instruction::Arc { .. } => {
                return Err(Unsupported::new(index, "an arc in a laser job"));
            }
            Instruction::Dwell(_) => return Err(Unsupported::new(index, "G4")),
            Instruction::Pause => return Err(Unsupported::new(index, "M0")),
            other => return Err(Unsupported::new(index, unsupported(other))),
        }
        Ok(())
    }

    /// An output word or an add-on marker: the air pump's flow, or a switch before the next block.
    fn output(&mut self, index: usize, instruction: &Instruction) -> Result<(), Unsupported> {
        match (instruction, self.resolved.action(index)) {
            (Instruction::Addon { id, value }, _)
                if id == AIR_PUMP_ADDON && self.context.air_pump =>
            {
                self.set_flow(*value);
            }
            (_, Some(Action::Switch(switch))) => self.switch(switch.clone()),
            (_, Some(Action::Flow(flow))) => {
                self.set_flow(*flow);
            }
            (Instruction::Addon { id, .. }, None) => {
                return Err(Unsupported::addon_not_mapped(index, id));
            }
            (Instruction::Output { index: k, .. }, None) => {
                return Err(Unsupported::not_mapped(index, *k));
            }
            _ => {}
        }
        Ok(())
    }

    /// The pump's flow: carried by the next block, or after the switches already waiting for it so
    /// the file's order stays.
    fn set_flow(&mut self, flow: u8) {
        if self.pending.is_empty() {
            self.flow = Some(flow);
            self.flow_open = true;
            self.fresh = true;
        } else {
            self.pending.push(BlockChange::Flow(flow));
        }
    }

    fn switch(&mut self, switch: Switch) {
        self.pending.push(BlockChange::Output(switch));
        self.fresh = true;
    }

    fn set_air(&mut self, on: bool) {
        self.air = on;
        self.fresh = true;
    }
}
