use std::sync::Arc;

use super::*;
use crate::{
    Affine, AnchorId, CopySource, FontKind, FontRef, Length, NewAnchor, NewImage, Point,
    RectBounds, TextLayoutValues, Vec2,
};

fn rect(document: &Document, x: f64) -> NodeId {
    document.create_rect(RectBounds {
        origin: Point::new(x, 0.0),
        width: Length::from_mm(10.0),
        height: Length::from_mm(10.0),
    })
}

fn open_path(document: &Document, n: u64) -> NodeId {
    document.create_path(
        &[
            NewAnchor::corner(AnchorId::new(1, n), Point::new(0.0, 0.0)),
            NewAnchor::corner(AnchorId::new(1, n + 1), Point::new(10.0, 0.0)),
        ],
        false,
    )
}

fn text(document: &Document, string: &str, kind: FontKind) -> NodeId {
    document
        .create_text(
            string,
            &FontRef {
                family: "Source Sans 3".to_owned(),
                style: "Bold".to_owned(),
                face_hash: "c".repeat(64),
                face_index: 0,
                kind,
            },
            Length::from_mm(10.0),
            Affine::IDENTITY,
            &TextLayoutValues::DEFAULT,
        )
        .unwrap()
}

fn last_label(document: &Document) -> String {
    document.own_steps().last().unwrap().label.clone()
}

fn undo(document: &Document) {
    let last = document.own_steps().last().unwrap().step;
    document.undo_step(last).unwrap();
}

#[test]
fn set_clip_makes_the_topmost_object_the_clip_in_one_commit() {
    // Criteria 1, 2: A (bottom), B, C (top); A and C selected: B stays below, C clips A.
    let document = Document::new(1);
    let (a, b, c) = (
        rect(&document, 0.0),
        rect(&document, 20.0),
        rect(&document, 40.0),
    );
    let before = document.loro().len_changes();
    let group = document.set_clip(&[c, a]).unwrap();
    assert_eq!(document.loro().len_changes(), before + 1);
    assert_eq!(last_label(&document), SET_CLIP_COMMIT_LABEL);
    assert_eq!(document.children(None), vec![b, group]);
    assert_eq!(
        document.children(Some(group)),
        vec![a, c],
        "the clip on top"
    );
    assert_eq!(document.clip_of(group), Some(c));
    assert_eq!(document.clip_chain(a), vec![(group, c)]);
}

#[test]
fn set_clip_then_undo_gives_the_document_back_byte_for_byte() {
    let document = Document::new(1);
    let (a, b) = (rect(&document, 0.0), rect(&document, 5.0));
    let before = document.export_json().unwrap();
    document.set_clip(&[a, b]).unwrap();
    undo(&document);
    assert_eq!(document.export_json().unwrap(), before);
}

#[test]
fn set_clip_then_release_clip_gives_the_document_back_byte_for_byte() {
    // Criterion 5.
    let document = Document::new(1);
    let ids = [
        rect(&document, 0.0),
        rect(&document, 5.0),
        rect(&document, 9.0),
    ];
    let before = document.export_json().unwrap();
    let group = document.set_clip(&ids).unwrap();
    let released = document.release_clip(&[group]).unwrap();
    assert_eq!(last_label(&document), RELEASE_CLIP_COMMIT_LABEL);
    assert_eq!(released, ids.to_vec());
    assert_eq!(document.export_json().unwrap(), before);
}

#[test]
fn release_clip_puts_the_clip_on_top_of_content_added_later() {
    let document = Document::new(1);
    let (a, b) = (rect(&document, 0.0), rect(&document, 5.0));
    let group = document.set_clip(&[a, b]).unwrap();
    document.set_draw_parent(Some(group));
    let c = rect(&document, 7.0);
    assert_eq!(
        document.clip_of(group),
        Some(b),
        "the clip is named, not placed"
    );
    let released = document.release_clip(&[group]).unwrap();
    assert_eq!(released, vec![a, c, b]);
    assert_eq!(document.children(None), vec![a, c, b]);
}

#[test]
fn set_clip_refuses_a_top_object_that_is_no_closed_shape() {
    // Criterion 3: an open path, a group and a clip group on top; nothing is written.
    let document = Document::new(1);
    let a = rect(&document, 0.0);
    let line = open_path(&document, 1);
    assert_eq!(
        document.set_clip(&[a, line]),
        Err(ClipError::NotAClip(line))
    );
    let (b, c) = (rect(&document, 5.0), rect(&document, 9.0));
    let group = document.group_objects(&[b, c]).unwrap();
    assert_eq!(
        document.set_clip(&[a, group]),
        Err(ClipError::NotAClip(group))
    );
    document.ungroup(&[group]).unwrap();
    let clip_group = document.set_clip(&[b, c]).unwrap();
    let front = document.children(None);
    assert_eq!(
        document.set_clip(&[a, clip_group]),
        Err(ClipError::NotAClip(clip_group)),
    );
    assert_eq!(document.children(None), front, "nothing was written");
}

#[test]
fn set_clip_refuses_fewer_than_two_objects_and_non_siblings() {
    let document = Document::new(1);
    let (a, b, c) = (
        rect(&document, 0.0),
        rect(&document, 5.0),
        rect(&document, 9.0),
    );
    assert_eq!(
        document.set_clip(&[a]),
        Err(ClipError::Structure(ObjectEditError::NotEnoughObjects))
    );
    let group = document.group_objects(&[a, b]).unwrap();
    assert_eq!(
        document.set_clip(&[c, a]),
        Err(ClipError::Structure(ObjectEditError::NotSiblings))
    );
    assert!(document.is_group(group));
}

#[test]
fn a_text_on_top_is_the_clip_and_an_empty_or_single_line_text_is_refused() {
    // Criteria 3, 3a, 3c (the face that is missing is the session's check).
    let document = Document::new(1);
    let a = rect(&document, 0.0);
    let word = text(&document, "CURVYO", FontKind::Outline);
    let group = document.set_clip(&[a, word]).unwrap();
    assert_eq!(document.clip_of(group), Some(word));
    let b = rect(&document, 0.0);
    let spaces = text(&document, "   ", FontKind::Outline);
    assert_eq!(
        document.set_clip(&[b, spaces]),
        Err(ClipError::NotAClip(spaces))
    );
    let single = text(&document, "Hi", FontKind::SingleLine);
    assert_eq!(
        document.set_clip(&[b, single]),
        Err(ClipError::NotAClip(single))
    );
}

#[test]
fn a_picture_is_content_and_its_asset_and_registers_stay_whole() {
    // Criteria 23, 24: Set clip then Release clip leaves the asset bytes and the image's registers.
    let document = Document::new(1);
    let picture = document
        .add_images(&[NewImage {
            bytes: Arc::from(&b"picture bytes"[..]),
            placement: Affine::new(10.0, 0.0, 0.0, 10.0, 0.0, 0.0),
            name: "p.png".to_owned(),
        }])
        .unwrap()[0];
    let before = document.export_json().unwrap();
    let image_before = document.object(picture);
    let clip = rect(&document, 2.0);
    let after_clip_made = document.export_json().unwrap();
    let group = document.set_clip(&[picture, clip]).unwrap();
    assert_eq!(document.clip_chain(picture), vec![(group, clip)]);
    assert_eq!(
        document.object(picture),
        image_before,
        "the image is not touched"
    );
    document.release_clip(&[group]).unwrap();
    assert_eq!(document.export_json().unwrap(), after_clip_made);
    assert_ne!(before, after_clip_made);
}

#[test]
fn a_locked_object_is_not_clipped_and_a_locked_clip_group_not_released() {
    // Criterion 13.
    let document = Document::new(1);
    let (a, b) = (rect(&document, 0.0), rect(&document, 5.0));
    document.set_node_locked(&[a], true).unwrap();
    assert_eq!(document.set_clip(&[a, b]), Err(ClipError::Locked));
    document.set_node_locked(&[a], false).unwrap();
    let group = document.set_clip(&[a, b]).unwrap();
    document.set_node_locked(&[group], true).unwrap();
    assert_eq!(document.release_clip(&[group]), Err(ClipError::Locked));
}

#[test]
fn release_clip_refuses_a_plain_group_and_a_leaf() {
    let document = Document::new(1);
    let (a, b) = (rect(&document, 0.0), rect(&document, 5.0));
    let group = document.group_objects(&[a, b]).unwrap();
    assert_eq!(
        document.release_clip(&[group]),
        Err(ClipError::NotAClipGroup)
    );
    assert_eq!(document.release_clip(&[a]), Err(ClipError::NotAClipGroup));
}

#[test]
fn ungroup_releases_a_clip_group_and_group_holds_one() {
    // Criterion 7.
    let document = Document::new(1);
    let (a, b, c) = (
        rect(&document, 0.0),
        rect(&document, 5.0),
        rect(&document, 9.0),
    );
    let clip_group = document.set_clip(&[a, b]).unwrap();
    let outer = document.group_objects(&[clip_group, c]).unwrap();
    assert!(!document.is_clip_group(outer));
    assert!(document.is_clip_group(clip_group));
    document.ungroup(&[outer]).unwrap();
    let released = document.ungroup(&[clip_group]).unwrap();
    assert_eq!(released, vec![a, b]);
    assert_eq!(document.clip_chain(a), Vec::new());
}

#[test]
fn deleting_the_clip_makes_a_plain_group_and_the_last_content_the_group() {
    // Criterion 11.
    let document = Document::new(1);
    let (a, b, c) = (
        rect(&document, 0.0),
        rect(&document, 5.0),
        rect(&document, 9.0),
    );
    let group = document.set_clip(&[a, b, c]).unwrap();
    document.delete_objects(&[c]).unwrap();
    assert!(document.is_group(group));
    assert!(!document.is_clip_group(group));
    let json = String::from_utf8(document.export_json().unwrap()).unwrap();
    assert!(
        !json.contains("\"clip\""),
        "the register is stripped: {json}"
    );

    let document = Document::new(1);
    let (a, b) = (rect(&document, 0.0), rect(&document, 5.0));
    let group = document.set_clip(&[a, b]).unwrap();
    document.delete_objects(&[a]).unwrap();
    assert!(
        !document.contains_node(group),
        "only the clip is left: the group goes with it"
    );
}

#[test]
fn a_nested_clip_group_chains_both_clips() {
    // Criterion 15.
    let document = Document::new(1);
    let (content, circle, square) = (
        rect(&document, 0.0),
        rect(&document, 5.0),
        rect(&document, 9.0),
    );
    let inner = document.set_clip(&[content, circle]).unwrap();
    let outer = document.set_clip(&[inner, square]).unwrap();
    assert_eq!(
        document.clip_chain(content),
        vec![(inner, circle), (outer, square)]
    );
    assert_eq!(document.clip_chain(circle), vec![(outer, square)]);
    assert_eq!(
        document.clip_groups(),
        vec![(outer, square), (inner, circle)]
    );
}

#[test]
fn a_duplicate_names_the_copy_of_its_clip() {
    // Criterion 14.
    let document = Document::new(1);
    let (a, b) = (rect(&document, 0.0), rect(&document, 5.0));
    let group = document.set_clip(&[a, b]).unwrap();
    let copies = document
        .duplicate_objects(
            &[CopySource {
                id: group,
                anchor_ids: Vec::new(),
            }],
            Vec2::new(30.0, 0.0),
        )
        .unwrap();
    let copy = copies[0];
    let clip = document.clip_of(copy).expect("the copy is a clip group");
    assert_ne!(clip, b);
    assert_eq!(document.children(Some(copy)).last(), Some(&clip));
    assert_eq!(document.clip_of(group), Some(b));
}

#[test]
fn a_concurrent_reorder_keeps_the_named_clip() {
    // ADR 0109 §1, `adrs.md` K7: the clip is named by id, so a peer that moves another child on
    // top does not change which shape clips.
    let first = Document::new(1);
    let (a, b) = (rect(&first, 0.0), rect(&first, 5.0));
    let group = first.set_clip(&[a, b]).unwrap();
    let second = Document::new(2);
    second
        .loro()
        .import(&first.loro().export(loro::ExportMode::Snapshot).unwrap())
        .unwrap();
    let tree = second.loro().get_tree(OBJECTS_TREE);
    tree.enable_fractional_index(0);
    tree.mov_to(
        tree_id_of(a),
        loro::TreeParentId::Node(tree_id_of(group)),
        1,
    )
    .unwrap();
    second.loro().commit();
    first
        .loro()
        .import(
            &second
                .loro()
                .export(loro::ExportMode::all_updates())
                .unwrap(),
        )
        .unwrap();
    assert_eq!(first.children(Some(group)), vec![b, a]);
    assert_eq!(first.clip_of(group), Some(b));
    assert_eq!(first.clip_chain(a), vec![(group, b)]);
}

fn square(n: u64, x: f64, size: f64) -> (Vec<NewAnchor>, bool) {
    let corners = [(0.0, 0.0), (size, 0.0), (size, size), (0.0, size)];
    let anchors = corners
        .iter()
        .enumerate()
        .map(|(i, &(dx, dy))| {
            NewAnchor::corner(AnchorId::new(9, n + i as u64), Point::new(x + dx, dy))
        })
        .collect();
    (anchors, true)
}

#[test]
fn object_to_path_on_a_text_clip_makes_one_compound_path_that_stays_the_clip() {
    // `adrs.md` K8, ADR 0109 §1: the clip group survives with one compound path as its clip.
    let document = Document::new(1);
    let content = rect(&document, 0.0);
    let word = text(&document, "OI", FontKind::Outline);
    let group = document.set_clip(&[content, word]).unwrap();
    let before = document.export_json().unwrap();
    let made = document
        .convert_to_paths_with_texts(
            &[],
            &[crate::TextConversion {
                id: word,
                name: "OI".to_owned(),
                glyphs: vec![
                    vec![square(0, 0.0, 6.0), square(4, 2.0, 2.0)],
                    vec![square(8, 8.0, 3.0)],
                ],
                frame: None,
            }],
        )
        .unwrap();
    let clip = made[0].expect("one path");
    assert_eq!(document.clip_of(group), Some(clip));
    assert_eq!(document.children(Some(group)), vec![content, clip]);
    let path = document.path(clip).expect("a path, not a group");
    assert_eq!(
        path.extra_subpaths.len(),
        2,
        "three outlines in one compound path"
    );
    assert!(!document.contains_node(word));
    undo(&document);
    assert_eq!(document.export_json().unwrap(), before);
    assert_eq!(document.clip_of(group), Some(word));
}

#[test]
fn the_clip_cannot_leave_its_group_and_a_dropped_row_lands_under_it() {
    // Criterion 11, UX notes P8.
    use crate::{MovePlan, MoveRefusal, MoveTarget};
    let document = Document::new(1);
    let (a, b, c) = (
        rect(&document, 0.0),
        rect(&document, 5.0),
        rect(&document, 9.0),
    );
    let group = document.set_clip(&[a, b]).unwrap();
    assert_eq!(
        document.move_nodes(&MovePlan {
            nodes: vec![b],
            target: MoveTarget::FrontOf(None),
        }),
        Err(MoveRefusal::ClipLeavesGroup)
    );
    document
        .move_nodes(&MovePlan {
            nodes: vec![c],
            target: MoveTarget::FrontOf(Some(group)),
        })
        .unwrap();
    assert_eq!(document.children(Some(group)), vec![a, c, b]);
}
