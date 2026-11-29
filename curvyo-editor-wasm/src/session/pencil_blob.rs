//! A Blob merge in the session (`specs/0158-pen-display` slice 4 criteria 15 to 21; ADR 0095
//! amendment B7): the switch, the candidates of a new outline shape on the active layer and page,
//! and the merge written in the stroke's own step.

use curvyo_document_core::{Fill, NewAnchor, NodeId, ObjectSnapshot};
use curvyo_ui_core::{AnchorIdMinter, blob_merge, is_blob_shape};

use super::Session;

impl Session {
    /// Whether Blob is on (criterion 15).
    #[must_use]
    pub const fn pencil_blob(&self) -> bool {
        self.pencil.options.blob
    }

    /// Turns Blob on or off; from the next stroke. The value stays while Round hides it.
    pub fn set_pencil_blob(&mut self, on: bool) {
        self.pencil.options.blob = on;
    }

    /// The candidates of a new shape filled with `fill` by their look, bottom first (criterion
    /// 16): the pickable (so visible, unlocked, top level of the active page) blob shapes.
    fn blob_candidates(&self, fill: &Fill) -> Vec<ObjectSnapshot> {
        self.pickable_objects()
            .iter()
            .filter(|object| is_blob_shape(object, fill))
            .cloned()
            .collect()
    }

    /// The document's part of criterion 16 for a box hit `id`: on the active layer, in no group
    /// (a group's members at any depth stay as they are, criterion 20), not generated, a stored
    /// Bézier path (a Spiro path is picked as its Bézier curve).
    fn blob_accepts(&self, id: NodeId) -> bool {
        self.layer_of(id) == self.active_layer()
            && self.document.parent_group(id).is_none()
            && !self.document.is_generated(id)
            && self
                .document
                .path(id)
                .is_some_and(|path| path.curve_kind.is_bezier())
    }

    /// With Blob on, unites the new shape `outlines` with the candidates it overlaps in one step
    /// `label` (criteria 17, 18): a new path in the lowest candidate's place with its style and its
    /// own operation memberships, the candidates removed, the result selected. False, with
    /// nothing written, when it overlaps none (criterion 19).
    pub(super) fn commit_blob(
        &mut self,
        outlines: &[(Vec<NewAnchor>, bool)],
        fill: &Fill,
        label: &str,
    ) -> bool {
        let candidates = self.blob_candidates(fill);
        let refs: Vec<&ObjectSnapshot> = candidates.iter().collect();
        let mut minter = std::mem::replace(&mut self.minter, AnchorIdMinter::new(0));
        let merge = blob_merge(outlines, &refs, |id| self.blob_accepts(id), &mut minter);
        self.minter = minter;
        let Some(merge) = merge else {
            return false;
        };
        let lowest = merge.merged[0];
        let Some(ObjectSnapshot::Path(base)) = candidates.iter().find(|o| o.id() == lowest) else {
            return false;
        };
        let style = base.style.clone();
        // The lowest candidate's own operation memberships (the slice 3 lesson); per-path records
        // of `0139` (tabs, leads) are not copied.
        let memberships = self.operation_memberships(&[lowest]);
        self.recording_unguarded(|this| {
            let created = this.document.batch(label, |doc| {
                // The ids are minted, so the document is not searched for them (criterion 22).
                let id = doc
                    .replace_with_fresh_path_at(
                        &merge.merged,
                        &style,
                        lowest,
                        &merge.outlines,
                        label,
                    )
                    .ok()?;
                for (operation, _) in &memberships {
                    doc.set_operation_members(*operation, &[vec![id]], true)
                        .ok()?;
                }
                Some(id)
            });
            if let Some(id) = created {
                this.selection.select_single(id);
                this.pencil.fresh = Some((id, this.selection.changes()));
            }
            created.is_some()
        })
    }
}
