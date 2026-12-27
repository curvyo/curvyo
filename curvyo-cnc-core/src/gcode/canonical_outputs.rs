//! Puts an operation's output words into the body of a mill job's canonical program
//! (`specs/bkdk-canonical-machine-interface` S2b-C3, S2b-C7, ADR 0hq1 decision 3).
//!
//! `from_spindle_job_mapped` writes no operation output, so the words are inserted here against
//! its `starts` (the body index each move starts as): the on word before an operation's first
//! cutting move (after the rapids that bring the head there), the off word right after its last
//! move (before a tool change or a spindle speed change the next operation brings, and before
//! the final `M5` for the last one). So a hook switch never stands between two cutting moves.

use machine_formats_core::gcode::canonical::Instruction;
use machine_formats_core::gcode::{Move, MoveKind};

/// The on word and the off word of one operation's output.
pub type OutputPair = [Instruction; 2];

/// One run of consecutive moves of one operation with an output.
struct Segment {
    pair: OutputPair,
    first: usize,
    last: usize,
    /// Where the on word goes: the first instruction of the first cutting move.
    on: usize,
    /// Where the off word goes: right after the last move's instruction.
    off: usize,
    /// Whether a move of an operation without an output stands between the run before and this one.
    after_gap: bool,
}

/// One word to put in before the instruction at `at`.
struct Insert {
    at: usize,
    word: Instruction,
    is_off: bool,
}

/// Whether move `k` wrote no instruction of its own: the writer drops a move that goes nowhere, so
/// its start is the next instruction's (another operation's move, a change, the closing `M5`).
fn dropped(moves: &[Move], starts: &[usize], body: &[Instruction], k: usize) -> bool {
    match moves.get(k + 1) {
        Some(next) => starts[k + 1] == starts[k] && next.operation != moves[k].operation,
        None => matches!(body.get(starts[k]), Some(Instruction::SpindleOff)),
    }
}

fn segments(
    moves: &[Move],
    body: &[Instruction],
    starts: &[usize],
    pairs: &[Option<OutputPair>],
) -> Vec<Segment> {
    let mut out: Vec<Segment> = Vec::new();
    let mut open: Option<usize> = None;
    let mut gap = false;
    for (k, m) in moves.iter().enumerate() {
        // a reference mark is no pass of an operation
        let pair = if m.kind == MoveKind::Mark {
            None
        } else {
            pairs.get(m.operation).cloned().flatten()
        };
        let Some(pair) = pair else {
            open = None;
            // a mark is no pass of an operation, so it does not end a run of equal pairs
            gap |= m.kind != MoveKind::Mark;
            continue;
        };
        let continues = open.is_some_and(|i| moves[out[i].last].operation == m.operation);
        if continues {
            if let Some(seg) = open.map(|i| &mut out[i]) {
                seg.last = k;
            }
        } else {
            out.push(Segment {
                pair,
                first: k,
                last: k,
                on: 0,
                off: 0,
                after_gap: std::mem::take(&mut gap),
            });
            open = Some(out.len() - 1);
        }
    }
    for seg in &mut out {
        let cutting = (seg.first..=seg.last).find(|&k| moves[k].kind != MoveKind::Rapid);
        seg.on = starts[cutting.unwrap_or(seg.first)];
        seg.off = if dropped(moves, starts, body, seg.last) {
            starts[seg.last]
        } else {
            starts[seg.last] + 1
        };
    }
    out
}

/// Whether `to` follows `from` with the same pair, no operation without an output between them and
/// no tool change.
fn joins(from: &Segment, to: &Segment, body: &[Instruction]) -> bool {
    from.pair == to.pair
        && !to.after_gap
        && !body.get(from.off..to.on).is_some_and(|between| {
            between
                .iter()
                .any(|i| matches!(i, Instruction::ToolChange { .. }))
        })
}

/// `body` with every operation's pair inserted and `starts` moved with the inserts. `pairs[i]` is
/// the on word and the off word of operation `i` (`None` for one without an output). Two
/// operations in a row with the same pair carry the words once around both, unless an operation
/// without an output stands between them or the job changes the tool between them: the output is
/// off while the tool is swapped (ADR 0hq1 decision 3).
///
/// `starts` holds one start per move, as `from_spindle_job_mapped` writes it.
///
/// A move's start stays on its own instruction, or on the on word that stands right before it.
/// Without a pair in `pairs`, `body` and `starts` come back unchanged.
#[must_use]
pub fn place_outputs(
    moves: &[Move],
    body: Vec<Instruction>,
    starts: Vec<usize>,
    pairs: &[Option<OutputPair>],
) -> (Vec<Instruction>, Vec<usize>) {
    // invariant: `from_spindle_job_mapped` returns one start per move; a caller that breaks it
    // fails on the index below rather than getting a body without its output words
    debug_assert_eq!(moves.len(), starts.len());
    if pairs.iter().all(Option::is_none) {
        return (body, starts);
    }
    let segments = segments(moves, &body, &starts, pairs);
    let mut inserts: Vec<Insert> = Vec::with_capacity(segments.len() * 2);
    for (i, seg) in segments.iter().enumerate() {
        let same_before = i > 0 && joins(&segments[i - 1], seg, &body);
        let same_after = segments.get(i + 1).is_some_and(|n| joins(seg, n, &body));
        if !same_before {
            inserts.push(Insert {
                at: seg.on,
                word: seg.pair[0].clone(),
                is_off: false,
            });
        }
        if !same_after {
            inserts.push(Insert {
                at: seg.off,
                word: seg.pair[1].clone(),
                is_off: true,
            });
        }
    }
    // the off word of one run stands before the on word of the next when both stand at one place
    inserts.sort_by_key(|i| i.at);
    let starts = starts
        .into_iter()
        .map(|s| {
            s + inserts.iter().filter(|i| i.at < s).count()
                + inserts.iter().filter(|i| i.at == s && i.is_off).count()
        })
        .collect();
    let mut out = Vec::with_capacity(body.len() + inserts.len());
    let mut rest = inserts.into_iter().peekable();
    for (index, instruction) in body.into_iter().enumerate() {
        while let Some(insert) = rest.next_if(|i| i.at <= index) {
            out.push(insert.word);
        }
        out.push(instruction);
    }
    out.extend(rest.map(|i| i.word));
    (out, starts)
}

#[cfg(test)]
#[path = "canonical_outputs_tests.rs"]
mod tests;
