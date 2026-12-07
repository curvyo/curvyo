//! The width profile a continue or a redraw writes (`specs/0158-pen-display` slice 3 criteria 16,
//! 18, 20, 24; ADR 0095 amendment S6, S7): the target's kept stretches and the stroke's new one,
//! re-expressed on the result's arc length by `profile_splice`.

use curvyo_document_core::{AnchorId, Length, NewAnchor, PathSnapshot};
use curvyo_geometry_core::{
    FittedStroke, OldWidths, PathMeasure, SpliceSpan, WidthPoint, WidthProfile, profile_splice,
};

use super::length_of;
use crate::anchor_id_minter::AnchorIdMinter;

/// One stretch of the result in stored order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Part {
    /// The target from arc `from` to `to` (mm; below `from` round a closed target's seam).
    Kept(f64, f64),
    /// The stroke, `reversed` when stored against the drawing direction.
    New { reversed: bool },
}

/// The target's profile, `None` when it has no width points.
pub(super) fn profile_of(path: &PathSnapshot) -> Option<WidthProfile> {
    if path.width_points.is_empty() {
        return None;
    }
    let points = path
        .width_points
        .iter()
        .enumerate()
        .filter_map(|(i, w)| WidthPoint::new(i as u128, w.position, w.multiplier, path.closed))
        .collect();
    WidthProfile::new(points, path.closed)
}

/// The result's complete profile with fresh ids, or `None` when none is written: in a shared
/// document, and for a uniform target with a stroke without widths (style untouched).
pub(super) fn spliced(
    path: &PathSnapshot,
    result: &[NewAnchor],
    closed: bool,
    parts: &[Part],
    fitted: &FittedStroke,
    (profiled, shared): (bool, bool),
    minter: &mut AnchorIdMinter,
) -> Option<Vec<(AnchorId, f64, f64)>> {
    let old = profile_of(path);
    if shared || (old.is_none() && !profiled) {
        return None;
    }
    let total = length_of(result, closed);
    let kept: f64 = parts
        .iter()
        .map(|part| match *part {
            Part::Kept(from, to) => span_of(path, from, to),
            Part::New { .. } => 0.0,
        })
        .sum();
    let new_length = (total - kept).max(0.0);
    let base = path.style.stroke.width.as_mm();
    let stroke = stroke_widths(fitted, new_length, base, profiled);
    let reversed: Vec<(Length, f64)> = stroke
        .iter()
        .rev()
        .map(|&(at, m)| (Length::from_mm(new_length - at.as_mm()), m))
        .collect();
    let spans: Vec<SpliceSpan<'_>> = parts
        .iter()
        .filter_map(|part| match *part {
            Part::Kept(from, to) => (span_of(path, from, to) > 0.0).then_some(SpliceSpan::Kept {
                from: Length::from_mm(from),
                to: Length::from_mm(to),
            }),
            Part::New { reversed: back } => Some(SpliceSpan::New {
                length: Length::from_mm(new_length),
                widths: profiled.then_some(if back { &reversed[..] } else { &stroke[..] }),
            }),
        })
        .collect();
    let old_widths = OldWidths {
        profile: old.as_ref(),
        length: Length::from_mm(length_of(&path.anchors, path.closed)),
        stroke_width: path.style.stroke.width,
    };
    Some(
        profile_splice(&old_widths, &spans, closed)
            .into_iter()
            .map(|(at, m)| (minter.mint(), at, m))
            .collect(),
    )
}

/// The arc length a kept part spans on the target.
fn span_of(path: &PathSnapshot, from: f64, to: f64) -> f64 {
    if to >= from {
        to - from
    } else {
        to + length_of(&path.anchors, path.closed) - from
    }
}

/// The stroke's profile points as `(arc along the new stretch, multiplier of the target's stroke
/// width)`, stretched onto `length`; a stroke without widths has none.
fn stroke_widths(
    fitted: &FittedStroke,
    length: f64,
    base: f64,
    profiled: bool,
) -> Vec<(Length, f64)> {
    let Some(profile) = fitted.profile.as_ref().filter(|_| profiled && base > 0.0) else {
        return Vec::new();
    };
    let triples = fitted.anchors.clone();
    let own = PathMeasure::new(&triples, false).length().as_mm();
    if own <= 0.0 {
        return Vec::new();
    }
    let scale = fitted.width.as_mm() / base;
    profile
        .positions()
        .map(|at| {
            (
                Length::from_mm(at * length),
                profile.sample(at).unwrap_or(1.0) * scale,
            )
        })
        .collect()
}
