//! Which shapes a Blob stroke merges with and what they become (`specs/0158-pen-display` slice 4
//! criteria 16, 17, 19, 20, 22; ADR 0095 amendment B7): the candidates the new shape's region
//! overlaps, found by their boxes first and the 0016 kernel's intersection only for box hits,
//! united with it into one outline set refitted as curves.

use curvyo_document_core::{Fill, FillPaint, NewAnchor, NodeId, ObjectSnapshot, Point, Vec2};
use curvyo_geometry_core::{
    BooleanOp, OffsetAnchor, Outline, OutlineTriple, REFIT_TOLERANCE, boolean, refit_outlines,
};

use crate::anchor_id_minter::AnchorIdMinter;
use crate::boolean::{BOOLEAN_TOLERANCE, outlines_of};
use crate::offset_plan::path_outlines;

/// Two regions overlap when their common area exceeds this (mm²): touching along an edge or at a
/// point does not count (criterion 16).
pub const BLOB_OVERLAP_MM2: f64 = 0.001;

/// The merge of a Blob stroke: the candidates it overlaps, bottom first, and the union of them
/// and the new shape as closed outlines with fresh ids, refitted as curves within
/// [`REFIT_TOLERANCE`] of the kernel's polygons.
#[derive(Debug, Clone)]
pub struct BlobMerge {
    /// The overlapped candidates in the order given (bottom first); the first is the lowest.
    pub merged: Vec<NodeId>,
    /// The union, one closed outline per polygon (outer outlines and holes).
    pub outlines: Vec<(Vec<NewAnchor>, bool)>,
}

/// Whether `object` can merge with a new shape filled with `fill` by its look (criterion 16): a
/// path whose every outline is closed, of Bézier curves, without width points, Fill Solid in the
/// same stored colour and opacity, Stroke off. Visibility, locks, layer, page, groups and
/// generated objects are the caller's to check.
#[must_use]
pub fn is_blob_shape(object: &ObjectSnapshot, fill: &Fill) -> bool {
    let ObjectSnapshot::Path(path) = object else {
        return false;
    };
    let own = &path.style.fill;
    path.curve_kind.is_bezier()
        && path.width_points.is_empty()
        && path.subpaths().all(|subpath| subpath.closed)
        && !path.style.stroke.enabled
        && own.enabled
        && own.paint == FillPaint::Colour
        && own.color == fill.color
        && own.opacity == fill.opacity
}

/// The candidates among `candidates` (bottom first, each a blob shape) that `accept` takes and
/// whose region overlaps the new shape `outlines` by more than [`BLOB_OVERLAP_MM2`], and the
/// union; `None` when none does. `accept` (the caller's checks that read the document) runs only
/// for candidates whose box meets the new shape's.
#[must_use]
pub fn blob_merge(
    outlines: &[(Vec<NewAnchor>, bool)],
    candidates: &[&ObjectSnapshot],
    accept: impl Fn(NodeId) -> bool,
    minter: &mut AnchorIdMinter,
) -> Option<BlobMerge> {
    let new: Vec<(Vec<OutlineTriple>, bool)> = outlines
        .iter()
        .map(|(anchors, closed)| {
            (
                anchors
                    .iter()
                    .map(|a| (a.point, a.handle_in, a.handle_out))
                    .collect(),
                *closed,
            )
        })
        .collect();
    let new_box = bounds(&new)?;
    let mut merged = Vec::new();
    let mut operands = vec![new.clone()];
    for candidate in candidates {
        let own = outlines_of(candidate);
        if bounds(&own).is_some_and(|b| overlaps(new_box, b))
            && accept(candidate.id())
            && region_overlaps(&new, &own)
        {
            merged.push(candidate.id());
            operands.push(own);
        }
    }
    if merged.is_empty() {
        return None;
    }
    let borrowed: Vec<Vec<Outline<'_>>> = operands.iter().map(|o| borrowed(o)).collect();
    let slices: Vec<&[Outline<'_>]> = borrowed.iter().map(Vec::as_slice).collect();
    let union = boolean(BooleanOp::Union, &slices, BOOLEAN_TOLERANCE).ok()?;
    let polygons: Vec<Vec<OffsetAnchor>> = union
        .outlines()
        .iter()
        .map(|polygon| {
            polygon
                .iter()
                .map(|&point| OffsetAnchor {
                    point,
                    handle_in: Vec2::ZERO,
                    handle_out: Vec2::ZERO,
                    smooth: false,
                })
                .collect()
        })
        .collect();
    let outlines = path_outlines(&refit_outlines(&polygons, REFIT_TOLERANCE), minter);
    Some(BlobMerge { merged, outlines })
}

fn borrowed(outlines: &[(Vec<OutlineTriple>, bool)]) -> Vec<Outline<'_>> {
    outlines
        .iter()
        .map(|(anchors, closed)| Outline::new(anchors, *closed))
        .collect()
}

/// Whether the regions of `a` and `b` share more than [`BLOB_OVERLAP_MM2`].
fn region_overlaps(a: &[(Vec<OutlineTriple>, bool)], b: &[(Vec<OutlineTriple>, bool)]) -> bool {
    let (a, b) = (borrowed(a), borrowed(b));
    match boolean(BooleanOp::Intersection, &[&a, &b], BOOLEAN_TOLERANCE) {
        Ok(common) => {
            let area: f64 = common
                .outlines()
                .iter()
                .map(|p| curvyo_geometry_core::signed_area_mm2(p))
                .sum();
            area.abs() > BLOB_OVERLAP_MM2
        }
        // `EmptyResult`: the regions only touch, or not at all.
        Err(_) => false,
    }
}

/// The box of the nodes and handles (it holds the curves), `None` for no node.
fn bounds(outlines: &[(Vec<OutlineTriple>, bool)]) -> Option<(Point, Point)> {
    let mut points = outlines.iter().flat_map(|(anchors, _)| {
        anchors.iter().flat_map(|&(p, hin, hout)| {
            [
                p,
                Point::new(p.x + hin.x, p.y + hin.y),
                Point::new(p.x + hout.x, p.y + hout.y),
            ]
        })
    });
    let first = points.next()?;
    Some(points.fold((first, first), |(lo, hi), p| {
        (
            Point::new(lo.x.min(p.x), lo.y.min(p.y)),
            Point::new(hi.x.max(p.x), hi.y.max(p.y)),
        )
    }))
}

fn overlaps((a_lo, a_hi): (Point, Point), (b_lo, b_hi): (Point, Point)) -> bool {
    a_lo.x <= b_hi.x && b_lo.x <= a_hi.x && a_lo.y <= b_hi.y && b_lo.y <= a_hi.y
}

#[cfg(test)]
#[path = "blob_merge_tests.rs"]
mod tests;
