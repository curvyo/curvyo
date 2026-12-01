//! The Ripple (`specs/0160-embroidery` criteria 48 and 49, `adrs.md` EM13): copies of one line
//! stepped inward or outward, each sewn as a running stitch and joined to the next, as one run.

use curvyo_document_core::{Length, Point as PagePoint, Tolerance};
use curvyo_geometry_core::{OffsetJoin, Outline, flatten_outline, offset, open_parallel};
use curvyo_inkstitch_core::{RUNNING_TOLERANCE, running_stitch};
use kurbo::Point;

use crate::operation_settings::{EmbroiderySettings, RippleDirection};
use crate::plan::{FLATTEN_MM, ItemOutline};

/// One outline's ripple: its run and how many copies it placed, the line itself included.
#[derive(Debug, Default)]
pub(crate) struct Ripple {
    /// The needle points in page mm, without ties.
    pub(crate) run: Vec<Point>,
    /// The copies placed: fewer than Lines when an inward copy vanished.
    pub(crate) placed: usize,
}

fn page(p: Point) -> PagePoint {
    PagePoint::new(p.x, p.y)
}

fn kurbo(p: PagePoint) -> Point {
    Point::new(p.x, p.y)
}

/// Twice the signed area of the closed ring `ring` (its last point its first) in page mm.
fn twice_area(ring: &[Point]) -> f64 {
    ring.windows(2)
        .map(|w| w[0].x * w[1].y - w[1].x * w[0].y)
        .sum()
}

/// The copies `k` x Spacing from the closed `outline` (k from 1): its region offset inward with
/// miter joins or outward with round ones, each ring closed and wound as `wound` (twice its
/// signed area); `None` once nothing is left (Proposal: any refusal ends the ripple as well).
fn closed_copy(
    outline: &ItemOutline,
    distance: f64,
    direction: RippleDirection,
    wound: f64,
) -> Option<Vec<Vec<Point>>> {
    let (signed, join) = match direction {
        RippleDirection::Inward => (-distance, OffsetJoin::Miter),
        RippleDirection::Outward => (distance, OffsetJoin::Round),
    };
    let tolerance = Tolerance::from_mm(FLATTEN_MM);
    let result = offset(
        &[Outline::new(&outline.anchors, true)],
        Length::from_mm(signed),
        join,
        tolerance,
    )
    .ok()?;
    let rings = result
        .outlines()
        .iter()
        .map(|anchors| {
            let triples: Vec<_> = anchors
                .iter()
                .map(|a| (a.point, a.handle_in, a.handle_out))
                .collect();
            let mut ring: Vec<Point> = flatten_outline(&triples, true, tolerance)
                .into_iter()
                .map(kurbo)
                .collect();
            if ring.len() > 1 && ring.first() != ring.last() {
                ring.push(ring[0]);
            }
            if twice_area(&ring) * wound < 0.0 {
                ring.reverse();
            }
            ring
        })
        .filter(|ring| ring.len() >= 4)
        .collect::<Vec<_>>();
    (!rings.is_empty()).then_some(rings)
}

/// The nearest point to `to` on the segment `a` to `b`.
fn nearest_on(a: Point, b: Point, to: Point) -> Point {
    let d = b - a;
    let length2 = d.hypot2();
    if length2 <= 0.0 {
        return a;
    }
    let t = ((to - a).dot(d) / length2).clamp(0.0, 1.0);
    a + d * t
}

/// The closed `ring` (its last point its first) started at its nearest point to `to`, and how far
/// that is.
fn started_near(ring: &[Point], to: Point) -> (Vec<Point>, f64) {
    let n = ring.len() - 1;
    let (mut best, mut at, mut gap) = (0, ring[0], f64::INFINITY);
    for i in 0..n {
        let q = nearest_on(ring[i], ring[i + 1], to);
        let d = q.distance(to);
        if d < gap {
            (best, at, gap) = (i, q, d);
        }
    }
    let mut out = vec![at];
    out.extend((1..=n).map(|k| ring[(best + k) % n]));
    out.push(at);
    out.dedup();
    (out, gap)
}

/// Adds `points` to `run`, its first point left out where the run already ends on it.
fn append(run: &mut Vec<Point>, points: Vec<Point>) {
    let skip = usize::from(run.last().is_some_and(|l| points.first() == Some(l)));
    run.extend(points.into_iter().skip(skip));
}

/// The ripple of `outline` (flattened as `line`, a closed one ending on its start) with the
/// numbers `s`: copy k (k = 0 to Lines - 1) the line offset k x Spacing in the Direction (on an
/// open line Inward is to its left), each a running stitch, joined by a running stitch from the
/// end of one to the nearest point of the next (an open line's copies so alternate direction). An
/// inward copy that vanishes ends the ripple.
pub(crate) fn ripple(outline: &ItemOutline, line: &[Point], s: EmbroiderySettings) -> Ripple {
    if line.len() < 2 {
        return Ripple::default();
    }
    let length = s.stitch_length();
    let stitch = |points: &[Point]| running_stitch(points, length, RUNNING_TOLERANCE);
    let mut out = Ripple {
        run: stitch(line),
        placed: 1,
    };
    let spacing = s.ripple_spacing().get();
    let wound = twice_area(line);
    for k in 1..usize::from(s.lines()) {
        #[allow(clippy::cast_precision_loss)] // invariant: k is at most 49
        let distance = spacing * k as f64;
        let rings = if outline.closed {
            let Some(rings) = closed_copy(outline, distance, s.direction(), wound) else {
                break;
            };
            rings
        } else {
            let side = match s.direction() {
                RippleDirection::Inward => distance,
                RippleDirection::Outward => -distance,
            };
            let join = match s.direction() {
                RippleDirection::Inward => OffsetJoin::Miter,
                RippleDirection::Outward => OffsetJoin::Round,
            };
            let points: Vec<PagePoint> = line.iter().map(|&p| page(p)).collect();
            let copy: Vec<Point> = open_parallel(
                &points,
                Length::from_mm(side),
                join,
                Tolerance::from_mm(FLATTEN_MM),
            )
            .into_iter()
            .map(kurbo)
            .collect();
            vec![copy]
        };
        sew_copy(&mut out.run, rings, outline.closed, &stitch);
        out.placed += 1;
    }
    out
}

/// Sews the rings of one copy onto `run`: nearest-next from where it ends, each joined to it by a
/// running stitch; an open copy from its end nearer the run's.
fn sew_copy(
    run: &mut Vec<Point>,
    mut rings: Vec<Vec<Point>>,
    closed: bool,
    stitch: &dyn Fn(&[Point]) -> Vec<Point>,
) {
    while !rings.is_empty() {
        let Some(&here) = run.last() else {
            return;
        };
        let (index, mut ring) = if closed {
            let (index, (ring, _)) = rings
                .iter()
                .map(|r| started_near(r, here))
                .enumerate()
                .min_by(|a, b| a.1.1.total_cmp(&b.1.1))
                .unwrap_or((0, (Vec::new(), 0.0)));
            (index, ring)
        } else {
            (0, rings[0].clone())
        };
        rings.remove(index);
        if !closed
            && let (Some(&a), Some(&b)) = (ring.first(), ring.last())
            && b.distance(here) < a.distance(here)
        {
            ring.reverse();
        }
        let Some(&start) = ring.first() else {
            continue;
        };
        append(run, stitch(&[here, start]));
        append(run, stitch(&ring));
    }
}

#[cfg(test)]
mod tests {
    use curvyo_document_core::Vec2;

    use super::*;
    use crate::operation::OpKind;
    use crate::operation_settings::edit_setting;

    #[test]
    fn an_outward_ripple_rounds_its_corners_at_each_step() {
        let corners = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
        let outline = ItemOutline {
            anchors: corners
                .iter()
                .map(|&(x, y)| (PagePoint::new(x, y), Vec2::ZERO, Vec2::ZERO))
                .collect(),
            closed: true,
        };
        let mut line: Vec<Point> = corners.iter().map(|&(x, y)| Point::new(x, y)).collect();
        line.push(line[0]);
        let s = edit_setting(
            OpKind::Ripple,
            EmbroiderySettings::default(),
            "direction",
            "outward",
        )
        .unwrap();
        let s = edit_setting(OpKind::Ripple, s, "lines", "3").unwrap();
        let r = ripple(&outline, &line, s);
        assert_eq!(r.placed, 3);
        // Past the top right corner every point lies 0, 2 or 4 mm from it (the round joins).
        let corner = Point::new(10.0, 0.0);
        let beyond: Vec<f64> = r
            .run
            .iter()
            .filter(|p| p.x > 10.05 && p.y < -0.05)
            .map(|p| p.distance(corner))
            .collect();
        assert_ne!(beyond.len(), 0);
        for d in beyond {
            assert!((d - 2.0).abs() < 0.05 || (d - 4.0).abs() < 0.05, "{d}");
        }
    }
}
