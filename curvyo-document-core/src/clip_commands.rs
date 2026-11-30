//! The Set clip and Release clip commands (`specs/0067-clipping` criteria 1 to 5, 13; ADR 0109 §1):
//! the checks before the first write and the one commit of each. The register is in
//! `crate::clip_group`.

use std::collections::HashSet;

use loro::{LoroTree, TreeID};

use crate::document::{Document, OBJECTS_TREE};
use crate::group_tree::{MAX_GROUP_DEPTH, children_of, group_parent, is_layer_node, node_id};
use crate::objects::ObjectEditError;
use crate::path_codec::node_exists;
use crate::path_model::{NodeId, PathSnapshot};
use crate::paths::tree_id_of;
use crate::primitive_model::ObjectSnapshot;

/// The label of Set clip's commit (its undo step reads "Set clip").
pub const SET_CLIP_COMMIT_LABEL: &str = "set_clip";
/// The label of Release clip's commit (its undo step reads "Release clip").
pub const RELEASE_CLIP_COMMIT_LABEL: &str = "release_clip";

/// Why Set clip or Release clip refused. Nothing is written in any of these cases.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ClipError {
    /// A refusal of the group structure (missing objects, fewer than two, not siblings, too
    /// deep, a layer, a placed page).
    #[error(transparent)]
    Structure(#[from] ObjectEditError),
    /// The topmost object is neither a closed shape nor a text with area (criteria 3, 3c).
    #[error("Set clip needs a closed shape or a text on top. Nothing was changed.")]
    NotAClip(NodeId),
    /// An object, or a group that holds it, is locked (criterion 13).
    #[error("a locked object is not clipped or released")]
    Locked,
    /// Release clip on an object that is not a clip group.
    #[error("not a clip group")]
    NotAClipGroup,
}

/// Whether `snapshot` may be a clip by its kind and shape (criterion 3): a path whose every
/// outline is closed, a primitive with a closed outline, a linked clone that resolves to one, or
/// a text with a visible character in an outline face (criterion 3c: the session refuses a text
/// whose face is missing and has no outline).
fn is_clip_shape(snapshot: &ObjectSnapshot) -> bool {
    let closed_path = |path: &PathSnapshot| {
        path.closed
            && path.anchors.len() >= 2
            && path.extra_subpaths.iter().all(|subpath| subpath.closed)
    };
    match snapshot {
        ObjectSnapshot::Path(path) => closed_path(path),
        ObjectSnapshot::Primitive(primitive) => {
            crate::primitive_outline::drawing_outline_of(&primitive.shape).closed
        }
        ObjectSnapshot::Clone(clone) => closed_path(&clone.resolved),
        ObjectSnapshot::Text(text) => {
            !text.string.trim().is_empty()
                && text.font.kind != crate::text_model::FontKind::SingleLine
        }
        _ => false,
    }
}

/// Whether `id` or a group that holds it is locked.
fn is_locked(tree: &LoroTree, id: TreeID) -> bool {
    let mut current = Some(id);
    let mut steps = 0;
    while let Some(node) = current {
        if tree
            .get_meta(node)
            .is_ok_and(|meta| crate::node_registers::read_registers(&meta).locked)
        {
            return true;
        }
        current = group_parent(tree, node);
        steps += 1;
        if steps > MAX_GROUP_DEPTH * 4 {
            break;
        }
    }
    false
}

impl Document {
    /// Makes the topmost of `ids` (the highest in z-order) the clip of the others, in **one
    /// commit** labelled [`SET_CLIP_COMMIT_LABEL`] (criteria 1, 2): one new clip group at the
    /// topmost object's place in the same parent, its children the objects in their order, the
    /// clip on top, and its `clip` register naming the clip. Returns the clip group.
    ///
    /// Everything is checked before the first write.
    ///
    /// # Errors
    /// [`ClipError::Structure`] for the checks of [`Document::group_objects`];
    /// [`ClipError::Locked`] when an object or a group above it is locked;
    /// [`ClipError::NotAClip`] when the topmost object is not a closed shape or a text with area;
    ///
    /// # Panics
    /// Does not panic in practice: the group's meta map is read right after creating it.
    pub fn set_clip(&self, ids: &[NodeId]) -> Result<NodeId, ClipError> {
        let clip = self.set_clip_check(ids)?;
        let tree = self.loro().get_tree(OBJECTS_TREE);
        let clip = tree_id_of(clip);
        let group = self.group_uncommitted(ids)?;
        // invariant: the group was just created.
        #[allow(clippy::unwrap_used)]
        crate::clip_group::write_register(&tree.get_meta(group).unwrap(), clip);
        self.commit_with_label(SET_CLIP_COMMIT_LABEL);
        Ok(node_id(group))
    }

    /// The checks of [`Document::set_clip`] without a write: the clip it would make, or why it
    /// refuses (the tooltip of Set clip says so before the press, UX notes 2.3).
    ///
    /// # Errors
    /// As [`Document::set_clip`].
    pub fn set_clip_check(&self, ids: &[NodeId]) -> Result<NodeId, ClipError> {
        let tree = self.loro().get_tree(OBJECTS_TREE);
        if !self.split_placements(ids).0.is_empty() {
            return Err(ObjectEditError::PlacedPage.into());
        }
        let members = crate::groups::group_members(&tree, ids)?;
        if members.iter().any(|&id| is_locked(&tree, id)) {
            return Err(ClipError::Locked);
        }
        let siblings = children_of(&tree, group_parent(&tree, members[0]));
        let clip = members
            .iter()
            .copied()
            .max_by_key(|id| siblings.iter().position(|s| s == id))
            .ok_or(ClipError::Structure(ObjectEditError::NotEnoughObjects))?;
        let clip_ok = !crate::guides::all_guides(&tree, &[clip])
            && self
                .object(node_id(clip))
                .is_some_and(|object| is_clip_shape(&object));
        if !clip_ok {
            return Err(ClipError::NotAClip(node_id(clip)));
        }
        // Slice 2 lifts criterion 4's refusal: pictures and shades are content (criterion 23).
        Ok(node_id(clip))
    }

    /// Replaces each clip group of `ids` by its content and its clip at its place, the clip on
    /// top, in **one commit** labelled [`RELEASE_CLIP_COMMIT_LABEL`] (criterion 5). Nothing about
    /// a child changes but its parent; the clip keeps its own style. Returns the released
    /// objects in z-order, group by group.
    ///
    /// # Errors
    /// [`ClipError::Structure`] with [`ObjectEditError::NoSuchObject`] when an id does not exist;
    /// [`ClipError::NotAClipGroup`] when an id is not a clip group; [`ClipError::Locked`] when a
    /// clip group or a group above it is locked (criterion 13).
    ///
    /// # Panics
    /// Does not panic in practice: every tree operation acts on nodes just confirmed live.
    pub fn release_clip(&self, ids: &[NodeId]) -> Result<Vec<NodeId>, ClipError> {
        let tree = self.loro().get_tree(OBJECTS_TREE);
        let mut seen = HashSet::new();
        let groups: Vec<TreeID> = ids
            .iter()
            .map(|&id| tree_id_of(id))
            .filter(|id| seen.insert(*id))
            .collect();
        if groups.iter().any(|&id| !node_exists(&tree, id)) {
            return Err(ObjectEditError::NoSuchObject.into());
        }
        let mut clips = Vec::with_capacity(groups.len());
        for &group in &groups {
            if is_layer_node(&tree, group) {
                return Err(ClipError::NotAClipGroup);
            }
            let clip =
                crate::clip_group::clip_child(&tree, group).ok_or(ClipError::NotAClipGroup)?;
            clips.push(clip);
        }
        if groups.is_empty() {
            return Err(ClipError::NotAClipGroup);
        }
        if groups.iter().any(|&id| is_locked(&tree, id)) {
            return Err(ClipError::Locked);
        }
        tree.enable_fractional_index(0);
        let parents: Vec<Option<TreeID>> = groups.iter().map(|&g| group_parent(&tree, g)).collect();
        let mut released = Vec::new();
        for (group, clip) in groups.into_iter().zip(clips) {
            let mut after = group;
            let children = children_of(&tree, Some(group));
            let ordered = children
                .iter()
                .copied()
                .filter(|&child| child != clip)
                .chain(std::iter::once(clip));
            for child in ordered {
                // invariant: the child and the group are live; `after` is a sibling of the
                // group's place.
                #[allow(clippy::unwrap_used)]
                tree.mov_after(child, after).unwrap();
                after = child;
                released.push(node_id(child));
            }
            // invariant: the group is live and now has no child.
            #[allow(clippy::unwrap_used)]
            tree.delete(group).unwrap();
        }
        crate::groups::remove_emptied_groups(&tree, &parents);
        self.commit_with_label(RELEASE_CLIP_COMMIT_LABEL);
        Ok(released)
    }
}

#[cfg(test)]
#[path = "clip_commands_tests.rs"]
mod tests;
