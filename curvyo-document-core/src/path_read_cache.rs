//! The decoded data of every plain path leaf, kept from one read of the nodes to the next until
//! a commit writes into that leaf's own containers (`specs/0176-performance-interaction`
//! criterion 6).
//!
//! Decoding the anchors out of Loro is nearly the whole cost of [`Document::read_nodes`] in a
//! large document (`docs/guides/editor-performance.md`, "Selecting texts and grouping them"); a
//! commit that moves nodes between parents, or edits a few objects, leaves every other path's
//! data as it was. The changed leaves are found from the operations between the version the
//! cache was made at and the current one: a path's data is a function of its meta map and the
//! containers below it, so a leaf none of whose containers an operation touched decodes to the
//! same snapshot. A commit that wrote only a leaf's meta map (a move writes its placement there,
//! ADR s5nn Decision 8) keeps the decoded outlines, which are local, and places them again from the
//! re-read registers. Only plain paths are kept; texts, clones, shapes, sketches and the other kinds
//! are cheap or read across nodes and are decoded every time.
//!
//! [`Document::read_nodes`]: crate::Document::read_nodes

use std::cell::RefCell;
use std::collections::HashMap;

use loro::{ContainerID, ContainerTrait, Frontiers, ID, Index, LoroDoc, LoroMap, TreeID};

use crate::path_decode::{LocalOutlines, path_from_outlines};
use crate::path_model::{NodeId, PathSnapshot};

/// One path leaf as kept: its decoded local outlines, the containers they were decoded from and,
/// unless a commit since wrote its meta map, its snapshot.
#[derive(Debug, Clone)]
struct Kept {
    outlines: LocalOutlines,
    lists: OutlineLists,
    /// `None` until placed again; a placed path may be damaged (`Some(None)`).
    #[allow(clippy::option_option)]
    path: Option<Option<PathSnapshot>>,
}

/// The ids of a path's `anchors` list and `extra_subpaths` list: a write to the meta map alone
/// that replaces or removes one of them (an offset in place, the undo of a Join) changes them.
type OutlineLists = (Option<ContainerID>, Option<ContainerID>);

/// The outline lists `meta` holds now.
fn outline_lists(meta: &LoroMap) -> OutlineLists {
    let id = |key: &str| match meta.get(key) {
        Some(loro::ValueOrContainer::Container(container)) => Some(container.id()),
        _ => None,
    };
    (
        id(crate::path_codec::KEY_ANCHORS),
        id(crate::subpath_codec::KEY_EXTRA_SUBPATHS),
    )
}

/// The decoded paths of the last read and the version they belong to.
#[derive(Debug)]
struct Held {
    at: Frontiers,
    paths: HashMap<TreeID, Kept>,
}

/// The path data kept across reads of one document.
#[derive(Debug, Default)]
pub(crate) struct PathReadCache {
    held: RefCell<Option<Held>>,
}

/// One read's use of the cache: what it may reuse, and what it decoded or reused for the next.
pub(crate) struct PathReads {
    /// The version the read runs at; `None` while a transaction is open: nothing is reused or
    /// kept, so a read never commits the transaction it runs inside.
    at: Option<Frontiers>,
    kept: HashMap<TreeID, Kept>,
    used: HashMap<TreeID, Kept>,
}

impl PathReadCache {
    /// Starts a read of `doc`: the paths kept from the last read whose containers no operation
    /// since has touched.
    pub(crate) fn begin(&self, doc: &LoroDoc, objects: &ContainerID) -> PathReads {
        if doc.get_pending_txn_len() > 0 {
            return PathReads {
                at: None,
                kept: HashMap::new(),
                used: HashMap::new(),
            };
        }
        let at = doc.state_frontiers();
        let kept = self
            .held
            .borrow_mut()
            .take()
            .and_then(|held| unchanged_since(doc, objects, held, &at))
            .unwrap_or_default();
        PathReads {
            at: Some(at),
            kept,
            used: HashMap::new(),
        }
    }

    /// The snapshot of the path leaf `leaf` as the last read decoded it, when the document is
    /// still at that read's version and no transaction is open: [`crate::Document::object`] then
    /// reads it without decoding (the release of a move checks its sources this way, ADR s5nn
    /// slice plan, commit 3). `None` when that cannot be told.
    #[allow(clippy::option_option)] // A kept leaf may be a damaged path.
    pub(crate) fn current(&self, doc: &LoroDoc, leaf: TreeID) -> Option<Option<PathSnapshot>> {
        if doc.get_pending_txn_len() > 0 {
            return None;
        }
        let held = self.held.borrow();
        let held = held.as_ref()?;
        if held.at != doc.state_frontiers() {
            return None;
        }
        held.paths.get(&leaf)?.path.clone()
    }

    /// Ends a read: what it used is kept for the next, if the document is still at the version
    /// the read began at.
    pub(crate) fn finish(&self, doc: &LoroDoc, reads: PathReads) {
        if let Some(at) = reads.at
            && doc.state_frontiers() == at
        {
            *self.held.borrow_mut() = Some(Held {
                at,
                paths: reads.used,
            });
        }
    }
}

impl PathReads {
    /// The data of the path leaf `leaf` (node `id`): reused when it is kept, placed again from
    /// its kept outlines when only its meta map was written, else decoded by `decode`.
    pub(crate) fn path(
        &mut self,
        (leaf, id): (TreeID, NodeId),
        meta: &LoroMap,
        decode: impl FnOnce(&LoroMap) -> LocalOutlines,
    ) -> Option<PathSnapshot> {
        let lists = outline_lists(meta);
        let mut kept = match self.kept.remove(&leaf) {
            Some(kept) if kept.lists == lists => kept,
            _ => Kept {
                outlines: decode(meta),
                lists,
                path: None,
            },
        };
        let path = kept
            .path
            .get_or_insert_with(|| path_from_outlines(id, meta, &kept.outlines))
            .clone();
        if self.at.is_some() {
            self.used.insert(leaf, kept);
        }
        path
    }
}

/// `held` without the paths whose containers an operation between its version and `now` wrote,
/// or `None` when that cannot be told (the document went back, as a checkout does, or a written
/// container cannot be placed).
fn unchanged_since(
    doc: &LoroDoc,
    objects: &ContainerID,
    held: Held,
    now: &Frontiers,
) -> Option<HashMap<TreeID, Kept>> {
    let Held { at, mut paths } = held;
    if at == *now {
        return Some(paths);
    }
    let spans = doc.try_find_id_spans_between(&at, now).ok()?;
    if !spans.retreat.is_empty() {
        return None;
    }
    let mut written = Vec::new();
    for (peer, span) in &spans.forward {
        let len = usize::try_from(span.end - span.start).ok()?;
        written.extend(doc.get_changed_containers_in(ID::new(*peer, span.start), len));
    }
    // Placing a written container at its node costs about what decoding one anchor map costs
    // (0.8 and 0.9 µs, `docs/guides/editor-performance.md`, "Selecting texts and grouping
    // them"), and each placed anchor of a changed path is then decoded as well. So when the
    // commit wrote more than half of the containers the kept paths were decoded from, placing
    // them costs more than decoding every path afresh, which is what is done then.
    if written.len() * 2 > containers_of(&paths) {
        return None;
    }
    let mut placed = Vec::new();
    for container in written {
        // The tree's own operations move, create and delete nodes: no node's data.
        if container == *objects {
            continue;
        }
        match owner_of(doc, objects, &container)? {
            Owner::Node(node) => {
                paths.remove(&node);
            }
            Owner::Meta(node) => placed.push(node),
            Owner::Outside => {}
        }
    }
    for node in placed {
        if let Some(kept) = paths.get_mut(&node) {
            kept.path = None;
        }
    }
    Some(paths)
}

/// How many containers the kept paths were decoded from: each path's meta map and anchor maps.
fn containers_of(paths: &HashMap<TreeID, Kept>) -> usize {
    paths
        .values()
        .map(|kept| 1 + kept.outlines.anchor_count())
        .sum()
}

/// Where a written container lies.
enum Owner {
    /// The meta map of this node of the objects tree.
    Meta(TreeID),
    /// Below the meta map of this node of the objects tree.
    Node(TreeID),
    /// Outside the objects tree (manufacturings, the root map).
    Outside,
}

/// Where `container` lies, or `None` when it cannot be placed. A path from the root names each
/// container with its place in its parent; a node's meta map is placed by the node.
fn owner_of(doc: &LoroDoc, objects: &ContainerID, container: &ContainerID) -> Option<Owner> {
    let path = doc.get_path_to_container(container)?;
    let root = path.first().map(|(root, _)| root)?;
    if root != objects {
        return Some(Owner::Outside);
    }
    let at = path
        .iter()
        .position(|(_, index)| matches!(index, Index::Node(_)))?;
    let Index::Node(node) = path[at].1 else {
        return None;
    };
    // The meta map is placed by its node: nothing follows the node in its path.
    Some(if at + 1 == path.len() {
        Owner::Meta(node)
    } else {
        Owner::Node(node)
    })
}

#[cfg(test)]
#[path = "path_read_cache_tests.rs"]
mod tests;
