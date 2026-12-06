//! The repair of the clones whose original a command removes (`specs/0049-linked-clone`
//! criteria 30, 31 and 54, ADR 0015 §5): each is re-pointed to the next original that stays, with
//! the skipped matrices composed, or unlinked into a path when its chain ends at a removed root.

use std::collections::HashSet;

use loro::{LoroTree, TreeID};

use crate::clone_codec::{CloneLink, write_clone_link};
use crate::clone_write::unlink_meta;
use crate::document::Document;
use crate::path_model::{AnchorId, NodeId, PathSnapshot};

impl Document {
    /// The fixes that turn the clones holding own values below a removed (`gone`) or unlinked
    /// node of `fixes` into paths.
    fn value_follower_fixes(&self, gone: &HashSet<NodeId>, fixes: &[Fix]) -> Vec<Fix> {
        let mut changed = gone.clone();
        let mut handled: HashSet<NodeId> = HashSet::new();
        for fix in fixes {
            match fix {
                Fix::Unlink(id, ..) => {
                    changed.insert(*id);
                    handled.insert(*id);
                }
                Fix::Copy(read) => {
                    changed.insert(read.id());
                    handled.insert(read.id());
                }
                Fix::Repoint(id, _) => {
                    handled.insert(*id);
                }
            }
        }
        self.value_followers(&changed, &handled)
            .into_iter()
            .map(|follower| Fix::Unlink(follower.clone, Box::new(follower.path), follower.opacity))
            .collect()
    }
}

/// The next original above `(origin, matrix)` that the removal leaves, the matrix composed over the
/// links skipped, and whether a skipped clone held own sketch values.
fn surviving_original(
    links: &crate::clone_transform::CloneLinks,
    gone: &HashSet<NodeId>,
    all: &crate::clone_read::ObjectRead,
    (origin, matrix): (NodeId, crate::affine::Affine),
) -> (NodeId, crate::affine::Affine, bool) {
    let (mut node, mut composed) = (origin, matrix);
    let mut skipped_values = false;
    for _ in 0..links.len() {
        match links.get(&node) {
            Some(&(next, m)) if gone.contains(&node) => {
                skipped_values |= holds_values(all, node);
                composed = composed.compose(m);
                node = next;
            }
            _ => break,
        }
    }
    (node, composed, skipped_values)
}

/// Whether the clone `node` of `read` holds own sketch values.
fn holds_values(read: &crate::clone_read::ObjectRead, node: NodeId) -> bool {
    matches!(
        read.get(node),
        Some(crate::primitive_model::ObjectSnapshot::Clone(clone)) if clone.chain.own_params
    )
}

/// What one repair did, for the notice of criterion 31.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CloneRepair {
    /// Clones that now follow the next original that stays.
    pub repointed: usize,
    /// Clones that became paths.
    pub unlinked: usize,
}

/// The anchor ids the repair gives an unlinked clone live in their own half of the counter
/// space, `(peer, 2^63 | n)`, which the session's minter (counting up from 0) never reaches.
/// The repair runs inside commands that take no minted ids (Delete, a Boolean, Break apart, an
/// undo), and its counter is never below the peer's operation count, so it never repeats.
const REPAIR_ID_SPACE: u64 = 1 << 63;

/// One decided repair, read before any write.
enum Fix {
    Repoint(NodeId, CloneLink),
    Unlink(NodeId, Box<PathSnapshot>, f64),
    /// A clone of a group, text, image or primitive: a copy of its root (ADR 0045 §5).
    Copy(Box<crate::clone_model::CloneSnapshot>),
}

/// Whether a clone outside `gone` has its original in it.
fn loses_original(
    links: &crate::clone_transform::CloneLinks,
    gone: &HashSet<NodeId>,
    clones: &[NodeId],
) -> bool {
    clones.iter().any(|clone| {
        links
            .get(clone)
            .is_some_and(|(origin, _)| !gone.contains(clone) && gone.contains(origin))
    })
}

impl Document {
    /// Writes the kept outline on every text whose carrier is removed, then repairs, without
    /// committing, every live clone outside `removed` (nodes and everything
    /// under them) whose original is in it. Call it before the nodes are deleted, in the commit
    /// that deletes them: it reads the state before the command. Records the counts for
    /// [`Document::take_clone_repair`].
    pub(crate) fn repair_clones_of_removed(&self, tree: &LoroTree, removed: &[TreeID]) {
        // The texts on a removed carrier keep its outline (`specs/0080-text-on-path` criterion 25).
        self.keep_carriers_of_removed(tree, removed);
        // The text clones of a removed source become texts (`specs/0080-text-on-path` criterion
        // 41).
        self.unlink_text_clones_of_removed(tree, removed);
        let links = self.clone_links();
        if links.is_empty() {
            return;
        }
        let mut gone: HashSet<NodeId> = HashSet::new();
        for &node in removed {
            gone.insert(NodeId::from_parts(node.peer, node.counter));
            for leaf in crate::group_tree::leaves_under(tree, Some(node)) {
                gone.insert(NodeId::from_parts(leaf.peer, leaf.counter));
            }
        }
        let mut fixes = Vec::new();
        let mut unlinked: Vec<TreeID> = Vec::new();
        let clones = self.object_ids();
        // Reading every object is the cost of a large project's undo: only a clone whose
        // original is removed needs it.
        let all = loses_original(&links, &gone, &clones).then(|| self.read_objects());
        for clone in clones {
            let Some(&(origin, matrix)) = links.get(&clone) else {
                continue;
            };
            if gone.contains(&clone) || !gone.contains(&origin) {
                continue;
            }
            // invariant: this clone is one of those `repaired` found, so the read was made.
            let Some(all) = all.as_ref() else {
                continue;
            };
            let (node, composed, skipped_values) =
                surviving_original(&links, &gone, all, (origin, matrix));
            if !gone.contains(&node) && skipped_values {
                // The removed clone gave this one values it would lose (`0099` A6).
                if let Some(read) = self.read_clone(clone) {
                    unlinked.push(crate::paths::tree_id_of(clone));
                    let opacity = crate::clone_write::source_opacity(tree, &read);
                    fixes.push(Fix::Unlink(clone, read.resolved, opacity));
                }
            } else if !gone.contains(&node) {
                fixes.push(Fix::Repoint(
                    clone,
                    CloneLink {
                        origin: node,
                        matrix: composed,
                    },
                ));
            } else if !links.contains_key(&node)
                && let Some(read) = self.read_clone(clone)
            {
                unlinked.push(crate::paths::tree_id_of(clone));
                if self.unlinks_as_copy(&read) {
                    fixes.push(Fix::Copy(Box::new(read)));
                } else {
                    let opacity = crate::clone_write::source_opacity(tree, &read);
                    fixes.push(Fix::Unlink(clone, read.resolved, opacity));
                }
            }
        }
        // A clone that holds own values below a removed or unlinked node becomes a path too, from
        // what it draws now, deepest first (`0099` A6).
        for fix in self.value_follower_fixes(&gone, &fixes) {
            if let Fix::Unlink(id, ..) = &fix {
                unlinked.push(crate::paths::tree_id_of(*id));
            }
            fixes.push(fix);
        }
        // A clone that stops being a clone (unlinked or copied) loses its members' keys in the
        // same step; its own key keeps its node id (ADR 0046 §2 (c)).
        self.remove_member_keys_of_clones(&unlinked);
        let copies = self.style_copies(&gone, &fixes);
        let mut repair = self.clone_repair.get();
        for (clone, style, opacity) in copies {
            if let Some(meta) = meta_of(tree, clone) {
                crate::clone_overrides::write_own_style(&meta, &style, opacity);
            }
        }
        for (clone, source) in self.adjustment_copies(&gone, &fixes) {
            if let (Some(meta), Some(source)) = (meta_of(tree, clone), meta_of(tree, source)) {
                crate::image_adjust_commands::own_copy(&meta, &source);
            }
        }
        for fix in fixes {
            match fix {
                Fix::Repoint(clone, link) => {
                    if let Some(meta) = meta_of(tree, clone) {
                        write_clone_link(&meta, link);
                        repair.repointed += 1;
                    }
                }
                Fix::Copy(read) => {
                    if self.unlink_as_copy_uncommitted(&read).is_ok() {
                        repair.unlinked += 1;
                    }
                }
                Fix::Unlink(clone, mut path, opacity) => {
                    let ids = self.repair_anchor_ids(path.all_anchors().count());
                    for (anchor, id) in path.all_anchors_mut().zip(ids) {
                        anchor.id = id;
                    }
                    if let Some(meta) = meta_of(tree, clone) {
                        unlink_meta(&meta, &path, opacity);
                        repair.unlinked += 1;
                    }
                }
            }
        }
        self.clone_repair.set(repair);
    }

    /// The clones that stay clones, have no own style and lose their style source to the removal,
    /// with the style and `opacity` register they show: they get them as their own, so their look
    /// does not change (ADR 0016 §4, `specs/0057-clone-overrides` criterion 31 (b)).
    fn style_copies(
        &self,
        gone: &HashSet<NodeId>,
        fixes: &[Fix],
    ) -> Vec<(NodeId, crate::style_model::Style, f64)> {
        let unlinked: HashSet<NodeId> = fixes
            .iter()
            .filter_map(|fix| match fix {
                Fix::Unlink(id, ..) => Some(*id),
                Fix::Copy(read) => Some(read.id()),
                Fix::Repoint(..) => None,
            })
            .collect();
        let tree = self.loro().get_tree(crate::document::OBJECTS_TREE);
        let read = self.read_objects();
        read.objects
            .iter()
            .filter_map(|object| match object {
                crate::primitive_model::ObjectSnapshot::Clone(clone)
                    if !clone.is_picture()
                        && !clone.chain.own_style
                        && gone.contains(&clone.chain.style_source)
                        && !gone.contains(&clone.id())
                        && !unlinked.contains(&clone.id()) =>
                {
                    let opacity = crate::clone_write::source_opacity(&tree, clone);
                    Some((clone.id(), clone.resolved.style.clone(), opacity))
                }
                _ => None,
            })
            .collect()
    }

    /// The clones of an image that stay clones, follow their original's adjustments and lose
    /// their adjustment source to the removal, each with that source: they get a copy of what
    /// they showed as their own (ADR 0072 §2, as ADR 0016 §4 for the style).
    fn adjustment_copies(&self, gone: &HashSet<NodeId>, fixes: &[Fix]) -> Vec<(NodeId, NodeId)> {
        let unlinked: HashSet<NodeId> = fixes
            .iter()
            .filter_map(|fix| match fix {
                Fix::Unlink(id, ..) => Some(*id),
                Fix::Copy(read) => Some(read.id()),
                Fix::Repoint(..) => None,
            })
            .collect();
        self.read_objects()
            .objects
            .iter()
            .filter_map(|object| match object {
                crate::primitive_model::ObjectSnapshot::Clone(clone)
                    if !clone.chain.own_adjustments
                        && clone.chain.adjust_source != clone.chain.root
                        && gone.contains(&clone.chain.adjust_source)
                        && !gone.contains(&clone.id())
                        && !unlinked.contains(&clone.id()) =>
                {
                    Some((clone.id(), clone.chain.adjust_source))
                }
                _ => None,
            })
            .collect()
    }

    /// What the clone repairs since the last call did, and resets the count: the session reads it
    /// after a command that removes objects, for its notice ("2 clones became paths.").
    pub fn take_clone_repair(&self) -> CloneRepair {
        self.clone_repair.take()
    }

    /// `count` fresh anchor ids for unlinked clones (see [`REPAIR_ID_SPACE`]).
    pub(crate) fn repair_anchor_ids(&self, count: usize) -> Vec<AnchorId> {
        let peer = self.loro().peer_id();
        let ops = self
            .loro()
            .oplog_vv()
            .get(&peer)
            .copied()
            .map_or(0, |n| u64::try_from(n).unwrap_or(0));
        let base = ops.max(self.repair_ids.get());
        let count = count as u64;
        self.repair_ids.set(base + count);
        (base..base + count)
            .map(|n| AnchorId::new(peer, REPAIR_ID_SPACE | n))
            .collect()
    }
}

fn meta_of(tree: &LoroTree, id: NodeId) -> Option<loro::LoroMap> {
    tree.get_meta(TreeID::new(id.peer, id.counter)).ok()
}
