//! The canonical program of a spindle job's typed program (`gcode::Program`): what the CNC
//! generator hands over, as instructions with no dialect in them (ADR bw87, S1-C6). The moves
//! become motion blocks with the axes that change, a Drill's moves become one hole per block when
//! they are exactly what a hole expands to, and the writer's own decisions (a tool change, a
//! speed change) become `T<n> M6` and `M3 S`.

use std::collections::BTreeMap;

use super::expand::expand_hole;
use super::program::{Axes, DrillHole, Head, Instruction, JobMode, Program, head_after};
use super::units::{Feed, Length, Speed, ToolNo};
use super::write::clean_comment;
use crate::gcode::{self as g, DrillCycle, Mm, Move, MoveKind, Program as Typed};
use crate::units::{FeedMmMin, Rpm};

/// `mm` in whole micrometres, half away from zero.
fn um(mm: f64) -> i64 {
    // invariant: machine coordinates in µm are far below 2^53
    #[allow(clippy::cast_possible_truncation)]
    let v = (mm * 1000.0).round() as i64;
    v
}

fn feed_of(feed: Option<FeedMmMin>) -> Option<Feed> {
    feed.map(|f| Feed(um(f.get())))
}

/// What a spindle job's page says that its typed program does not (E6 and E7, canonical 2): the
/// changer's raised safe Z of some changes and the stock's centre.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JobData {
    /// The raised safe Z (machine Z) of a change, by the change's index (0 is the first change,
    /// the second tool run). Not the connector's run index (`JobFacts.raised` counts the first run
    /// as 0, so its key is this one plus 1).
    pub raises: BTreeMap<usize, Length>,
    /// The centre of the stock top in work X and Y (E7).
    pub stock_centre: Option<[Length; 2]>,
}

/// The canonical program of `typed` written for `title`, with the head at work zero at the start,
/// the spindle at `rpm` and `safe` the height the job ends at, and, for each move of `typed`, the
/// index in the program's body of the
/// instruction the move starts as: a move the writer drops (it goes nowhere) takes the next
/// instruction, and the moves of a hole take the hole's. A client names the block of a pass by
/// it (`SubmitJobMap`, S1-C23).
#[must_use]
pub fn from_spindle_job_mapped(
    typed: &Typed,
    title: &str,
    safe: Mm,
    rpm: Rpm,
    data: &JobData,
) -> (Program, Vec<usize>) {
    let mut starts: Vec<usize> = Vec::with_capacity(typed.moves.len());
    let mut program = Program::new(JobMode::Spindle);
    program.header = vec![clean_comment(title)];
    program.stock_centre = data.stock_centre;
    let mut b = Build {
        out: Vec::with_capacity(typed.moves.len() + 16),
        head: [0; 3],
    };
    if let Some(first) = typed.runs.first() {
        b.out.push(Instruction::ToolChange {
            tool: tool_no(first.number),
            safe_z: None,
        });
    }
    b.out.push(Instruction::SpindleOn {
        reverse: false,
        speed: Speed(rpm.get()),
    });
    let mut changes = typed.runs.iter().skip(1).enumerate().peekable();
    let (mut running, mut last_operation) = (rpm, None);
    let mut plain_until = 0;
    let mut i = 0;
    while i < typed.moves.len() {
        let m = &typed.moves[i];
        let new_operation = last_operation != Some(m.operation);
        last_operation = Some(m.operation);
        if let Some((change, run)) = changes.next_if(|(_, r)| r.first_move == i) {
            running = run.tool.rpm;
            b.out.push(Instruction::ToolChange {
                tool: tool_no(run.number),
                safe_z: data.raises.get(&change).copied(),
            });
        } else if new_operation
            && let Some(&speed) = typed.speeds.get(m.operation)
            && speed != running
        {
            running = speed;
            b.out.push(Instruction::SpindleOn {
                reverse: false,
                speed: Speed(speed.get()),
            });
        }
        let in_marks = typed.marks.is_some_and(|k| i <= k.last);
        let cycle = typed
            .drills
            .get(m.operation)
            .copied()
            .flatten()
            .filter(|_| !in_marks);
        if let Some(cycle) = cycle
            && i >= plain_until
        {
            if let Some((lead, holes, end)) = b.holes(typed, i, cycle, safe) {
                for lift in &typed.moves[i..i + lead] {
                    starts.push(b.out.len());
                    b.motion(lift);
                }
                for (hole, moves) in holes {
                    starts.extend(std::iter::repeat_n(b.out.len(), moves));
                    b.push(Instruction::Drill(hole));
                }
                i = end;
                continue;
            }
            // not what a hole expands to: the moves are written one by one
            plain_until = typed.moves[i..]
                .iter()
                .position(|n| n.operation != m.operation)
                .map_or(typed.moves.len(), |n| i + n);
        }
        starts.push(b.out.len());
        b.motion(m);
        i += 1;
    }
    b.out.push(Instruction::SpindleOff);
    b.push(Instruction::Traverse(Axes::z(Length(um(safe.0)))));
    b.out.push(Instruction::End);
    program.body = b.out;
    (program, starts)
}

fn tool_no(number: usize) -> ToolNo {
    ToolNo(u16::try_from(number).unwrap_or(u16::MAX))
}

struct Build {
    out: Vec<Instruction>,
    head: Head,
}

/// The end of a drill run, its holes with the moves each takes, and the move after the run.
type HoleRun = (usize, Vec<(DrillHole, usize)>, usize);

impl Build {
    fn push(&mut self, instruction: Instruction) {
        self.head = head_after(self.head, &instruction);
        self.out.push(instruction);
    }

    /// The axes of `to` that differ from where the head stands.
    fn changed(&self, to: g::WorkPoint) -> Axes {
        let new = [um(to.x()), um(to.y()), um(to.z())];
        let pick = |k: usize| (new[k] != self.head[k]).then_some(Length(new[k]));
        Axes {
            x: pick(0),
            y: pick(1),
            z: pick(2),
        }
    }

    fn motion(&mut self, m: &Move) {
        let feed = feed_of(m.feed);
        if let Some(arc) = m.arc {
            let mut to = self.changed(m.to);
            to.x = Some(Length(um(m.to.x())));
            to.y = Some(Length(um(m.to.y())));
            let centre = [Length(um(arc.centre.x())), Length(um(arc.centre.y()))];
            self.push(Instruction::Arc {
                to,
                centre,
                clockwise: arc.clockwise,
                feed,
            });
            return;
        }
        let to = self.changed(m.to);
        if to == Axes::default() {
            // the writer writes nothing for a move that goes nowhere
            return;
        }
        if m.kind == MoveKind::Rapid {
            self.push(Instruction::Traverse(to));
        } else {
            self.push(Instruction::Feed {
                to,
                feed,
                power: None,
            });
        }
    }

    /// The holes of the Drill whose moves start at `start`, and the index after its moves, when
    /// the moves are exactly what the holes expand to and the head stands at the clear height.
    #[allow(clippy::similar_names)] // invariant: left and right of one comparison
    fn holes(&self, typed: &Typed, start: usize, cycle: DrillCycle, safe: Mm) -> Option<HoleRun> {
        let operation = typed.moves[start].operation;
        let end = typed.moves[start..]
            .iter()
            .position(|m| m.operation != operation)
            .map_or(typed.moves.len(), |n| start + n);
        // the lift to the clear height the generator makes before the first hole stays a move
        let lead = typed.moves[start..end]
            .iter()
            .take_while(|m| {
                m.kind == MoveKind::Rapid
                    && m.arc.is_none()
                    && [um(m.to.x()), um(m.to.y())] == [self.head[0], self.head[1]]
            })
            .count();
        let ops = &typed.moves[start + lead..end];
        let mut spots: Vec<[f64; 2]> = Vec::new();
        for (k, m) in ops.iter().enumerate() {
            let first = k == 0 || ops[k - 1].kind != MoveKind::Plunge;
            let new_hole = spots
                .last()
                .is_none_or(|p| (p[0] - m.to.x()).hypot(p[1] - m.to.y()) > 1e-6);
            if m.kind == MoveKind::Plunge && first && new_hole {
                spots.push([m.to.x(), m.to.y()]);
            }
        }
        let plunge = ops
            .iter()
            .find(|m| m.kind == MoveKind::Plunge)
            .and_then(|m| m.feed);
        // before the first motion the writer's own `G0 Z<safe>` puts the head at the clear height
        let moved = self.out.iter().any(|i| {
            matches!(
                i,
                Instruction::Traverse(_)
                    | Instruction::Feed { .. }
                    | Instruction::Arc { .. }
                    | Instruction::Drill(_)
            )
        });
        let at_clear = lead > 0 && um(typed.moves[start + lead - 1].to.z()) == um(safe.0);
        if spots.is_empty() || (moved && !at_clear && self.head[2] != um(safe.0)) {
            return None;
        }
        let expected: Vec<Move> = spots
            .iter()
            .flat_map(|&at| {
                expand_hole(
                    [Mm(at[0]), Mm(at[1])],
                    cycle.depth,
                    cycle.peck,
                    cycle.retract,
                    safe,
                    plunge,
                    operation,
                )
            })
            .collect();
        let same = |left: &Move, right: &Move| {
            (left.kind == MoveKind::Rapid) == (right.kind == MoveKind::Rapid)
                && [left.to.x(), left.to.y(), left.to.z()].map(um)
                    == [right.to.x(), right.to.y(), right.to.z()].map(um)
                && left.feed.map(|f| um(f.get())) == right.feed.map(|f| um(f.get()))
                && left.arc.is_none()
        };
        if expected.len() != ops.len() || !expected.iter().zip(ops).all(|(a, b)| same(a, b)) {
            return None;
        }
        let holes = spots
            .iter()
            .map(|at| {
                let hole = DrillHole {
                    at: [Length(um(at[0])), Length(um(at[1]))],
                    bottom: Length(-cycle.depth.um()),
                    retract: Length(um(cycle.retract.0)),
                    peck: (cycle.peck.um() > 0).then_some(Length(cycle.peck.um())),
                    feed: feed_of(plunge),
                };
                let moves = expand_hole(
                    [Mm(at[0]), Mm(at[1])],
                    cycle.depth,
                    cycle.peck,
                    cycle.retract,
                    safe,
                    plunge,
                    operation,
                )
                .len();
                (hole, moves)
            })
            .collect();
        Some((lead, holes, end))
    }
}
