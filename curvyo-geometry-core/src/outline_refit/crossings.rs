//! Which rings of a set (closed, or open when told so) cross one another or themselves: each ring is sampled the two ways
//! its consumers see it (flattened within 0.002 mm, and 40 points per segment), and the polylines'
//! segments are compared through a grid of cells.

use std::collections::{BTreeSet, HashMap};

use curvyo_document_core::{Length, Point, Tolerance};

use crate::offset::OffsetAnchor;
use crate::{OutlineTriple, flatten_outline};

/// The flattening of the first sampling.
const FINE: Tolerance = Tolerance::from_mm(0.002);

/// The points per segment of the second sampling, as a tool that samples by parameter takes them.
const UNIFORM_STEPS: usize = 40;

/// The nodes `(ring, node)` of the `rings` whose segment (to the next node) crosses a segment of a
/// ring, its own included, in either sampling. `closed[i]` says whether ring `i` returns to its
/// first node; an open ring has no segment from its last node.
#[must_use]
pub(crate) fn crossing_nodes(
    rings: &[Vec<OffsetAnchor>],
    closed: &[bool],
) -> BTreeSet<(usize, usize)> {
    let mut found = crossing_nodes_pass(rings, closed, false);
    found.extend(crossing_nodes_pass(rings, closed, true));
    found
}

/// [`crossing_nodes`] for one of its two samplings (`uniform` or not), so a stepped job can spend
/// them in separate calls.
#[must_use]
pub(crate) fn crossing_nodes_pass(
    rings: &[Vec<OffsetAnchor>],
    closed: &[bool],
    uniform: bool,
) -> BTreeSet<(usize, usize)> {
    let mut found = BTreeSet::new();
    let sampled: Vec<(Vec<Point>, Vec<usize>)> = rings
        .iter()
        .zip(closed)
        .map(|(ring, &closed)| sample(ring, uniform, closed))
        .collect();
    let polylines: Vec<Vec<Point>> = sampled.iter().map(|(p, _)| p.clone()).collect();
    for (ring, segment) in crossing_segments(&polylines, closed) {
        found.insert((ring, sampled[ring].1[segment]));
    }
    found
}

/// The ring as a polyline (a closed ring's first point not repeated, an open ring's last point
/// ending it) and, per polyline point, the node it starts from.
fn sample(ring: &[OffsetAnchor], uniform: bool, closed: bool) -> (Vec<Point>, Vec<usize>) {
    let n = ring.len();
    let mut points = Vec::new();
    let mut owners = Vec::new();
    let segments = if closed { n } else { n.saturating_sub(1) };
    for (i, from) in ring.iter().enumerate().take(segments) {
        let to = &ring[(i + 1) % n];
        let line = from.handle_out.x == 0.0
            && from.handle_out.y == 0.0
            && to.handle_in.x == 0.0
            && to.handle_in.y == 0.0;
        let piece: Vec<Point> = if line {
            vec![from.point]
        } else if uniform {
            let (p0, p3) = (from.point, to.point);
            let (p1, p2) = (p0.translated(from.handle_out), p3.translated(to.handle_in));
            (0..UNIFORM_STEPS)
                .map(|k| {
                    #[allow(clippy::cast_precision_loss)]
                    let t = k as f64 / UNIFORM_STEPS as f64;
                    let rest = 1.0 - t;
                    let w = [
                        rest * rest * rest,
                        3.0 * rest * rest * t,
                        3.0 * rest * t * t,
                        t * t * t,
                    ];
                    Point::new(
                        w[0] * p0.x + w[1] * p1.x + w[2] * p2.x + w[3] * p3.x,
                        w[0] * p0.y + w[1] * p1.y + w[2] * p2.y + w[3] * p3.y,
                    )
                })
                .collect()
        } else {
            let pair: [OutlineTriple; 2] = [
                (from.point, from.handle_in, from.handle_out),
                (to.point, to.handle_in, to.handle_out),
            ];
            let mut flat = flatten_outline(&pair, false, FINE);
            flat.pop();
            flat
        };
        owners.extend(std::iter::repeat_n(i, piece.len()));
        points.extend(piece);
    }
    if !closed && let Some(last) = ring.last() {
        points.push(last.point);
        owners.push(n - 1);
    }
    (points, owners)
}

/// The side of a grid cell; widened when the rings would need too many cells.
const CELL: Length = Length::from_mm(0.5);

/// At most this many cells per segment over the rings' box.
const CELLS_PER_SEGMENT: f64 = 4.0;

/// The segments `(ring, segment)` of the `rings` (a closed ring's first point not repeated,
/// segment `i` from point `i` to the next, a closed ring's last back to its first) that properly
/// cross another segment of a ring, its own included; touches and shared stretches are not
/// crossings.
#[must_use]
fn crossing_segments(rings: &[Vec<Point>], closed: &[bool]) -> BTreeSet<(usize, usize)> {
    let segments: Vec<(usize, usize, Point, Point)> = rings
        .iter()
        .zip(closed)
        .enumerate()
        .flat_map(|(r, (ring, &closed))| {
            let n = ring.len();
            let count = if closed { n } else { n.saturating_sub(1) };
            (0..count).map(move |i| (r, i, ring[i], ring[(i + 1) % n]))
        })
        .filter(|s| s.2 != s.3)
        .collect();
    let mut found = BTreeSet::new();
    let Some(cell) = cell_size(&segments) else {
        return found;
    };
    let mut grid: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (index, &(_, _, a, b)) in segments.iter().enumerate() {
        let (x0, x1) = span(a.x, b.x, cell);
        let (y0, y1) = span(a.y, b.y, cell);
        for x in x0..=x1 {
            for y in y0..=y1 {
                grid.entry((x, y)).or_default().push(index);
            }
        }
    }
    for members in grid.values() {
        for (k, &i) in members.iter().enumerate() {
            for &j in &members[k + 1..] {
                let (ri, si, a0, a1) = segments[i];
                let (rj, sj, b0, b1) = segments[j];
                if ri == rj && adjacent(si, sj, rings[ri].len(), closed[ri]) {
                    continue;
                }
                if properly_cross(a0, a1, b0, b1) {
                    found.insert((ri, si));
                    found.insert((rj, sj));
                }
            }
        }
    }
    found
}

/// The cell side for these segments, `None` without a segment or with a coordinate that is not
/// finite.
fn cell_size(segments: &[(usize, usize, Point, Point)]) -> Option<f64> {
    let mut points = segments.iter().flat_map(|s| [s.2, s.3]);
    let first = points.next()?;
    let (lo, hi) = points.fold((first, first), |(lo, hi), p| {
        (
            Point::new(lo.x.min(p.x), lo.y.min(p.y)),
            Point::new(hi.x.max(p.x), hi.y.max(p.y)),
        )
    });
    let (w, h) = (hi.x - lo.x, hi.y - lo.y);
    if !(w.is_finite() && h.is_finite()) {
        return None;
    }
    #[allow(clippy::cast_precision_loss)]
    let budget = CELLS_PER_SEGMENT * segments.len() as f64;
    let side = CELL.as_mm().max((w * h / budget).sqrt());
    Some(side)
}

/// The cell indices `[floor(a / cell), floor(b / cell)]` in order.
fn span(a: f64, b: f64, cell: f64) -> (i64, i64) {
    #[allow(clippy::cast_possible_truncation)]
    let (i, j) = (
        (a.min(b) / cell).floor() as i64,
        (a.max(b) / cell).floor() as i64,
    );
    (i, j)
}

/// Whether segments `i` and `j` of a ring of `n` points share a point.
const fn adjacent(i: usize, j: usize, n: usize, closed: bool) -> bool {
    if closed {
        i == j || (i + 1) % n == j || (j + 1) % n == i
    } else {
        i == j || i + 1 == j || j + 1 == i
    }
}

/// Whether the open segments `a0 a1` and `b0 b1` cross at one point inside both.
fn properly_cross(a0: Point, a1: Point, b0: Point, b1: Point) -> bool {
    let side = |o: Point, p: Point, q: Point| (p.x - o.x) * (q.y - o.y) - (p.y - o.y) * (q.x - o.x);
    let (d1, d2) = (side(a0, a1, b0), side(a0, a1, b1));
    let (d3, d4) = (side(b0, b1, a0), side(b0, b1, a1));
    d1 * d2 < 0.0 && d3 * d4 < 0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ring(points: &[(f64, f64)]) -> Vec<Point> {
        points.iter().map(|&(x, y)| Point::new(x, y)).collect()
    }

    #[test]
    fn a_bow_tie_crosses_itself_and_a_square_does_not() {
        let square = ring(&[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]);
        let bow = ring(&[(5.0, 0.0), (6.0, 1.0), (6.0, 0.0), (5.0, 1.0)]);
        let rings: Vec<usize> = crossing_segments(&[square, bow], &[true, true])
            .into_iter()
            .map(|(ring, _)| ring)
            .collect();
        assert_eq!(rings, vec![1, 1]);
    }

    #[test]
    fn two_overlapping_squares_cross_and_touching_ones_do_not() {
        let a = ring(&[(0.0, 0.0), (2.0, 0.0), (2.0, 2.0), (0.0, 2.0)]);
        let b = ring(&[(1.0, 1.0), (3.0, 1.0), (3.0, 3.0), (1.0, 3.0)]);
        let c = ring(&[(2.0, 0.0), (4.0, 0.0), (4.0, -2.0), (2.0, -2.0)]);
        assert_eq!(crossing_segments(&[a.clone(), b], &[true, true]).len(), 4);
        assert!(crossing_segments(&[a, c], &[true, true]).is_empty());
    }
}
