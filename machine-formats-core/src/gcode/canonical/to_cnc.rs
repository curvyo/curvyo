//! Turns a canonical spindle program into the typed program the dialect writers read (ADR bw87,
//! S1-C6, S1-C14), refusing by instruction index what they cannot say yet.

use std::collections::BTreeMap;

use super::expand::expand_hole;
use super::outputs::{Action, Resolved};
use super::program::{Axes, DrillHole, Instruction, JobMode, Program, head_after};
use super::units::{Length, spell};
use super::unsupported::Unsupported;
use crate::gcode::{
    ArcTo, DrillCycle, Extra, JobTool, Mm, Move, MoveKind, Program as Typed, ToolRun, WorkPoint,
};
use crate::units::{Depth, FeedMmMin, Peck, Rpm, Seconds};

/// A spindle job as the dialect writers read it: its typed program and the speed it starts at.
#[derive(Debug, Clone, PartialEq)]
pub struct SpindleJob {
    /// The moves, the tool runs, the Drills and the speeds.
    pub program: Typed,
    /// The spindle's speed at the start.
    pub rpm: Rpm,
    /// The raised safe Z (E6) of a change, by the index of its run in `program.runs`: the z in
    /// micrometres and the index of the change's instruction in the body.
    pub raised: BTreeMap<usize, (Length, usize)>,
}

fn mm(um: i64) -> f64 {
    #[allow(clippy::cast_precision_loss)] // exact: micrometres far below 2^53
    let v = um as f64 / 1000.0;
    v
}

fn no(index: usize, what: impl Into<String>) -> Unsupported {
    Unsupported::new(index, what)
}

fn feed(index: usize, f: Option<super::units::Feed>) -> Result<Option<FeedMmMin>, Unsupported> {
    f.map(|f| {
        FeedMmMin::new(mm(f.0)).ok_or_else(|| {
            Unsupported::out_of_range(index, format!("F{}", spell(f.0)), "1 to 50000 mm/min")
        })
    })
    .transpose()
}

struct Reverse<'a> {
    typed: Typed,
    tools: &'a [(usize, JobTool)],
    resolved: &'a Resolved,
    safe: Mm,
    head: [i64; 3],
    /// Whether a move named a Z yet: before it the head's height is not known.
    z_known: bool,
    rpm: Option<Rpm>,
    /// The speed in force.
    speed: Option<Rpm>,
    /// Whether the next move starts a new operation.
    fresh: bool,
    /// The 1-based index of the instruction being read: the origin of what it adds.
    origin: u32,
    /// The origin of the spindle word that set the speed in force.
    speed_origin: u32,
    /// What the spindle does.
    spin: Spin,
    /// The raised safe Z of the changes read so far, by run index.
    raised: BTreeMap<usize, (Length, usize)>,
}

/// What the spindle does at the point of the program being read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Spin {
    /// Clockwise: the writer's own `M3 S` follows the operations' speeds.
    Clockwise,
    /// Counter-clockwise: the next `M3` is written as it stands.
    CounterClockwise,
    /// Off (`M5`): no move may follow before a spindle word.
    Off,
}

/// How many instructions at the end the writers write themselves: the end, `M5` and the retract
/// to the safe height `safe` (in µm), in either order, with comments between them left. A last
/// move to another height stays a move, and so does a retract that comes before the `M5` while the
/// head is still below the safe height: the writer stops the spindle before its own raise.
fn written_tail(body: &[Instruction], safe: i64) -> usize {
    let mut end = body.len();
    let (mut ended, mut off, mut retract) = (false, false, false);
    loop {
        let mut k = end;
        while k > 0 && matches!(body[k - 1], Instruction::Comment(_)) {
            k -= 1;
        }
        let Some(last) = k.checked_sub(1).map(|k| &body[k]) else {
            return end;
        };
        match last {
            Instruction::End if !ended && !off && !retract => ended = true,
            Instruction::SpindleOff if !off => off = true,
            Instruction::Traverse(a)
                if !retract
                    && a.x.is_none()
                    && a.y.is_none()
                    && a.z == Some(Length(safe))
                    && (!off || height_before(body, k - 1) >= safe) =>
            {
                retract = true;
            }
            _ => return end,
        }
        end = k - 1;
    }
}

/// The head's Z in µm before the instruction at `index`.
fn height_before(body: &[Instruction], index: usize) -> i64 {
    body[..index].iter().fold([0; 3], head_after)[2]
}

/// The typed program and the starting speed of `program`, with `tools` the job's tool table
/// (the T number and the tool) and `safe` the height the Drills clear to.
///
/// # Errors
/// [`Unsupported`] for an instruction the typed writers cannot write yet.
pub fn to_spindle_job(
    program: &Program,
    tools: &[(usize, JobTool)],
    safe: Mm,
) -> Result<SpindleJob, Unsupported> {
    to_spindle_job_with(program, tools, safe, &Resolved::none())
}

/// [`to_spindle_job`] with the output changes `resolved` (S2-C3, S2-C4): a hook switch or a pin
/// word is written between the moves where the job has it.
///
/// # Errors
/// As [`to_spindle_job`].
pub(crate) fn to_spindle_job_with(
    program: &Program,
    tools: &[(usize, JobTool)],
    safe: Mm,
    resolved: &Resolved,
) -> Result<SpindleJob, Unsupported> {
    if program.mode != JobMode::Spindle {
        return Err(no(0, "a laser job on a spindle dialect"));
    }
    if program.relative {
        return Err(no(0, "G91 in a spindle job"));
    }
    let end = written_tail(&program.body, round(safe.0));
    let mut r = Reverse {
        typed: Typed::default(),
        tools,
        resolved,
        safe,
        head: [0; 3],
        z_known: false,
        rpm: None,
        speed: None,
        fresh: true,
        origin: 0,
        speed_origin: 0,
        spin: Spin::Clockwise,
        raised: BTreeMap::new(),
    };
    r.typed.work_offset = program.work_offset;
    r.tail_origins(&program.body, end, round(safe.0));
    let body = &program.body[..end];
    let mut index = 0;
    while index < body.len() {
        r.origin = u32::try_from(index + 1).unwrap_or(u32::MAX);
        index += r.instruction(index, body)?;
    }
    let rpm = r.rpm.ok_or_else(|| no(0, "a spindle job without M3 S"))?;
    Ok(SpindleJob {
        program: r.typed,
        rpm,
        raised: r.raised,
    })
}

impl Reverse<'_> {
    /// The operation the next move belongs to: a new one when something changed since the last.
    fn operation(&mut self, index: usize, drill: Option<DrillCycle>) -> Result<usize, Unsupported> {
        let speed = self.speed.ok_or_else(|| no(index, "a move before M3 S"))?;
        if self.spin == Spin::Off {
            return Err(no(index, "a move with the spindle off"));
        }
        if self.fresh || self.typed.speeds.is_empty() || drill.is_some() {
            self.typed.speeds.push(speed);
            self.typed.origins.operations.push(self.speed_origin);
            self.typed.drills.push(drill);
            self.fresh = false;
        }
        Ok(self.typed.speeds.len() - 1)
    }

    fn point(&self, to: Axes) -> [i64; 3] {
        let mut at = self.head;
        for (k, v) in to.array().into_iter().enumerate() {
            if let Some(v) = v {
                at[k] = v.0;
            }
        }
        at
    }

    /// Reads the instruction at `index` of `body` and returns how many it used.
    fn instruction(&mut self, index: usize, body: &[Instruction]) -> Result<usize, Unsupported> {
        let instruction = &body[index];
        match instruction {
            Instruction::Comment(_) => {}
            Instruction::ToolChange { tool, safe_z } => {
                self.tool_change(index, body, usize::from(tool.0), *safe_z)?;
            }
            Instruction::SpindleOn { reverse, speed } => {
                self.spindle_on(index, instruction, *reverse, speed.0)?;
            }
            Instruction::SpindleOff => {
                self.guard_extra(index, instruction)?;
                self.extra(Extra::SpindleOff);
                self.spin = Spin::Off;
            }
            Instruction::Dwell(_) if self.resolved.skips(index) => {}
            Instruction::Dwell(d) => {
                self.guard_extra(index, instruction)?;
                #[allow(clippy::cast_precision_loss)] // invariant: milliseconds far below 2^53
                self.extra(Extra::Dwell(Seconds(d.0 as f64 / 1000.0)));
            }
            Instruction::Pause => {
                self.guard_extra(index, instruction)?;
                self.extra(Extra::Pause);
            }
            Instruction::Output { index: k, .. } => match self.resolved.action(index) {
                Some(Action::Switch(switch)) => {
                    // no guard: at the job's start or right after a change it is written where
                    // the writer has its word (S2-C7, permit over refuse)
                    self.extra(Extra::Switch(switch.clone()));
                }
                _ => return Err(Unsupported::not_mapped(index, *k)),
            },
            Instruction::Addon { id, .. } => match self.resolved.action(index) {
                Some(Action::Switch(switch)) => {
                    // no guard: at the job's start or right after a change it is written where
                    // the writer has its word (S2-C7, permit over refuse)
                    self.extra(Extra::Switch(switch.clone()));
                }
                _ => return Err(Unsupported::addon_not_mapped(index, id)),
            },
            Instruction::Coolant(c) => {
                self.guard_extra(index, instruction)?;
                self.extra(Extra::Coolant(*c));
            }
            Instruction::Traverse(to) => {
                let operation = self.operation(index, None)?;
                self.push_move(MoveKind::Rapid, *to, None, operation, None);
            }
            Instruction::Feed {
                to,
                feed: f,
                power: None,
            } => {
                let f = feed(index, *f)?;
                let operation = self.operation(index, None)?;
                self.push_move(MoveKind::Cut, *to, f, operation, None);
            }
            Instruction::Arc {
                to,
                centre,
                clockwise,
                feed: f,
            } => {
                let f = feed(index, *f)?;
                let operation = self.operation(index, None)?;
                let at = self.point(*to);
                if !on_circle(self.head, *centre, at) {
                    return Err(no(index, "an arc whose end is not on its circle"));
                }
                let z = at[2];
                let arc = ArcTo {
                    centre: WorkPoint::mm(mm(centre[0].0), mm(centre[1].0), mm(z)),
                    clockwise: *clockwise,
                };
                self.push_move(MoveKind::Cut, *to, f, operation, Some(arc));
            }
            Instruction::Drill(first) => return self.drill(index, body, first),
            other => return Err(no(index, unsupported(other))),
        }
        Ok(1)
    }

    fn tool_change(
        &mut self,
        index: usize,
        body: &[Instruction],
        number: usize,
        raise: Option<Length>,
    ) -> Result<(), Unsupported> {
        let mut tool = self
            .tools
            .iter()
            .find(|(n, _)| *n == number)
            .map(|(_, t)| t.clone())
            .ok_or_else(|| no(index, format!("T{number}, which is not in the job's tools")))?;
        let first_move = self.typed.moves.len();
        if self.typed.runs.is_empty() && first_move > 0 {
            return Err(no(index, "a tool change after the first move"));
        }
        let first = self.typed.runs.is_empty();
        if !first {
            if self.head[2] < round(self.safe.0) {
                return Err(no(index, "a tool change below the safe height"));
            }
            // the speed of this change: the spindle word before its first move, else the tool's
            // own (never the speed another change of the same tool was given)
            let word = body[index + 1..]
                .iter()
                .take_while(|i| !is_motion(i))
                .filter_map(|i| match i {
                    Instruction::SpindleOn { speed, .. } => Some(speed.0),
                    _ => None,
                })
                .last();
            if let Some(word) = word {
                tool.rpm = Rpm::new(u64::from(word))
                    .ok_or_else(|| no(index, "a spindle speed above 100000"))?;
            }
        }
        if let Some(z) = raise {
            if first {
                return Err(no(index, "a raised safe Z before the first tool"));
            }
            self.raised.insert(self.typed.runs.len(), (z, index));
        }
        self.typed.runs.push(ToolRun {
            number,
            first_move,
            tool: tool.clone(),
        });
        self.typed.origins.runs.push(self.origin);
        if !first {
            self.speed = Some(tool.rpm);
            self.speed_origin = self.origin;
            self.fresh = true;
            self.spin = Spin::Clockwise;
        }
        Ok(())
    }

    /// `M3 S` or `M4 S`: the first one is the start, a later `M3` follows the speeds of the
    /// operations, an `M4` and every word after it is written as it stands.
    fn spindle_on(
        &mut self,
        index: usize,
        instruction: &Instruction,
        reverse: bool,
        rpm: u32,
    ) -> Result<(), Unsupported> {
        let rpm =
            Rpm::new(u64::from(rpm)).ok_or_else(|| no(index, "a spindle speed above 100000"))?;
        if self.rpm.is_none() {
            self.rpm = Some(rpm);
            self.typed.start_reverse = reverse;
            self.typed.origins.start = self.origin;
        } else if reverse || self.spin == Spin::CounterClockwise {
            self.guard_extra(index, instruction)?;
            self.extra(Extra::SpindleOn { reverse, rpm });
        }
        self.spin = if reverse {
            Spin::CounterClockwise
        } else {
            Spin::Clockwise
        };
        self.speed = Some(rpm);
        self.speed_origin = self.origin;
        self.fresh = true;
        Ok(())
    }

    /// Whether the writer can put the word `instruction` where the file has it: it writes a
    /// word before the next move, so one right after a change (which it writes at that move)
    /// or before the start (which it writes first) would land on the wrong side of it.
    fn guard_extra(&self, index: usize, instruction: &Instruction) -> Result<(), Unsupported> {
        let word = match instruction {
            Instruction::SpindleOff => "M5",
            Instruction::SpindleOn { reverse: true, .. } => "M4",
            Instruction::SpindleOn { .. } => "M3",
            Instruction::Dwell(_) => "G4",
            Instruction::Pause => "M0",
            _ => "M7, M8 or M9",
        };
        if self.rpm.is_none() {
            return Err(no(index, format!("{word} before the spindle start")));
        }
        let after_change = self.typed.runs.len() > 1
            && self
                .typed
                .runs
                .last()
                .is_some_and(|run| run.first_move == self.typed.moves.len());
        if after_change {
            return Err(no(index, format!("{word} right after a tool change")));
        }
        Ok(())
    }

    /// A word between the moves, written before the next one.
    fn extra(&mut self, extra: Extra) {
        self.typed.extras.push((self.typed.moves.len(), extra));
        self.typed.origins.extras.push(self.origin);
    }

    /// The origins of the end the writer writes itself.
    fn tail_origins(&mut self, body: &[Instruction], end: usize, safe: i64) {
        for (k, instruction) in body.iter().enumerate().skip(end) {
            let origin = u32::try_from(k + 1).unwrap_or(u32::MAX);
            match instruction {
                Instruction::End => self.typed.origins.end = origin,
                Instruction::SpindleOff => self.typed.origins.off = origin,
                Instruction::Traverse(a) if a.z == Some(Length(safe)) => {
                    self.typed.origins.retract = origin;
                }
                _ => {}
            }
        }
    }

    fn push_move(
        &mut self,
        kind: MoveKind,
        to: Axes,
        feed: Option<FeedMmMin>,
        operation: usize,
        arc: Option<ArcTo>,
    ) {
        let at = self.point(to);
        self.typed.moves.push(Move {
            kind,
            to: WorkPoint::mm(mm(at[0]), mm(at[1]), mm(at[2])),
            feed,
            operation,
            pass: 0,
            arc,
        });
        self.typed.origins.moves.push(self.origin);
        self.head = at;
        self.z_known |= to.z.is_some();
    }

    /// The consecutive holes of one cycle from `index`: one Drill operation whose moves are what
    /// the holes expand to.
    fn drill(
        &mut self,
        index: usize,
        body: &[Instruction],
        first: &DrillHole,
    ) -> Result<usize, Unsupported> {
        let holes: Vec<&DrillHole> = body[index..]
            .iter()
            .map_while(|i| match i {
                Instruction::Drill(h) if h.same_cycle(first) => Some(h),
                _ => None,
            })
            .collect();
        let safe = round(self.safe.0);
        let name = if first.peck.is_some() { "G83" } else { "G81" };
        if !self.z_known {
            return Err(no(index, "a drill cycle before the first Z move"));
        }
        let height = self.head[2];
        if height < safe {
            return Err(no(index, format!("{name} below the safe height")));
        }
        if first.retract.0 > height {
            return Err(no(
                index,
                format!("R{} above the safe height", spell(first.retract.0)),
            ));
        }
        let clear = Mm(mm(height));
        let depth = Depth::new(mm(-first.bottom.0))
            .ok_or_else(|| no(index, "a hole depth outside 0.1 to 1000 mm"))?;
        let peck = Peck::new(first.peck.map_or(0.0, |q| mm(q.0)))
            .ok_or_else(|| no(index, "a peck outside 0.1 to 1000 mm"))?;
        let plunge = feed(index, first.feed)?;
        let cycle = DrillCycle {
            depth,
            peck,
            retract: Mm(mm(first.retract.0)),
        };
        let operation = self.operation(index, Some(cycle))?;
        for (k, hole) in holes.iter().enumerate() {
            let at = [Mm(mm(hole.at[0].0)), Mm(mm(hole.at[1].0))];
            let moves = expand_hole(at, depth, peck, cycle.retract, clear, plunge, operation);
            let origin = self.origin + u32::try_from(k).unwrap_or(0);
            self.typed
                .origins
                .moves
                .extend(std::iter::repeat_n(origin, moves.len()));
            self.typed.moves.extend(moves);
            let after = head_after(self.head, &Instruction::Drill(**hole));
            self.head = [after[0], after[1], height];
        }
        self.fresh = true;
        Ok(holes.len())
    }
}

/// How far in µm an arc's end radius may differ from its start radius (the rounding of two
/// micrometre points, with room).
const ARC_RADIUS_TOLERANCE_UM: f64 = 5.0;

/// Whether `end` is as far from `centre` as `start` is, within [`ARC_RADIUS_TOLERANCE_UM`].
fn on_circle(start: [i64; 3], centre: [Length; 2], end: [i64; 3]) -> bool {
    #[allow(clippy::cast_precision_loss)] // invariant: micrometres far below 2^53
    let radius = |p: [i64; 3]| ((p[0] - centre[0].0) as f64).hypot((p[1] - centre[1].0) as f64);
    (radius(start) - radius(end)).abs() <= ARC_RADIUS_TOLERANCE_UM
}

/// Whether the instruction moves the head.
fn is_motion(instruction: &Instruction) -> bool {
    matches!(
        instruction,
        Instruction::Traverse(_)
            | Instruction::Feed { .. }
            | Instruction::Arc { .. }
            | Instruction::Drill(_)
    )
}

fn round(mm: f64) -> i64 {
    // invariant: machine coordinates in µm are far below 2^53
    #[allow(clippy::cast_possible_truncation)]
    let v = (mm * 1000.0).round() as i64;
    v
}

/// What an instruction the typed writers do not take is called in the refusal.
pub(crate) fn unsupported(instruction: &Instruction) -> &'static str {
    match instruction {
        Instruction::SpindleOn { reverse: true, .. } => "M4",
        Instruction::SpindleOff => "M5 inside the job",
        Instruction::Coolant(_) => "M7, M8 and M9",
        Instruction::Dwell(_) => "G4",
        Instruction::Pause => "M0",
        Instruction::Output { .. } => "an output change",
        Instruction::Addon { .. } => "an add-on marker",
        Instruction::LaserArm { .. } | Instruction::RasterLine { .. } => "a laser word",
        Instruction::Feed { .. } => "S on a feed move",
        Instruction::End => "M2 inside the job",
        Instruction::SpindleOn { .. } => "M3",
        Instruction::ToolChange { .. } => "a tool change",
        Instruction::Traverse(_) => "G0",
        Instruction::Arc { .. } => "G2 and G3",
        Instruction::Drill(_) => "a drill cycle",
        Instruction::Comment(_) => "a comment",
    }
}
