//! The object clipboard's copy taken out of a document (`specs/0175-editing-basics` criterion 2,
//! ADR 0113 decision 2): a private snapshot of the document with the roots recorded, in which
//! every reference that leaves the copy is kept, so a later paste can decide per reference.

use crate::document::{Document, OBJECTS_TREE};
use crate::fragment::{Fragment, FragmentError, all_nodes};
use crate::path_model::NodeId;

impl Document {
    /// Takes the top-level objects `roots` out of this document as a clipboard copy: a
    /// [`Fragment`] that is a private snapshot of this document, so a later edit or delete of the
    /// originals does not change what a paste makes. Unlike [`Document::extract_fragment`] it
    /// prunes nothing: a linked clone whose original was not taken and a text on path whose
    /// carrier was not taken keep their references, which
    /// [`Document::paste_clipboard`] resolves per paste. Each placed page among the roots comes
    /// in as copies of its drawing page's members named in `placed` (ADR 0084 decision 6). This
    /// document is not changed.
    ///
    /// # Errors
    /// [`FragmentError::Empty`] when no root is named, [`FragmentError::NotFound`] for an object
    /// that does not exist or is a layer, [`FragmentError::Unreadable`] if the snapshot fails.
    pub fn extract_clipboard(
        &self,
        roots: &[NodeId],
        placed: &[(NodeId, Vec<NodeId>)],
    ) -> Result<Fragment, FragmentError> {
        if roots.is_empty() {
            return Err(FragmentError::Empty);
        }
        let mut wanted = self.wanted_nodes(roots, None)?;
        let source = self.private_copy()?;
        let before = all_nodes(&source.loro().get_tree(OBJECTS_TREE));
        source.bake_placements(&mut wanted, placed);
        let roots = source.live_roots(&wanted, &before);
        let assets = source.assets_of(&roots);
        Ok(Fragment {
            source,
            roots,
            page: None,
            assets,
            clones_became_paths: 0,
            texts_released: 0,
        })
    }
}
