//! Tests of the visible boxes of a clip group (`specs/0067-clipping` criteria 9, 15, 22c).
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

use std::sync::Arc;

use curvyo_document_core::{
    Document, EllipseFrame, Length, NodeId, ObjectSnapshot, Point, RectBounds, Vec2,
};
use curvyo_geometry_core::{BooleanOp, CLIP_TOLERANCE, Outline, boolean};

use super::*;
use crate::clip::pieces_box;

fn rect(document: &Document, x: f64, y: f64, w: f64, h: f64) -> NodeId {
    document.create_rect(RectBounds {
        origin: Point::new(x, y),
        width: Length::from_mm(w),
        height: Length::from_mm(h),
    })
}

fn circle(document: &Document, centre: Point, radius: f64) -> NodeId {
    document.create_ellipse(EllipseFrame {
        center: centre,
        rx: Length::from_mm(radius),
        ry: Length::from_mm(radius),
    })
}

fn object(document: &Document, id: NodeId) -> ObjectSnapshot {
    document.object(id).unwrap()
}

fn member(document: &Document, leaf: NodeId, chain: &[NodeId]) -> VisibleMember {
    VisibleMember {
        leaf: object(document, leaf),
        chain: chain.iter().map(|&c| object(document, c)).collect(),
        is_clip: false,
    }
}

fn assert_box(found: Option<LeafBox>, min: Point, max: Point) {
    let Some(LeafBox::Box(low, high)) = found else {
        panic!("expected a box, got {found:?}");
    };
    for (a, b) in [
        (low.x, min.x),
        (low.y, min.y),
        (high.x, max.x),
        (high.y, max.y),
    ] {
        assert!(
            (a - b).abs() < 0.01,
            "{low:?} {high:?} against {min:?} {max:?}"
        );
    }
}

fn anchors(object: &ObjectSnapshot) -> Vec<Vec<curvyo_geometry_core::OutlineTriple>> {
    crate::clip::clip_outlines(object)
}

#[test]
fn a_circle_over_a_rectangle_boxes_like_the_intersection() {
    // Criterion 9: the box of the visible region, the Intersection as the oracle.
    let document = Document::new(1);
    let content = rect(&document, 0.0, 0.0, 100.0, 50.0);
    let clip = circle(&document, Point::new(90.0, 25.0), 20.0);
    let (a, b) = (
        anchors(&object(&document, content)),
        anchors(&object(&document, clip)),
    );
    let left: Vec<Outline<'_>> = a.iter().map(|o| Outline::new(o, true)).collect();
    let right: Vec<Outline<'_>> = b.iter().map(|o| Outline::new(o, true)).collect();
    let oracle = boolean(BooleanOp::Intersection, &[&left, &right], CLIP_TOLERANCE).unwrap();
    let (min, max) = pieces_box(oracle.outlines()).unwrap();
    let visible = GroupVisible::new(
        object(&document, clip),
        vec![member(&document, content, &[clip])],
    );
    assert!(
        !visible.is_computed(),
        "nothing runs before a consumer asks"
    );
    assert_box(visible.leaf_box(&object(&document, content)), min, max);
    assert!((max.x - 100.0).abs() < 0.01 && (min.x - 70.0).abs() < 0.01);
    assert_eq!(
        visible.leaf_box(&object(&document, clip)),
        Some(LeafBox::Hidden)
    );
    assert!(visible.is_computed());
}

#[test]
fn an_empty_visible_region_counts_by_the_clip_box() {
    // Criterion 22c.
    let document = Document::new(1);
    let content = rect(&document, 0.0, 0.0, 10.0, 10.0);
    let clip = rect(&document, 50.0, 0.0, 20.0, 20.0);
    let visible = GroupVisible::new(
        object(&document, clip),
        vec![member(&document, content, &[clip])],
    );
    assert_eq!(
        visible.leaf_box(&object(&document, content)),
        Some(LeafBox::Hidden)
    );
    assert_box(
        visible.leaf_box(&object(&document, clip)),
        Point::new(50.0, 0.0),
        Point::new(70.0, 20.0),
    );
}

#[test]
fn a_nested_chain_boxes_inside_every_clip() {
    // Criterion 15: rectangle in a circle in a square; the inner clip is hidden.
    let document = Document::new(1);
    let content = rect(&document, 0.0, 0.0, 100.0, 100.0);
    let inner = circle(&document, Point::new(50.0, 50.0), 30.0);
    let outer = rect(&document, 0.0, 0.0, 40.0, 100.0);
    let visible = GroupVisible::new(
        object(&document, outer),
        vec![
            member(&document, content, &[inner, outer]),
            VisibleMember {
                is_clip: true,
                ..member(&document, inner, &[outer])
            },
        ],
    );
    assert_box(
        visible.leaf_box(&object(&document, content)),
        Point::new(20.0, 50.0 - (30.0f64 * 30.0f64 - 10.0f64 * 10.0f64).sqrt()),
        Point::new(40.0, 50.0 + (30.0f64 * 30.0f64 - 10.0f64 * 10.0f64).sqrt()),
    );
    assert_eq!(
        visible.leaf_box(&object(&document, inner)),
        Some(LeafBox::Hidden)
    );
    assert_eq!(
        visible.leaf_box(&object(&document, outer)),
        Some(LeafBox::Hidden)
    );
}

#[test]
fn reuse_keeps_translates_and_recomputes() {
    // ADR 0109 §5: a style edit keeps, a move translates, a scale recomputes.
    let document = Document::new(1);
    let content = rect(&document, 0.0, 0.0, 100.0, 50.0);
    let clip = rect(&document, 30.0, 10.0, 40.0, 20.0);
    let build = || {
        GroupVisible::new(
            object(&document, clip),
            vec![member(&document, content, &[clip])],
        )
    };
    let old = Arc::new(build());
    let kept = GroupVisible::reuse(&old, build());
    assert!(
        Arc::ptr_eq(&old, &kept),
        "unchanged outlines keep the entry"
    );
    assert_box(
        old.leaf_box(&object(&document, content)),
        Point::new(30.0, 10.0),
        Point::new(70.0, 30.0),
    );
    document
        .translate_objects(&[content, clip], Vec2::new(5.0, -2.0))
        .unwrap();
    let moved = GroupVisible::reuse(&old, build());
    assert!(
        moved.is_computed(),
        "a translation moves the computed boxes"
    );
    assert_box(
        moved.leaf_box(&object(&document, content)),
        Point::new(35.0, 8.0),
        Point::new(75.0, 28.0),
    );
    let fresh = Arc::new(build());
    let not_computed = GroupVisible::reuse(&fresh, build());
    assert!(Arc::ptr_eq(&fresh, &not_computed));
    document
        .translate_objects(&[clip], Vec2::new(10.0, 0.0))
        .unwrap();
    let changed = GroupVisible::reuse(&moved, build());
    assert!(
        !changed.is_computed(),
        "the clip moved alone: recomputed on demand"
    );
    assert_box(
        changed.leaf_box(&object(&document, content)),
        Point::new(45.0, 8.0),
        Point::new(85.0, 28.0),
    );
}

#[test]
fn the_mask_counts_the_outermost_group_and_others_by_their_own_box() {
    let document = Document::new(1);
    let content = rect(&document, 0.0, 0.0, 100.0, 50.0);
    let clip = rect(&document, 30.0, 10.0, 40.0, 20.0);
    let free = rect(&document, 200.0, 0.0, 10.0, 10.0);
    let visible = Arc::new(GroupVisible::new(
        object(&document, clip),
        vec![member(&document, content, &[clip])],
    ));
    let mut mask = crate::ClipMask::default();
    mask.add_group(&object(&document, clip), &[content], &visible);
    let own = |o: &ObjectSnapshot| Some(crate::object_bounds::object_outline_bounds(o));
    assert_box(
        mask.counted_box(&object(&document, content), own),
        Point::new(30.0, 10.0),
        Point::new(70.0, 30.0),
    );
    assert_eq!(
        mask.counted_box(&object(&document, clip), own),
        Some(LeafBox::Hidden)
    );
    assert_box(
        mask.counted_box(&object(&document, free), own),
        Point::new(200.0, 0.0),
        Point::new(210.0, 10.0),
    );
    assert_eq!(mask.counted_box(&object(&document, free), |_| None), None);
}

#[test]
fn a_live_leaf_mapped_by_a_drag_counts_by_its_mapped_pieces() {
    // Criterion 9 during a drag: the same ids twice the size, no kernel run again.
    let (held, live) = (Document::new(1), Document::new(1));
    let content = rect(&held, 0.0, 0.0, 100.0, 50.0);
    let clip = circle(&held, Point::new(90.0, 25.0), 20.0);
    assert_eq!(rect(&live, 0.0, 0.0, 200.0, 100.0), content);
    assert_eq!(circle(&live, Point::new(180.0, 50.0), 40.0), clip);
    let visible = GroupVisible::new(object(&held, clip), vec![member(&held, content, &[clip])]);
    assert_box(
        visible.leaf_box(&object(&live, content)),
        Point::new(140.0, 50.0 - 40.0),
        Point::new(200.0, 50.0 + 40.0),
    );
}

/// Content 0..100 squared clipped by 30..70 x 0..40, as units of the root with the mask.
fn clipped_units() -> (Document, NodeId, NodeId, crate::Units) {
    let document = Document::new(1);
    let content = rect(&document, 0.0, 0.0, 100.0, 100.0);
    let clip = rect(&document, 30.0, 0.0, 40.0, 40.0);
    document.set_clip(&[content, clip]).unwrap();
    let visible = Arc::new(GroupVisible::new(
        object(&document, clip),
        vec![member(&document, content, &[clip])],
    ));
    let mut mask = crate::ClipMask::default();
    mask.add_group(&object(&document, clip), &[content], &visible);
    let units = crate::Units::build(&document, None).with_clips(Arc::new(mask));
    (document, content, clip, units)
}

#[test]
fn the_marquee_measures_a_clip_group_by_its_visible_part() {
    // Criterion 9: Contain takes it although the hidden part leaves the rectangle; Touch across
    // only the hidden part takes nothing.
    let (document, content, clip, units) = clipped_units();
    let objects = vec![object(&document, content)];
    let tolerance = curvyo_document_core::Tolerance::from_mm(0.01);
    let contained = crate::units_in_marquee(
        &objects,
        &units,
        Point::new(25.0, -5.0),
        Point::new(75.0, 45.0),
        crate::MarqueeMode::Contain,
        tolerance,
    );
    assert_eq!(units.widen(&contained), vec![content, clip]);
    let hidden = crate::units_in_marquee(
        &objects,
        &units,
        Point::new(0.0, 60.0),
        Point::new(20.0, 90.0),
        crate::MarqueeMode::Touch,
        tolerance,
    );
    assert!(hidden.is_empty(), "{hidden:?}");
}

#[test]
fn the_lasso_across_only_the_hidden_part_takes_nothing() {
    // Criterion 9: the lasso's samples count only where the content shows (its outline, the
    // rectangle being unfilled: the left edge is hidden, the top edge shows from 30 to 70).
    let (document, content, _, units) = clipped_units();
    let objects = vec![object(&document, content)];
    let tolerance = curvyo_document_core::Tolerance::from_mm(1.0);
    let along = |line: &[Point]| {
        crate::hit_test_object::hit_test_objects_along_with_artwork(
            &objects,
            line,
            tolerance,
            (
                &crate::variable_artwork::synchronous_artwork,
                units.clip_mask(),
            ),
        )
    };
    assert_eq!(
        along(&[Point::new(-5.0, 60.0), Point::new(25.0, 60.0)]),
        Vec::<NodeId>::new()
    );
    assert_eq!(
        along(&[Point::new(40.0, -3.0), Point::new(40.0, 3.0)]),
        vec![content]
    );
}
