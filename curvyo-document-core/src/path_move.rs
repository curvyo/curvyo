//! Writes a move of a Bézier or B-spline path as one placement register instead of every anchor.
//!
//! ADR s5nn Decisions 3, 4 and 7: a move composes its translation into the path's placement, one
//! register write whatever the anchor count, and every other command writes local anchors under
//! the placement it finds. While a document is shared (Frage 3arh, its default B until the
//! customer answers) a move writes the anchors as before, so a peer on an older build keeps
//! receiving updates.

use loro::{LoroMap, LoroMovableList};

use crate::path_codec::anchor_map_at;
use crate::path_model::AnchorSnapshot;
use crate::path_placement::{self, PathPlacement, read_point, write_point};
use crate::subpath_codec::all_anchor_lists;
use crate::units::Vec2;
use crate::{Affine, CurveKind, Document};

/// How far apart the per-anchor offsets of a result may be for it to count as one translation, in
/// mm (the geometry tolerance of `specs/0176-performance-interaction` criterion 10).
pub(crate) const TRANSLATION_TOLERANCE_MM: f64 = 1e-9;

/// Where a move of a plain path is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MoveWrite {
    /// Composed into the placement register (ADR s5nn Decision 3).
    Placement,
    /// Into every anchor, as before format 105: a shared document (Frage 3arh, default B).
    Anchors,
}

impl Document {
    /// Where a move in this document is written: the anchors while it is shared.
    pub(crate) fn move_write(&self) -> MoveWrite {
        if self.extended_edits_blocked() {
            MoveWrite::Anchors
        } else {
            MoveWrite::Placement
        }
    }

    /// Raises the root format before a move of `metas` by `offset` writes a first placement.
    pub(crate) fn prepare_placement_move<'a>(
        &self,
        metas: impl IntoIterator<Item = &'a LoroMap>,
        offset: Vec2,
    ) {
        if offset != Vec2::ZERO
            && self.move_write() == MoveWrite::Placement
            && metas.into_iter().any(moves_by_placement)
        {
            self.ensure_current_format();
        }
    }
}

impl Document {
    /// [`Document::prepare_placement_move`] for the objects `ids` and every leaf under them, run
    /// before a command's first write: a batch that writes first (a placed page's link) would
    /// otherwise commit those writes into the reserved migration step.
    pub(crate) fn prepare_placement_move_of(&self, ids: &[crate::NodeId], offset: Vec2) {
        let tree = self.loro().get_tree(crate::document::OBJECTS_TREE);
        let metas: Vec<LoroMap> = ids
            .iter()
            .flat_map(|&id| {
                let id = crate::paths::tree_id_of(id);
                std::iter::once(id).chain(crate::group_tree::leaves_under(&tree, Some(id)))
            })
            .filter(|&id| crate::path_codec::node_exists(&tree, id))
            .filter_map(|id| tree.get_meta(id).ok())
            .collect();
        self.prepare_placement_move(&metas, offset);
    }
}

/// Whether `meta` is a Bézier or B-spline path, whose move a placement records.
pub(crate) fn moves_by_placement(meta: &LoroMap) -> bool {
    matches!(
        crate::shape_codec::leaf_kind(meta),
        crate::shape_codec::LeafKind::Path
    ) && crate::curve_kind::read(meta).is_some_and(|kind| kind != CurveKind::Spiro)
}

/// Moves the Bézier or B-spline path `meta` by `offset`: one placement write, or every anchor
/// for [`MoveWrite::Anchors`] (handles are relative and stay).
pub(crate) fn translate_path(meta: &LoroMap, offset: Vec2, write: MoveWrite) {
    if offset == Vec2::ZERO {
        return;
    }
    let current = path_placement::read(meta)
        .flatten()
        .unwrap_or(Affine::IDENTITY);
    let composed = Affine::translation(offset).compose(current);
    // A placement beyond the entry limit would be damage: such a far move writes the anchors, as
    // before format 105 (they read leniently).
    if write == MoveWrite::Placement && composed.is_within_limit() {
        path_placement::write(meta, composed);
        return;
    }
    for anchors in all_anchor_lists(meta) {
        for index in 0..anchors.len() {
            let map = anchor_map_at(&anchors, index);
            write_point(&map, read_point(&map).translated(offset));
        }
    }
}

/// The one offset that maps every stored anchor of `anchors` onto its result, when the result of a
/// Bézier or B-spline path differs from it by a translation alone: every point by the same vector
/// within [`TRANSLATION_TOLERANCE_MM`] and every handle unchanged. `None` otherwise, or when
/// nothing moves. Align and Distribute write their moves as results (`transform_objects`).
pub(crate) fn pure_translation(
    meta: &LoroMap,
    anchors: &[(LoroMovableList, usize, &AnchorSnapshot)],
) -> Option<Vec2> {
    if !moves_by_placement(meta) || anchors.len() != crate::subpath_codec::total_anchor_count(meta)
    {
        return None;
    }
    let placement = PathPlacement::of(meta);
    let mut offset = None;
    for (list, index, anchor) in anchors {
        let map = anchor_map_at(list, *index);
        if crate::path_codec::read_vec2(&map, crate::path_codec::KEY_HANDLE_IN) != anchor.handle_in
            || crate::path_codec::read_vec2(&map, crate::path_codec::KEY_HANDLE_OUT)
                != anchor.handle_out
        {
            return None;
        }
        let moved = placement.to_page(read_point(&map)).vector_to(anchor.point);
        let first = *offset.get_or_insert(moved);
        if (moved.x - first.x).abs() > TRANSLATION_TOLERANCE_MM
            || (moved.y - first.y).abs() > TRANSLATION_TOLERANCE_MM
        {
            return None;
        }
    }
    offset.filter(|offset| *offset != Vec2::ZERO)
}

/// Writes the placement of the fresh copy `meta` into its anchors and removes it: a node that
/// comes from another document starts without one, as an import does (ADR s5nn Decision 4). A
/// Spiro path keeps its placement (ADR 0053).
pub(crate) fn bake_fresh_copy(meta: &LoroMap) {
    if !moves_by_placement(meta) || meta.get(path_placement::KEY).is_none() {
        return;
    }
    let placement = PathPlacement::of(meta);
    for anchors in all_anchor_lists(meta) {
        for index in 0..anchors.len() {
            let map = anchor_map_at(&anchors, index);
            let page = placement.to_page(read_point(&map));
            write_point(&map, PathPlacement::IDENTITY.to_local(page));
        }
    }
    // invariant: deleting a key just found on an attached map cannot fail.
    #[allow(clippy::unwrap_used)]
    meta.delete(path_placement::KEY).unwrap();
}

#[cfg(test)]
#[path = "path_move_tests.rs"]
mod tests;
