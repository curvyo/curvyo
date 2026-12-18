//! Independent acceptance tests for `specs/x0k2-continue-job` slice 1 in the machine-family core:
//! the pass starts of a written mill job (adrs X1), the lines the job map and the entry points are
//! built from. Written from the specification before reading the implementation.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use curvyo_cnc_core::{FeedMmMin, Move, MoveKind, WorkPoint, pass_starts};

fn mv(kind: MoveKind, z: f64, operation: usize, pass: u32) -> Move {
    Move {
        kind,
        to: WorkPoint::mm(0.0, 0.0, z),
        feed: match kind {
            MoveKind::Rapid => None,
            _ => FeedMmMin::new(800.0),
        },
        operation,
        pass,
        arc: None,
    }
}

/// Operation 0 has two passes (1 and 2); a rapid of pass 0 sits between them and before
/// operation 1, whose pass 1 starts at line 11.
#[test]
fn x0k2_c03_a_pass_starts_at_its_first_cut_line_and_rapids_never_start_one() {
    let moves = vec![
        mv(MoveKind::Rapid, 5.0, 0, 0),   // line 2
        mv(MoveKind::Plunge, -1.0, 0, 1), // line 3: pass 1 starts
        mv(MoveKind::Cut, -1.0, 0, 1),    // line 4
        mv(MoveKind::Cut, -1.0, 0, 1),    // line 5
        mv(MoveKind::Rapid, 5.0, 0, 0),   // line 6
        mv(MoveKind::Plunge, -2.0, 0, 2), // line 7: pass 2 starts
        mv(MoveKind::Cut, -2.0, 0, 2),    // line 8
        mv(MoveKind::Rapid, 5.0, 1, 0),   // line 9
        mv(MoveKind::Plunge, -1.0, 1, 1), // line 11: operation 1, pass 1
    ];
    let lines = [2, 3, 4, 5, 6, 7, 8, 9, 11];
    let starts: Vec<(usize, u32, u32)> = pass_starts(&moves, &lines)
        .iter()
        .map(|s| (s.operation, s.pass, s.line))
        .collect();
    assert_eq!(starts, vec![(0, 1, 3), (0, 2, 7), (1, 1, 11)]);
}

/// A canned cycle's moves share one line and give one start (documented on `pass_starts`).
#[test]
fn x0k2_c03_moves_sharing_one_line_give_one_start() {
    let moves = vec![
        mv(MoveKind::Plunge, -1.0, 0, 1),
        mv(MoveKind::Cut, -1.0, 0, 1),
        mv(MoveKind::Cut, -1.0, 0, 1),
    ];
    let lines = [5, 5, 5];
    let starts = pass_starts(&moves, &lines);
    assert_eq!(starts.len(), 1);
    assert_eq!(starts[0].line, 5);
}
