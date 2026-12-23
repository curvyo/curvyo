//! The two reference crosses of a laser job: their places, the block whose numbers burn them
//! (`specs/x0k2-continue-job` criterion 36, adrs X14).

use crate::job_input::PointUm;
use crate::job_moves::{Block, Frame};
use crate::operation_settings::Role;
use crate::output_settings::ReferenceMarks;

/// The length of one arm of a cross, from its centre, in µm: two 6 mm lines (Proposal).
pub const ARM_UM: i64 = 3_000;
/// How far beyond the corner of the burn box a default mark lies on each axis, in µm (Proposal).
pub const CORNER_GAP_UM: i64 = 5_000;
/// The least distance between the centres of the two marks, in µm: the connector's `MIN_SPREAD` of
/// 10 mm plus 10 µm of tolerance for its float check, so a pair never falls back to one point.
pub const MIN_APART_UM: i64 = 10_010;

/// The two crosses of a job.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Marks {
    /// The block whose numbers (and air) burn both crosses.
    pub block: usize,
    /// The centres in page µm: mark 1, then mark 2.
    pub centres: [PointUm; 2],
}

impl Marks {
    /// The eight moves in run order as `(travel to, burn to)` pairs: for each mark its horizontal
    /// arm, then its vertical one.
    #[must_use]
    pub fn strokes(&self) -> [(PointUm, PointUm); 4] {
        let [a, b] = self.centres;
        let arm = |c: PointUm, horizontal: bool| {
            let (dx, dy) = if horizontal { (ARM_UM, 0) } else { (0, ARM_UM) };
            (
                PointUm::new(c.x - dx, c.y - dy),
                PointUm::new(c.x + dx, c.y + dy),
            )
        };
        [arm(a, true), arm(a, false), arm(b, true), arm(b, false)]
    }
}

/// The marks of a job whose burn box is `[lo, hi]` (page µm) on `frame` placed by `shift`:
/// `None` when the page has them off, the job burns nothing, or the places leave less than
/// [`MIN_APART_UM`] between them after they are kept inside the bed (Proposal: then no marks at
/// all, never one).
#[must_use]
pub fn marks_of(
    setting: ReferenceMarks,
    burn_box: Option<(PointUm, PointUm)>,
    blocks: &[Block],
    frame: Frame,
    shift: PointUm,
) -> Option<Marks> {
    if !setting.on() {
        return None;
    }
    let (lo, hi) = burn_box?;
    let centres = match setting {
        ReferenceMarks::Off => return None,
        ReferenceMarks::Moved(at) => at,
        ReferenceMarks::On => {
            // The page's Y grows downward: the lower-left corner is the smallest X, largest Y.
            [
                PointUm::new(lo.x - CORNER_GAP_UM, hi.y + CORNER_GAP_UM),
                PointUm::new(hi.x + CORNER_GAP_UM, lo.y - CORNER_GAP_UM),
            ]
        }
    };
    let centres = centres.map(|c| inside_the_bed(c, frame, shift));
    let (dx, dy) = (centres[0].x - centres[1].x, centres[0].y - centres[1].y);
    if dx * dx + dy * dy < MIN_APART_UM * MIN_APART_UM {
        return None;
    }
    Some(Marks {
        block: least_energy(blocks)?,
        centres,
    })
}

/// The pair `centres` with mark `index` dragged to `to` (page µm): kept inside the bed at its placed
/// position and at least [`MIN_APART_UM`] from the other mark, which it stops at (criterion 36,
/// ux-notes X42). Unchanged when no such place is left.
#[must_use]
pub fn moved_pair(
    centres: [PointUm; 2],
    index: usize,
    to: PointUm,
    frame: Frame,
    shift: PointUm,
) -> [PointUm; 2] {
    let Some(&other) = centres.get(1 - index.min(1)) else {
        return centres;
    };
    let mut at = inside_the_bed(to, frame, shift);
    let apart = |a: PointUm| {
        let (dx, dy) = (a.x - other.x, a.y - other.y);
        dx * dx + dy * dy
    };
    if apart(at) < MIN_APART_UM * MIN_APART_UM {
        // Out to exactly the least distance, along the line from the other mark.
        #[allow(clippy::cast_precision_loss)] // exact: µm of a page are far below 2^53
        let (dx, dy) = ((at.x - other.x) as f64, (at.y - other.y) as f64);
        let norm = (dx * dx + dy * dy).sqrt();
        let (ux, uy) = if norm == 0.0 {
            (1.0, 0.0)
        } else {
            (dx / norm, dy / norm)
        };
        #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
        // invariant: 10 mm in µm
        let out = |v: f64, o: i64| o + (v * MIN_APART_UM as f64).ceil() as i64;
        at = inside_the_bed(
            PointUm::new(out(ux, other.x), out(uy, other.y)),
            frame,
            shift,
        );
    }
    if apart(at) < MIN_APART_UM * MIN_APART_UM {
        return centres;
    }
    let mut moved = centres;
    moved[index.min(1)] = at;
    moved
}

/// `c` moved the least that puts a cross centred on it, placed by `shift`, inside the bed.
fn inside_the_bed(c: PointUm, frame: Frame, shift: PointUm) -> PointUm {
    let keep = |v: i64, shift: i64, size: i64| {
        let (lo, hi) = (ARM_UM, (size - ARM_UM).max(ARM_UM));
        (v + shift).clamp(lo, hi) - shift
    };
    PointUm::new(
        keep(c.x, shift.x, frame.width),
        keep(c.y, shift.y, frame.height),
    )
}

/// The block with the least power per speed (an image counts at its set power, the highest it
/// fires); the first in run order on a tie (Proposal).
fn least_energy(blocks: &[Block]) -> Option<usize> {
    let energy = |b: &Block| {
        let n = b.of(Role::Main);
        (u64::from(n.power.tenths()), u64::from(n.feed.get().max(1)))
    };
    let mut best: Option<(usize, (u64, u64))> = None;
    for (index, block) in blocks.iter().enumerate() {
        let e = energy(block);
        // p / f < bp / bf without a division.
        if best.is_none_or(|(_, (bp, bf))| e.0 * bf < bp * e.1) {
            best = Some((index, e));
        }
    }
    best.map(|(index, _)| index)
}

#[cfg(test)]
#[path = "job_reference_marks_tests.rs"]
mod tests;
