//! Independent tester tests for `specs/0067-clipping` slice 1 at the document model: Set clip and
//! Release clip, the clip group's structure, refusals, undo and redo, locks, hidden clips, delete,
//! ungroup, duplicate and nesting. Written from `specification.md` before the implementation was
//! read; only public API is used.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::float_cmp)]
#![allow(missing_docs, clippy::doc_markdown, clippy::too_many_lines)]
// Short names for the coordinates and the document in each test, as the repo's other tester files do.
#![allow(clippy::many_single_char_names)]

use curvyo_document_core::{
    Affine, AnchorId, ClipError, CopySource, Document, EllipseFrame, FontKind, FontRef, Length,
    NewAnchor, NodeId, NodeKind, NodeRead, ObjectSnapshot, Point, RELEASE_CLIP_COMMIT_LABEL,
    RectBounds, SET_CLIP_COMMIT_LABEL, StepRef, TextLayoutValues, Vec2,
};

fn doc() -> Document {
    Document::new(7)
}

fn rect(d: &Document, x: f64, y: f64, w: f64, h: f64) -> NodeId {
    d.create_rect(RectBounds {
        origin: Point::new(x, y),
        width: Length::from_mm(w),
        height: Length::from_mm(h),
    })
}

fn circle(d: &Document, cx: f64, cy: f64, r: f64) -> NodeId {
    d.create_ellipse(EllipseFrame {
        center: Point::new(cx, cy),
        rx: Length::from_mm(r),
        ry: Length::from_mm(r),
    })
}

fn anchor(n: u64, x: f64, y: f64) -> NewAnchor {
    NewAnchor::corner(AnchorId::new(9, n), Point::new(x, y))
}

/// An open two-anchor path.
fn open_path(d: &Document, from: (f64, f64), to: (f64, f64)) -> NodeId {
    d.create_path(&[anchor(1, from.0, from.1), anchor(2, to.0, to.1)], false)
}

fn sans() -> FontRef {
    FontRef {
        family: "Source Sans 3".to_owned(),
        style: "Bold".to_owned(),
        face_hash: "c".repeat(64),
        face_index: 0,
        kind: FontKind::Outline,
    }
}

fn nodes(d: &Document) -> Vec<NodeRead> {
    d.read_nodes()
}

fn node(d: &Document, id: NodeId) -> NodeRead {
    nodes(d)
        .into_iter()
        .find(|n| n.id == id)
        .expect("node exists")
}

fn exists(d: &Document, id: NodeId) -> bool {
    nodes(d).iter().any(|n| n.id == id)
}

/// The children of `parent` in the order `read_nodes` gives (z-order, first at the bottom).
fn kids(d: &Document, parent: Option<NodeId>) -> Vec<NodeId> {
    nodes(d)
        .into_iter()
        .filter(|n| n.parent == parent)
        .map(|n| n.id)
        .collect()
}

fn is_group(d: &Document, id: NodeId) -> bool {
    matches!(node(d, id).kind, NodeKind::Group)
}

fn json(d: &Document) -> Vec<u8> {
    d.export_json().expect("export")
}

fn last_label(d: &Document) -> String {
    d.own_steps().last().expect("a step").label.clone()
}

fn last_step(d: &Document) -> StepRef {
    d.own_steps().last().expect("a step").step
}

// ---------------------------------------------------------------------------------------------
// Criteria 1, 2: Set clip, the topmost object, the z-place, the parent, undo and redo.
// ---------------------------------------------------------------------------------------------

#[test]
fn c1_set_and_release_are_one_commit_each_with_their_own_labels() {
    let d = doc();
    let a = rect(&d, 0.0, 0.0, 100.0, 50.0);
    let b = circle(&d, 50.0, 25.0, 20.0);
    let g = d.set_clip(&[a, b]).expect("set clip");
    assert_eq!(last_label(&d), SET_CLIP_COMMIT_LABEL);
    assert_eq!(SET_CLIP_COMMIT_LABEL, "set_clip");
    d.release_clip(&[g]).expect("release");
    assert_eq!(last_label(&d), RELEASE_CLIP_COMMIT_LABEL);
    assert_eq!(RELEASE_CLIP_COMMIT_LABEL, "release_clip");
}

#[test]
fn c2_topmost_object_is_the_clip_and_the_group_takes_its_z_place() {
    let d = doc();
    let a = rect(&d, 0.0, 0.0, 10.0, 10.0);
    let b = rect(&d, 20.0, 0.0, 10.0, 10.0);
    let c = rect(&d, 40.0, 0.0, 10.0, 10.0);
    let layer = node(&d, a).parent;
    // Z-order is creation order here: a bottom, b middle, c top. Clip a and b: b is topmost of
    // the two, so the group takes b's place, below c and above nothing else.
    let g = d.set_clip(&[a, b]).expect("set clip");
    assert_eq!(
        d.clip_of(g),
        Some(b),
        "the topmost of the selection is the clip"
    );
    assert_eq!(
        node(&d, g).parent,
        layer,
        "the group stays in the parent of its objects"
    );
    assert_eq!(
        kids(&d, layer),
        vec![g, c],
        "the group sits at the z-place of b, below c"
    );
    assert!(exists(&d, a), "the content stays in the document");
    assert!(d.is_clip_group(g));
}

#[test]
fn c2_group_stays_inside_the_group_its_objects_were_in() {
    let d = doc();
    let x = rect(&d, 0.0, 0.0, 10.0, 10.0);
    let y = rect(&d, 20.0, 0.0, 10.0, 10.0);
    let outer = d.group_objects(&[x, y]).expect("outer group");
    // x and y are now siblings inside `outer`; Set clip on them makes the new clip group a child
    // of `outer` (criterion 2: the same parent as its objects).
    let g = d.set_clip(&[x, y]).expect("set clip inside a group");
    assert_eq!(node(&d, g).parent, Some(outer));
    assert!(is_group(&d, outer));
    assert!(d.is_clip_group(g));
}

#[test]
fn c2_undo_of_set_clip_gives_the_document_back_byte_for_byte() {
    let d = doc();
    let a = rect(&d, 0.0, 0.0, 100.0, 50.0);
    let b = circle(&d, 50.0, 25.0, 20.0);
    let before = json(&d);
    d.set_clip(&[a, b]).expect("set clip");
    let step = last_step(&d);
    d.undo_step(step).expect("undo");
    assert_eq!(
        json(&d),
        before,
        "Set clip then Undo: the document is byte for byte the same"
    );
}

#[test]
fn c2_redo_of_set_clip_gives_the_same_document_again() {
    let d = doc();
    let a = rect(&d, 0.0, 0.0, 100.0, 50.0);
    let b = circle(&d, 50.0, 25.0, 20.0);
    d.set_clip(&[a, b]).expect("set clip");
    let after = json(&d);
    let step = last_step(&d);
    d.undo_step(step).expect("undo");
    d.redo_step(step).expect("redo");
    assert_eq!(
        json(&d),
        after,
        "redo gives the document of the Set clip again"
    );
}

// ---------------------------------------------------------------------------------------------
// Criteria 3, 3a, 3c: what may be the clip.
// ---------------------------------------------------------------------------------------------

#[test]
fn c3_open_path_on_top_is_refused_and_nothing_is_written() {
    let d = doc();
    let a = rect(&d, 0.0, 0.0, 100.0, 50.0);
    let p = open_path(&d, (0.0, 0.0), (10.0, 10.0));
    let before = json(&d);
    let err = d
        .set_clip(&[a, p])
        .expect_err("open path cannot be the clip");
    assert!(matches!(err, ClipError::NotAClip(_)), "got {err:?}");
    assert_eq!(json(&d), before, "nothing was changed");
    assert!(matches!(
        d.set_clip_check(&[a, p]),
        Err(ClipError::NotAClip(_))
    ));
}

#[test]
fn c3_group_on_top_is_refused_and_so_is_a_clip_group_on_top() {
    let d = doc();
    // c is created first (bottom); a and b above it, grouped at the place of the topmost member,
    // so the group is above c and is the topmost of [c, grp].
    let c = rect(&d, 60.0, 0.0, 10.0, 10.0);
    let a = rect(&d, 0.0, 0.0, 10.0, 10.0);
    let b = rect(&d, 20.0, 0.0, 10.0, 10.0);
    let grp = d.group_objects(&[a, b]).expect("group");
    let layer = node(&d, c).parent;
    let order = kids(&d, layer);
    assert!(
        order.iter().position(|&i| i == grp) > order.iter().position(|&i| i == c),
        "precondition: the group is above c, order {order:?}"
    );
    let before = json(&d);
    let err = d.set_clip(&[c, grp]).expect_err("a group is not a clip");
    assert!(matches!(err, ClipError::NotAClip(_)), "got {err:?}");
    assert_eq!(json(&d), before);
}

#[test]
fn c3_open_path_is_allowed_as_content() {
    let d = doc();
    let p = open_path(&d, (-50.0, 0.0), (50.0, 0.0));
    let c = circle(&d, 0.0, 0.0, 20.0);
    let g = d
        .set_clip(&[p, c])
        .expect("an open path is content, not a clip");
    assert_eq!(d.clip_of(g), Some(c));
}

#[test]
fn c3a_text_on_top_is_the_clip_and_stays_a_text() {
    let d = doc();
    let r = rect(&d, 0.0, 0.0, 100.0, 40.0);
    let t = d
        .create_text(
            "CURVYO",
            &sans(),
            Length::from_mm(20.0),
            Affine::IDENTITY,
            &TextLayoutValues::default(),
        )
        .expect("text");
    let g = d.set_clip(&[r, t]).expect("a text on top is a clip");
    let clip = d.clip_of(g).expect("clip");
    assert_eq!(clip, t, "the text is the clip");
    match node(&d, clip).kind {
        NodeKind::Leaf(ObjectSnapshot::Text(_)) => {}
        other => panic!("the clip is no longer a text: {other:?}"),
    }
}

#[test]
fn c3c_text_of_spaces_only_is_refused_as_clip() {
    let d = doc();
    let r = rect(&d, 0.0, 0.0, 100.0, 40.0);
    let t = d
        .create_text(
            "   ",
            &sans(),
            Length::from_mm(20.0),
            Affine::IDENTITY,
            &TextLayoutValues::default(),
        )
        .expect("a space text can be created");
    let before = json(&d);
    let err = d.set_clip(&[r, t]).expect_err("spaces have no area");
    assert!(matches!(err, ClipError::NotAClip(_)), "got {err:?}");
    assert_eq!(json(&d), before);
}

#[test]
fn c3c_single_line_font_text_is_refused_as_clip() {
    let d = doc();
    let r = rect(&d, 0.0, 0.0, 100.0, 40.0);
    let mut font = sans();
    font.kind = FontKind::SingleLine;
    let t = d
        .create_text(
            "CURVYO",
            &font,
            Length::from_mm(20.0),
            Affine::IDENTITY,
            &TextLayoutValues::default(),
        )
        .expect("text");
    let err = d
        .set_clip(&[r, t])
        .expect_err("a single-line face has no outline area");
    assert!(matches!(err, ClipError::NotAClip(_)), "got {err:?}");
}

#[test]
fn c3c_empty_text_cannot_be_created_so_it_cannot_be_a_clip() {
    let d = doc();
    let res = d.create_text(
        "",
        &sans(),
        Length::from_mm(20.0),
        Affine::IDENTITY,
        &TextLayoutValues::default(),
    );
    assert!(res.is_err(), "an empty text is refused at creation");
}

// ---------------------------------------------------------------------------------------------
// Criterion 5: Release clip, and its undo.
// ---------------------------------------------------------------------------------------------

#[test]
fn c5_release_gives_back_two_ordinary_objects_with_the_clip_on_top() {
    let d = doc();
    let a = rect(&d, 0.0, 0.0, 100.0, 50.0);
    let b = circle(&d, 50.0, 25.0, 20.0);
    let layer = node(&d, a).parent;
    let g = d.set_clip(&[a, b]).expect("set");
    let back = d.release_clip(&[g]).expect("release");
    assert!(!exists(&d, g), "the group is gone");
    assert!(
        back.contains(&a) && back.contains(&b),
        "both objects come back"
    );
    assert!(!d.is_clip_group(g));
    assert_eq!(d.clip_groups().len(), 0);
    let order = kids(&d, layer);
    let pa = order.iter().position(|&i| i == a).unwrap();
    let pb = order.iter().position(|&i| i == b).unwrap();
    assert!(pb > pa, "the clip is above the content, as before Set clip");
}

#[test]
fn c5_set_then_release_gives_the_document_back_byte_for_byte() {
    let d = doc();
    let a = rect(&d, 0.0, 0.0, 100.0, 50.0);
    let b = circle(&d, 50.0, 25.0, 20.0);
    let before = json(&d);
    let g = d.set_clip(&[a, b]).expect("set");
    d.release_clip(&[g]).expect("release");
    assert_eq!(
        json(&d),
        before,
        "Set clip then Release clip: the same document, byte for byte"
    );
}

#[test]
fn c5_undo_of_release_brings_the_clip_group_back() {
    let d = doc();
    let a = rect(&d, 0.0, 0.0, 100.0, 50.0);
    let b = circle(&d, 50.0, 25.0, 20.0);
    let g = d.set_clip(&[a, b]).expect("set");
    let after_set = json(&d);
    d.release_clip(&[g]).expect("release");
    let step = last_step(&d);
    d.undo_step(step).expect("undo release");
    assert_eq!(
        json(&d),
        after_set,
        "undo of Release clip gives the clip group back"
    );
}

#[test]
fn c5_release_on_a_plain_object_is_refused_and_nothing_changes() {
    let d = doc();
    let a = rect(&d, 0.0, 0.0, 100.0, 50.0);
    let before = json(&d);
    assert!(d.release_clip(&[a]).is_err());
    assert_eq!(json(&d), before);
}

// ---------------------------------------------------------------------------------------------
// Criteria 7, 11, 12: Ungroup, Delete, the clip's place as the first child, hidden clips.
// ---------------------------------------------------------------------------------------------

#[test]
fn c7_ungroup_on_a_clip_group_releases_the_clip() {
    let d = doc();
    let a = rect(&d, 0.0, 0.0, 100.0, 50.0);
    let b = circle(&d, 50.0, 25.0, 20.0);
    let g = d.set_clip(&[a, b]).expect("set");
    d.ungroup(&[g]).expect("ungroup");
    assert!(!exists(&d, g), "the group is gone");
    assert!(
        exists(&d, a) && exists(&d, b),
        "both objects stay as ordinary objects"
    );
    assert!(d.clip_groups().is_empty(), "no clip is left");
}

#[test]
fn c11_deleting_the_clip_leaves_an_ordinary_group_with_its_content() {
    let d = doc();
    let a = rect(&d, 0.0, 0.0, 100.0, 50.0);
    let b = circle(&d, 50.0, 25.0, 20.0);
    let g = d.set_clip(&[a, b]).expect("set");
    d.delete_objects(&[b]).expect("delete the clip");
    assert!(exists(&d, g), "the group stays");
    assert!(is_group(&d, g));
    assert!(!d.is_clip_group(g), "no clip any more");
    assert!(exists(&d, a), "the content stays where it is");
    assert_eq!(node(&d, a).parent, Some(g));
}

#[test]
fn c11_deleting_the_last_content_object_deletes_the_group_and_the_clip() {
    let d = doc();
    let a = rect(&d, 0.0, 0.0, 100.0, 50.0);
    let b = circle(&d, 50.0, 25.0, 20.0);
    let g = d.set_clip(&[a, b]).expect("set");
    d.delete_objects(&[a]).expect("delete the content");
    assert!(!exists(&d, g), "the group is gone");
    assert!(!exists(&d, b), "and so the clip");
}

#[test]
fn c12_the_clip_is_the_topmost_child_of_the_group_in_z_order() {
    // The Objects panel lists the top object first, so "first child" in the panel is the topmost
    // child in z-order (the last one `read_nodes` gives, which lists the bottom first).
    let d = doc();
    let a = rect(&d, 0.0, 0.0, 100.0, 50.0);
    let b = circle(&d, 50.0, 25.0, 20.0);
    let g = d.set_clip(&[a, b]).expect("set");
    let children = kids(&d, Some(g));
    assert_eq!(
        children.last(),
        Some(&b),
        "the clip is the topmost child, got {children:?}"
    );
    assert_eq!(children.len(), 2);
}

#[test]
fn c12_hidden_clip_stays_in_force() {
    let d = doc();
    let a = rect(&d, 0.0, 0.0, 100.0, 50.0);
    let b = circle(&d, 50.0, 25.0, 20.0);
    let g = d.set_clip(&[a, b]).expect("set");
    d.set_node_visible(&[b], false).expect("hide the clip");
    assert_eq!(d.clip_of(g), Some(b), "a hidden clip is still the clip");
    assert!(d.is_clip_group(g));
    assert!(!node(&d, b).visible);
}

// ---------------------------------------------------------------------------------------------
// Criterion 13: locks.
// ---------------------------------------------------------------------------------------------

#[test]
fn c13_a_locked_object_cannot_be_clipped() {
    let d = doc();
    let a = rect(&d, 0.0, 0.0, 100.0, 50.0);
    let b = circle(&d, 50.0, 25.0, 20.0);
    d.set_node_locked(&[a], true).expect("lock");
    let before = json(&d);
    assert!(matches!(d.set_clip_check(&[a, b]), Err(ClipError::Locked)));
    assert!(matches!(d.set_clip(&[a, b]), Err(ClipError::Locked)));
    assert_eq!(json(&d), before);
}

#[test]
fn c13_a_locked_clip_group_cannot_be_released() {
    let d = doc();
    let a = rect(&d, 0.0, 0.0, 100.0, 50.0);
    let b = circle(&d, 50.0, 25.0, 20.0);
    let g = d.set_clip(&[a, b]).expect("set");
    d.set_node_locked(&[g], true).expect("lock the group");
    let before = json(&d);
    assert!(matches!(d.release_clip(&[g]), Err(ClipError::Locked)));
    assert_eq!(json(&d), before);
}

// ---------------------------------------------------------------------------------------------
// Criterion 14: duplicate (copy and paste share the same operation).
// ---------------------------------------------------------------------------------------------

#[test]
fn c14_duplicate_copies_the_clip_group_with_new_ids_and_its_relation() {
    let d = doc();
    let a = rect(&d, 0.0, 0.0, 100.0, 50.0);
    let b = circle(&d, 50.0, 25.0, 20.0);
    let g = d.set_clip(&[a, b]).expect("set");
    let copies = d
        .duplicate_objects(
            &[CopySource {
                id: g,
                anchor_ids: Vec::new(),
            }],
            Vec2::new(5.0, 5.0),
        )
        .expect("duplicate");
    assert_eq!(copies.len(), 1, "one new clip group comes back");
    let g2 = copies[0];
    assert_ne!(g2, g);
    let clip2 = d.clip_of(g2).expect("the copy has a clip");
    assert_ne!(clip2, b, "the copied clip is a new object");
    assert_eq!(
        d.clip_groups().len(),
        2,
        "the original and the copy are both clip groups"
    );
    assert_eq!(
        kids(&d, Some(g2)).len(),
        2,
        "the copy holds its clip and its content"
    );
    assert!(exists(&d, a) && exists(&d, b), "the original is untouched");
}

// ---------------------------------------------------------------------------------------------
// Criterion 15: nesting.
// ---------------------------------------------------------------------------------------------

#[test]
fn c15_a_clip_group_may_be_the_content_of_another_clip() {
    let d = doc();
    let r = rect(&d, -50.0, -25.0, 100.0, 50.0);
    let c = circle(&d, 0.0, 0.0, 25.0);
    let g1 = d.set_clip(&[r, c]).expect("inner");
    let s = rect(&d, -5.0, -5.0, 10.0, 10.0);
    let g2 = d
        .set_clip(&[g1, s])
        .expect("outer: a clip group is content");
    assert_eq!(d.clip_of(g2), Some(s));
    assert_eq!(
        node(&d, g1).parent,
        Some(g2),
        "the inner group is inside the outer one"
    );
}

#[test]
fn c15_a_clip_group_cannot_be_the_clip() {
    let d = doc();
    // x is the bottom object; r and c above it form the clip group g1, which sits above x.
    let x = rect(&d, 300.0, 0.0, 10.0, 10.0);
    let r = rect(&d, -50.0, -25.0, 100.0, 50.0);
    let c = circle(&d, 0.0, 0.0, 25.0);
    let g1 = d.set_clip(&[r, c]).expect("inner");
    let layer = node(&d, x).parent;
    let order = kids(&d, layer);
    assert!(
        order.iter().position(|&i| i == g1) > order.iter().position(|&i| i == x),
        "precondition: g1 is above x, order {order:?}"
    );
    let before = json(&d);
    let err = d
        .set_clip(&[x, g1])
        .expect_err("a clip group is not a clip");
    assert!(matches!(err, ClipError::NotAClip(_)), "got {err:?}");
    assert_eq!(json(&d), before);
}

// ---------------------------------------------------------------------------------------------
// Criterion 20 at the model: an empty visible region is no refusal (the geometry is in
// curvyo-ui-core). Criterion 1: the commands exist in the model for every selection shape.
// ---------------------------------------------------------------------------------------------

#[test]
fn c20_set_clip_is_not_refused_when_the_content_lies_outside_the_clip() {
    let d = doc();
    let content = rect(&d, 300.0, 300.0, 10.0, 10.0);
    let clip = circle(&d, 0.0, 0.0, 5.0);
    let g = d
        .set_clip(&[content, clip])
        .expect("not refused (Proposal, criterion 20)");
    assert_eq!(d.clip_of(g), Some(clip));
}

#[test]
fn c1_set_clip_needs_two_objects() {
    let d = doc();
    let a = rect(&d, 0.0, 0.0, 10.0, 10.0);
    assert!(d.set_clip(&[a]).is_err(), "one object is no clip group");
}
