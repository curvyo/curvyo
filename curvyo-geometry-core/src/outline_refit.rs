//! Curves for closed outline rings that came out of a union or a rebuild as polylines or as dense
//! pieces (`specs/0158-pen-display` slice 4 criteria 3 and 17): each ring is cut at its corners and
//! every corner-free run is fitted with the shared piece fit of [`crate::cubic_fit`].
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

pub(crate) mod crossings;
mod ring;

use std::collections::BTreeSet;

use curvyo_document_core::{Length, Point as DocPoint, Tolerance, Vec2 as DocVec};

use crate::offset::OffsetAnchor;
use crate::{OutlineTriple, flatten_outline, signed_area_mm2};
use ring::RingFit;

/// The accuracy outline brushes and Blob merges are refitted to: well under a laser's kerf.
pub const REFIT_TOLERANCE: Tolerance = Tolerance::from_mm(0.03);

/// A ring with fewer than one node per this much outline is refitted even when it has curves.
pub const REFIT_NODE_SPACING: Length = Length::from_mm(2.0);

/// Curves are flattened to this fraction of the tolerance for the fit's source points and the
/// checks.
const FLATTEN_FRACTION: f64 = 0.1;

/// The closed `rings` with each polyline ring, and each ring with fewer than one node per
/// [`REFIT_NODE_SPACING`], refitted as cubic curves within `tolerance` of it. Corners stay sharp
/// nodes, every ring stays closed with its orientation and the order of the rings is kept. A run
/// between two corners whose fit would cross a ring (itself included; the rings flattened within
/// 0.002 mm and sampled 40 points per segment) is cut in two while it is long, then fitted
/// again at half the accuracy a few times, then keeps its points; a refitted ring that still
/// crosses, turns over, changes its area by more than `tolerance` times its length, or gains
/// nodes is kept as it came, so the result crosses nowhere the rings given do not.
#[must_use]
pub fn refit_outlines(rings: &[Vec<OffsetAnchor>], tolerance: Tolerance) -> Vec<Vec<OffsetAnchor>> {
    let accuracy = tolerance.as_mm();
    if !(accuracy.is_finite() && accuracy > 0.0) {
        return rings.to_vec();
    }
    let flatten = Tolerance::from_mm(accuracy * FLATTEN_FRACTION);
    let sources: Vec<Vec<DocPoint>> = rings
        .iter()
        .map(|ring| flattened(ring, flatten).0)
        .collect();
    let mut fits: Vec<Option<RingFit>> = rings
        .iter()
        .zip(&sources)
        .map(|(ring, source)| {
            wants_refit(ring, source)
                .then(|| RingFit::new(source, accuracy))
                .flatten()
        })
        .collect();
    loop {
        let mut current: Vec<Option<(Vec<OffsetAnchor>, Vec<usize>)>> = fits
            .iter()
            .map(|fit| fit.as_ref().map(RingFit::anchors))
            .collect();
        // A fit that gains nodes or moves the area too far is no fit.
        let mut changed = false;
        for (i, slot) in current.iter_mut().enumerate() {
            let bad = slot.as_ref().is_some_and(|(anchors, _)| {
                anchors.len() > rings[i].len()
                    || !keeps_area(&sources[i], anchors, flatten, accuracy)
            });
            if bad {
                *slot = None;
                fits[i] = None;
                changed = true;
            }
        }
        let written: Vec<Vec<OffsetAnchor>> = current
            .iter()
            .zip(rings)
            .map(|(slot, ring)| {
                slot.as_ref()
                    .map_or_else(|| ring.clone(), |(a, _)| a.clone())
            })
            .collect();
        let runs: BTreeSet<(usize, usize)> =
            crossings::crossing_nodes(&written, &vec![true; written.len()])
                .into_iter()
                .filter_map(|(ring, node)| {
                    current[ring]
                        .as_ref()
                        .map(|(_, owners)| (ring, owners[node]))
                })
                .collect();
        // Per ring, its crossing runs are followed more closely; a ring none of whose crossing
        // runs can be (they keep their points) stays as it came.
        let mut stuck: BTreeSet<usize> = runs.iter().map(|&(ring, _)| ring).collect();
        for &(ring, run) in runs.iter().rev() {
            if let Some(fit) = fits[ring].as_mut()
                && fit.loosen(run)
            {
                stuck.remove(&ring);
                changed = true;
            }
        }
        for ring in stuck {
            fits[ring] = None;
            changed = true;
        }
        if !changed {
            return current
                .into_iter()
                .zip(rings)
                .map(|(slot, ring)| slot.map_or_else(|| ring.clone(), |(anchors, _)| anchors))
                .collect();
        }
    }
}

/// Whether `ring` is a polyline, or has fewer than one node per [`REFIT_NODE_SPACING`] of its
/// `source` polyline.
fn wants_refit(ring: &[OffsetAnchor], source: &[DocPoint]) -> bool {
    let polyline = ring
        .iter()
        .all(|a| is_zero(a.handle_in) && is_zero(a.handle_out));
    #[allow(clippy::cast_precision_loss)]
    let dense = (ring.len() as f64) * REFIT_NODE_SPACING.as_mm() > perimeter(source);
    ring.len() > 2 && (polyline || dense)
}

fn is_zero(v: DocVec) -> bool {
    v.x == 0.0 && v.y == 0.0
}

/// The ring as a closed polyline within `tolerance` (its first point not repeated) and, per
/// polyline segment, the index of the node it starts from.
fn flattened(ring: &[OffsetAnchor], tolerance: Tolerance) -> (Vec<DocPoint>, Vec<usize>) {
    let n = ring.len();
    let mut points = Vec::new();
    let mut owners = Vec::new();
    for (i, a) in ring.iter().enumerate() {
        let b = &ring[(i + 1) % n];
        let pair: [OutlineTriple; 2] = [
            (a.point, a.handle_in, a.handle_out),
            (b.point, b.handle_in, b.handle_out),
        ];
        let piece = flatten_outline(&pair, false, tolerance);
        let count = piece.len().saturating_sub(1).max(1);
        points.extend(piece.into_iter().take(count));
        owners.extend(std::iter::repeat_n(i, count));
    }
    (points, owners)
}

fn perimeter(points: &[DocPoint]) -> f64 {
    let n = points.len();
    (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            libm::hypot(b.x - a.x, b.y - a.y)
        })
        .sum()
}

/// Whether the refitted ring keeps the orientation of `source` and its area within `accuracy`
/// times its length.
fn keeps_area(
    source: &[DocPoint],
    fitted: &[OffsetAnchor],
    flatten: Tolerance,
    accuracy: f64,
) -> bool {
    let before = signed_area_mm2(source);
    let after = signed_area_mm2(&flattened(fitted, flatten).0);
    before.signum() == after.signum() && (after - before).abs() <= accuracy * perimeter(source)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(side: f64) -> Vec<OffsetAnchor> {
        [(0.0, 0.0), (side, 0.0), (side, side), (0.0, side)]
            .into_iter()
            .map(|(x, y)| OffsetAnchor {
                point: DocPoint::new(x, y),
                handle_in: DocVec::ZERO,
                handle_out: DocVec::ZERO,
                smooth: false,
            })
            .collect()
    }

    #[test]
    fn a_square_keeps_its_four_corners() {
        let out = refit_outlines(&[square(10.0)], REFIT_TOLERANCE);
        assert_eq!(out[0].len(), 4);
        let mut points: Vec<(f64, f64)> = out[0].iter().map(|a| (a.point.x, a.point.y)).collect();
        points.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(
            points,
            vec![(0.0, 0.0), (0.0, 10.0), (10.0, 0.0), (10.0, 10.0)]
        );
    }

    #[test]
    fn a_bad_tolerance_changes_nothing() {
        let rings = vec![square(1.0)];
        assert_eq!(refit_outlines(&rings, Tolerance::from_mm(0.0)).len(), 1);
    }
}
