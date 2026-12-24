//! The moves of one drill hole for a dialect without canned cycles (ADR bw87,
//! S1-C14), the same moves as the CNC generator makes, so holes in canonical form write the bytes of a
//! program with the moves.

use crate::gcode::{Mm, Move, MoveKind, PECK_REENTRY_MM, WorkPoint};
use crate::units::{Depth, FeedMmMin, Peck};

/// The depths of the pecks, mm below Z 0: the multiples of the peck above the bottom, then the
/// bottom; one plunge to the bottom when the peck is 0 or not smaller than the depth.
#[must_use]
pub fn peck_depths(depth: Depth, peck: Peck) -> Vec<f64> {
    let (d, p) = (depth.um(), peck.um());
    if p == 0 || p >= d {
        return vec![depth.get()];
    }
    #[allow(clippy::cast_precision_loss)] // invariant: a depth in µm is far below 2^52
    let mut out: Vec<f64> = (1..=d / p)
        .map(|k| k * p)
        .filter(|&z| z < d)
        .map(|z| z as f64 / 1_000.0)
        .collect();
    out.push(depth.get());
    out
}

/// The moves that drill one hole at `at` from the clear height `clear` (the head stands there
/// already, so the first move is level): `retract` is the plane above Z 0, `plunge` the feed of the plunges, `operation` the operation they belong to.
#[must_use]
pub(super) fn expand_hole(
    at: [Mm; 2],
    depth: Depth,
    peck: Peck,
    retract: Mm,
    clear: Mm,
    plunge: Option<FeedMmMin>,
    operation: usize,
) -> Vec<Move> {
    let point = |z: f64| WorkPoint::mm(at[0].0, at[1].0, z);
    let rapid = |z: f64| Move {
        kind: MoveKind::Rapid,
        to: point(z),
        feed: None,
        operation,
        pass: 0,
        arc: None,
    };
    let mut moves = vec![rapid(clear.0), rapid(retract.0)];
    let mut reached = None;
    for (k, &z) in (1_u32..).zip(&peck_depths(depth, peck)) {
        if let Some(reached) = reached {
            moves.push(rapid(retract.0));
            moves.push(rapid(PECK_REENTRY_MM - reached));
        }
        moves.push(Move {
            kind: MoveKind::Plunge,
            to: point(-z),
            feed: plunge,
            operation,
            pass: k,
            arc: None,
        });
        reached = Some(z);
    }
    moves.push(rapid(clear.0));
    moves
}
