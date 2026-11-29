//! Blob candidates by look, overlap and touch, and the union (criteria 16, 17, 19, 20).

use curvyo_document_core::{AnchorId, Color, Document, Style};

use super::*;
use crate::boolean::corner_anchors;

fn square(minter: &mut AnchorIdMinter, x: f64, y: f64, side: f64) -> Vec<(Vec<NewAnchor>, bool)> {
    let points = [
        Point::new(x, y),
        Point::new(x + side, y),
        Point::new(x + side, y + side),
        Point::new(x, y + side),
    ];
    vec![(corner_anchors(&points, minter), true)]
}

fn blob_style() -> Style {
    let mut style = Style::default();
    style.fill.enabled = true;
    style.fill.paint = FillPaint::Colour;
    style.stroke.enabled = false;
    style
}

fn object(doc: &Document, outlines: &[(Vec<NewAnchor>, bool)], style: &Style) -> ObjectSnapshot {
    let id = doc.create_outlines(outlines, style).unwrap();
    doc.object(id).unwrap()
}

#[test]
fn a_shape_of_the_same_look_is_a_candidate_and_others_are_not() {
    let doc = Document::new(1);
    let mut minter = AnchorIdMinter::new(2);
    let style = blob_style();
    let same = object(&doc, &square(&mut minter, 0.0, 0.0, 10.0), &style);
    assert!(is_blob_shape(&same, &style.fill));
    let mut red = style.clone();
    red.fill.color = Color { r: 200, g: 0, b: 0 };
    assert!(!is_blob_shape(&same, &red.fill), "another colour");
    let mut stroked = style.clone();
    stroked.stroke.enabled = true;
    let with_stroke = object(&doc, &square(&mut minter, 20.0, 0.0, 10.0), &stroked);
    assert!(
        !is_blob_shape(&with_stroke, &style.fill),
        "a shape with a stroke"
    );
    let mut none = style.clone();
    none.fill.enabled = false;
    let unfilled = object(&doc, &square(&mut minter, 40.0, 0.0, 10.0), &none);
    assert!(!is_blob_shape(&unfilled, &style.fill), "Fill None");
    let open = object(
        &doc,
        &[(square(&mut minter, 60.0, 0.0, 10.0)[0].0.clone(), false)],
        &style,
    );
    assert!(!is_blob_shape(&open, &style.fill), "an open path");
}

#[test]
fn overlapping_candidates_merge_into_one_union_and_touching_ones_do_not() {
    let doc = Document::new(1);
    let mut minter = AnchorIdMinter::new(2);
    let style = blob_style();
    let below = object(&doc, &square(&mut minter, 0.0, 0.0, 10.0), &style);
    let touching = object(&doc, &square(&mut minter, 20.0, 0.0, 10.0), &style);
    let above = object(&doc, &square(&mut minter, 8.0, 8.0, 10.0), &style);
    // The new shape overlaps `below` and `above` and touches `touching` along x = 20.
    let new = square(&mut minter, 5.0, 2.0, 15.0);
    let merge = blob_merge(&new, &[&below, &touching, &above], |_| true, &mut minter).unwrap();
    assert_eq!(
        merge.merged,
        vec![below.id(), above.id()],
        "bottom first, no touch"
    );
    let refused = blob_merge(&new, &[&below, &above], |id| id != below.id(), &mut minter).unwrap();
    assert_eq!(refused.merged, vec![above.id()], "the caller's refusal");
    assert_eq!(merge.outlines.len(), 1);
    let ring: Vec<Point> = merge.outlines[0].0.iter().map(|a| a.point).collect();
    // 10x10 + 15x15 + 10x10 minus the two overlaps (5x8 and 10x9) = 100 + 225 + 100 - 40 - 90.
    let area = curvyo_geometry_core::signed_area_mm2(&ring).abs();
    assert!((area - 295.0).abs() < 1e-6, "{area}");
    let ids: std::collections::HashSet<AnchorId> = merge
        .outlines
        .iter()
        .flat_map(|(a, _)| a.iter().map(|n| n.id))
        .collect();
    assert_eq!(ids.len(), ring.len(), "fresh ids");
}

#[test]
fn a_shape_that_overlaps_nothing_merges_with_nothing() {
    let doc = Document::new(1);
    let mut minter = AnchorIdMinter::new(2);
    let style = blob_style();
    let far = object(&doc, &square(&mut minter, 100.0, 100.0, 10.0), &style);
    let corner = object(&doc, &square(&mut minter, 20.0, 20.0, 10.0), &style);
    let new = square(&mut minter, 0.0, 0.0, 20.0);
    assert!(
        blob_merge(&new, &[&far, &corner], |_| true, &mut minter).is_none(),
        "a point touch is none"
    );
}

#[test]
fn a_ring_left_after_the_merge_keeps_its_hole() {
    let doc = Document::new(1);
    let mut minter = AnchorIdMinter::new(2);
    let style = blob_style();
    // A U; the new bar across its open end closes it into a ring.
    let u = [
        (0.0, 0.0),
        (30.0, 0.0),
        (30.0, 30.0),
        (27.0, 30.0),
        (27.0, 3.0),
        (3.0, 3.0),
        (3.0, 30.0),
        (0.0, 30.0),
    ]
    .map(|(x, y)| Point::new(x, y));
    let objects = [object(
        &doc,
        &[(corner_anchors(&u, &mut minter), true)],
        &style,
    )];
    let points = [
        Point::new(0.0, 27.0),
        Point::new(30.0, 27.0),
        Point::new(30.0, 30.0),
        Point::new(0.0, 30.0),
    ];
    let new = vec![(corner_anchors(&points, &mut minter), true)];
    let refs: Vec<&ObjectSnapshot> = objects.iter().collect();
    let merge = blob_merge(&new, &refs, |_| true, &mut minter).unwrap();
    assert_eq!(merge.merged.len(), 1);
    assert_eq!(merge.outlines.len(), 2, "the outer outline and the hole");
}
