//! Where the indexed leaves of a laser page stand in page mm (`specs/0029` criteria 13, 33; ADR
//! 0064 §1, ADR 0109 §7): the page's and its placements' maps, each leaf's geometry by its source,
//! its clip area.

use std::sync::Arc;

use curvyo_document_core::{Affine, NodeId, Point, Vec2};
use curvyo_laser_core::job::LeafGeometry;

use super::super::Session;
use super::super::object_cache::DocumentRead;
use super::super::operations::index::{IndexedLeaf, LeafSource};
use super::leaf_geometry::{leaf_geometry, part_geometry, polygon};

/// The page-mm maps of a laser page: the page's own (document to page) first, then each
/// placement's in placement order.
pub(in crate::session) fn page_maps(
    session: &Session,
    manufacturing: &curvyo_document_core::ManufacturingSnapshot,
) -> Vec<Affine> {
    let Some(page) = manufacturing.page.as_ref() else {
        return Vec::new();
    };
    let pages = session.document.pages();
    let mut maps = vec![Affine::translation(Vec2::new(
        -page.origin.x,
        -page.origin.y,
    ))];
    for placement in &manufacturing.placements {
        maps.push(
            pages
                .iter()
                .find(|p| p.id == placement.page)
                .map_or(placement.matrix, |source| {
                    curvyo_ui_core::placement_map(source, placement.matrix)
                }),
        );
    }
    maps
}

/// The clip area of `leaf` on its laser page, `None` when it is not clipped (ADR 0109 §7): a
/// leaf of the page by the page's map, a placed page's member by its placement's.
pub(super) fn page_clip_area(
    session: &Session,
    read: &DocumentRead,
    manufacturing: &curvyo_document_core::ManufacturingSnapshot,
    maps: &[Affine],
    leaf: &IndexedLeaf,
) -> Option<Arc<curvyo_geometry_core::ClipArea>> {
    if read.clips.is_empty() {
        return None;
    }
    let (index, map) = match leaf.source {
        LeafSource::Own(at) => (at, *maps.first()?),
        LeafSource::PlacedMember { index, placement } => {
            let at = manufacturing
                .placements
                .iter()
                .position(|p| p.id == placement)?;
            (index, *maps.get(at + 1)?)
        }
        _ => return None,
    };
    let id = read.leaves.get(index)?.id();
    session.clip_area_mapped(id, map).map(Arc::new)
}

/// Whether the read leaf at `index` is the clip of a clip group: a clip is never output
/// (`specs/0067-clipping` criteria 6, 18).
fn is_clip_leaf(read: &DocumentRead, index: usize) -> bool {
    read.leaves.get(index).is_some_and(|object| {
        read.clips
            .iter()
            .any(|group| group.clip.as_ref().is_some_and(|c| c.id() == object.id()))
    })
}

/// The geometry of `leaf` on its laser page.
pub(super) fn geometry_of(
    session: &Session,
    read: &DocumentRead,
    manufacturing: &curvyo_document_core::ManufacturingSnapshot,
    maps: &[Affine],
    leaf: &IndexedLeaf,
) -> Option<LeafGeometry> {
    let own = *maps.first()?;
    let placement_map = |placement: NodeId| {
        let at = manufacturing
            .placements
            .iter()
            .position(|p| p.id == placement)?;
        maps.get(at + 1).copied()
    };
    let is_clip = |index: usize| is_clip_leaf(read, index);
    match leaf.source {
        LeafSource::Own(at) | LeafSource::PlacedMember { index: at, .. } if is_clip(at) => None,
        LeafSource::Own(at) => leaf_geometry(read.leaves.get(at)?, own),
        LeafSource::GeneratedParts { at, parts } => {
            let id = read.leaves.get(at)?.id();
            part_geometry(&session.document.generated(id)?, parts, own)
        }
        LeafSource::CloneMember { clone, member } => {
            leaf_geometry(read.leaves.get(clone)?.picture()?.get(member)?, own)
        }
        LeafSource::NotDrawn => None,
        LeafSource::PlacedMember { index, placement } => {
            leaf_geometry(read.leaves.get(index)?, placement_map(placement)?)
        }
        LeafSource::PlacedCloneMember {
            clone,
            member,
            placement,
        } => leaf_geometry(
            read.leaves.get(clone)?.picture()?.get(member)?,
            placement_map(placement)?,
        ),
        LeafSource::PlacedFrame(placement) => {
            let snapshot = manufacturing
                .placements
                .iter()
                .find(|p| p.id == placement)?;
            let source = session
                .document
                .pages()
                .into_iter()
                .find(|p| p.id == snapshot.page)?;
            let (w, h) = (source.size.width.as_mm(), source.size.height.as_mm());
            let corners = [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)]
                .map(|(x, y)| snapshot.matrix.apply_point(Point::new(x, y)));
            Some(LeafGeometry::Outlines(vec![polygon(&corners, true)]))
        }
    }
}
