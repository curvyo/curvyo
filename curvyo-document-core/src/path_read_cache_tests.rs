//! Every read of the nodes through the kept paths equals a read of a copy that never read
//! (`specs/0176-performance-interaction` criterion 6), after each kind of commit.

use loro::{ContainerTrait, LoroTree, ValueOrContainer};

use super::{Owner, owner_of};
use crate::document::{Document, OBJECTS_TREE};
use crate::path_codec::anchors_container;
use crate::{AnchorId, NewAnchor, NodeId, NodeRead, Point, Vec2};

fn ring(d: &Document, first: u64, x: f64) -> NodeId {
    let anchors: Vec<_> = (0..6)
        .map(|n| {
            let angle = std::f64::consts::TAU * f64::from(u32::try_from(n).unwrap()) / 6.0;
            NewAnchor::corner(
                AnchorId::new(d.loro().peer_id(), first + n),
                Point::new(x + libm::cos(angle), libm::sin(angle)),
            )
        })
        .collect();
    d.create_path(&anchors, true)
}

/// The nodes as a document that has never read reads them.
fn fresh(d: &Document) -> Vec<NodeRead> {
    let copy = Document::from_loro_snapshot(99, &d.export_loro_snapshot().unwrap()).unwrap();
    copy.read_nodes()
}

#[track_caller]
fn assert_fresh(d: &Document, after: &str) {
    assert_eq!(d.read_nodes(), fresh(d), "the read after {after}");
}

fn last_step(d: &Document) -> crate::StepRef {
    d.own_steps().last().unwrap().step
}

#[test]
fn a_read_after_each_kind_of_commit_equals_a_fresh_read() {
    let d = Document::new(1);
    let ids: Vec<NodeId> = (0..5u32)
        .map(|n| ring(&d, u64::from(n) * 10, f64::from(n) * 5.0))
        .collect();
    assert_fresh(&d, "the paths were drawn");
    let group = d.group_objects(&ids[1..4]).unwrap();
    assert_fresh(&d, "Group");
    d.translate_objects(&[ids[0]], Vec2::new(3.0, 1.0)).unwrap();
    assert_fresh(&d, "a move");
    d.move_anchors(&[(ids[4], AnchorId::new(1, 40), Point::new(9.0, 9.0))])
        .unwrap();
    assert_fresh(&d, "an anchor edit");
    let moved = last_step(&d);
    d.undo_step(moved).unwrap();
    assert_fresh(&d, "Undo");
    d.redo_step(moved).unwrap();
    assert_fresh(&d, "Redo");
    d.ungroup(&[group]).unwrap();
    assert_fresh(&d, "Ungroup");
    d.delete_objects(&[ids[2]]).unwrap();
    assert_fresh(&d, "a delete");
    d.undo_step(last_step(&d)).unwrap();
    assert_fresh(&d, "the undo of a delete");
    let layer = d.new_layer(None);
    d.rename_node(layer, "Cut").unwrap();
    assert_fresh(&d, "a new layer");
}

#[test]
fn a_read_after_a_merge_equals_a_fresh_read() {
    let a = Document::new(1);
    let ids: Vec<NodeId> = (0..3u32)
        .map(|n| ring(&a, u64::from(n) * 10, f64::from(n) * 5.0))
        .collect();
    let b = Document::from_loro_snapshot(2, &a.export_loro_snapshot().unwrap()).unwrap();
    let _ = a.read_nodes();
    let _ = b.read_nodes();
    b.translate_objects(&[ids[1]], Vec2::new(0.0, 4.0)).unwrap();
    a.translate_objects(&[ids[2]], Vec2::new(4.0, 0.0)).unwrap();
    let _ = a.read_nodes();
    a.loro().import(&b.export_loro_snapshot().unwrap()).unwrap();
    assert_fresh(&a, "a merge of a remote move");
}

#[test]
fn a_read_inside_an_open_transaction_commits_nothing_and_keeps_nothing() {
    let d = Document::new(1);
    let id = ring(&d, 0, 0.0);
    let _ = d.read_nodes();
    let tree: LoroTree = d.loro().get_tree(OBJECTS_TREE);
    let meta = tree.get_meta(crate::paths::tree_id_of(id)).unwrap();
    meta.insert("closed", false).unwrap();
    assert!(d.loro().get_pending_txn_len() > 0);
    let inside = d.read_nodes();
    assert!(
        d.loro().get_pending_txn_len() > 0,
        "the read did not commit"
    );
    d.loro().commit();
    assert_eq!(inside, fresh(&d), "the read inside the transaction");
    assert_fresh(&d, "the transaction's commit");
}

/// A write to a path's own meta map is placed as its meta map, one to an anchor map below it at
/// the path's node; the tree's own operations are not placed at any node.
#[test]
fn a_written_container_is_placed_at_its_node() {
    let d = Document::new(1);
    let id = ring(&d, 0, 0.0);
    let tree = d.loro().get_tree(OBJECTS_TREE);
    let node = crate::paths::tree_id_of(id);
    let meta = tree.get_meta(node).unwrap();
    let anchors = anchors_container(&meta);
    let Some(ValueOrContainer::Container(anchor)) = anchors.get(0) else {
        panic!("an anchor map")
    };
    assert!(matches!(
        owner_of(d.loro(), &tree.id(), &meta.id()),
        Some(Owner::Meta(n)) if n == node
    ));
    assert!(matches!(
        owner_of(d.loro(), &tree.id(), &anchor.id()),
        Some(Owner::Node(n)) if n == node
    ));
    let root = d.loro().get_map(crate::document::ROOT_MAP);
    assert!(matches!(
        owner_of(d.loro(), &tree.id(), &root.id()),
        Some(Owner::Outside)
    ));
}

/// How many paths `read` decodes.
fn decoded(d: &Document) -> usize {
    let before = crate::object_read::path_reads();
    let _ = d.read_nodes();
    crate::object_read::path_reads() - before
}

/// A commit that moves nodes between parents decodes no path again; a move of one path decodes
/// that path alone; a write outside the objects tree decodes none.
#[test]
fn a_read_decodes_only_the_paths_a_commit_wrote() {
    let d = Document::new(1);
    let ids: Vec<NodeId> = (0..5u32)
        .map(|n| ring(&d, u64::from(n) * 10, f64::from(n) * 5.0))
        .collect();
    assert_eq!(decoded(&d), 5);
    assert_eq!(decoded(&d), 0, "a read at the same version");
    let group = d.group_objects(&ids[..4]).unwrap();
    assert_eq!(decoded(&d), 0, "Group");
    d.translate_objects(&[ids[4]], Vec2::new(1.0, 0.0)).unwrap();
    assert_eq!(
        decoded(&d),
        0,
        "a move writes only the placement (ADR s5nn Decision 8)"
    );
    assert_fresh(&d, "a move of one path");
    let node = d.path(ids[4]).unwrap().anchors[0];
    d.move_anchors(&[(ids[4], node.id, Point::new(9.0, 9.0))])
        .unwrap();
    assert_eq!(decoded(&d), 1, "a node drag of one path");
    d.ungroup(&[group]).unwrap();
    assert_eq!(decoded(&d), 0, "Ungroup");
    d.undo_step(last_step(&d)).unwrap();
    assert_eq!(decoded(&d), 0, "the undo of Ungroup");
    assert_fresh(&d, "the undo of Ungroup");
}

/// A commit that wrote more than half the containers the kept paths were decoded from (here every
/// node of 3 of 5 paths) decodes every path afresh instead of placing each written container, and
/// the read still equals a fresh one.
#[test]
fn a_commit_that_wrote_most_containers_decodes_every_path() {
    let d = Document::new(1);
    let ids: Vec<NodeId> = (0..5u32)
        .map(|n| ring(&d, u64::from(n) * 10, f64::from(n) * 5.0))
        .collect();
    assert_eq!(decoded(&d), 5);
    // Every anchor of 3 paths: a move writes one placement since format 105 (ADR s5nn).
    let moves: Vec<_> = ids[..3]
        .iter()
        .flat_map(|&id| {
            d.path(id)
                .unwrap()
                .all_anchors()
                .map(|a| (id, a.id, a.point.translated(Vec2::new(1.0, 0.0))))
                .collect::<Vec<_>>()
        })
        .collect();
    d.move_anchors(&moves).unwrap();
    assert_eq!(decoded(&d), 5, "every path, not the 3 edited");
    assert_fresh(&d, "a node drag over most paths");
    d.translate_objects(&ids, Vec2::new(0.0, 2.0)).unwrap();
    assert_eq!(decoded(&d), 0, "a move keeps every decoded outline");
    assert_fresh(&d, "a move of every path");
    let node = d.path(ids[0]).unwrap().anchors[0];
    d.move_anchors(&[(ids[0], node.id, Point::new(9.0, 9.0))])
        .unwrap();
    assert_eq!(
        decoded(&d),
        1,
        "after the fallback the paths are kept again"
    );
}

/// `Document::object` reads a path the last read decoded without decoding it again, and never
/// a kept one after a commit that the cache has not seen yet.
#[test]
fn object_takes_the_kept_path_only_at_its_version() {
    let d = Document::new(1);
    let id = ring(&d, 0, 0.0);
    let _ = d.read_nodes();
    let fresh_object = || {
        let tree = d.loro().get_tree(OBJECTS_TREE);
        crate::shapes::object_in(&tree, id)
    };
    assert_eq!(d.object(id), fresh_object(), "at the read's version");
    d.translate_objects(&[id], Vec2::new(3.0, 0.0)).unwrap();
    assert_eq!(d.object(id), fresh_object(), "after a commit not read yet");
    let _ = d.read_nodes();
    assert_eq!(d.object(id), fresh_object(), "after the next read");
}

/// A write of the meta map alone that removes a path's further outlines decodes it afresh: the
/// kept outlines were decoded from the list that went.
#[test]
fn removing_the_further_outlines_alone_decodes_the_path_afresh() {
    let d = Document::new(1);
    let a = ring(&d, 0, 0.0);
    let b = ring(&d, 10, 5.0);
    let outline = |id: NodeId| {
        let path = d.path(id).unwrap();
        let anchors: Vec<NewAnchor> = path
            .anchors
            .iter()
            .map(|n| NewAnchor::corner(n.id, n.point))
            .collect();
        (anchors, true)
    };
    let compound = d
        .replace_with_path(&[a, b], a, &[outline(a), outline(b)], "combine_paths")
        .unwrap();
    let _ = d.read_nodes();
    let meta = d
        .loro()
        .get_tree(OBJECTS_TREE)
        .get_meta(crate::paths::tree_id_of(compound))
        .unwrap();
    meta.delete(crate::subpath_codec::KEY_EXTRA_SUBPATHS)
        .unwrap();
    d.loro().commit();
    assert_fresh(&d, "the further outlines removed");
}
