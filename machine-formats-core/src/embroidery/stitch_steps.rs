//! The step splitter of the job files (`specs/0160-embroidery` criteria 15, 119, `adrs.md` EM3,
//! EM35): the stitch list's absolute tenths as the relative steps a format writes, a step past
//! the format's limit split into jumps.

use crate::embroidery::stitch::{Stitch, StitchKind, StitchPoint, TenthMm};

/// The points that split the step `from` to `to` into equal parts no longer than `max` in X or
/// Y, each rounded to whole tenths, `to` last (EM3: the parts sum exactly).
#[must_use]
pub fn split(from: StitchPoint, to: StitchPoint, max: TenthMm) -> Vec<StitchPoint> {
    let (dx, dy) = (to.x.get() - from.x.get(), to.y.get() - from.y.get());
    let longest = dx.unsigned_abs().max(dy.unsigned_abs());
    let max = max.get().unsigned_abs().max(1);
    let parts = longest.div_ceil(max).max(1);
    (1..=parts)
        .map(|k| {
            let at = |a: i32, d: i32| {
                let t = f64::from(k) / f64::from(parts);
                TenthMm::of_mm((f64::from(a) + f64::from(d) * t) / 10.0)
            };
            StitchPoint {
                x: at(from.x.get(), dx),
                y: at(from.y.get(), dy),
            }
        })
        .collect()
}

/// One record of a job file before its format's encoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    /// A needle point `dx`, `dy` tenths from the last one, Y up.
    Stitch(i32, i32),
    /// A move without a needle point.
    Jump(i32, i32),
    /// Cut the thread where the needle is.
    Trim,
    /// Stop for the next colour.
    ColourChange,
    /// The end of the design.
    End,
}

/// The steps of `stitches` from the work-area centre: deltas of the rounded absolutes (EM3), a
/// step longer than `limit` tenths in X or Y split into equal parts of whole tenths, every part
/// but the last a jump; trims, colour changes and the end keep the needle where it is.
pub(crate) fn steps(stitches: &[Stitch], limit: TenthMm) -> Vec<Step> {
    steps_split(stitches, limit, limit)
}

/// As [`steps`], with a needle point's step split at `stitch_limit` and a jump's at `jump_limit`
/// (VP3: 25.5 and 320 mm, pyembroidery's `MAX_STITCH_DISTANCE` and `MAX_JUMP_DISTANCE`).
pub(crate) fn steps_split(
    stitches: &[Stitch],
    stitch_limit: TenthMm,
    jump_limit: TenthMm,
) -> Vec<Step> {
    let mut out = Vec::with_capacity(stitches.len() + stitches.len() / 8);
    let mut at = StitchPoint::ORIGIN;
    for stitch in stitches {
        let moves = match stitch.kind {
            StitchKind::Normal => Some(false),
            StitchKind::Jump => Some(true),
            StitchKind::Trim => {
                out.push(Step::Trim);
                None
            }
            StitchKind::ColourChange => {
                out.push(Step::ColourChange);
                None
            }
            StitchKind::End => {
                out.push(Step::End);
                None
            }
        };
        let Some(jump) = moves else { continue };
        let parts = split(at, stitch.at, if jump { jump_limit } else { stitch_limit });
        let last = parts.len() - 1;
        for (k, to) in parts.into_iter().enumerate() {
            let (dx, dy) = (to.x.get() - at.x.get(), to.y.get() - at.y.get());
            out.push(if jump || k < last {
                Step::Jump(dx, dy)
            } else {
                Step::Stitch(dx, dy)
            });
            at = to;
        }
    }
    out
}

/// One step at its absolute place in pyembroidery's frame (Y down, tenths from the centre), as
/// pyembroidery's writers walk their stitch list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Record {
    /// X, right.
    pub x: i32,
    /// Y, down.
    pub y: i32,
    /// The step that ends here.
    pub step: Step,
}

/// The `steps` at their absolute places in pyembroidery's frame.
pub(crate) fn records(steps: &[Step]) -> Vec<Record> {
    let (mut x, mut y) = (0, 0);
    steps
        .iter()
        .map(|&step| {
            if let Step::Stitch(dx, dy) | Step::Jump(dx, dy) = step {
                x += dx;
                y -= dy;
            }
            Record { x, y, step }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(x: i32, y: i32, kind: StitchKind) -> Stitch {
        Stitch {
            at: StitchPoint::new(x, y),
            kind,
        }
    }

    #[test]
    fn steps_are_deltas_and_a_long_one_is_split_into_jumps() {
        use StitchKind::{ColourChange, End, Jump, Normal, Trim};
        let list = [
            s(100, 0, Jump),
            s(100, 0, Normal),
            s(100, 300, Normal),
            s(100, 300, Trim),
            s(100, 300, ColourChange),
            s(100, 300, End),
        ];
        assert_eq!(
            steps(&list, TenthMm::new(127)),
            [
                Step::Jump(100, 0),
                Step::Stitch(0, 0),
                Step::Jump(0, 100),
                Step::Jump(0, 100),
                Step::Stitch(0, 100),
                Step::Trim,
                Step::ColourChange,
                Step::End,
            ]
        );
        assert_eq!(steps(&list, TenthMm::new(2047)).len(), 6);
    }
}
