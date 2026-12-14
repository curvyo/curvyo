//! Which objects a step touched, derived from its operations and never stored (ADR 0014 §5).
//!
//! Tree operations name their target directly. Every other operation names a container, which maps
//! to an object through the chain of containers up to an object's meta map. The chain comes from
//! the container-creating operations of the log, so it also resolves the nested containers of
//! deleted objects, which `get_path_to_container` cannot.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use loro::{
    ContainerID, ContainerType, JsonChange, JsonListOp, JsonMapOp, JsonMovableListOp,
    JsonOpContent, JsonTreeOp, LoroDoc, LoroValue, TreeID, VersionVector,
};

use crate::document::{OBJECTS_TREE, ROOT_MAP};

/// What a container belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Owner {
    /// The document root map.
    Root,
    /// An object's tree node.
    Node(TreeID),
}

/// The objects one step created, deleted, moved or changed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Touched {
    pub(crate) created: Vec<TreeID>,
    pub(crate) deleted: Vec<TreeID>,
    pub(crate) moved: Vec<TreeID>,
    pub(crate) changed: Vec<TreeID>,
    /// The step wrote a root register (size, unit).
    pub(crate) root: bool,
    /// For a node the step only changed, the keys of its meta map the step's operations wrote;
    /// every other key is equal before and after the step. A node not listed is read whole.
    pub(crate) keys: BTreeMap<TreeID, BTreeSet<String>>,
}

impl Touched {
    /// The same step cut to one object: what an object undo of a Change, Create or Delete step
    /// restores.
    pub(crate) fn only(&self, object: TreeID) -> Self {
        let keep = |nodes: &[TreeID]| nodes.iter().copied().filter(|n| *n == object).collect();
        Self {
            created: keep(&self.created),
            deleted: keep(&self.deleted),
            moved: keep(&self.moved),
            changed: keep(&self.changed),
            root: false,
            keys: self
                .keys
                .iter()
                .filter(|(node, _)| **node == object)
                .map(|(node, keys)| (*node, keys.clone()))
                .collect(),
        }
    }

    /// Whether the step only created objects: nothing it touched existed before it. Revivals (an
    /// object undo bringing a node back) are recorded in `moved`, never in `created`, so a step
    /// that revived a node is not `only_created`.
    pub(crate) fn only_created(&self) -> bool {
        self.deleted.is_empty() && self.moved.is_empty() && self.changed.is_empty() && !self.root
    }

    /// Every touched object, created ones first.
    pub(crate) fn nodes(&self) -> impl Iterator<Item = TreeID> + '_ {
        self.created
            .iter()
            .chain(&self.deleted)
            .chain(&self.moved)
            .chain(&self.changed)
            .copied()
    }
}

/// Where an operation's container lies under the meta map of the object it belongs to.
enum Place {
    /// It is the meta map itself.
    Meta,
    /// It lies in the chain under this container, which the meta map holds.
    Below(ContainerID),
    /// The chain is not known (the live document was asked for the object).
    Unknown,
}

impl Place {
    fn of(below: Option<ContainerID>) -> Self {
        below.map_or(Self::Meta, Self::Below)
    }
}

/// The child-to-parent chain of every container created in the log so far.
#[derive(Debug, Default)]
pub(crate) struct ContainerIndex {
    parents: HashMap<ContainerID, ContainerID>,
    /// The key under which a container was inserted into its parent map.
    keys: HashMap<ContainerID, String>,
    indexed: VersionVector,
}

impl ContainerIndex {
    /// Reads the changes committed since the last call into the index.
    pub(crate) fn extend(&mut self, doc: &LoroDoc) {
        let end = doc.oplog_vv();
        if end == self.indexed {
            return;
        }
        // An unreadable range stays unindexed (`indexed` is not advanced), so a later call retries it.
        let Ok(updates) = doc.export_json_updates_without_peer_compression(&self.indexed, &end)
        else {
            return;
        };
        for change in &updates.changes {
            for op in &change.ops {
                self.note(&op.container, &op.content);
            }
        }
        self.indexed = end;
    }

    fn note(&mut self, parent: &ContainerID, content: &JsonOpContent) {
        if let JsonOpContent::Map(JsonMapOp::Insert {
            key,
            value: LoroValue::Container(id),
        }) = content
        {
            self.keys.insert(id.clone(), key.clone());
        }
        let mut child = |value: &LoroValue| {
            if let LoroValue::Container(id) = value {
                self.parents.insert(id.clone(), parent.clone());
            }
        };
        match content {
            JsonOpContent::Map(JsonMapOp::Insert { value, .. })
            | JsonOpContent::MovableList(JsonMovableListOp::Set { value, .. }) => child(value),
            JsonOpContent::List(JsonListOp::Insert { value, .. })
            | JsonOpContent::MovableList(JsonMovableListOp::Insert { value, .. }) => {
                value.iter().for_each(child);
            }
            _ => {}
        }
    }

    /// The object a container belongs to, following the chain up to a meta map or the root map.
    pub(crate) fn owner(&self, doc: &LoroDoc, container: &ContainerID) -> Option<Owner> {
        self.owner_and_child(doc, container).0
    }

    /// The object a container belongs to and where `container` lies under its meta map.
    fn owner_and_child(&self, doc: &LoroDoc, container: &ContainerID) -> (Option<Owner>, Place) {
        let mut current = container.clone();
        let mut below: Option<ContainerID> = None;
        for _ in 0..64 {
            match &current {
                ContainerID::Root {
                    name,
                    container_type: ContainerType::Map,
                } if name.as_str() == ROOT_MAP => return (Some(Owner::Root), Place::of(below)),
                ContainerID::Normal {
                    peer,
                    counter,
                    container_type: ContainerType::Map,
                } => {
                    let id = TreeID::new(*peer, *counter);
                    if doc.get_tree(OBJECTS_TREE).contains(id) {
                        return (Some(Owner::Node(id)), Place::of(below));
                    }
                }
                _ => {}
            }
            match self.parents.get(&current) {
                Some(parent) => {
                    below = Some(std::mem::replace(&mut current, parent.clone()));
                }
                None => break,
            }
        }
        (Self::owner_by_path(doc, container), Place::Unknown)
    }

    /// The key of the object's meta map that the operation `content` wrote, from where its
    /// container lies (`Self::owner_and_child`): the map operation's own key on the meta map, or
    /// the key that holds the container chain below it. `None` when it cannot be told.
    fn meta_key(&self, place: &Place, content: &JsonOpContent) -> Option<String> {
        match place {
            Place::Below(child) => self.keys.get(child).cloned(),
            Place::Meta => match content {
                JsonOpContent::Map(JsonMapOp::Insert { key, .. } | JsonMapOp::Delete { key }) => {
                    Some(key.clone())
                }
                _ => None,
            },
            Place::Unknown => None,
        }
    }

    /// A container the chain does not know (created before a wipe): ask the live document.
    fn owner_by_path(doc: &LoroDoc, container: &ContainerID) -> Option<Owner> {
        let path = doc.get_path_to_container(container)?;
        path.iter().find_map(|(_, index)| match index {
            loro::Index::Node(id) => Some(Owner::Node(*id)),
            _ => None,
        })
    }

    /// The touched objects of the given changes of one step.
    pub(crate) fn touched(&self, doc: &LoroDoc, changes: &[JsonChange]) -> Touched {
        self.collect(doc, changes, true)
    }

    /// Every object the changes touched, unfiltered: an object created and deleted within them is
    /// in both sets (applying a version, `specs/0042-history-branches` criterion 10).
    pub(crate) fn touched_all(&self, doc: &LoroDoc, changes: &[JsonChange]) -> Touched {
        self.collect(doc, changes, false)
    }

    fn collect(&self, doc: &LoroDoc, changes: &[JsonChange], filtered: bool) -> Touched {
        let mut created_ids = BTreeSet::new();
        let mut deleted_ids = BTreeSet::new();
        let mut moved_ids = BTreeSet::new();
        let mut changed_ids = BTreeSet::new();
        let mut root = false;
        // The meta keys each changed node's operations wrote; `None` once one cannot be told.
        let mut keys: HashMap<TreeID, Option<BTreeSet<String>>> = HashMap::new();
        let mut order: Vec<TreeID> = Vec::new();
        let mut noted: HashSet<TreeID> = HashSet::new();
        let mut note = |id: TreeID, order: &mut Vec<TreeID>| {
            if noted.insert(id) {
                order.push(id);
            }
        };
        for op in changes.iter().flat_map(|change| &change.ops) {
            match &op.content {
                JsonOpContent::Tree(tree_op) => match tree_op {
                    JsonTreeOp::Create { target, .. } => {
                        note(*target, &mut order);
                        created_ids.insert(*target);
                    }
                    JsonTreeOp::Move { target, .. } => {
                        note(*target, &mut order);
                        moved_ids.insert(*target);
                    }
                    JsonTreeOp::Delete { target } => {
                        note(*target, &mut order);
                        deleted_ids.insert(*target);
                    }
                },
                _ => match self.owner_and_child(doc, &op.container) {
                    (Some(Owner::Root), _) => root = true,
                    (Some(Owner::Node(id)), place) => {
                        note(id, &mut order);
                        changed_ids.insert(id);
                        let key = self.meta_key(&place, &op.content);
                        let entry = keys.entry(id).or_insert_with(|| Some(BTreeSet::new()));
                        match (entry.as_mut(), key) {
                            (Some(set), Some(key)) => {
                                set.insert(key);
                            }
                            _ => *entry = None,
                        }
                    }
                    (None, _) => {}
                },
            }
        }
        if !filtered {
            // Every object any operation touched, in each set it was touched in: applying a
            // version needs them all, also one created and then deleted since (`0042`).
            let all = |set: &BTreeSet<TreeID>| -> Vec<TreeID> {
                order
                    .iter()
                    .copied()
                    .filter(|id| set.contains(id))
                    .collect()
            };
            return Touched {
                created: all(&created_ids),
                deleted: all(&deleted_ids),
                moved: all(&moved_ids),
                changed: all(&changed_ids),
                root,
                keys: BTreeMap::new(),
            };
        }
        // A created object is not also "moved" (its placement) or "changed" (its first values);
        // a deleted one is not "changed".
        let pick = |set: &BTreeSet<TreeID>, skip: &[&BTreeSet<TreeID>]| -> Vec<TreeID> {
            order
                .iter()
                .copied()
                .filter(|id| set.contains(id) && skip.iter().all(|other| !other.contains(id)))
                .collect()
        };
        // Only a node that was neither created, deleted nor moved is read by its keys.
        let keys = keys
            .into_iter()
            .filter(|(id, _)| {
                !created_ids.contains(id) && !deleted_ids.contains(id) && !moved_ids.contains(id)
            })
            .filter_map(|(id, keys)| Some((id, keys?)))
            .collect();
        Touched {
            created: pick(&created_ids, &[&deleted_ids]),
            deleted: pick(&deleted_ids, &[&created_ids]),
            moved: pick(&moved_ids, &[&created_ids, &deleted_ids]),
            changed: pick(&changed_ids, &[&created_ids, &deleted_ids]),
            root,
            keys,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{AnchorId, Document, NewAnchor, NodeId, Point, Vec2};

    use super::super::step_log::find_step;
    use super::Touched;

    fn path(document: &Document, first: u64) -> NodeId {
        let anchors: Vec<NewAnchor> = (0..4)
            .map(|n| {
                NewAnchor::corner(
                    AnchorId::new(1, first + n),
                    Point::new(f64::from(u32::try_from(n).unwrap()), 0.0),
                )
            })
            .collect();
        document.create_path(&anchors, true)
    }

    fn last_step(document: &Document) -> Touched {
        let step = document.own_steps().last().unwrap().step;
        let log = find_step(document.loro(), step).unwrap();
        document.touched_of(&log)
    }

    #[test]
    fn a_move_names_the_meta_keys_it_wrote_and_not_the_anchors() {
        let document = Document::new(1);
        let id = path(&document, 0);
        document
            .translate_objects(&[id], Vec2::new(5.0, 0.0))
            .unwrap();
        let touched = last_step(&document);
        let node = crate::paths::tree_id_of(id);
        assert_eq!(touched.changed, vec![node]);
        let keys = &touched.keys[&node];
        assert!(!keys.is_empty());
        assert!(
            !keys.contains(crate::path_codec::KEY_ANCHORS),
            "a move writes the placement, not the anchors: {keys:?}"
        );
    }

    #[test]
    fn a_node_edit_names_the_key_that_holds_the_anchors() {
        let document = Document::new(1);
        let id = path(&document, 0);
        let before: std::collections::BTreeSet<String> = document
            .loro()
            .get_tree(crate::document::OBJECTS_TREE)
            .get_meta(crate::paths::tree_id_of(id))
            .unwrap()
            .keys()
            .map(|k| k.to_string())
            .collect();
        document
            .move_anchors(&[(id, AnchorId::new(1, 1), Point::new(1.0, 3.0))])
            .unwrap();
        let touched = last_step(&document);
        let keys = &touched.keys[&crate::paths::tree_id_of(id)];
        assert!(!keys.is_empty());
        assert!(keys.contains(crate::path_codec::KEY_ANCHORS), "{keys:?}");
        assert!(keys.iter().all(|key| before.contains(key)), "{keys:?}");
    }

    #[test]
    fn a_node_whose_container_chain_is_unknown_is_read_whole() {
        let document = Document::new(1);
        let id = path(&document, 0);
        document
            .move_anchors(&[(id, AnchorId::new(1, 1), Point::new(1.0, 3.0))])
            .unwrap();
        let step = document.own_steps().last().unwrap().step;
        let log = find_step(document.loro(), step).unwrap();
        let changes = document.loro().export_json_in_id_span(log.span());
        // An index that never read the log asks the live document for every container, as for
        // a container created before a wipe.
        let touched = super::ContainerIndex::default().touched(document.loro(), &changes);
        let node = crate::paths::tree_id_of(id);
        assert_eq!(touched.changed, vec![node]);
        assert!(!touched.keys.contains_key(&node), "{:?}", touched.keys);
    }

    #[test]
    fn a_created_node_is_read_whole() {
        let document = Document::new(1);
        let _ = path(&document, 0);
        let touched = last_step(&document);
        assert_eq!(touched.created.len(), 1);
        assert!(touched.keys.is_empty());
    }
}
