//! Clip groups in the laser job (ADR 0109 §7, `specs/0067-clipping` criteria 18 to 20, 3d): every
//! leaf that carries a clip area burns only inside it. Applied once to the whole input before
//! anything is planned, so every block kind (Cut, Score, Engrave hatch, Burns) reads the clipped
//! geometry and the clip's own outline is never added.

use std::borrow::Cow;

use curvyo_document_core::Vec2;
use curvyo_geometry_core::{CLIP_TOLERANCE, ClipArea, Outline, clip_closed, clip_open};

use crate::job_input::{JobInput, LeafGeometry, LeafInput, LeafOutline};

fn polyline(points: Vec<curvyo_document_core::Point>, closed: bool) -> LeafOutline {
    LeafOutline {
        anchors: points
            .into_iter()
            .map(|point| (point, Vec2::ZERO, Vec2::ZERO))
            .collect(),
        closed,
    }
}

/// `outlines` cut by `area`: the closed outlines together as one region (the nonzero rule)
/// intersected with the area, the open ones trimmed into open pieces (criterion 19). Empty when
/// nothing lies inside; a coordinate the kernel cannot read gives nothing either.
#[must_use]
pub fn clip_outlines(outlines: &[LeafOutline], area: &ClipArea) -> Vec<LeafOutline> {
    let closed: Vec<Outline<'_>> = outlines
        .iter()
        .filter(|o| o.closed)
        .map(|o| Outline::new(&o.anchors, true))
        .collect();
    let open: Vec<Outline<'_>> = outlines
        .iter()
        .filter(|o| !o.closed)
        .map(|o| Outline::new(&o.anchors, false))
        .collect();
    let mut out = Vec::new();
    if !closed.is_empty()
        && let Ok(region) = clip_closed(&closed, area, CLIP_TOLERANCE)
    {
        out.extend(region.into_iter().map(|points| polyline(points, true)));
    }
    if !open.is_empty()
        && let Ok(pieces) = clip_open(&open, area, CLIP_TOLERANCE)
    {
        out.extend(pieces.into_iter().map(|points| polyline(points, false)));
    }
    out
}

/// `leaf` with its geometry and its stroke loops cut by its clip area and the clip taken off;
/// `None` when nothing of it is visible (criterion 20). An image keeps its frame (slice 2 clips
/// pictures).
fn clipped_leaf(leaf: &LeafInput, area: &ClipArea) -> Option<LeafInput> {
    let mut out = leaf.clone();
    out.clip = None;
    out.geometry = match &leaf.geometry {
        LeafGeometry::Outlines(outlines) => LeafGeometry::Outlines(clip_outlines(outlines, area)),
        LeafGeometry::Gradient { outlines, gradient } => LeafGeometry::Gradient {
            outlines: clip_outlines(outlines, area),
            gradient: gradient.clone(),
        },
        image @ LeafGeometry::Image { .. } => image.clone(),
    };
    if let Some(loops) = &leaf.stroke.outlines {
        let clipped = clip_outlines(loops, area);
        out.stroke.outlines = (!clipped.is_empty()).then(|| clipped.into());
    }
    let empty = match &out.geometry {
        LeafGeometry::Outlines(o) | LeafGeometry::Gradient { outlines: o, .. } => o.is_empty(),
        LeafGeometry::Image { .. } => false,
    };
    (!empty || out.stroke.outlines.is_some()).then_some(out)
}

/// `input` with every clipped leaf cut by its clip area; borrowed unchanged when no leaf carries a
/// clip, so an unclipped job costs nothing.
#[must_use]
pub fn clipped_input(input: &JobInput) -> Cow<'_, JobInput> {
    let any = input
        .blocks
        .iter()
        .flat_map(|block| &block.leaves)
        .any(|leaf| leaf.clip.is_some());
    if !any {
        return Cow::Borrowed(input);
    }
    let mut owned = input.clone();
    for block in &mut owned.blocks {
        // An Image block keeps its pictures and shades whole and masks their dots instead, so
        // the dot grid and the dither stay those of the unclipped item (ADR 0109 §7, crit. 27).
        let image = block.kind.known() == Some(crate::operation_kind::OperationKind::Image);
        block.leaves = block
            .leaves
            .iter()
            .filter_map(|leaf| match &leaf.clip {
                Some(_) if image && crate::job_raster_plan::burns_dots(&leaf.geometry) => {
                    Some(leaf.clone())
                }
                Some(area) => clipped_leaf(leaf, area),
                None => Some(leaf.clone()),
            })
            .collect();
    }
    Cow::Owned(owned)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use curvyo_document_core::Point;

    use super::*;

    fn square(x: f64, y: f64, side: f64) -> LeafOutline {
        polyline(
            vec![
                Point::new(x, y),
                Point::new(x + side, y),
                Point::new(x + side, y + side),
                Point::new(x, y + side),
            ],
            true,
        )
    }

    fn area(outline: &LeafOutline) -> ClipArea {
        ClipArea::of_chain(&[&[Outline::new(&outline.anchors, true)]], CLIP_TOLERANCE).unwrap()
    }

    #[test]
    fn closed_outlines_are_cut_and_open_ones_trimmed() {
        let clip = area(&square(0.0, 0.0, 10.0));
        let line = polyline(vec![Point::new(-5.0, 5.0), Point::new(15.0, 5.0)], false);
        let out = clip_outlines(&[square(5.0, 5.0, 10.0), line], &clip);
        assert_eq!(out.len(), 2);
        assert!(out[0].closed && !out[1].closed);
        let xs: Vec<f64> = out[1].anchors.iter().map(|a| a.0.x).collect();
        assert_eq!(xs, vec![0.0, 10.0], "the line from edge to edge");
    }

    #[test]
    fn a_leaf_wholly_outside_its_clip_is_dropped() {
        let clip = area(&square(0.0, 0.0, 10.0));
        let leaf = LeafInput {
            node: curvyo_document_core::Document::new(1).create_rect(
                curvyo_document_core::RectBounds::from_corners(
                    Point::new(0.0, 0.0),
                    Point::new(1.0, 1.0),
                ),
            ),
            stacking: 0,
            geometry: LeafGeometry::Outlines(vec![square(50.0, 50.0, 5.0)]),
            cut: crate::cut_item_records::LeafTabs::default(),
            path: crate::cut_entry_records::LeafPath::default(),
            stroke: crate::job_input::LeafStroke::default(),
            clip: Some(Arc::new(clip)),
        };
        assert_eq!(clipped_leaf(&leaf, leaf.clip.as_ref().unwrap()), None);
    }
}
