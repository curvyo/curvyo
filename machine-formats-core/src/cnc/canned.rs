//! A Drill as a canned cycle (`specs/0161-cnc-output` criterion 87, `adrs.md` CN36): `G98` with
//! `G81` or `G83`, one `X Y` line per further hole, `G80` and a rapid to safe height.

use std::fmt::Write as _;

use super::Writer;
use super::number;
use crate::drill::PECK_CLEAR_MM;
use crate::job_moves::{DrillCycle, Move, MoveKind};
use crate::units::FeedMmMin;

/// The cycle of the Drill whose moves start at `start` in `moves`; returns the index after them.
#[allow(clippy::many_single_char_names)] // the G-code's own letters
pub(super) fn write(
    w: &mut Writer,
    moves: &[Move],
    start: usize,
    cycle: DrillCycle,
    safe: f64,
) -> usize {
    let operation = moves[start].operation;
    let end = moves[start..]
        .iter()
        .position(|m| m.operation != operation)
        .map_or(moves.len(), |n| start + n);
    let ops = &moves[start..end];
    // The holes: each one's first plunge.
    let mut holes: Vec<(f64, f64)> = Vec::new();
    for (k, m) in ops.iter().enumerate() {
        let first = k == 0 || ops[k - 1].kind != MoveKind::Plunge;
        // A hole's pecks share its point; the next hole is at least a drill apart.
        let new_hole = holes
            .last()
            .is_none_or(|&(x, y)| (x - m.to.x()).hypot(y - m.to.y()) > 1e-6);
        if m.kind == MoveKind::Plunge && first && new_hole {
            holes.push((m.to.x(), m.to.y()));
        }
    }
    let feed = ops
        .iter()
        .find(|m| m.kind == MoveKind::Plunge)
        .and_then(|m| m.feed)
        .map(FeedMmMin::get);
    let Some((&(x, y), rest)) = holes.split_first() else {
        return end;
    };
    // Over the first hole at safe height: `G98` returns there between holes.
    w.motion(true, [None, None, Some(safe)], None);
    w.motion(true, [Some(x), Some(y), None], None);
    let depth = number(-cycle.depth.get());
    let r = number(PECK_CLEAR_MM);
    let mut line = if cycle.peck.get() > 0.0 {
        format!(
            "G98 G83 X{} Y{} Z{depth} R{r} Q{}",
            number(x),
            number(y),
            number(cycle.peck.get())
        )
    } else {
        format!("G98 G81 X{} Y{} Z{depth} R{r}", number(x), number(y))
    };
    if let Some(f) = feed {
        // The cycle's feed is always written: the controller may hold another.
        let _ = write!(line, " F{}", number(f));
        w.feed = Some(super::text::micrometres(f));
    }
    w.line(&line);
    for &(x, y) in rest {
        w.line(&format!("X{} Y{}", number(x), number(y)));
    }
    w.line("G80");
    if let Some(&(x, y)) = holes.last() {
        w.at[0] = Some(super::text::micrometres(x));
        w.at[1] = Some(super::text::micrometres(y));
    }
    // After `G80` the Z is the controller's: always write the safe height.
    w.at[2] = None;
    w.motion(true, [None, None, Some(safe)], None);
    end
}
