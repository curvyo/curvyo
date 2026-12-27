//! Puts an operation's output words into the body of a laser job's canonical program
//! (`specs/bkdk-canonical-machine-interface` S2b-C3, S2b-C7, ADR 0hq1 decision 3).
//!
//! `from_laser_program` writes no operation output, so the words are inserted here by walking its
//! body in step with the program's moves: the on word before a block's first motion instruction
//! (after the block's flow and air words), the off word after its last one (before the next
//! block's flow word, and before the final `M5` for the last block).

use machine_formats_core::gcode::canonical::Instruction;
use machine_formats_core::laser::{LaserProgram, MoveKind};

/// The on word and the off word of one operation's output.
pub type Pair = [Instruction; 2];

/// Where one move's instructions stand in the body: `start..end`, empty for a move that wrote none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    /// The index of the move's first instruction.
    pub start: usize,
    /// One past its last.
    pub end: usize,
}

const fn is_motion(i: &Instruction) -> bool {
    matches!(
        i,
        Instruction::Traverse(_) | Instruction::Feed { .. } | Instruction::RasterLine { .. }
    )
}

/// The span of each of the program's moves except the closing travel (which `from_laser_program`
/// writes after `M5`), in `body`, the body `from_laser_program` made for `program`.
///
/// A travel, burn, mark, run-out or Z move takes one motion instruction; a sweep one `RasterLine`
/// when one stands there, else one `Feed` per run; a move of no block takes one instruction when it
/// is a travel and none otherwise. What stands before a block's first motion instruction (flow,
/// coolant) belongs to no move.
#[must_use]
pub fn move_starts(program: &LaserProgram, body: &[Instruction]) -> Vec<Span> {
    let moves = match program.moves.split_last() {
        Some((last, rest)) if last.kind == MoveKind::Travel => rest,
        _ => program.moves.as_slice(),
    };
    // the arm stands first
    let mut pos = 1;
    let mut spans = Vec::with_capacity(moves.len());
    for m in moves {
        let blocked = program.blocks.get(m.block).is_some();
        let take = match m.kind {
            MoveKind::Sweep { sweep, .. } => {
                let runs = program.sweeps.get(sweep).map_or(0, Vec::len);
                // a sweep without runs writes nothing, so what stands here is the next move's
                if runs == 0 {
                    0
                } else {
                    while body.get(pos).is_some_and(|i| !is_motion(i)) {
                        pos += 1;
                    }
                    if matches!(body.get(pos), Some(Instruction::RasterLine { .. })) {
                        1
                    } else {
                        runs
                    }
                }
            }
            MoveKind::Travel if !blocked => 1,
            _ if !blocked => 0,
            _ => 1,
        };
        if take == 1 && !matches!(m.kind, MoveKind::Sweep { .. }) {
            while body.get(pos).is_some_and(|i| !is_motion(i)) {
                pos += 1;
            }
        }
        spans.push(Span {
            start: pos,
            end: pos + take,
        });
        pos += take;
    }
    // invariant: the walk ends at the `M5` that closes the body (a test pins every move kind)
    debug_assert!(matches!(body.get(pos), Some(Instruction::SpindleOff)));
    spans
}

/// One run of moves of one block with an output.
struct Segment {
    /// `None` for a block without an output: it carries no word but ends a run of equal pairs.
    pair: Option<Pair>,
    start: usize,
    end: usize,
}

/// The runs of consecutive moves of one block, each with the pair of its block (`None` for a block
/// without one, which stands between its neighbours); a move of no block starts no run.
fn segments(program: &LaserProgram, spans: &[Span], pairs: &[Option<Pair>]) -> Vec<Segment> {
    let mut out: Vec<Segment> = Vec::new();
    let mut current: Option<usize> = None;
    for (m, span) in program.moves.iter().zip(spans) {
        if program.blocks.get(m.block).is_none() {
            continue;
        }
        if current != Some(m.block) {
            current = Some(m.block);
            out.push(Segment {
                pair: pairs.get(m.block).cloned().flatten(),
                start: usize::MAX,
                end: 0,
            });
        }
        if span.end > span.start
            && let Some(seg) = out.last_mut()
        {
            seg.start = seg.start.min(span.start);
            seg.end = seg.end.max(span.end);
        }
    }
    out
}

/// `body` with every block's pair inserted, and `marks` (the indexes of the job's first move and
/// last mark move) moved with the inserts. Two blocks in a row with the same pair carry the words
/// once around both. Without a pair in `pairs`, `body` and `marks` come back unchanged.
#[must_use]
pub fn place_outputs(
    program: &LaserProgram,
    body: Vec<Instruction>,
    marks: Option<[usize; 2]>,
    pairs: &[Option<Pair>],
) -> (Vec<Instruction>, Option<[usize; 2]>) {
    if pairs.iter().all(Option::is_none) {
        return (body, marks);
    }
    let spans = move_starts(program, &body);
    // a block run without a motion instruction has nothing to switch around and stands aside; a
    // block without a pair that does move stays in the list, so the words are not carried over it
    let segments: Vec<Segment> = segments(program, &spans, pairs)
        .into_iter()
        .filter(|s| s.end > s.start)
        .collect();
    let mut inserts: Vec<(usize, Instruction)> = Vec::new();
    for (i, seg) in segments.iter().enumerate() {
        let Some(pair) = &seg.pair else { continue };
        let same_before = i > 0 && segments[i - 1].pair.as_ref() == Some(pair);
        let same_after = segments
            .get(i + 1)
            .is_some_and(|n| n.pair.as_ref() == Some(pair));
        if !same_before {
            inserts.push((seg.start, pair[0].clone()));
        }
        if !same_after {
            inserts.push((seg.end, pair[1].clone()));
        }
    }
    // the off word of one run stands before the on word of the next when both stand at one place
    inserts.sort_by_key(|(at, _)| *at);
    let shift = |index: usize| index + inserts.iter().filter(|(at, _)| *at <= index).count();
    let marks = marks.map(|m| m.map(shift));
    let mut out = Vec::with_capacity(body.len() + inserts.len());
    let mut rest = inserts.into_iter().peekable();
    for (index, instruction) in body.into_iter().enumerate() {
        while let Some((_, word)) = rest.next_if(|(at, _)| *at <= index) {
            out.push(word);
        }
        out.push(instruction);
    }
    out.extend(rest.map(|(_, word)| word));
    (out, marks)
}

#[cfg(test)]
#[path = "job_write_outputs_tests.rs"]
mod tests;
