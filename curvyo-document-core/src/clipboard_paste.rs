//! The paste of a clipboard copy into a document (`specs/0175-editing-basics` criteria 3, 5, 6, 7,
//! ADR 0113 decision 3): plain copies at the end of the drawing parent in one commit, no Came
//! from record, outside references kept or released per reference.

use std::collections::HashSet;

use loro::{TreeID, TreeParentId};

use crate::assets::AssetHash;
use crate::document::{Document, OBJECTS_TREE};
use crate::fragment::{Fragment, all_nodes, walk};
use crate::fragment_insert::ImportError;
use crate::page_kind::PageKind;
use crate::path_model::{AnchorId, NodeId};
use crate::paths::tree_id_of;
use crate::units::Vec2;

/// The label of the step a paste writes.
pub const PASTE_COMMIT_LABEL: &str = "paste";

/// Where a clipboard copy goes.
#[derive(Debug, Clone, Copy)]
pub struct PasteTarget<'a> {
    /// The page the copies land on.
    pub page: &'a str,
    /// The move from the copy's place to the paste's place (the target page's corner minus the
    /// source page's corner; zero on the same page).
    pub offset: Vec2,
    /// The copy was taken from this document: a clone whose original still exists stays a clone,
    /// and with a zero offset a text on path goes back on its carrier.
    pub same_source: bool,
}

/// What a paste made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PasteReport {
    /// The copies of the copy's roots, in paint order.
    pub roots: Vec<NodeId>,
}

impl Document {
    /// Pastes `copy` as plain copies at `target`, in one commit labelled [`PASTE_COMMIT_LABEL`]:
    /// at the end of the drawing parent (the "Initial Layer" is made in the same step), with the
    /// copy's pictures and fonts added by hash, no `came_from`. `mint` makes the fresh anchor
    /// ids. A reference that leaves the copy is kept when the copy comes from this document and
    /// the referenced object still exists (a clone stays a clone; a text on path goes back on its
    /// carrier shifted by [`crate::DUPLICATE_TEXT_SHIFT`] when the offset is zero); otherwise the
    /// removal rules apply (a clone becomes a path, a text keeps its straight placement).
    ///
    /// # Errors
    /// [`ImportError::NoSuchPage`], [`ImportError::SketchPage`] or [`ImportError::ProjectFull`];
    /// nothing is written then.
    pub fn paste_clipboard(
        &self,
        copy: &Fragment,
        target: PasteTarget<'_>,
        mint: &mut dyn FnMut() -> AnchorId,
    ) -> Result<PasteReport, ImportError> {
        match self.page_kind(target.page) {
            None => return Err(ImportError::NoSuchPage),
            Some(PageKind::Sketch) => return Err(ImportError::SketchPage),
            Some(_) => {}
        }
        self.check_budget(copy)?;
        let resolved = self.resolve_outside_references(copy, target);
        let used = resolved.as_ref().unwrap_or(copy);
        let anchors: Vec<AnchorId> = (0..used.anchor_count()).map(|_| mint()).collect();
        let roots = self.batch(PASTE_COMMIT_LABEL, |doc| {
            let tree = doc.loro().get_tree(OBJECTS_TREE);
            let places = vec![doc.drawing_parent(&tree); used.roots.len()];
            let made = doc.copy_fragment_nodes(used, &places, target.offset, None, &anchors);
            used.roots
                .iter()
                .filter_map(|root| made.iter().find(|(source, _)| source == root))
                .map(|(_, copy)| NodeId::from_parts(copy.peer, copy.counter))
                .collect()
        });
        Ok(PasteReport { roots })
    }

    /// `None` when every reference that leaves `copy` can be kept in this document (the copy is
    /// pasted as it is); else a pruned private copy of it in which the references that cannot
    /// be kept follow the removal rules.
    fn resolve_outside_references(
        &self,
        copy: &Fragment,
        target: PasteTarget<'_>,
    ) -> Option<Fragment> {
        let from = copy.source.loro().get_tree(OBJECTS_TREE);
        let here = self.loro().get_tree(OBJECTS_TREE);
        let mut inside: HashSet<TreeID> = HashSet::new();
        for &root in &copy.roots {
            inside.insert(root);
            walk(&from, TreeParentId::Node(root), &mut |node| {
                inside.insert(node);
                true
            });
        }
        let links = copy.source.clone_links();
        let mut kept: Vec<TreeID> = Vec::new();
        let mut all_kept = true;
        for &node in &inside {
            let id = NodeId::from_parts(node.peer, node.counter);
            if let Some(&(origin, _)) = links.get(&id) {
                let origin = tree_id_of(origin);
                if !inside.contains(&origin) {
                    if target.same_source && crate::path_codec::node_exists(&here, origin) {
                        kept.push(origin);
                    } else {
                        all_kept = false;
                    }
                }
            }
            let Ok(meta) = from.get_meta(node) else {
                continue;
            };
            if let Some(carrier) = crate::text_path_codec::read_carrier(&meta) {
                let carrier = tree_id_of(carrier.node);
                if !inside.contains(&carrier) {
                    let stays = target.same_source
                        && target.offset == Vec2::ZERO
                        && crate::path_codec::node_exists(&here, carrier);
                    if stays {
                        kept.push(carrier);
                    } else {
                        all_kept = false;
                    }
                }
            }
        }
        if all_kept {
            return None;
        }
        let source = copy.source.private_copy().ok()?;
        let tree = source.loro().get_tree(OBJECTS_TREE);
        let before = all_nodes(&tree);
        let mut keep = copy.roots.clone();
        keep.extend(kept);
        let clones_became_paths = source.prune_to(&keep);
        let roots = source.live_roots(&copy.roots, &before);
        let texts_released = source.release_orphan_texts(&roots);
        let assets: Vec<(AssetHash, std::sync::Arc<[u8]>, bool)> = copy.assets.clone();
        Some(Fragment {
            source,
            roots,
            page: None,
            assets,
            clones_became_paths,
            texts_released,
        })
    }
}
