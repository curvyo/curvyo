//! The stretch edit of a redraw (`specs/0158-pen-display` slice 3 criteria 19, 20; ADR 0095
//! amendment S5): the target cut on the exact curve at the stroke's two ends, the part between
//! replaced by the stroke, the junctions Corner nodes on the cut points.

use curvyo_document_core::{
    AnchorKind, AnchorSnapshot, NewAnchor, PathSnapshot, StretchEdit, Vec2,
};
use curvyo_geometry_core::{FittedStroke, OutlineTriple, Subdivision, subdivide_at_parameter};

use super::widths::{Part, spliced};
use super::{LinePoint, fitted_anchor, length_of};
use crate::anchor_id_minter::AnchorIdMinter;

/// Two arcs this close in length are a tie (millimetres).
const TIE_MM: f64 = 1e-9;
/// Two handle lengths this close are equal (millimetres).
const EQUAL_HANDLES_MM: f64 = 1e-9;

/// What a redraw writes.
#[derive(Debug, Clone, PartialEq)]
pub struct RedrawPlan {
    /// The edit for `Document::replace_stretch`.
    pub edit: StretchEdit,
    /// The replaced stretch's two ends on the target, in its direction.
    pub cuts: (LinePoint, LinePoint),
}

/// The stretch of `path` between where the stroke started and ended that a redraw replaces:
/// on an open path the one between them, on a closed one the shorter arc (a tie runs forward
/// from the lower arc position). Returned in the path's direction, with whether the stroke runs
/// against it.
#[must_use]
pub fn replaced_stretch(
    path: &PathSnapshot,
    start: LinePoint,
    end: LinePoint,
) -> (LinePoint, LinePoint, bool) {
    if !path.closed {
        return if start.arc.as_mm() <= end.arc.as_mm() {
            (start, end, false)
        } else {
            (end, start, true)
        };
    }
    let total = length_of(&path.anchors, true);
    let forward = (end.arc.as_mm() - start.arc.as_mm()).rem_euclid(total);
    let back = total - forward;
    let tie = (forward - back).abs() <= TIE_MM;
    if (forward < back && !tie) || (tie && start.arc.as_mm() <= end.arc.as_mm()) {
        (start, end, false)
    } else {
        (end, start, true)
    }
}

/// The redraw of `path` by the fitted stroke from `start` to `end` (both on its line); `None` when
/// the two cuts give no stretch.
#[must_use]
pub fn plan_redraw(
    path: &PathSnapshot,
    (start, end): (LinePoint, LinePoint),
    fitted: &FittedStroke,
    (profiled, shared): (bool, bool),
    minter: &mut AnchorIdMinter,
) -> Option<RedrawPlan> {
    let count = path.anchors.len();
    let (a, b, reversed) = replaced_stretch(path, start, end);
    let mut drawn: Vec<OutlineTriple> = fitted.anchors.clone();
    if reversed {
        drawn = drawn.into_iter().rev().map(|(p, i, o)| (p, o, i)).collect();
    }
    let last = drawn.len() - 1;
    drawn[0].0 = a.point;
    drawn[last].0 = b.point;
    let node = |k: usize| path.anchors[k % count];
    let after = node(a.segment);
    let before = if b.t > 0.0 {
        node(b.segment + 1)
    } else {
        node(b.segment)
    };
    if before.id == after.id && a.t <= 0.0 {
        return None;
    }
    let first_cut = (a.t > 0.0).then(|| {
        let next = node(a.segment + 1);
        subdivide_at_parameter(
            after.point,
            after.handle_out,
            next.handle_in,
            next.point,
            a.t,
        )
    });
    let (mut replace, mut added) = junction_a(after, a, first_cut, drawn[0].2, minter);
    added.extend(
        drawn[1..last]
            .iter()
            .map(|t| fitted_anchor(minter.mint(), t)),
    );
    let (kept, junction) = junction_b(path, (a, b), first_cut, drawn[last].1, minter);
    replace.push(kept);
    added.extend(junction);
    let replace = merged_replacements(replace);
    let profile = redraw_profile(
        path,
        (after, before),
        &added,
        &replace,
        (a, b, reversed),
        fitted,
        (profiled, shared),
        minter,
    );
    Some(RedrawPlan {
        edit: StretchEdit {
            path: path.id,
            after: after.id,
            before: before.id,
            added,
            replace,
            profile,
        },
        cuts: (a, b),
    })
}

/// The node before cut `a` with its handle toward the cut, and the junction node on the cut (none
/// when the cut is that node, which then turns Corner and takes the stroke's first handle).
fn junction_a(
    after: AnchorSnapshot,
    a: LinePoint,
    cut: Option<Subdivision>,
    stroke_out: Vec2,
    minter: &mut AnchorIdMinter,
) -> (Vec<AnchorSnapshot>, Vec<NewAnchor>) {
    match cut {
        None => (
            vec![NewAnchor {
                handle_out: stroke_out,
                kind: AnchorKind::Corner,
                ..after
            }],
            Vec::new(),
        ),
        Some(cut) => (
            vec![kept_kind(NewAnchor {
                handle_out: cut.prev_out,
                ..after
            })],
            vec![NewAnchor {
                id: minter.mint(),
                point: a.point,
                handle_in: cut.new_handle_in,
                handle_out: stroke_out,
                kind: AnchorKind::Corner,
            }],
        ),
    }
}

/// The node after cut `b` with its handle toward the cut and the junction node on the cut, or
/// the node at the cut turned Corner with the stroke's last handle. A cut in the segment `a` cut
/// first is made on the rest of that segment.
fn junction_b(
    path: &PathSnapshot,
    (a, b): (LinePoint, LinePoint),
    first_cut: Option<Subdivision>,
    stroke_in: Vec2,
    minter: &mut AnchorIdMinter,
) -> (AnchorSnapshot, Option<NewAnchor>) {
    let count = path.anchors.len();
    let node = |k: usize| path.anchors[k % count];
    if b.t <= 0.0 {
        let at = node(b.segment);
        return (
            NewAnchor {
                handle_in: stroke_in,
                kind: AnchorKind::Corner,
                ..at
            },
            None,
        );
    }
    let (start, before) = (node(b.segment), node(b.segment + 1));
    let cut = match first_cut {
        Some(first) if a.segment == b.segment && a.t < b.t => subdivide_at_parameter(
            first.new_point,
            first.new_handle_out,
            first.next_in,
            before.point,
            (b.t - a.t) / (1.0 - a.t),
        ),
        _ => subdivide_at_parameter(
            start.point,
            start.handle_out,
            before.handle_in,
            before.point,
            b.t,
        ),
    };
    (
        kept_kind(NewAnchor {
            handle_in: cut.next_in,
            ..before
        }),
        Some(NewAnchor {
            id: minter.mint(),
            point: b.point,
            handle_in: stroke_in,
            handle_out: cut.new_handle_out,
            kind: AnchorKind::Corner,
        }),
    )
}

/// Two replacements of one node (A at a node and B ending on it) are one.
fn merged_replacements(replace: Vec<AnchorSnapshot>) -> Vec<AnchorSnapshot> {
    let mut out: Vec<AnchorSnapshot> = Vec::with_capacity(replace.len());
    for r in replace {
        out.retain(|o| o.id != r.id);
        out.push(r);
    }
    out
}

/// The result's profile of a redraw: the kept stretches and the stroke between them in the
/// result's stored order (`replace_stretch` starts a closed outline at `before` when the stretch
/// runs round its seam).
#[allow(clippy::too_many_arguments)]
fn redraw_profile(
    path: &PathSnapshot,
    (after, before): (AnchorSnapshot, AnchorSnapshot),
    added: &[NewAnchor],
    replace: &[AnchorSnapshot],
    (a, b, reversed): (LinePoint, LinePoint, bool),
    fitted: &FittedStroke,
    flags: (bool, bool),
    minter: &mut AnchorIdMinter,
) -> Option<Vec<(curvyo_document_core::AnchorId, f64, f64)>> {
    let index = |id| path.anchors.iter().position(|x| x.id == id);
    let (ia, ib) = (index(after.id)?, index(before.id)?);
    let resolved = |anchor: &AnchorSnapshot| {
        replace
            .iter()
            .find(|r| r.id == anchor.id)
            .copied()
            .unwrap_or(*anchor)
    };
    let all: Vec<NewAnchor> = path.anchors.iter().map(resolved).collect();
    let (sa, sb) = (a.arc.as_mm(), b.arc.as_mm());
    let total = length_of(&path.anchors, path.closed);
    let wraps = ia >= ib;
    let (result, parts) = if wraps {
        let arc_before = length_of(&path.anchors[..=ib], false);
        let mut result: Vec<NewAnchor> = all[ib..].to_vec();
        result.extend_from_slice(&all[..=ia]);
        result.extend_from_slice(added);
        let parts = vec![
            Part::Kept(arc_before, sa),
            Part::New { reversed },
            Part::Kept(sb, arc_before),
        ];
        (result, parts)
    } else {
        let mut result: Vec<NewAnchor> = all[..=ia].to_vec();
        result.extend_from_slice(added);
        result.extend_from_slice(&all[ib..]);
        (
            result,
            vec![
                Part::Kept(0.0, sa),
                Part::New { reversed },
                Part::Kept(sb, total),
            ],
        )
    };
    spliced(path, &result, path.closed, &parts, fitted, flags, minter)
}

/// A Symmetric node whose handles a cut made unequal turns Asymmetric (`0036` criterion 5).
fn kept_kind(anchor: NewAnchor) -> NewAnchor {
    let unequal = (anchor.handle_in.length() - anchor.handle_out.length()).abs() > EQUAL_HANDLES_MM;
    if anchor.kind == AnchorKind::Symmetric && unequal {
        NewAnchor {
            kind: AnchorKind::Asymmetric,
            ..anchor
        }
    } else {
        anchor
    }
}
