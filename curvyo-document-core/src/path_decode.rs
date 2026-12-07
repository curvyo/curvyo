//! Decodes a path's outlines in its local frame and places them on the page through its placement.
//!
//! Decoding the anchor maps is nearly the whole cost of a path's read; its placement and its other
//! registers live in its meta map. A move writes only that map (ADR s5nn Decision 8), so the
//! read cache keeps the decoded [`LocalOutlines`] across it and places them again.

use loro::LoroMap;

use crate::path_codec::{
    anchor_map_at, anchors_container, read_anchor_snapshot, read_closed, read_rotation,
};
use crate::path_model::{AnchorSnapshot, NodeId, PathSnapshot, SubpathSnapshot};
use crate::path_placement::PathPlacement;
use crate::style_codec;

/// A path's outlines as stored: every point in the path's local frame.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LocalOutlines {
    anchors: Vec<AnchorSnapshot>,
    extra: Vec<SubpathSnapshot>,
}

impl LocalOutlines {
    /// How many anchors the outlines hold.
    pub(crate) fn anchor_count(&self) -> usize {
        self.anchors.len()
            + self
                .extra
                .iter()
                .map(|outline| outline.anchors.len())
                .sum::<usize>()
    }
}

/// Decodes the outlines of the path `meta` without placing them.
pub(crate) fn read_local_outlines(meta: &LoroMap) -> LocalOutlines {
    let list = anchors_container(meta);
    LocalOutlines {
        anchors: (0..list.len())
            .map(|index| {
                read_anchor_snapshot(&anchor_map_at(&list, index), PathPlacement::IDENTITY)
            })
            .collect(),
        extra: crate::subpath_codec::read_extra_subpaths(meta, PathPlacement::IDENTITY),
    }
}

/// The path `meta` as its snapshot shows it, from its already decoded `outlines`: a Bézier or
/// B-spline path in page coordinates (ADR s5nn Decision 2), a Spiro path with local controls and
/// its placement. `None` for damaged registers.
pub(crate) fn path_from_outlines(
    id: NodeId,
    meta: &LoroMap,
    outlines: &LocalOutlines,
) -> Option<PathSnapshot> {
    let placement = PathPlacement::of(meta);
    let place = |anchors: &[AnchorSnapshot]| -> Vec<AnchorSnapshot> {
        anchors
            .iter()
            .map(|anchor| AnchorSnapshot {
                // The decoded point is the stored local one: identity in, placement out.
                point: placement.to_page(PathPlacement::IDENTITY.to_local(anchor.point)),
                ..*anchor
            })
            .collect()
    };
    let curve_kind = crate::curve_kind::read(meta)?;
    Some(PathSnapshot {
        id,
        closed: read_closed(meta),
        style: style_codec::read_style(meta),
        anchors: place(&outlines.anchors),
        extra_subpaths: outlines
            .extra
            .iter()
            .map(|outline| SubpathSnapshot {
                closed: outline.closed,
                anchors: place(&outline.anchors),
            })
            .collect(),
        rotation: read_rotation(meta),
        curve_kind,
        // A Bézier or B-spline placement is placed into the anchors above; only Spiro keeps it.
        spiro_transform: crate::path_placement::read(meta)?
            .filter(|_| curve_kind == crate::CurveKind::Spiro)
            .map(Box::new),
        width_points: crate::width_profile::read(meta, read_closed(meta))?,
        paint_runs: Vec::new(),
        series_extent: None,
    })
}
