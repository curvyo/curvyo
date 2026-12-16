//! The pictures an assignment to an Image operation moves onto Laser (auto)
//! (`specs/cb8k-image-sharpen` criterion 48 and its amendment, Frage gk7r B).

use std::collections::HashSet;

use curvyo_document_core::{AdjustOwner, AdjustmentsWrite, Document, NodeId, ObjectSnapshot};
use curvyo_laser_core::operations::{KindRead, OperationKind};

use super::super::Session;
use super::assign::Selection;
use super::index::LeafSource;

/// The Laser (auto) start of each picture one assignment step puts into an Image operation.
pub(super) type AutoStarts = Vec<(NodeId, AdjustmentsWrite)>;

impl Session {
    /// The pictures of `selection` that start on Laser (auto) when they enter an operation of
    /// kind `kind` (criterion 48): only for Image; own images and image clones selected, or own
    /// images inside a selected group (Proposal P24), that show default adjustments (criterion
    /// 50) of their own or, for a clone, of the original it follows (criterion 48 amendment: the
    /// start becomes the clone's own set, its original keeps what it has). Never a placed page's
    /// frame or member and never a member of a cloned group (they have no register of their own,
    /// a write would change the drawing-page original), never a clone with its own set already,
    /// never a picture already in an Image operation of the active page.
    pub(super) fn auto_starts(&self, selection: &Selection, kind: Option<&str>) -> AutoStarts {
        if KindRead::of(kind).known() != Some(OperationKind::Image) {
            return Vec::new();
        }
        let mut seen = HashSet::new();
        self.assigned_images(selection)
            .into_iter()
            .filter(|&id| seen.insert(id))
            .filter(|&id| match self.document.object(id) {
                Some(ObjectSnapshot::Image(_)) => !self.is_placement(id),
                Some(ObjectSnapshot::Clone(_)) => true,
                _ => false,
            })
            .filter(|&id| {
                self.document.shown_adjustments(id).is_ok_and(|shown| {
                    matches!(
                        shown.owner,
                        AdjustOwner::Image | AdjustOwner::CloneFollowing
                    ) && curvyo_ui_core::is_default_adjustments(&shown.adjustments)
                })
            })
            .filter(|&id| self.picture_operations(id).is_empty())
            .map(|id| {
                let start = curvyo_ui_core::laser_auto_start(self.original_analysis(id).as_ref());
                (id, start)
            })
            .collect()
    }

    /// The selection's targets and the own leaves of its selected groups, in order.
    fn assigned_images(&self, selection: &Selection) -> Vec<NodeId> {
        let mut nodes = selection.targets.clone();
        if !selection.groups.is_empty() {
            for leaf in self.active_leaves().iter() {
                let LeafSource::Own(_) = leaf.source else {
                    continue;
                };
                let in_group = leaf.chain.iter().skip(1).any(
                    |key| matches!(key.as_slice(), [group] if selection.groups.contains(group)),
                );
                if let (true, Some([node])) = (in_group, leaf.chain.first().map(Vec::as_slice)) {
                    nodes.push(*node);
                }
            }
        }
        nodes
    }
}

/// Writes `starts` inside the caller's batch, so the registers join the assignment's one step;
/// on a clone that follows its original the write gives it its own set first
/// ([`Document::edit_image_adjustments`]), so the original is untouched.
pub(super) fn write_auto_starts(document: &Document, starts: &AutoStarts) {
    for (id, start) in starts {
        let _ = document.edit_image_adjustments(*id, start);
    }
}
