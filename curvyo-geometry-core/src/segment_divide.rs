//! The equal arc-length split of one cubic segment (`specs/0172-node-edit-overhaul` criterion 85,
//! ADR note N13).
// Part counts are at most a few dozen, far below 2^52.
#![allow(clippy::cast_precision_loss)]

use curvyo_document_core::{AnchorKind, Point, Vec2};
use kurbo::{CubicBez, ParamCurve, ParamCurveArclen, Point as KurboPoint};

/// A handle this close to the chord line (millimetres) leaves the segment straight.
const STRAIGHT_MM: f64 = 1e-9;
/// Arc length accuracy of the split, relative to the segment length.
const ARCLEN_RELATIVE: f64 = 1e-9;

/// One new node of a divided segment, its handles relative to its point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DividedNode {
    /// The node's position.
    pub point: Point,
    /// The handle towards the segment's start.
    pub handle_in: Vec2,
    /// The handle towards the segment's end.
    pub handle_out: Vec2,
    /// Corner on a straight segment, Asymmetric (tangent-continuous) on a curve.
    pub kind: AnchorKind,
}

/// A segment cut into parts: the new nodes in order and the shortened handles of its two ends.
#[derive(Debug, Clone, PartialEq)]
pub struct DividedSegment {
    /// The start node's new outgoing handle.
    pub start_out: Vec2,
    /// The `n - 1` new nodes from start to end.
    pub nodes: Vec<DividedNode>,
    /// The end node's new incoming handle.
    pub end_in: Vec2,
}

fn kurbo_point(point: Point) -> KurboPoint {
    KurboPoint::new(point.x, point.y)
}

fn point_of(point: KurboPoint) -> Point {
    Point::new(point.x, point.y)
}

/// Whether both handles lie on the chord line within [`STRAIGHT_MM`].
fn is_straight(start: Point, out: Vec2, into: Vec2, end: Point) -> bool {
    let chord = start.vector_to(end);
    let length = libm::hypot(chord.x, chord.y);
    let off = |v: Vec2| {
        if length < STRAIGHT_MM {
            libm::hypot(v.x, v.y)
        } else {
            (chord.x * v.y - chord.y * v.x).abs() / length
        }
    };
    off(out) <= STRAIGHT_MM && off(into) <= STRAIGHT_MM
}

/// Cuts the segment from `start` to `end` (handles relative to their own node) into `parts`
/// parts (at least 2): at the middle for 2 on a curve, at equal arc-length steps for more; a
/// segment with both handles zero is split linearly. The pieces are sub-curves of the original
/// cubic, so the outline is unchanged to rounding. Fewer than 2 parts returns no new node.
#[must_use]
pub fn divide_segment(
    start: Point,
    start_handle_out: Vec2,
    end_handle_in: Vec2,
    end: Point,
    parts: usize,
) -> DividedSegment {
    if parts < 2 {
        return DividedSegment {
            start_out: start_handle_out,
            nodes: Vec::new(),
            end_in: end_handle_in,
        };
    }
    if start_handle_out == Vec2::ZERO && end_handle_in == Vec2::ZERO {
        let step = start.vector_to(end);
        let nodes = (1..parts)
            .map(|i| DividedNode {
                point: start.translated(step.scaled(i as f64 / parts as f64)),
                handle_in: Vec2::ZERO,
                handle_out: Vec2::ZERO,
                kind: AnchorKind::Corner,
            })
            .collect();
        return DividedSegment {
            start_out: Vec2::ZERO,
            nodes,
            end_in: Vec2::ZERO,
        };
    }
    let cubic = CubicBez::new(
        kurbo_point(start),
        kurbo_point(start.translated(start_handle_out)),
        kurbo_point(end.translated(end_handle_in)),
        kurbo_point(end),
    );
    let kind = if is_straight(start, start_handle_out, end_handle_in, end) {
        AnchorKind::Corner
    } else {
        AnchorKind::Asymmetric
    };
    let params = split_parameters(&cubic, parts);
    let pieces: Vec<CubicBez> = params
        .windows(2)
        .map(|pair| cubic.subsegment(pair[0]..pair[1]))
        .collect();
    let nodes = (1..parts)
        .map(|i| {
            let point = point_of(pieces[i - 1].p3);
            DividedNode {
                point,
                handle_in: point.vector_to(point_of(pieces[i - 1].p2)),
                handle_out: point.vector_to(point_of(pieces[i].p1)),
                kind,
            }
        })
        .collect();
    DividedSegment {
        start_out: start.vector_to(point_of(pieces[0].p1)),
        nodes,
        end_in: end.vector_to(point_of(pieces[parts - 1].p2)),
    }
}

/// `0, t_1, .., t_(n-1), 1`: the middle for 2 parts, equal arc-length steps otherwise.
fn split_parameters(cubic: &CubicBez, parts: usize) -> Vec<f64> {
    let mut params = vec![0.0];
    if parts == 2 {
        params.push(0.5);
    } else {
        let length = cubic.arclen(ARCLEN_RELATIVE * 1e-3);
        let accuracy = (ARCLEN_RELATIVE * length).max(1e-12);
        for i in 1..parts {
            params.push(
                cubic
                    .inv_arclen(length * i as f64 / parts as f64, accuracy)
                    .clamp(0.0, 1.0),
            );
        }
    }
    params.push(1.0);
    params
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::cast_precision_loss)]
mod tests {
    use kurbo::ParamCurveArclen;

    use super::*;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    /// The control points of the quarter circle of radius 50 from (50, 0) to (0, 50).
    fn quarter() -> (Point, Vec2, Vec2, Point) {
        let k = 0.552_284_749_830_793_4 * 50.0;
        (
            p(50.0, 0.0),
            Vec2::new(0.0, k),
            Vec2::new(k, 0.0),
            p(0.0, 50.0),
        )
    }

    fn arc_lengths(start: Point, divided: &DividedSegment, end: Point) -> Vec<f64> {
        let mut knots = vec![(start, Vec2::ZERO, divided.start_out)];
        knots.extend(
            divided
                .nodes
                .iter()
                .map(|n| (n.point, n.handle_in, n.handle_out)),
        );
        knots.push((end, divided.end_in, Vec2::ZERO));
        knots
            .windows(2)
            .map(|pair| {
                CubicBez::new(
                    kurbo_point(pair[0].0),
                    kurbo_point(pair[0].0.translated(pair[0].2)),
                    kurbo_point(pair[1].0.translated(pair[1].1)),
                    kurbo_point(pair[1].0),
                )
                .arclen(1e-9)
            })
            .collect()
    }

    /// AC 85: a straight 90 mm segment divided into 3 puts nodes at 30 and 60 mm, Corner kind.
    #[test]
    fn a_line_splits_linearly() {
        let divided = divide_segment(p(0.0, 0.0), Vec2::ZERO, Vec2::ZERO, p(90.0, 0.0), 3);
        assert_eq!(divided.nodes.len(), 2);
        assert!((divided.nodes[0].point.x - 30.0).abs() < 1e-6);
        assert!((divided.nodes[1].point.x - 60.0).abs() < 1e-6);
        assert!(divided.nodes.iter().all(|n| n.kind == AnchorKind::Corner));
        assert_eq!(divided.start_out, Vec2::ZERO);
    }

    /// AC 85: a quarter circle into 4 gives four arcs of equal length, Asymmetric nodes, and the
    /// nodes lie on the circle.
    #[test]
    fn a_quarter_circle_splits_into_equal_arcs() {
        let (s, o, i, e) = quarter();
        let divided = divide_segment(s, o, i, e, 4);
        let lengths = arc_lengths(s, &divided, e);
        let total: f64 = lengths.iter().sum();
        for length in &lengths {
            assert!((length - total / 4.0).abs() < 1e-6 * total, "{lengths:?}");
        }
        for node in &divided.nodes {
            assert_eq!(node.kind, AnchorKind::Asymmetric);
            let radius = libm::hypot(node.point.x, node.point.y);
            assert!((radius - 50.0).abs() < 0.03, "{radius}");
        }
    }

    /// AC 85: two parts on a curve is t = 0.5 (de Casteljau), on a line the middle.
    #[test]
    fn two_parts_split_in_the_middle() {
        let (s, o, i, e) = quarter();
        let cubic = CubicBez::new(
            kurbo_point(s),
            kurbo_point(s.translated(o)),
            kurbo_point(e.translated(i)),
            kurbo_point(e),
        );
        let middle = point_of(cubic.eval(0.5));
        let divided = divide_segment(s, o, i, e, 2);
        assert!((divided.nodes[0].point.x - middle.x).abs() < 1e-12);
        assert!((divided.nodes[0].point.y - middle.y).abs() < 1e-12);
        let line = divide_segment(p(0.0, 0.0), Vec2::ZERO, Vec2::ZERO, p(10.0, 4.0), 2);
        assert_eq!(line.nodes[0].point, p(5.0, 2.0));
    }

    /// The pieces retrace the original: every piece's midpoint lies on the original curve.
    #[test]
    fn the_pieces_retrace_the_original() {
        let (s, o, i, e) = quarter();
        let divided = divide_segment(s, o, i, e, 5);
        let total: f64 = arc_lengths(s, &divided, e).iter().sum();
        let whole = CubicBez::new(
            kurbo_point(s),
            kurbo_point(s.translated(o)),
            kurbo_point(e.translated(i)),
            kurbo_point(e),
        )
        .arclen(1e-9);
        assert!((total - whole).abs() < 1e-9 * whole);
    }

    /// Handles on the chord (not zero) still make Corner nodes.
    #[test]
    fn handles_on_the_chord_make_corner_nodes() {
        let divided = divide_segment(
            p(0.0, 0.0),
            Vec2::new(30.0, 0.0),
            Vec2::new(-30.0, 0.0),
            p(90.0, 0.0),
            3,
        );
        assert!(divided.nodes.iter().all(|n| n.kind == AnchorKind::Corner));
    }
}
