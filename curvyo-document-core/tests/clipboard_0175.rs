//! The object clipboard's copy and paste (`specs/0175-editing-basics` criteria 2, 3, 5, 6, 7,
//! ADR 0113 decisions 2 and 3): a snapshot at copy time, copies in place, ids that never repeat,
//! no Came from record, and a clone that stays a clone only while its original exists in the
//! same document.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::float_cmp)]

use std::collections::HashSet;

use curvyo_document_core::{
    Affine, AnchorId, CarrierRef, Document, FontKind, FontRef, FragmentError, Length, NewAnchor,
    NodeId, ObjectSnapshot, OnPathValues, PasteTarget, Point, RectBounds, TextLayoutValues, Vec2,
};

static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(900_000);

fn aid(peer: u64) -> AnchorId {
    AnchorId::new(peer, NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst))
}

fn square(d: &Document, x: f64, y: f64) -> NodeId {
    d.create_path(
        &[
            NewAnchor::corner(aid(1), Point::new(x, y)),
            NewAnchor::corner(aid(1), Point::new(x + 10.0, y)),
            NewAnchor::corner(aid(1), Point::new(x + 10.0, y + 10.0)),
            NewAnchor::corner(aid(1), Point::new(x, y + 10.0)),
        ],
        true,
    )
}

fn corner(d: &Document, id: NodeId) -> Point {
    match d.object(id).unwrap() {
        ObjectSnapshot::Path(p) => p.all_anchors().next().unwrap().point,
        other => panic!("not a path: {other:?}"),
    }
}

fn target(offset: Vec2, same_source: bool) -> PasteTarget<'static> {
    PasteTarget {
        page: "first",
        offset,
        same_source,
    }
}

fn paste(
    d: &Document,
    copy: &curvyo_document_core::Fragment,
    t: PasteTarget<'_>,
    peer: u64,
) -> Vec<NodeId> {
    d.paste_clipboard(copy, t, &mut || aid(peer)).unwrap().roots
}

fn steps(d: &Document) -> usize {
    d.own_steps().len()
}

#[test]
fn a_copy_is_a_snapshot_and_pastes_in_place_in_one_step_without_came_from() {
    let d = Document::new(1);
    let a = square(&d, 20.0, 20.0);
    let copy = d.extract_clipboard(&[a], &[]).unwrap();
    d.translate_objects(&[a], Vec2::new(20.0, 0.0)).unwrap();
    let before = steps(&d);
    let pasted = paste(&d, &copy, target(Vec2::ZERO, true), 1);
    assert_eq!(steps(&d), before + 1);
    assert_eq!(d.own_steps().last().unwrap().label, "paste");
    assert_eq!(pasted.len(), 1);
    let p = corner(&d, pasted[0]);
    assert!(
        (p.x - 20.0).abs() < 0.001 && (p.y - 20.0).abs() < 0.001,
        "{p:?}"
    );
    assert!(d.came_from(pasted[0]).is_none());
    assert_eq!(corner(&d, a).x, 40.0, "the original did not move back");
}

#[test]
fn the_paste_applies_the_page_offset_and_keeps_stacking_order() {
    let d = Document::new(1);
    let a = square(&d, 0.0, 0.0);
    let b = square(&d, 30.0, 0.0);
    let copy = d.extract_clipboard(&[b, a], &[]).unwrap();
    let pasted = paste(&d, &copy, target(Vec2::new(100.0, 50.0), true), 1);
    assert_eq!(pasted.len(), 2);
    // Stacking order of the originals is a then b, whatever order the roots were named in.
    assert!((corner(&d, pasted[0]).x - 100.0).abs() < 0.001);
    assert!((corner(&d, pasted[1]).x - 130.0).abs() < 0.001);
    assert!((corner(&d, pasted[1]).y - 50.0).abs() < 0.001);
}

#[test]
fn a_group_comes_with_its_children() {
    let d = Document::new(1);
    let a = square(&d, 0.0, 0.0);
    let b = square(&d, 30.0, 0.0);
    let group = d.group_objects(&[a, b]).unwrap();
    let copy = d.extract_clipboard(&[group], &[]).unwrap();
    let pasted = paste(&d, &copy, target(Vec2::ZERO, true), 1);
    assert_eq!(pasted.len(), 1);
    assert!(d.is_group(pasted[0]));
    assert_eq!(d.leaves_of(pasted[0]).len(), 2);
}

#[test]
fn two_thousand_objects_pasted_twice_get_distinct_ids_in_one_commit_each() {
    let d = Document::new(1);
    let ids: Vec<NodeId> = (0..2000)
        .map(|k| square(&d, f64::from(k % 50) * 12.0, f64::from(k / 50) * 12.0))
        .collect();
    let copy = d.extract_clipboard(&ids, &[]).unwrap();
    let before = steps(&d);
    paste(&d, &copy, target(Vec2::ZERO, true), 1);
    paste(&d, &copy, target(Vec2::ZERO, true), 1);
    assert_eq!(steps(&d), before + 2, "one commit per paste");
    let all = d.object_ids();
    assert_eq!(all.len(), 6000);
    assert_eq!(all.iter().collect::<HashSet<_>>().len(), 6000);
    let anchors: HashSet<AnchorId> = all
        .iter()
        .filter_map(|&id| match d.object(id) {
            Some(ObjectSnapshot::Path(p)) => Some(p),
            _ => None,
        })
        .flat_map(|p| p.all_anchors().map(|a| a.id).collect::<Vec<_>>())
        .collect();
    assert_eq!(anchors.len(), 6000 * 4, "every anchor id differs");
}

#[test]
fn a_clone_stays_a_clone_while_its_original_exists_in_the_same_document() {
    let d = Document::new(1);
    let original = square(&d, 0.0, 0.0);
    let clone = d.linked_clone(&[original], &[]).unwrap()[0];
    let copy = d.extract_clipboard(&[clone], &[]).unwrap();
    let pasted = paste(&d, &copy, target(Vec2::ZERO, true), 1);
    let links = d.clone_links();
    assert_eq!(links.get(&pasted[0]).map(|l| l.0), Some(original));
}

#[test]
fn a_clone_becomes_a_path_when_its_original_is_gone_or_the_document_is_another() {
    let d = Document::new(1);
    let original = square(&d, 0.0, 0.0);
    let clone = d.linked_clone(&[original], &[]).unwrap()[0];
    let copy = d.extract_clipboard(&[clone], &[]).unwrap();
    // Another document: the link cannot be kept.
    let other = Document::new(2);
    let pasted = paste(&other, &copy, target(Vec2::ZERO, false), 2);
    assert!(!other.clone_links().contains_key(&pasted[0]));
    assert!(matches!(
        other.object(pasted[0]),
        Some(ObjectSnapshot::Path(_))
    ));
    // The original deleted: the same.
    d.delete_objects(&[original]).unwrap();
    let pasted = paste(&d, &copy, target(Vec2::ZERO, true), 1);
    assert!(!d.clone_links().contains_key(&pasted[0]));
}

#[test]
fn nothing_named_or_a_missing_object_is_refused() {
    let d = Document::new(1);
    assert!(matches!(
        d.extract_clipboard(&[], &[]),
        Err(FragmentError::Empty)
    ));
    let a = square(&d, 0.0, 0.0);
    d.delete_objects(&[a]).unwrap();
    assert!(matches!(
        d.extract_clipboard(&[a], &[]),
        Err(FragmentError::NotFound)
    ));
}

#[test]
fn a_rectangle_primitive_keeps_its_frame() {
    let d = Document::new(1);
    let r = d.create_rect(RectBounds {
        origin: Point::new(10.0, 10.0),
        width: Length::from_mm(20.0),
        height: Length::from_mm(5.0),
    });
    let copy = d.extract_clipboard(&[r], &[]).unwrap();
    let pasted = paste(&d, &copy, target(Vec2::new(5.0, 0.0), true), 1);
    assert!(matches!(
        d.object(pasted[0]),
        Some(ObjectSnapshot::Primitive(_))
    ));
}

fn on_path_text(d: &Document, carrier: NodeId) -> NodeId {
    let text = d
        .create_text(
            "On a path",
            &FontRef {
                family: "Source Sans 3".to_owned(),
                style: "Regular".to_owned(),
                face_hash: "c".repeat(64),
                face_index: 0,
                kind: FontKind::Outline,
            },
            Length::from_mm(5.0),
            Affine::IDENTITY,
            &TextLayoutValues::DEFAULT,
        )
        .unwrap();
    d.put_text_on_path(
        text,
        CarrierRef {
            node: carrier,
            outline: 0,
        },
        &OnPathValues::at(Length::from_mm(0.0)),
        false,
    )
    .unwrap();
    text
}

/// ADR 0113 decision 3, criterion 5: a text on path alone goes back on its carrier shifted 5 mm
/// when pasted in place in the same document; across pages, documents or with the carrier gone it
/// keeps its straight placement.
#[test]
fn a_text_on_path_returns_to_its_carrier_in_place_and_is_released_elsewhere() {
    let d = Document::new(1);
    let carrier = square(&d, 0.0, 0.0);
    let text = on_path_text(&d, carrier);
    let copy = d.extract_clipboard(&[text], &[]).unwrap();
    let pasted = paste(&d, &copy, target(Vec2::ZERO, true), 1);
    let on = d.text(pasted[0]).unwrap().on_path.unwrap();
    assert_eq!(on.carrier.node, carrier);
    assert!(
        (on.values.position.as_mm() - 5.0).abs() < 1e-9,
        "5 mm along"
    );
    // Another page of the same document (offset): straight placement.
    let pasted = paste(&d, &copy, target(Vec2::new(300.0, 0.0), true), 1);
    assert!(d.text(pasted[0]).unwrap().on_path.is_none());
    // Another document.
    let other = Document::new(2);
    let pasted = paste(&other, &copy, target(Vec2::ZERO, false), 2);
    assert!(other.text(pasted[0]).unwrap().on_path.is_none());
    // The carrier deleted.
    d.delete_objects(&[carrier]).unwrap();
    let pasted = paste(&d, &copy, target(Vec2::ZERO, true), 1);
    assert!(d.text(pasted[0]).unwrap().on_path.is_none());
}
