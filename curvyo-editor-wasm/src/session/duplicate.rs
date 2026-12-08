//! The in-place copy of objects both the Layers tab's Duplicate button and Ctrl+D run
//! (`specs/0175-editing-basics` criterion 4, ADR notes E4).

use curvyo_document_core::{CopySource, NodeId, Vec2};

use super::Session;
use super::layers::ActiveLayer;

impl Session {
    /// Copies `roots` shifted by `offset` (zero: in place), each copy directly above its original, in one
    /// step (`duplicate_objects`), and selects the copies; with `layer_target` (a layer copied
    /// through the Layers tab) the copy becomes the active layer instead. Returns the copies.
    ///
    /// # Errors
    /// `Err(())` when the document refused: nothing was written.
    pub(super) fn duplicate_roots(
        &mut self,
        roots: &[NodeId],
        layer_target: bool,
        offset: Vec2,
    ) -> Result<Vec<NodeId>, ()> {
        let sources: Vec<CopySource> = roots
            .iter()
            .map(|&id| CopySource {
                id,
                anchor_ids: (0..self.document.anchor_count(id))
                    .map(|_| self.minter.mint())
                    .collect(),
            })
            .collect();
        let Ok(copies) = self.document.duplicate_objects(&sources, offset) else {
            return Err(());
        };
        if layer_target && self.active_layer().is_some() {
            self.layers.active = ActiveLayer::Chosen(copies.first().copied());
        } else {
            let leaves: Vec<NodeId> = copies
                .iter()
                .flat_map(|&copy| self.document.leaves_of(copy))
                .collect();
            self.selection.set(&leaves);
        }
        Ok(copies)
    }
}
