//! Whether a Pencil stroke is a scribble and which objects its legs touch (`specs/0158-pen-display`
//! slice 5 criteria 25, 26; ADR 0095 amendment H5).
//!
//! The tips are simplified within [`SCRIBBLE_SIMPLIFY_MM`]; a reversal is a turn of more than
//! [`SCRIBBLE_TURN_DEGREES`] between two consecutive stretches of at least
//! [`SCRIBBLE_STRETCH_MM`]; the legs are the runs of tips between reversals. The caller adds
//! the "not a sure shape" test and the hit test per leg.
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

use curvyo_document_core::{NodeId, Point};
use curvyo_geometry_core::minimum_area_box;

/// The simplification tolerance, mm (criterion 25).
pub const SCRIBBLE_SIMPLIFY_MM: f64 = 1.0;
/// A reversal turns by more than this (criterion 25).
pub const SCRIBBLE_TURN_DEGREES: f64 = 120.0;
/// Both stretches of a reversal are at least this long, mm (criterion 25).
pub const SCRIBBLE_STRETCH_MM: f64 = 3.0;
/// The fewest reversals of a scribble, eight legs (criterion 25; seven, so a sloppy cursive "mm"
/// or a double W over a shape is no scribble).
pub const SCRIBBLE_REVERSALS: usize = 7;
/// A scribble's path is at least this many times the longer side of its minimum-area box.
pub const SCRIBBLE_LENGTH_SIDES: f64 = 4.0;
/// An object is hit by at least this many different legs (criterion 26).
pub const SCRIBBLE_LEG_HITS: usize = 3;
/// A scribble that would delete more objects than this deletes nothing (criterion 27).
pub const SCRIBBLE_MAX_OBJECTS: usize = 20;

/// A stroke read as a scribble.
#[derive(Debug, Clone, PartialEq)]
pub struct ScribbleLegs {
    /// The runs of tips between reversals, in order; every leg but the last is final.
    pub legs: Vec<Vec<Point>>,
    /// Whether it reverses often enough and runs back and forth rather than on (criterion 25,
    /// without the shape test).
    pub zigzags: bool,
}

/// The indices of `points` Douglas-Peucker keeps within `tolerance`, first and last included.
fn simplified(points: &[Point], tolerance: f64) -> Vec<usize> {
    let n = points.len();
    if n < 3 {
        return (0..n).collect();
    }
    let mut keep = vec![false; n];
    keep[0] = true;
    keep[n - 1] = true;
    let mut spans = vec![(0, n - 1)];
    while let Some((a, b)) = spans.pop() {
        let (pa, pb) = (points[a], points[b]);
        let (dx, dy) = (pb.x - pa.x, pb.y - pa.y);
        let length = libm::hypot(dx, dy);
        let mut worst = (0.0, a);
        for (i, p) in points.iter().enumerate().take(b).skip(a + 1) {
            let d = if length > 0.0 {
                ((p.x - pa.x) * dy - (p.y - pa.y) * dx).abs() / length
            } else {
                libm::hypot(p.x - pa.x, p.y - pa.y)
            };
            if d > worst.0 {
                worst = (d, i);
            }
        }
        if worst.0 > tolerance {
            keep[worst.1] = true;
            spans.push((a, worst.1));
            spans.push((worst.1, b));
        }
    }
    (0..n).filter(|&i| keep[i]).collect()
}

fn distance(a: Point, b: Point) -> f64 {
    libm::hypot(b.x - a.x, b.y - a.y)
}

/// The legs of `tips` and whether it zigzags as a scribble does.
#[must_use]
pub fn scribble_legs(tips: &[Point]) -> ScribbleLegs {
    let kept = simplified(tips, SCRIBBLE_SIMPLIFY_MM);
    let limit = SCRIBBLE_TURN_DEGREES * (core::f64::consts::PI / 180.0);
    let mut cuts = vec![0];
    for w in kept.windows(3) {
        let (a, b, c) = (tips[w[0]], tips[w[1]], tips[w[2]]);
        let (l1, l2) = (distance(a, b), distance(b, c));
        if l1 < SCRIBBLE_STRETCH_MM || l2 < SCRIBBLE_STRETCH_MM {
            continue;
        }
        let (ux, uy) = ((b.x - a.x) / l1, (b.y - a.y) / l1);
        let (vx, vy) = ((c.x - b.x) / l2, (c.y - b.y) / l2);
        if libm::acos((ux * vx + uy * vy).clamp(-1.0, 1.0)) > limit {
            cuts.push(w[1]);
        }
    }
    let reversals = cuts.len() - 1;
    cuts.push(tips.len().saturating_sub(1));
    let legs: Vec<Vec<Point>> = cuts
        .windows(2)
        .filter(|w| w[1] > w[0])
        .map(|w| tips[w[0]..=w[1]].to_vec())
        .collect();
    let length: f64 = tips.windows(2).map(|w| distance(w[0], w[1])).sum();
    let long = minimum_area_box(tips)
        .is_some_and(|b| length >= SCRIBBLE_LENGTH_SIDES * b.longer_side().as_mm());
    ScribbleLegs {
        legs,
        zigzags: reversals >= SCRIBBLE_REVERSALS && long,
    }
}

/// The objects touched by at least [`SCRIBBLE_LEG_HITS`] different legs, given each leg's hits,
/// in the order they were first hit (criterion 26).
#[must_use]
pub fn scribble_hits(leg_hits: &[Vec<NodeId>]) -> Vec<NodeId> {
    let mut counts: Vec<(NodeId, usize)> = Vec::new();
    for hits in leg_hits {
        let mut seen: Vec<NodeId> = Vec::new();
        for &id in hits {
            if seen.contains(&id) {
                continue;
            }
            seen.push(id);
            match counts.iter_mut().find(|(known, _)| *known == id) {
                Some(entry) => entry.1 += 1,
                None => counts.push((id, 1)),
            }
        }
    }
    counts
        .into_iter()
        .filter(|&(_, n)| n >= SCRIBBLE_LEG_HITS)
        .map(|(id, _)| id)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A zigzag of `legs` legs `width` mm across, advancing `pitch` mm per leg.
    fn zigzag(legs: usize, width: f64, pitch: f64) -> Vec<Point> {
        let mut out = Vec::new();
        for leg in 0..legs {
            let (a, b) = if leg % 2 == 0 {
                (0.0, width)
            } else {
                (width, 0.0)
            };
            for k in 0..40 {
                let t = f64::from(k) / 40.0;
                #[allow(clippy::cast_precision_loss)]
                out.push(Point::new(a + t * (b - a), pitch * (leg as f64 + t)));
            }
        }
        out
    }

    #[test]
    fn criterion_25_eight_legs_over_40_mm_zigzag() {
        let s = scribble_legs(&zigzag(8, 40.0, 1.5));
        assert!(s.zigzags);
        assert_eq!(s.legs.len(), 8);
    }

    #[test]
    fn criterion_25_a_circle_a_spiral_and_a_wavy_line_do_not() {
        let circle: Vec<Point> = (0..=400)
            .map(|i| {
                let a = std::f64::consts::TAU * 3.0 * f64::from(i) / 400.0;
                Point::new(30.0 * libm::cos(a), 30.0 * libm::sin(a))
            })
            .collect();
        assert!(!scribble_legs(&circle).zigzags, "three rounds of a circle");
        let spiral: Vec<Point> = (0..=600)
            .map(|i| {
                let t = f64::from(i) / 600.0;
                let a = std::f64::consts::TAU * 3.0 * t;
                Point::new(
                    (3.0 + 30.0 * t) * libm::cos(a),
                    (3.0 + 30.0 * t) * libm::sin(a),
                )
            })
            .collect();
        assert!(!scribble_legs(&spiral).zigzags);
        let wave: Vec<Point> = (0..=300)
            .map(|i| Point::new(f64::from(i) * 0.4, 5.0 * libm::sin(f64::from(i) * 0.1)))
            .collect();
        assert!(!scribble_legs(&wave).zigzags);
        assert!(
            !scribble_legs(&zigzag(7, 40.0, 1.5)).zigzags,
            "six reversals"
        );
        assert!(!scribble_legs(&zigzag(8, 40.0, 30.0)).zigzags, "it runs on");
        // Eight legs whose path is 3.65 times the box's longer side (under four): a tall W.
        assert!(
            !scribble_legs(&zigzag(8, 40.0, 11.4)).zigzags,
            "eight legs of 40 mm over 91 mm run on"
        );
    }

    #[test]
    fn criterion_26_an_object_is_hit_by_three_different_legs() {
        let doc = curvyo_document_core::Document::new(1);
        let line = |tag: u64| {
            let anchors = [
                curvyo_document_core::NewAnchor::corner(
                    curvyo_document_core::AnchorId::new(1, tag),
                    Point::new(0.0, 0.0),
                ),
                curvyo_document_core::NewAnchor::corner(
                    curvyo_document_core::AnchorId::new(1, tag + 1),
                    Point::new(1.0, 0.0),
                ),
            ];
            doc.create_path(&anchors, false)
        };
        let (a, b) = (line(1), line(3));
        let legs = vec![vec![a, b], vec![a, a], vec![b], vec![a]];
        assert_eq!(scribble_hits(&legs), vec![a]);
    }
}
