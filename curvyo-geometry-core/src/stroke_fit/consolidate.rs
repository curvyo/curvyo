//! The release pass of the live fit (ADR 0095 amendment S2): left to right, segments that meet at
//! smooth nodes (seams and splits, never corners) become one cubic when it stays within the accuracy of every tip they span and
//! within [`MERGE_MM`] of the two segments, so a released stroke keeps slice 1's node counts.

use kurbo::{
    BezPath, Line, ParamCurve, ParamCurveDeriv, ParamCurveNearest, PathEl, PathSeg, Point,
};

use super::runs::farthest;
use crate::cubic_fit::{fit_piece_between, simplify};

/// How far a merged cubic may stray from the two segments it replaces, in millimetres.
pub(crate) const MERGE_MM: f64 = 0.08;
/// Points per segment of a run a merged cubic is measured against.
const RUN_PROBES: u32 = 16;

/// One fitted piece of the stroke: its curve, its first and last tip, and per segment whether
/// its end is a smooth node (a seam or a split, never a corner) consolidation may remove.
pub(super) struct Joined {
    pub(super) path: BezPath,
    pub(super) tips: (usize, usize),
    pub(super) joins: Vec<bool>,
}

/// A segment with the tips it spans.
struct Spanned {
    seg: PathSeg,
    from: usize,
    to: usize,
}

/// The pieces joined into one path: from each segment, the longest run of segments joined by
/// smooth seams that one cubic replaces is replaced by it (a greedy farthest reach, measured
/// against the original segments, so merges never add up their errors).
pub(super) fn consolidated(pieces: &[Joined], tips: &[Point], accuracy: f64) -> BezPath {
    let mut all: Vec<Spanned> = Vec::new();
    let mut seam_after: Vec<bool> = Vec::new();
    for piece in pieces {
        let segments: Vec<PathSeg> = piece.path.segments().collect();
        let range = &tips[piece.tips.0..=piece.tips.1];
        for (k, seg) in segments.into_iter().enumerate() {
            let from = piece.tips.0 + nearest_tip(range, seg.start());
            let to = piece.tips.0 + nearest_tip(range, seg.end());
            all.push(Spanned { seg, from, to });
            seam_after.push(piece.joins.get(k).copied().unwrap_or(false));
        }
    }
    let mut out: Vec<PathSeg> = Vec::with_capacity(all.len());
    let mut i = 0;
    while i < all.len() {
        let mut best = all[i].seg;
        let mut j = i;
        while j + 1 < all.len() && seam_after[j] {
            match merged(&all[i..=j + 1], tips, accuracy) {
                Some(seg) => {
                    best = seg;
                    j += 1;
                }
                None => break,
            }
        }
        out.push(best);
        i = j + 1;
    }
    let mut path = BezPath::new();
    if let Some(first) = out.first() {
        path.move_to(first.start());
    }
    for seg in &out {
        path.push(element(*seg));
    }
    path
}

fn element(seg: PathSeg) -> PathEl {
    match seg {
        PathSeg::Line(line) => PathEl::LineTo(line.p1),
        PathSeg::Quad(q) => PathEl::QuadTo(q.p1, q.p2),
        PathSeg::Cubic(c) => PathEl::CurveTo(c.p1, c.p2, c.p3),
    }
}

/// The index in `tips` of the tip nearest to `point`.
fn nearest_tip(tips: &[Point], point: Point) -> usize {
    tips.iter()
        .enumerate()
        .min_by(|a, b| (*a.1 - point).hypot2().total_cmp(&(*b.1 - point).hypot2()))
        .map_or(0, |(i, _)| i)
}

/// The run of segments as one segment, when one fits the tips they span within `accuracy`: a
/// line for a run of lines, else kurbo's fit of the run within [`MERGE_MM`].
fn merged(run: &[Spanned], tips: &[Point], accuracy: f64) -> Option<PathSeg> {
    let from = run.iter().map(|s| s.from).min()?;
    let to = run.iter().map(|s| s.to).max()?;
    let span = &tips[from..=to];
    let (start, end) = (run[0].seg.start(), run[run.len() - 1].seg.end());
    if run.iter().all(|s| matches!(s.seg, PathSeg::Line(_))) {
        let line = Line::new(start, end);
        let off = |p: Point| line.nearest(p, 1e-9).distance_sq.sqrt();
        // A run of lines is farthest from its chord at its nodes.
        let fits = span.iter().all(|&p| off(p) <= accuracy)
            && run.iter().all(|s| off(s.seg.end()) <= MERGE_MM);
        return fits.then_some(PathSeg::Line(line));
    }
    let mut source = BezPath::new();
    source.move_to(start);
    for spanned in run {
        source.push(element(spanned.seg));
    }
    // kurbo's fit of the run at a few accuracies, then of the tips with the run's end tangents;
    // the true distance to the run decides.
    let tangents = (
        tangent_at(run[0].seg, 0.0),
        tangent_at(run[run.len() - 1].seg, 1.0),
    );
    let candidates = [MERGE_MM, 2.0 * MERGE_MM, accuracy.max(MERGE_MM)]
        .map(|fit| simplify(&source, fit))
        .into_iter()
        .chain(
            [MERGE_MM, 2.0 * MERGE_MM, 4.0 * MERGE_MM]
                .map(|fit| fit_piece_between(span, fit.min(accuracy), tangents.0, tangents.1)),
        );
    for candidate in candidates {
        let mut segments = candidate.segments();
        let Some(seg) = segments.next() else {
            continue;
        };
        if segments.next().is_some() {
            continue;
        }
        let near_run = run.iter().all(|spanned| {
            (1..RUN_PROBES).all(|k| {
                let p = spanned.seg.eval(f64::from(k) / f64::from(RUN_PROBES));
                seg.nearest(p, 1e-9).distance_sq.sqrt() <= MERGE_MM
            })
        });
        let ends_kept = (seg.start() - start).hypot() < 1e-9 && (seg.end() - end).hypot() < 1e-9;
        if ends_kept && near_run && farthest(&candidate, span, accuracy).1 <= accuracy {
            return Some(seg);
        }
    }
    None
}

/// The direction of `seg` at its start (`t` 0) or end (`t` 1), `None` where it has none.
fn tangent_at(seg: PathSeg, t: f64) -> Option<kurbo::Vec2> {
    let d = match seg {
        PathSeg::Line(line) => line.p1 - line.p0,
        PathSeg::Quad(q) => q.deriv().eval(t).to_vec2(),
        PathSeg::Cubic(c) => {
            let d = c.deriv().eval(t).to_vec2();
            if d.hypot() > 1e-12 {
                d
            } else if t == 0.0 {
                c.p2 - c.p0
            } else {
                c.p3 - c.p1
            }
        }
    };
    (d.hypot() > 1e-12).then_some(d)
}
