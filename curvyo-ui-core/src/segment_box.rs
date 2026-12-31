//! The box of chains of curve segments, tight to the curves' extrema, without solving the segments
//! that cannot widen it (`docs/guides/editor-performance.md`, "Pointer latency, round 2").
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

use curvyo_document_core::{Point, Vec2};
use curvyo_geometry_core::segment_bounds;

use crate::hit_test::segment_pairs;

/// How far inside the box the control points of a segment must lie, per millimetre of the
/// largest coordinate, before its extrema are not asked for: a thousand times and more above the
/// rounding of the curve's evaluation, so no extremum of a skipped segment can reach the box.
const INSIDE_MARGIN: f64 = 1e-9;

/// One closed or open chain of anchors, each `(point, handle_in, handle_out)`.
pub(crate) type Chain = (Vec<(Point, Vec2, Vec2)>, bool);

/// Grows `(min, max)` to hold every segment of `chains`, tight to the curves' extrema: the
/// union of [`segment_bounds`] over the segments, the same box. The ends of all segments go in
/// first; a segment whose control points then lie well inside the box cannot widen it (a curve
/// stays in the hull of its control points) and is not solved for its extrema, which is most
/// segments of a long outline or of an outline of many parts.
pub(crate) fn grow_by_segments(chains: &[Chain], min: &mut Point, max: &mut Point) {
    for (anchors, closed) in chains {
        for (i, j) in segment_pairs(anchors.len(), *closed) {
            for point in [anchors[i].0, anchors[j].0] {
                min.x = min.x.min(point.x);
                min.y = min.y.min(point.y);
                max.x = max.x.max(point.x);
                max.y = max.y.max(point.y);
            }
        }
    }
    for (anchors, closed) in chains {
        for (i, j) in segment_pairs(anchors.len(), *closed) {
            let (start, _, handle_out) = anchors[i];
            let (end, handle_in, _) = anchors[j];
            let largest = min
                .x
                .abs()
                .max(min.y.abs())
                .max(max.x.abs())
                .max(max.y.abs());
            let margin = INSIDE_MARGIN * (1.0 + largest);
            let inside = |point: Point| {
                point.x > min.x + margin
                    && point.x < max.x - margin
                    && point.y > min.y + margin
                    && point.y < max.y - margin
            };
            // The ends are in the box already; only a control point can carry the curve out.
            if inside(start.translated(handle_out)) && inside(end.translated(handle_in)) {
                continue;
            }
            let (seg_min, seg_max) = segment_bounds(start, handle_out, handle_in, end);
            min.x = min.x.min(seg_min.x);
            min.y = min.y.min(seg_min.y);
            max.x = max.x.max(seg_max.x);
            max.y = max.y.max(seg_max.y);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The union of every segment's own bounds: the rule `grow_by_segments` shortens.
    fn union_of_segments(anchors: &[(Point, Vec2, Vec2)], closed: bool) -> (Point, Point) {
        let mut min = Point::new(f64::INFINITY, f64::INFINITY);
        let mut max = Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        for (i, j) in segment_pairs(anchors.len(), closed) {
            let (lo, hi) = segment_bounds(anchors[i].0, anchors[i].2, anchors[j].1, anchors[j].0);
            min = Point::new(min.x.min(lo.x), min.y.min(lo.y));
            max = Point::new(max.x.max(hi.x), max.y.max(hi.y));
        }
        (min, max)
    }

    proptest::proptest! {
        /// Over outlines of straight and curved segments, with handles that stay inside the
        /// outline and handles that swing far out of it, near the origin and far from it: the
        /// box is the union of every segment's bounds, exactly.
        #[test]
        fn the_box_of_a_chain_is_the_union_of_its_segments(
            anchors in proptest::collection::vec(
                (
                    (-50.0..50.0_f64, -50.0..50.0_f64),
                    (-1.0..1.0_f64, -1.0..1.0_f64),
                    (-1.0..1.0_f64, -1.0..1.0_f64),
                    0..4_u8,
                ),
                0..60,
            ),
            closed in proptest::bool::ANY,
            far in proptest::bool::ANY,
        ) {
            let shift = if far { 1.0e6 } else { 0.0 };
            let anchors: Vec<(Point, Vec2, Vec2)> = anchors
                .into_iter()
                .map(|((x, y), (ix, iy), (ox, oy), kind)| {
                    // A corner, short handles, or handles longer than the outline is wide.
                    let reach = [0.0, 3.0, 3.0, 200.0][usize::from(kind)];
                    (
                        Point::new(x + shift, y - shift),
                        Vec2::new(ix * reach, iy * reach),
                        Vec2::new(ox * reach, oy * reach),
                    )
                })
                .collect();
            let mut min = Point::new(f64::INFINITY, f64::INFINITY);
            let mut max = Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
            // As one chain, and as two chains of one outline of two parts.
            grow_by_segments(&[(anchors.clone(), closed)], &mut min, &mut max);
            let whole = union_of_segments(&anchors, closed);
            proptest::prop_assert_eq!((min, max), whole);
            let (first, second) = anchors.split_at(anchors.len() / 2);
            let mut min = Point::new(f64::INFINITY, f64::INFINITY);
            let mut max = Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
            grow_by_segments(
                &[(first.to_vec(), closed), (second.to_vec(), !closed)],
                &mut min,
                &mut max,
            );
            let (a, b) = (
                union_of_segments(first, closed),
                union_of_segments(second, !closed),
            );
            proptest::prop_assert_eq!(
                (min, max),
                (
                    Point::new(a.0.x.min(b.0.x), a.0.y.min(b.0.y)),
                    Point::new(a.1.x.max(b.1.x), a.1.y.max(b.1.y)),
                )
            );
        }
    }

    #[test]
    fn a_circle_of_two_thousand_arcs_has_the_box_of_its_segments() {
        // A circle of 2 000 short arcs: only the arcs at the four extremes can widen the box.
        let count = 2_000_u32;
        let step = std::f64::consts::TAU / f64::from(count);
        let anchors: Vec<(Point, Vec2, Vec2)> = (0..count)
            .map(|n| {
                let angle = step * f64::from(n);
                let tangent =
                    Vec2::new(-libm::sin(angle), libm::cos(angle)).scaled(100.0 * step / 3.0);
                (
                    Point::new(100.0 * libm::cos(angle), 100.0 * libm::sin(angle)),
                    Vec2::new(-tangent.x, -tangent.y),
                    tangent,
                )
            })
            .collect();
        let mut min = Point::new(f64::INFINITY, f64::INFINITY);
        let mut max = Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        grow_by_segments(&[(anchors.clone(), true)], &mut min, &mut max);
        assert_eq!((min, max), union_of_segments(&anchors, true));
    }
}
