//! The one-sided parallel of an open polyline (`specs/0160-embroidery` criterion 49, `adrs.md`
//! EM13): [`crate::offset()`] offsets regions only, so an open line's copy to one side is built here.
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

use curvyo_document_core::{Length, Point, Tolerance, Vec2};

use crate::offset::OffsetJoin;

/// Two points closer than this (mm) are one.
const SAME_MM: f64 = 1e-9;

/// A miter longer than this many times the distance from its node is cut as a bevel (as
/// [`crate::offset()`] clips its miters).
const MITER_LIMIT: f64 = 4.0;

/// The unit left normal of `d` on the page (Y down): left of the drawn direction.
fn left(d: Vec2) -> Vec2 {
    let n = Vec2::new(d.y, -d.x);
    let length = n.length();
    if length > SAME_MM {
        n.scaled(1.0 / length)
    } else {
        Vec2::ZERO
    }
}

/// The parallel of the open polyline `points` at `distance` to its left (Y down; a negative
/// distance lies to its right), in the drawn direction: each segment moved along its normal; at a
/// node where the side turns inward the two moved segments meet at their crossing, where it turns
/// outward `join` closes the gap (Miter clipped at 4 x |distance| to a bevel, Round as arcs within
/// `tolerance`). A crossing of parts further apart is left as it is (Proposal). Repeated points
/// count once; fewer than two distinct points give them unmoved.
#[must_use]
pub fn open_parallel(
    points: &[Point],
    distance: Length,
    join: OffsetJoin,
    tolerance: Tolerance,
) -> Vec<Point> {
    let mut line: Vec<Point> = Vec::with_capacity(points.len());
    for &p in points {
        if line
            .last()
            .is_none_or(|q| q.vector_to(p).length() > SAME_MM)
        {
            line.push(p);
        }
    }
    let d = distance.as_mm();
    if line.len() < 2 || d.abs() <= SAME_MM {
        return line;
    }
    let moved = |p: Point, n: Vec2| p.translated(n.scaled(d));
    let mut out = Vec::with_capacity(line.len() + 4);
    out.push(moved(line[0], left(line[0].vector_to(line[1]))));
    for i in 1..line.len() - 1 {
        let node = line[i];
        let (d1, d2) = (line[i - 1].vector_to(node), node.vector_to(line[i + 1]));
        let (n1, n2) = (left(d1), left(d2));
        let cross = d1.x * d2.y - d1.y * d2.x;
        let dot = n1.x * n2.x + n1.y * n2.y;
        let meet = (1.0 + dot > 1e-6).then(|| node.translated((n1 + n2).scaled(d / (1.0 + dot))));
        let outward = cross * d > 0.0 || meet.is_none();
        match (outward, meet, join) {
            (false, Some(tip), _) => out.push(tip),
            (true, Some(tip), OffsetJoin::Miter)
                if tip.vector_to(node).length() <= MITER_LIMIT * d.abs() =>
            {
                out.push(tip);
            }
            (true, _, OffsetJoin::Round) => out.extend(arc(node, (n1, n2), d, tolerance)),
            _ => {
                out.push(moved(node, n1));
                out.push(moved(node, n2));
            }
        }
    }
    let last = line.len() - 1;
    out.push(moved(
        line[last],
        left(line[last - 1].vector_to(line[last])),
    ));
    out
}

/// The arc around `centre` of radius |`d`| from its normal `n1` to `n2` (turning the short way),
/// with chords within `tolerance`.
fn arc(centre: Point, (n1, n2): (Vec2, Vec2), d: f64, tolerance: Tolerance) -> Vec<Point> {
    let r = d.abs();
    let (a1, a2) = (
        libm::atan2(n1.y * d, n1.x * d),
        libm::atan2(n2.y * d, n2.x * d),
    );
    let mut sweep = a2 - a1;
    while sweep > std::f64::consts::PI {
        sweep -= std::f64::consts::TAU;
    }
    while sweep < -std::f64::consts::PI {
        sweep += std::f64::consts::TAU;
    }
    let step = 2.0 * libm::acos(1.0 - (tolerance.as_mm() / r).min(1.0));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    // invariant: a finite count of at most a few thousand chords
    let n = ((sweep.abs() / step.max(1e-3)).ceil() as usize).clamp(1, 4096);
    #[allow(clippy::cast_precision_loss)] // invariant: n is at most 4096
    (0..=n)
        .map(|k| {
            let a = a1 + sweep * k as f64 / n as f64;
            Point::new(centre.x + r * libm::cos(a), centre.y + r * libm::sin(a))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOLERANCE: Tolerance = Tolerance::from_mm(0.01);

    fn near(a: Point, x: f64, y: f64) -> bool {
        (a.x - x).abs() < 1e-9 && (a.y - y).abs() < 1e-9
    }

    #[test]
    fn a_straight_line_moves_to_its_left_and_a_negative_distance_to_its_right() {
        let line = [Point::new(0.0, 0.0), Point::new(10.0, 0.0)];
        let up = open_parallel(&line, Length::from_mm(2.0), OffsetJoin::Miter, TOLERANCE);
        assert!(near(up[0], 0.0, -2.0) && near(up[1], 10.0, -2.0), "{up:?}");
        let down = open_parallel(&line, Length::from_mm(-2.0), OffsetJoin::Miter, TOLERANCE);
        assert!(
            near(down[0], 0.0, 2.0) && near(down[1], 10.0, 2.0),
            "{down:?}"
        );
    }

    #[test]
    fn an_l_corner_meets_inside_and_takes_its_join_outside() {
        // Right, then down the page: a right turn, so its left is the outer side.
        let l = [
            Point::new(0.0, 0.0),
            Point::new(10.0, 0.0),
            Point::new(10.0, 10.0),
        ];
        let miter = open_parallel(&l, Length::from_mm(2.0), OffsetJoin::Miter, TOLERANCE);
        assert_eq!(miter.len(), 3);
        assert!(near(miter[1], 12.0, -2.0), "the sharp corner: {miter:?}");
        let inner = open_parallel(&l, Length::from_mm(-2.0), OffsetJoin::Round, TOLERANCE);
        assert_eq!(inner.len(), 3);
        assert!(near(inner[1], 8.0, 2.0), "the crossing inside: {inner:?}");
        let round = open_parallel(&l, Length::from_mm(2.0), OffsetJoin::Round, TOLERANCE);
        assert!(round.len() > 4);
        for p in &round[1..round.len() - 1] {
            let r = p.vector_to(Point::new(10.0, 0.0)).length();
            assert!((r - 2.0).abs() < 1e-9, "on the arc: {r}");
        }
    }
}
