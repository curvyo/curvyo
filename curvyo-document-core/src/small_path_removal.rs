//! The command that removes whole objects and single outlines of compound paths in one commit
//! (Remove small paths, `specs/0172-node-edit-overhaul` criteria 51, 52, 55; ADR N6).

use std::collections::HashSet;

use loro::{LoroMap, ValueOrContainer};

use crate::document::{Document, OBJECTS_TREE};
use crate::manufacturing_codec::{json_of, write_plain_map};
use crate::own_item_registers::{ENTRY_PREFIX, TABS_PREFIX, member_key_text};
use crate::path_model::NodeId;
use crate::paths::tree_id_of;
use crate::subpath_codec::remove_outlines;

/// What one Remove small paths commit takes away.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SmallPathRemoval {
    /// Objects removed whole: small paths and primitives, and groups that are empty already.
    /// Groups that this removal empties follow by themselves.
    pub objects: Vec<NodeId>,
    /// Compound paths that lose some outlines (storage numbers, `0` for the first) and keep at
    /// least one.
    pub outlines: Vec<(NodeId, Vec<u32>)>,
}

/// Why a removal was refused; nothing is written then.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SmallPathRemovalError {
    /// An object or path in the removal is gone, or a layer.
    #[error("an object of the removal is gone or cannot be removed")]
    NoSuchObject,
    /// An outline number the path does not have, or a removal of every outline of a path (that
    /// is a removal of the object).
    #[error("an outline of the removal does not exist, or no outline would stay")]
    BadOutline,
}

/// The reference text of `"<n>"` or `"<below>:<n>"`: its `below` part and the outline number, or
/// `None` for a stroke loop (`"s<n>"`) or anything else.
fn split_reference(reference: &str) -> Option<(&str, u32)> {
    let (below, number) = reference.rsplit_once(':').unwrap_or(("", reference));
    Some((below, number.parse().ok()?))
}

/// `reference` with its outline number replaced.
fn with_outline(reference: &str, outline: u32) -> String {
    reference.rsplit_once(':').map_or_else(
        || outline.to_string(),
        |(below, _)| format!("{below}:{outline}"),
    )
}

/// The register `value` (own tabs or entries, a plain map by outline reference) of the leaf
/// whose membership key text is `leaf_key` after its outlines moved: `renumber` maps an old
/// outline number to its new one, or to `None` when the outline is gone (its reference is
/// removed). When two references end on one number the one that did not move stays.
/// `target_is_leaf` tells whether the record belongs to the leaf itself (references `"<n>"`) or
/// to a group or clone holding it (references `"<below>:<n>"` whose last `below` node is the
/// leaf). `None` when nothing changes or the register is not a plain map.
fn renumbered_register(
    value: &serde_json::Value,
    leaf_key: &str,
    target_is_leaf: bool,
    renumber: &dyn Fn(u32) -> Option<u32>,
) -> Option<serde_json::Value> {
    let map = value.as_object()?;
    let mut next = serde_json::Map::new();
    for (reference, entry) in map {
        let ours = split_reference(reference).filter(|&(below, _)| {
            if below.is_empty() {
                target_is_leaf
            } else {
                !target_is_leaf && below.rsplit('/').next() == Some(leaf_key)
            }
        });
        let Some((_, outline)) = ours else {
            next.insert(reference.clone(), entry.clone());
            continue;
        };
        let Some(moved) = renumber(outline) else {
            continue;
        };
        let key = with_outline(reference, moved);
        if moved == outline || !next.contains_key(&key) {
            next.insert(key, entry.clone());
        }
    }
    let next = serde_json::Value::Object(next);
    (&next != value).then_some(next)
}

/// The renumbering of dropping the outlines `doomed`: a dropped one has no new number, later
/// ones move down by the dropped ones before them.
pub(crate) fn after_dropping(doomed: &[u32]) -> impl Fn(u32) -> Option<u32> + '_ {
    move |old| {
        if doomed.contains(&old) {
            return None;
        }
        let before = doomed.iter().filter(|&&gone| gone < old).count();
        Some(old - u32::try_from(before).unwrap_or(0))
    }
}

impl Document {
    /// Removes the objects and the outlines of `removal` as one commit `remove_small_paths`
    /// (`specs/0172-node-edit-overhaul` criteria 51, 52, 55): a group left without a member goes
    /// too, a compound path keeps its id, style and place and stays compound. Texts on a later
    /// outline of a path that loses outlines stay on the outline they sit on, and the own tabs
    /// and entries of the operations that name an outline follow their outline (a reference to a
    /// dropped outline is removed). Everything is checked before the first write.
    ///
    /// # Errors
    /// [`SmallPathRemovalError::NoSuchObject`] for an object that is gone or a layer;
    /// [`SmallPathRemovalError::BadOutline`] for an outline number the path lacks or a removal
    /// that would leave the path without outline.
    ///
    /// # Panics
    /// Never: every outline number was checked against the path just read.
    pub fn remove_small_paths(
        &self,
        removal: &SmallPathRemoval,
    ) -> Result<(), SmallPathRemovalError> {
        let paths = self.check_small_path_removal(removal)?;
        self.batch("remove_small_paths", |d| {
            d.apply_small_path_removal(removal, &paths)
        })
    }

    /// Checks `removal` against the document without writing; the outlines to drop per path,
    /// sorted and free of duplicates, for [`Document::apply_small_path_removal`].
    pub(crate) fn check_small_path_removal(
        &self,
        removal: &SmallPathRemoval,
    ) -> Result<Vec<(NodeId, Vec<usize>)>, SmallPathRemovalError> {
        let mut paths: Vec<(NodeId, Vec<usize>)> = Vec::new();
        let mut seen: HashSet<NodeId> = HashSet::new();
        for (path, outlines) in &removal.outlines {
            let snapshot = self
                .path(*path)
                .ok_or(SmallPathRemovalError::NoSuchObject)?;
            let count = snapshot.subpaths().count();
            let mut doomed: Vec<usize> = outlines.iter().map(|&n| n as usize).collect();
            doomed.sort_unstable();
            doomed.dedup();
            if !seen.insert(*path)
                || doomed.is_empty()
                || doomed.iter().any(|&n| n >= count)
                || doomed.len() >= count
                || removal.objects.contains(path)
            {
                return Err(SmallPathRemovalError::BadOutline);
            }
            paths.push((*path, doomed));
        }
        if removal.objects.iter().any(|&id| !self.contains_node(id)) {
            return Err(SmallPathRemovalError::NoSuchObject);
        }
        Ok(paths)
    }

    /// Writes a removal that [`Document::check_small_path_removal`] accepted, uncommitted.
    pub(crate) fn apply_small_path_removal(
        &self,
        removal: &SmallPathRemoval,
        paths: &[(NodeId, Vec<usize>)],
    ) -> Result<(), SmallPathRemovalError> {
        if !removal.objects.is_empty() {
            self.delete_objects(&removal.objects)
                .map_err(|_| SmallPathRemovalError::NoSuchObject)?;
        }
        for (path, doomed) in paths {
            self.drop_outlines(*path, doomed)?;
        }
        Ok(())
    }

    /// Drops outlines of one path with everything that points at them, uncommitted.
    fn drop_outlines(&self, path: NodeId, doomed: &[usize]) -> Result<(), SmallPathRemovalError> {
        let (meta, _) = self
            .path_parts(path)
            .map_err(|_| SmallPathRemovalError::NoSuchObject)?;
        remove_outlines(&meta, doomed);
        let tree = self.loro().get_tree(OBJECTS_TREE);
        let shift = |old: u32| {
            let before = doomed.iter().filter(|&&gone| gone < old as usize).count();
            old - u32::try_from(before).unwrap_or(old)
        };
        crate::text_carrier::renumber_carried_outlines(&tree, path, &shift);
        let numbers: Vec<u32> = doomed
            .iter()
            .map(|&n| u32::try_from(n).unwrap_or(u32::MAX))
            .collect();
        self.renumber_outline_records(path, &after_dropping(&numbers));
        Ok(())
    }

    /// Moves the outline references of the `tabs.` and `entry.` records that name `path` after
    /// its outlines were renumbered (`renumber`, see `renumbered_register`), uncommitted.
    pub(crate) fn renumber_outline_records(
        &self,
        path: NodeId,
        renumber: &dyn Fn(u32) -> Option<u32>,
    ) {
        let tree = self.loro().get_tree(OBJECTS_TREE);
        let leaf = tree_id_of(path);
        let leaf_key = member_key_text(&[path]);
        let mut writes: Vec<(LoroMap, String, serde_json::Value)> = Vec::new();
        for (op, key, target) in self.record_entries() {
            if !key.starts_with(TABS_PREFIX) && !key.starts_with(ENTRY_PREFIX) {
                continue;
            }
            let Ok(meta) = tree.get_meta(op) else {
                continue;
            };
            let Some(ValueOrContainer::Value(value)) = meta.get(&key) else {
                continue;
            };
            let Some(value) = json_of(&value) else {
                continue;
            };
            let target_is_leaf = target.as_slice() == [leaf];
            if let Some(next) = renumbered_register(&value, &leaf_key, target_is_leaf, renumber) {
                writes.push((meta, key, next));
            }
        }
        for (meta, key, value) in writes {
            if let Some(map) = value.as_object() {
                write_plain_map(&meta, &key, map);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// AC 55: a reference to a dropped outline goes, later ones move down by the dropped ones
    /// before them, a stroke loop and other leaves' references stay.
    #[test]
    fn references_follow_their_outline() {
        let tabs = json!({"0": [1], "1": [2], "2": [3], "3": [4], "s1": [9]});
        let next = renumbered_register(&tabs, "k", true, &after_dropping(&[1])).unwrap();
        assert_eq!(next, json!({"0": [1], "1": [3], "2": [4], "s1": [9]}));
        let next = renumbered_register(&tabs, "k", true, &after_dropping(&[0, 2])).unwrap();
        assert_eq!(next, json!({"0": [2], "1": [4], "s1": [9]}));
        assert_eq!(
            renumbered_register(&tabs, "k", true, &after_dropping(&[7])),
            None
        );
    }

    /// A group's record names the leaf by its last `below` node: only that leaf's references move.
    #[test]
    fn a_group_target_moves_only_the_references_of_its_leaf() {
        let entry = json!({"a/k:0": {"x": 0}, "a/k:2": {"x": 2}, "a/other:2": {"x": 5}, "1": {}});
        let next = renumbered_register(&entry, "k", false, &after_dropping(&[0])).unwrap();
        assert_eq!(
            next,
            json!({"a/k:1": {"x": 2}, "a/other:2": {"x": 5}, "1": {}})
        );
        // a record of the leaf itself does not read a group's references
        assert_eq!(
            renumbered_register(&entry, "k", true, &after_dropping(&[5])),
            None
        );
    }

    #[test]
    fn a_damaged_register_is_kept() {
        assert_eq!(
            renumbered_register(&json!([1, 2]), "k", true, &after_dropping(&[0])),
            None
        );
    }
}
