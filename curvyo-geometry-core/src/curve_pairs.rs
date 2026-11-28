//! The segment pairs the crossing search compares (`specs/0036-cut-at-crossings`, moved out of
//! `curve_intersections` by ADR 0095 amendment S8): candidates from a sweep over the segments'
//! boxes (optionally only those that involve one contour), neighbours on one contour by their
//! joins.

use curvyo_document_core::Point;

use crate::Outline;
use crate::curve_chords::{CUT_MERGE_MM, dist};
use crate::curve_intersections::{Meeting, NEIGHBOUR_MM, Seg};

/// The sweep's entry for one segment: its box, grown so that boxes within reach overlap.
struct Item {
    id: SegmentId,
    bounds: (f64, f64, f64, f64),
}

/// A segment as `(contour, segment)`.
pub(crate) type SegmentId = (usize, usize);

/// The pairs of segments whose boxes are within reach of each other, each pair once, found by a
/// sweep over the boxes sorted by their minimum x. The first of a pair is the smaller id.
/// With a `focus`, only the pairs with a segment of that contour.
pub(crate) fn candidate_pairs(
    segs: &[Vec<Seg>],
    focus: Option<usize>,
    reach: f64,
) -> Vec<(SegmentId, SegmentId)> {
    let mut items: Vec<Item> = Vec::new();
    for (c, list) in segs.iter().enumerate() {
        for (k, seg) in list.iter().enumerate() {
            let b = seg.curve.bounds();
            let grow = reach * 0.5;
            items.push(Item {
                id: (c, k),
                bounds: (b.0 - grow, b.1 + grow, b.2 - grow, b.3 + grow),
            });
        }
    }
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.sort_by(|&l, &r| {
        items[l]
            .bounds
            .0
            .total_cmp(&items[r].bounds.0)
            .then(l.cmp(&r))
    });
    let mut pairs = Vec::new();
    let mut active: Vec<usize> = Vec::new();
    for &index in &order {
        let item = &items[index];
        active.retain(|&held| items[held].bounds.1 >= item.bounds.0);
        for &held in &active {
            let other = &items[held];
            let involved = focus.is_none_or(|f| other.id.0 == f || item.id.0 == f);
            if involved && other.bounds.2 <= item.bounds.3 && item.bounds.2 <= other.bounds.3 {
                pairs.push((other.id.min(item.id), other.id.max(item.id)));
            }
        }
        active.push(index);
    }
    pairs
}

/// Whether the polyline length between two segments of one contour is short enough that they are
/// neighbours, and the points where they join (meetings there are the join, not a cut).
pub(crate) fn junctions(
    outline: &Outline<'_>,
    along: &[f64],
    segs: &[Seg],
    i: usize,
    j: usize,
) -> Vec<Point> {
    let (low, high) = (i.min(j), i.max(j));
    let mut joins = Vec::new();
    let forward = along[high] - along[low + 1];
    if forward <= NEIGHBOUR_MM {
        joins.push(segs[low].curve.0[3]);
    }
    if outline.closed {
        let total = along[segs.len()];
        let wrap = along[low] + (total - along[high + 1]);
        if wrap <= NEIGHBOUR_MM {
            joins.push(segs[low].curve.0[0]);
        }
    }
    joins
}

/// The cumulative chord length at the start of each segment, and in total at the end.
pub(crate) fn cumulative(segs: &[Seg]) -> Vec<f64> {
    let mut along = Vec::with_capacity(segs.len() + 1);
    along.push(0.0);
    for seg in segs {
        let last = along[along.len() - 1];
        along.push(last + dist(seg.curve.0[0], seg.curve.0[3]));
    }
    along
}

/// The cuts at `contour` that a pair of segments makes: the meetings that are not just the
/// point where two neighbours join.
pub(crate) fn away_from(joins: &[Point], a: &Seg, b: &Seg, meeting: Meeting) -> bool {
    let (pa, pb) = (a.point_at(meeting.0), b.point_at(meeting.1));
    !joins
        .iter()
        .any(|&j| dist(pa, j) <= CUT_MERGE_MM && dist(pb, j) <= CUT_MERGE_MM)
}
