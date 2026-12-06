//! Ctrl+D and the Layers tab's Duplicate copy every object kind in place
//! (`specs/0175-editing-basics` criteria 1, 4, 5): one test per kind, written before Ctrl+D
//! existed because `Document::duplicate_objects` already covers them. Text, text on path and
//! generator objects are proved by `acceptance_0080_tester` (criterion 31, the 5 mm shift) and the
//! document-core duplicate tests; this file adds the kinds that are cheap to build here.

#![allow(clippy::unwrap_used, clippy::too_many_lines, missing_docs)]

use std::collections::HashSet;

use curvyo_document_core::{
    Affine, AnchorId, Document, Length, NewAnchor, NewImage, NodeId, Point, RectBounds, pack,
    unpack,
};
use curvyo_editor_wasm::{KeyInput, Session, Tool};

const TOL: f64 = 0.001;

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

/// A filled rectangle (an unfilled one cannot be clicked inside).
fn rect(d: &Document, x: f64, y: f64) -> NodeId {
    let id = d.create_rect(RectBounds {
        origin: pt(x, y),
        width: Length::from_mm(30.0),
        height: Length::from_mm(30.0),
    });
    fill(d, id);
    id
}

fn fill(d: &Document, id: NodeId) {
    d.edit_style(
        &[id],
        &curvyo_document_core::StyleEdit::FillColor(curvyo_document_core::Color {
            r: 255,
            g: 0,
            b: 0,
        }),
    )
    .unwrap();
}

fn open(d: &Document) -> Session {
    let mut s = Session::open(2, &pack(d, "0.1.0").unwrap()).unwrap();
    s.set_tool(Tool::Select);
    s.resize_viewport(1600.0, 1000.0);
    s
}

fn doc_of(s: &Session) -> Document {
    unpack(99, &s.pack("0.1.0").unwrap()).unwrap()
}

/// Selects everything (the documents here hold one object, group or clone pair).
fn select_all(s: &mut Session) {
    s.key_down(KeyInput {
        key: "a",
        ctrl: true,
        ..KeyInput::default()
    });
    assert!(s.selected_object_count() >= 1, "something is selected");
}

fn triangle(d: &Document, x: f64, first: u64) -> NodeId {
    let anchors = [
        NewAnchor::corner(AnchorId::new(1, first), pt(x, 20.0)),
        NewAnchor::corner(AnchorId::new(1, first + 1), pt(x + 40.0, 20.0)),
        NewAnchor::corner(AnchorId::new(1, first + 2), pt(x + 20.0, 60.0)),
    ];
    let id = d.create_path(&anchors, true);
    fill(d, id);
    id
}

/// The joint box of the leaves under `id`.
fn box_of(d: &Document, id: NodeId) -> (Point, Point) {
    let leaves = if d.is_group(id) {
        d.leaves_of(id)
    } else {
        vec![id]
    };
    let mut lo = pt(f64::INFINITY, f64::INFINITY);
    let mut hi = pt(f64::NEG_INFINITY, f64::NEG_INFINITY);
    for leaf in leaves {
        let (a, b) = curvyo_ui_core::object_outline_bounds(&d.object(leaf).unwrap());
        lo = pt(lo.x.min(a.x), lo.y.min(a.y));
        hi = pt(hi.x.max(b.x), hi.y.max(b.y));
    }
    (lo, hi)
}

fn same_place(a: (Point, Point), b: (Point, Point)) -> bool {
    [
        (a.0.x, b.0.x),
        (a.0.y, b.0.y),
        (a.1.x, b.1.x),
        (a.1.y, b.1.y),
    ]
    .iter()
    .all(|(p, q)| (p - q).abs() < TOL)
}

fn origin_of(d: &Document, id: NodeId) -> Option<NodeId> {
    d.clone_links().get(&id).map(|&(origin, _)| origin)
}

fn commits(s: &Session) -> usize {
    let l = loro::LoroDoc::new();
    l.import(&doc_of(s).export_loro_snapshot().unwrap())
        .unwrap();
    let ids: Vec<loro::ID> = l.oplog_frontiers().iter().collect();
    let mut n = 0;
    l.travel_change_ancestors(&ids, &mut |_| {
        n += 1;
        std::ops::ControlFlow::Continue(())
    })
    .unwrap();
    n
}

/// Selects the object under `at`, duplicates, and returns the new top-level objects with the
/// number of steps the duplicate took. Every copy lies where its source lies.
fn duplicate_selected(s: &mut Session) -> (Vec<NodeId>, Document, usize) {
    let before = doc_of(s);
    let steps = commits(s);
    let _ = s.duplicate_layer_target();
    let after = doc_of(s);
    let old: HashSet<NodeId> = before.object_ids().into_iter().collect();
    let new: Vec<NodeId> = after
        .object_ids()
        .into_iter()
        .filter(|id| !old.contains(id))
        .collect();
    assert!(!new.is_empty(), "the duplicate made copies");
    (new, after, commits(s) - steps)
}

#[test]
fn a_path_is_duplicated_in_place_with_new_ids_in_one_step() {
    let d = Document::new(1);
    let anchors = [
        NewAnchor::corner(AnchorId::new(1, 1), pt(20.0, 20.0)),
        NewAnchor::corner(AnchorId::new(1, 2), pt(60.0, 20.0)),
        NewAnchor::corner(AnchorId::new(1, 3), pt(40.0, 60.0)),
    ];
    let path = d.create_path(&anchors, true);
    fill(&d, path);
    let want = box_of(&d, path);
    let mut s = open(&d);
    select_all(&mut s);
    let (copies, after, steps) = duplicate_selected(&mut s);
    assert_eq!(steps, 1);
    assert!(same_place(box_of(&after, copies[0]), want));
    let ids: HashSet<AnchorId> = after
        .object_ids()
        .into_iter()
        .filter_map(|id| match after.object(id) {
            Some(curvyo_document_core::ObjectSnapshot::Path(p)) => Some(p),
            _ => None,
        })
        .flat_map(|p| p.all_anchors().map(|a| a.id).collect::<Vec<_>>())
        .collect();
    assert_eq!(ids.len(), 6, "every anchor id differs");
}

#[test]
fn a_primitive_is_duplicated_in_place() {
    let d = Document::new(1);
    let id = rect(&d, 20.0, 20.0);
    let want = box_of(&d, id);
    let mut s = open(&d);
    select_all(&mut s);
    let (copies, after, steps) = duplicate_selected(&mut s);
    assert_eq!(steps, 1);
    assert!(same_place(box_of(&after, copies[0]), want));
}

#[test]
fn a_group_is_duplicated_with_its_children_and_nesting() {
    let d = Document::new(1);
    let a = rect(&d, 20.0, 20.0);
    let b = rect(&d, 70.0, 20.0);
    let group = d.group_objects(&[a, b]).unwrap();
    let want = box_of(&d, group);
    let mut s = open(&d);
    select_all(&mut s);
    let (copies, after, steps) = duplicate_selected(&mut s);
    assert_eq!(steps, 1);
    assert_eq!(copies.len(), 2, "both children are copied");
    let parent = after
        .parent_group(copies[0])
        .expect("the copies are grouped");
    assert_eq!(after.parent_group(copies[1]), Some(parent));
    assert_ne!(Some(parent), after.parent_group(a).or(Some(group)));
    assert!(same_place(box_of(&after, parent), want));
}

#[test]
fn an_image_is_duplicated_sharing_its_asset() {
    let png = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../curvyo-image-core/tests/fixtures/images/png_rgba_8.png"),
    )
    .unwrap();
    let d = Document::new(1);
    let id = d
        .add_images(&[NewImage {
            bytes: png.into(),
            placement: Affine::new(40.0, 0.0, 0.0, 40.0, 20.0, 20.0),
            name: "x".into(),
        }])
        .unwrap()[0];
    let want = box_of(&d, id);
    let mut s = open(&d);
    select_all(&mut s);
    let (copies, after, steps) = duplicate_selected(&mut s);
    assert_eq!(steps, 1);
    assert!(same_place(box_of(&after, copies[0]), want));
    let asset = |id| match after.object(id) {
        Some(curvyo_document_core::ObjectSnapshot::Image(i)) => i.asset,
        _ => panic!("not an image"),
    };
    assert_eq!(
        asset(id),
        asset(copies[0]),
        "the asset is shared, not copied"
    );
}

#[test]
fn a_clip_group_is_duplicated_with_its_clip_and_content() {
    let d = Document::new(1);
    let content = rect(&d, 20.0, 20.0);
    let clip = d.create_rect(RectBounds {
        origin: pt(30.0, 30.0),
        width: Length::from_mm(10.0),
        height: Length::from_mm(10.0),
    });
    fill(&d, clip);
    let group = d.set_clip(&[content, clip]).unwrap();
    let want = box_of(&d, group);
    let mut s = open(&d);
    select_all(&mut s);
    let (copies, after, steps) = duplicate_selected(&mut s);
    assert_eq!(steps, 1);
    assert_eq!(copies.len(), 2, "the clipped content and the clip");
    let parent = after
        .parent_group(copies[0])
        .expect("the copies are grouped");
    assert!(after.is_clip_group(parent), "the copy is a clip group");
    assert!(same_place(box_of(&after, parent), want));
}

#[test]
fn a_linked_clone_alone_stays_a_clone_of_the_same_source() {
    let d = Document::new(1);
    let original = triangle(&d, 20.0, 1);
    let clone = d.linked_clone(&[original], &[]).unwrap()[0];
    d.translate_objects(&[clone], curvyo_document_core::Vec2::new(100.0, 0.0))
        .unwrap();
    d.set_node_locked(&[original], true).unwrap();
    let want = box_of(&d, clone);
    let mut s = open(&d);
    select_all(&mut s);
    assert_eq!(
        s.selected_object_count(),
        1,
        "the locked original is not selected"
    );
    let (copies, after, steps) = duplicate_selected(&mut s);
    assert_eq!(steps, 1);
    assert!(same_place(box_of(&after, copies[0]), want));
    assert_eq!(
        origin_of(&after, copies[0]),
        Some(original),
        "the copy is a clone of the same source"
    );
}

#[test]
fn a_linked_clone_with_its_source_follows_the_sources_copy() {
    let d = Document::new(1);
    let original = triangle(&d, 20.0, 1);
    let clone = d.linked_clone(&[original], &[]).unwrap()[0];
    d.translate_objects(&[clone], curvyo_document_core::Vec2::new(100.0, 0.0))
        .unwrap();
    let mut s = open(&d);
    s.key_down(KeyInput {
        key: "a",
        ctrl: true,
        ..KeyInput::default()
    });
    let _ = s.duplicate_layer_target();
    let after = doc_of(&s);
    let old: HashSet<NodeId> = [original, clone].into_iter().collect();
    let new: Vec<NodeId> = after
        .object_ids()
        .into_iter()
        .filter(|id| !old.contains(id))
        .collect();
    assert_eq!(new.len(), 2);
    let clone_copy = new
        .iter()
        .copied()
        .find(|&id| origin_of(&after, id).is_some())
        .unwrap();
    let origin = origin_of(&after, clone_copy).unwrap();
    assert!(
        new.contains(&origin),
        "the clone's copy follows the original's copy"
    );
}
