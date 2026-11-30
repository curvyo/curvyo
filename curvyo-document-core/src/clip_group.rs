//! The stored shape of a clip group (ADR 0109 §1, `specs/0067-clipping`): the `clip` register of a
//! group, read, written, validated, remapped on copy and stripped as residue here.
//!
//! ```text
//! meta map of a clip group (format 101), besides `group: true`:
//!   clip : "<peer>:<counter>"   the id of one direct child, the clip
//! ```
//!
//! Damage (refused at open): `clip` on a node that is not a group, or a value that is not an id
//! string. Tolerated merge residue, read as a plain group and stripped by the next write to that
//! group: the named node is not a live direct child, is a group, image, dimension, registration
//! mark or fixture job, or the group is a layer. The commands that set and release a clip are in
//! `crate::clip_commands`.

use std::collections::HashMap;

use loro::{LoroMap, LoroTree, LoroValue, TreeID, ValueOrContainer};

use crate::document::{Document, OBJECTS_TREE};
use crate::group_tree::{MAX_GROUP_DEPTH, group_parent, is_layer_node, meta_is_group, node_id};
use crate::history::{decode_node, encode_node};
use crate::path_codec::node_exists;
use crate::path_model::NodeId;
use crate::paths::tree_id_of;

/// The register that names a group's clip child.
pub(crate) const KEY_CLIP: &str = "clip";

/// The register as stored: `None` when absent, `Some(Err(()))` when malformed.
fn read_register(meta: &LoroMap) -> Option<Result<TreeID, ()>> {
    match meta.get(KEY_CLIP)? {
        ValueOrContainer::Value(LoroValue::String(text)) => Some(decode_node(&text).ok_or(())),
        _ => Some(Err(())),
    }
}

/// Writes `clip` as the clip of the group whose meta map is `meta`. Uncommitted.
pub(crate) fn write_register(meta: &LoroMap, clip: TreeID) {
    // invariant: inserting a plain value under a known key on an attached map cannot fail.
    #[allow(clippy::unwrap_used)]
    meta.insert(KEY_CLIP, encode_node(clip)).unwrap();
}

/// Removes the register from `meta`, if it is there. Uncommitted.
pub(crate) fn remove_register(meta: &LoroMap) {
    if meta.get(KEY_CLIP).is_some() {
        // invariant: deleting a present key of an attached map cannot fail.
        #[allow(clippy::unwrap_used)]
        meta.delete(KEY_CLIP).unwrap();
    }
}

/// The open-file check of one node's `clip` register: only on a group, and an id string.
pub(crate) fn register_is_valid(meta: &LoroMap, is_group: bool) -> bool {
    match read_register(meta) {
        None => true,
        Some(Ok(_)) => is_group,
        Some(Err(())) => false,
    }
}

/// Whether the leaf `node` is a kind that may be a clip: a path, a primitive, a linked clone or a
/// text; not a group, image, dimension, registration mark, fixture job or generated object.
fn is_clip_kind(tree: &LoroTree, node: TreeID) -> bool {
    tree.get_meta(node).is_ok_and(|meta| {
        !meta_is_group(&meta)
            && !crate::image_codec::is_image_meta(&meta)
            && !crate::dimension_codec::is_dimension_meta(&meta)
            && !crate::registration_mark_codec::is_registration_mark_meta(&meta)
            && !crate::fixture_job_codec::is_job_meta(&meta)
    })
}

/// The clip child of `group` when it is a clip group: the register names a live direct child of
/// a clip kind and the group is not a layer. `None` for a plain group, a leaf and residue.
pub(crate) fn clip_child(tree: &LoroTree, group: TreeID) -> Option<TreeID> {
    let meta = tree.get_meta(group).ok()?;
    if !meta_is_group(&meta) {
        return None;
    }
    let clip = read_register(&meta)?.ok()?;
    (node_exists(tree, clip)
        && group_parent(tree, clip) == Some(group)
        && is_clip_kind(tree, clip)
        && !is_layer_node(tree, group))
    .then_some(clip)
}

/// Strips the register of `group` when it is residue (it names no valid clip). Uncommitted.
pub(crate) fn strip_residue(tree: &LoroTree, group: TreeID) {
    if !node_exists(tree, group) {
        return;
    }
    let Ok(meta) = tree.get_meta(group) else {
        return;
    };
    if meta.get(KEY_CLIP).is_some() && clip_child(tree, group).is_none() {
        remove_register(&meta);
    }
}

/// After a copy: a copied clip group names the copy of its clip; a register whose clip was not
/// copied with it is removed (ADR 0109 §1, the id map of every copy path). Uncommitted.
pub(crate) fn relink_copied_clips(tree: &LoroTree, made: &[(TreeID, TreeID)]) {
    let map: HashMap<TreeID, TreeID> = made.iter().copied().collect();
    for &(_, copy) in made {
        let Ok(meta) = tree.get_meta(copy) else {
            continue;
        };
        let Some(stored) = read_register(&meta) else {
            continue;
        };
        match stored.ok().and_then(|clip| map.get(&clip)) {
            Some(&copied) => write_register(&meta, copied),
            None => remove_register(&meta),
        }
        strip_residue(tree, copy);
    }
}

/// `doomed` plus the clip of every clip group whose content is all in `doomed`, directly or by an
/// ancestor (deleting the last content deletes the group and so its clip, criterion 11).
pub(crate) fn with_orphaned_clips(tree: &LoroTree, mut doomed: Vec<TreeID>) -> Vec<TreeID> {
    let groups: Vec<TreeID> = doomed
        .iter()
        .filter_map(|&id| group_parent(tree, id))
        .collect();
    for group in groups {
        let Some(clip) = clip_child(tree, group) else {
            continue;
        };
        if doomed.contains(&clip) {
            continue;
        }
        let all_gone = crate::group_tree::children_of(tree, Some(group))
            .into_iter()
            .filter(|&child| child != clip)
            .all(|child| {
                doomed.contains(&child) || crate::group_tree::has_ancestor_in(tree, child, &doomed)
            });
        if all_gone {
            doomed.push(clip);
        }
    }
    doomed
}

/// Whether `id` is a clip group, holds one at any depth, or is the clip of the group that holds
/// it: what a command that flattens its sources into leaves refuses (`specs/0067-clipping`
/// criterion 17), because the clip leaf would become drawn content.
pub(crate) fn holds_clip(tree: &LoroTree, id: TreeID) -> bool {
    if group_parent(tree, id).is_some_and(|group| clip_child(tree, group) == Some(id)) {
        return true;
    }
    let mut stack = vec![id];
    while let Some(node) = stack.pop() {
        if clip_child(tree, node).is_some() {
            return true;
        }
        if crate::group_tree::is_group_node(tree, node) {
            stack.extend(crate::group_tree::children_of(tree, Some(node)));
        }
    }
    false
}

/// Moves the clip of `group` back on top of its children when it is not. Uncommitted.
pub(crate) fn keep_clip_on_top_of(tree: &LoroTree, group: TreeID) {
    if !node_exists(tree, group) {
        return;
    }
    let Some(clip) = clip_child(tree, group) else {
        return;
    };
    let children = crate::group_tree::children_of(tree, Some(group));
    if let Some(&last) = children.last()
        && last != clip
    {
        tree.enable_fractional_index(0);
        // invariant: both nodes are live children of `group`.
        #[allow(clippy::unwrap_used)]
        tree.mov_after(clip, last).unwrap();
    }
}

impl Document {
    /// Moves the clip of the draw parent back on top when objects were created above it: the
    /// writers keep the clip the topmost child (ADR 0109 §1). Uncommitted; nothing when the draw
    /// parent is no clip group or its clip is on top already.
    pub(crate) fn keep_clip_on_top(&self) {
        let Some(group) = self.draw_parent.get() else {
            return;
        };
        let tree = self.loro().get_tree(OBJECTS_TREE);
        keep_clip_on_top_of(&tree, group);
    }

    /// The clip child of `group` when `group` is a clip group (ADR 0109 §1); `None` for a plain
    /// group, a leaf, a node that does not exist and merge residue.
    #[must_use]
    pub fn clip_of(&self, group: NodeId) -> Option<NodeId> {
        let tree = self.loro().get_tree(OBJECTS_TREE);
        let group = tree_id_of(group);
        if !node_exists(&tree, group) {
            return None;
        }
        clip_child(&tree, group).map(node_id)
    }

    /// Whether `id` is a clip group.
    #[must_use]
    pub fn is_clip_group(&self, id: NodeId) -> bool {
        self.clip_of(id).is_some()
    }

    /// Whether `id` is a clip group, holds one at any depth, or is a clip: a command that
    /// flattens its selection into leaves refuses such a selection (`specs/0067-clipping`
    /// criterion 17). `false` for a node that does not exist.
    #[must_use]
    pub fn holds_clip(&self, id: NodeId) -> bool {
        let tree = self.loro().get_tree(OBJECTS_TREE);
        let tree_id = tree_id_of(id);
        node_exists(&tree, tree_id) && holds_clip(&tree, tree_id)
    }

    /// Whether `id` is the clip of the group that holds it.
    #[must_use]
    pub fn is_clip_leaf(&self, id: NodeId) -> bool {
        let tree = self.loro().get_tree(OBJECTS_TREE);
        let tree_id = tree_id_of(id);
        node_exists(&tree, tree_id)
            && group_parent(&tree, tree_id).is_some_and(|g| clip_child(&tree, g) == Some(tree_id))
    }

    /// The clip chain of `id` (ADR 0109 §3): the clip groups that hold `id`, the nearest first,
    /// each with its clip leaf. A clip leaf is not clipped by its own group, so the group whose
    /// clip `id` is is left out. Empty for an unclipped node and one that does not exist.
    #[must_use]
    pub fn clip_chain(&self, id: NodeId) -> Vec<(NodeId, NodeId)> {
        let tree = self.loro().get_tree(OBJECTS_TREE);
        let mut current = tree_id_of(id);
        if !node_exists(&tree, current) {
            return Vec::new();
        }
        let mut chain = Vec::new();
        let mut steps = 0;
        while let Some(parent) = group_parent(&tree, current) {
            if let Some(clip) = clip_child(&tree, parent)
                && clip != current
            {
                chain.push((node_id(parent), node_id(clip)));
            }
            current = parent;
            steps += 1;
            if steps > MAX_GROUP_DEPTH * 4 {
                break;
            }
        }
        chain
    }

    /// Every clip group of the drawing with its clip leaf, in tree order: what a renderer, a hit
    /// test and an output need to know without a walk per leaf.
    #[must_use]
    pub fn clip_groups(&self) -> Vec<(NodeId, NodeId)> {
        let tree = self.loro().get_tree(OBJECTS_TREE);
        let mut found = Vec::new();
        let mut stack: Vec<TreeID> = crate::group_tree::children_of(&tree, None);
        stack.reverse();
        while let Some(node) = stack.pop() {
            let Ok(meta) = tree.get_meta(node) else {
                continue;
            };
            if !meta_is_group(&meta) {
                continue;
            }
            if meta.get(KEY_CLIP).is_some()
                && let Some(clip) = clip_child(&tree, node)
            {
                found.push((node_id(node), node_id(clip)));
            }
            let mut children = crate::group_tree::children_of(&tree, Some(node));
            children.reverse();
            stack.extend(children);
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use loro::TreeParentId;

    use super::*;
    use crate::group_tree::KEY_GROUP;
    use crate::{Point, RectBounds};

    fn rect(document: &Document, x: f64) -> NodeId {
        document.create_rect(RectBounds {
            origin: Point::new(x, 0.0),
            width: crate::Length::from_mm(10.0),
            height: crate::Length::from_mm(10.0),
        })
    }

    fn raw_group(document: &Document, members: &[NodeId], clip: Option<&str>) -> NodeId {
        let tree = document.loro().get_tree(OBJECTS_TREE);
        let group = tree.create(TreeParentId::Root).unwrap();
        let meta = tree.get_meta(group).unwrap();
        meta.insert(KEY_GROUP, true).unwrap();
        if let Some(clip) = clip {
            meta.insert(KEY_CLIP, clip).unwrap();
        }
        for &member in members {
            tree.mov(tree_id_of(member), group).unwrap();
        }
        document.loro().commit();
        node_id(group)
    }

    fn id_text(id: NodeId) -> String {
        encode_node(tree_id_of(id))
    }

    #[test]
    fn a_group_that_names_a_child_is_a_clip_group() {
        let document = Document::new(1);
        let (content, clip) = (rect(&document, 0.0), rect(&document, 5.0));
        let group = raw_group(&document, &[content, clip], Some(&id_text(clip)));
        assert_eq!(document.clip_of(group), Some(clip));
        assert!(document.is_clip_group(group));
        assert!(document.is_clip_leaf(clip));
        assert!(!document.is_clip_leaf(content));
        assert_eq!(document.clip_chain(content), vec![(group, clip)]);
        assert_eq!(document.clip_chain(clip), Vec::new());
        assert_eq!(document.clip_groups(), vec![(group, clip)]);
    }

    #[test]
    fn residue_reads_as_a_plain_group() {
        // A dangling id, a grandchild and a group as the clip are merge residue (ADR 0109 §1).
        let document = Document::new(1);
        let (a, b, c) = (
            rect(&document, 0.0),
            rect(&document, 5.0),
            rect(&document, 9.0),
        );
        let inner = document.group_objects(&[b, c]).unwrap();
        let dangling = raw_group(&document, &[a, inner], Some("99:99"));
        assert_eq!(document.clip_of(dangling), None);
        let tree = document.loro().get_tree(OBJECTS_TREE);
        let meta = tree.get_meta(tree_id_of(dangling)).unwrap();
        meta.insert(KEY_CLIP, id_text(b)).unwrap();
        assert_eq!(document.clip_of(dangling), None, "a grandchild is no clip");
        meta.insert(KEY_CLIP, id_text(inner)).unwrap();
        assert_eq!(document.clip_of(dangling), None, "a group is no clip");
        assert_eq!(document.clip_chain(b), Vec::new());
        strip_residue(&tree, tree_id_of(dangling));
        assert!(meta.get(KEY_CLIP).is_none(), "residue is stripped");
    }

    #[test]
    fn the_open_check_refuses_a_clip_on_a_leaf_and_a_non_string() {
        let document = Document::new(1);
        let a = rect(&document, 0.0);
        let tree = document.loro().get_tree(OBJECTS_TREE);
        let meta = tree.get_meta(tree_id_of(a)).unwrap();
        assert!(register_is_valid(&meta, false));
        meta.insert(KEY_CLIP, "1:2").unwrap();
        assert!(!register_is_valid(&meta, false), "a leaf carries no clip");
        assert!(register_is_valid(&meta, true));
        meta.insert(KEY_CLIP, 7_i64).unwrap();
        assert!(!register_is_valid(&meta, true), "not an id string");
        meta.insert(KEY_CLIP, "not an id").unwrap();
        assert!(!register_is_valid(&meta, true), "not an id string");
    }
}

#[cfg(test)]
#[path = "clip_group_format_tests.rs"]
mod format_tests;
