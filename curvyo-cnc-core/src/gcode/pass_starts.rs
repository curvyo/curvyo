//! Where each pass of a written job starts, as the line of the job text that writes its first cut
//! (`specs/x0k2-continue-job` adrs X1).

use crate::job_moves::{Move, MoveKind};

/// How far below the highest rapid a retract still counts as one to the safe height.
const SAFE_TOLERANCE_MM: f64 = 1e-6;

/// The start of one pass of one operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PassStart {
    /// The operation's index in the job's list.
    pub operation: usize,
    /// The pass, from 1; it repeats per item of the operation.
    pub pass: u32,
    /// The line of the job text (from 1) that writes the pass's first move.
    pub line: u32,
}

/// The pass starts of `moves` in order, with `lines` as [`super::move_lines`] gives them (per
/// move, the line that writes it): a pass starts at the first non-rapid move whose operation and
/// pass differ from the previous non-rapid move's, or that follows a retract to the safe height
/// (the highest a rapid goes, so the end of an item whose passes number the same as the next
/// item's: two items of one pass each give two starts). A peck's retract is lower and does not
/// split a hole. The rapids before a start are not part of it, so the state before its line is
/// the head over the pass at the safe height. A canned cycle's moves share one line and give
/// one start.
#[must_use]
pub fn pass_starts(moves: &[Move], lines: &[usize]) -> Vec<PassStart> {
    let mut starts: Vec<PassStart> = Vec::new();
    let mut last: Option<(usize, u32)> = None;
    let safe = moves
        .iter()
        .filter(|m| m.kind == MoveKind::Rapid)
        .map(|m| m.to.z())
        .fold(f64::NEG_INFINITY, f64::max);
    for (m, &line) in moves.iter().zip(lines) {
        if m.kind == MoveKind::Rapid {
            if m.to.z() >= safe - SAFE_TOLERANCE_MM {
                last = None;
            }
            continue;
        }
        // A reference spot is no pass (`specs/x0k2-continue-job` criterion 39).
        if m.kind == MoveKind::Mark {
            continue;
        }
        let key = (m.operation, m.pass);
        if last == Some(key) {
            continue;
        }
        last = Some(key);
        let line = u32::try_from(line).unwrap_or(u32::MAX);
        if starts.last().is_some_and(|s| s.line == line) {
            continue;
        }
        starts.push(PassStart {
            operation: m.operation,
            pass: m.pass,
            line,
        });
    }
    starts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::work::WorkPoint;

    fn mv(kind: MoveKind, operation: usize, pass: u32) -> Move {
        Move {
            kind,
            to: WorkPoint::mm(0.0, 0.0, 0.0),
            feed: None,
            operation,
            pass,
            arc: None,
        }
    }

    fn start(operation: usize, pass: u32, line: u32) -> PassStart {
        PassStart {
            operation,
            pass,
            line,
        }
    }

    #[test]
    fn a_pass_starts_at_its_first_cut_not_at_the_rapids_before_it() {
        use MoveKind::{Cut, Plunge, Ramp, Rapid};
        let moves = [
            mv(Rapid, 0, 0),
            mv(Plunge, 0, 1),
            mv(Cut, 0, 1),
            mv(Cut, 0, 1),
            mv(Rapid, 0, 0),
            mv(Rapid, 0, 0),
            mv(Ramp, 0, 2),
            mv(Cut, 0, 2),
            mv(Rapid, 1, 0),
            mv(Plunge, 1, 1),
            mv(Cut, 1, 1),
        ];
        let lines = [5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
        assert_eq!(
            pass_starts(&moves, &lines),
            [start(0, 1, 6), start(0, 2, 11), start(1, 1, 14)]
        );
    }

    #[test]
    fn a_repeat_of_the_same_pass_per_item_starts_again_after_another_one() {
        use MoveKind::{Cut, Rapid};
        // Items A and B each run passes 1 and 2: pass numbers repeat per item.
        let moves = [
            mv(Cut, 0, 1),
            mv(Cut, 0, 2),
            mv(Rapid, 0, 0),
            mv(Cut, 0, 1),
            mv(Cut, 0, 2),
        ];
        let starts = pass_starts(&moves, &[1, 2, 3, 4, 5]);
        assert_eq!(
            starts,
            [
                start(0, 1, 1),
                start(0, 2, 2),
                start(0, 1, 4),
                start(0, 2, 5)
            ]
        );
    }

    #[test]
    fn two_items_of_one_pass_each_give_two_starts() {
        use MoveKind::{Cut, Plunge, Rapid};
        let at = |m: Move, z: f64| Move {
            to: WorkPoint::mm(0.0, 0.0, z),
            ..m
        };
        // Both items are "pass 1"; a retract to the safe height (5) lies between them.
        let moves = [
            at(mv(Rapid, 0, 0), 5.0),
            at(mv(Plunge, 0, 1), -1.0),
            at(mv(Cut, 0, 1), -1.0),
            at(mv(Rapid, 0, 0), 5.0),
            at(mv(Rapid, 0, 0), 5.0),
            at(mv(Plunge, 0, 1), -1.0),
            at(mv(Cut, 0, 1), -1.0),
        ];
        let starts = pass_starts(&moves, &[1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(starts, [start(0, 1, 2), start(0, 1, 6)]);
        // A peck's retract, below the safe height, does not split a hole.
        let hole = [
            at(mv(Rapid, 0, 0), 5.0),
            at(mv(Plunge, 0, 1), -1.0),
            at(mv(Rapid, 0, 0), 1.0),
            at(mv(Plunge, 0, 1), -2.0),
        ];
        assert_eq!(pass_starts(&hole, &[1, 2, 3, 4]), [start(0, 1, 2)]);
    }

    #[test]
    fn a_canned_cycle_gives_one_start_for_its_shared_line() {
        use MoveKind::{Cut, Plunge, Rapid};
        let moves = [
            mv(Rapid, 3, 0),
            mv(Plunge, 3, 1),
            mv(Cut, 3, 2),
            mv(Rapid, 3, 0),
        ];
        assert_eq!(pass_starts(&moves, &[7, 8, 8, 8]), [start(3, 1, 8)]);
    }

    #[test]
    fn a_job_that_only_travels_has_no_start() {
        let moves = [mv(MoveKind::Rapid, 0, 0)];
        assert_eq!(pass_starts(&moves, &[1]), []);
        assert_eq!(pass_starts(&[], &[]), []);
    }
}
