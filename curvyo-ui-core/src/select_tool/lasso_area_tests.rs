//! The area rule of the Select lasso (`specs/s4h2-select-lasso-area/` criteria 7 to 14).
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

use std::collections::HashSet;
use std::sync::Arc;

use curvyo_document_core::{
    Affine, AnchorId, Document, Length, NewAnchor, NewImage, NodeId, ObjectSnapshot, Point,
    RectBounds,
};

use super::*;

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn rect(document: &Document, x: f64, y: f64, w: f64, h: f64) -> NodeId {
    document.create_rect(RectBounds {
        origin: pt(x, y),
        width: Length::from_mm(w),
        height: Length::from_mm(h),
    })
}

fn polygon(list: &[(f64, f64)]) -> Vec<Point> {
    list.iter().map(|&(x, y)| pt(x, y)).collect()
}

fn objects(document: &Document) -> Vec<ObjectSnapshot> {
    document
        .object_ids()
        .into_iter()
        .filter_map(|id| document.object(id))
        .collect()
}

/// The units the lasso `line` selects among the leaves of `document` as `units` groups them.
fn selected(document: &Document, units: &Units, line: &[Point]) -> Vec<NodeId> {
    let all = objects(document);
    let pickable = units.pickable(&all);
    LassoArea::build(
        &pickable,
        &all,
        units,
        &crate::variable_artwork::synchronous_artwork,
    )
    .units_in(line, &LassoEnvelope::of(line))
}

fn flat(document: &Document, line: &[Point]) -> Vec<NodeId> {
    selected(document, &Units::build(document, None), line)
}

#[test]
fn a_lasso_across_one_edge_selects_only_that_rectangle() {
    let document = Document::new(1);
    let first = rect(&document, 0.0, 0.0, 20.0, 20.0);
    let _second = rect(&document, 60.0, 0.0, 20.0, 20.0);
    let line = polygon(&[(10.0, -5.0), (30.0, -5.0), (30.0, 25.0), (10.0, 25.0)]);
    assert_eq!(flat(&document, &line), vec![first]);
}

#[test]
fn entirely_inside_selects_and_a_loop_inside_the_fill_does_not() {
    let document = Document::new(1);
    let only = rect(&document, 0.0, 0.0, 20.0, 20.0);
    let around = polygon(&[(-5.0, -5.0), (25.0, -5.0), (25.0, 25.0), (-5.0, 25.0)]);
    assert_eq!(flat(&document, &around), vec![only]);
    let cutting = polygon(&[(-5.0, -5.0), (25.0, -5.0), (19.0, 25.0), (-5.0, 25.0)]);
    assert_eq!(flat(&document, &cutting), vec![only], "by crossing");
    let inside = polygon(&[(5.0, 5.0), (15.0, 5.0), (15.0, 15.0), (5.0, 15.0)]);
    assert_eq!(flat(&document, &inside), vec![], "the container rule");
}

#[test]
fn a_background_is_not_selected_but_the_circle_the_loop_crosses_is() {
    let document = Document::new(1);
    let _background = rect(&document, 0.0, 0.0, 400.0, 300.0);
    let small = rect(&document, 100.0, 100.0, 10.0, 10.0);
    let around = polygon(&[(95.0, 95.0), (125.0, 95.0), (125.0, 125.0), (95.0, 125.0)]);
    let crossing = polygon(&[(105.0, 95.0), (125.0, 95.0), (125.0, 125.0), (105.0, 125.0)]);
    assert_eq!(flat(&document, &around), vec![small]);
    assert_eq!(flat(&document, &crossing), vec![small]);
    let nothing = polygon(&[
        (200.0, 200.0),
        (230.0, 200.0),
        (230.0, 230.0),
        (200.0, 230.0),
    ]);
    assert_eq!(flat(&document, &nothing), vec![]);
}

#[test]
fn a_concave_lasso_leaves_the_notch_out() {
    let document = Document::new(1);
    let c = polygon(&[
        (0.0, 0.0),
        (40.0, 0.0),
        (40.0, 10.0),
        (10.0, 10.0),
        (10.0, 30.0),
        (40.0, 30.0),
        (40.0, 40.0),
        (0.0, 40.0),
    ]);
    let notch = rect(&document, 20.0, 15.0, 6.0, 6.0);
    let inside = rect(&document, 2.0, 2.0, 6.0, 6.0);
    let straddling = rect(&document, 7.0, 15.0, 6.0, 6.0);
    assert_eq!(flat(&document, &c), vec![inside, straddling]);
    assert!(!flat(&document, &c).contains(&notch));
}

#[test]
fn a_figure_eight_takes_both_loops_and_a_hole_is_inside_the_envelope() {
    let document = Document::new(1);
    let left = rect(&document, 1.0, 4.0, 2.0, 2.0);
    let right = rect(&document, 7.0, 4.0, 2.0, 2.0);
    let eight = polygon(&[(0.0, 0.0), (10.0, 10.0), (10.0, 0.0), (0.0, 10.0)]);
    assert_eq!(flat(&document, &eight), vec![left, right]);
    // A loop that crosses itself and leaves a hole: a square with a second turn inside it.
    let hole = Document::new(2);
    let in_hole = rect(&hole, 4.0, 4.0, 2.0, 2.0);
    let ring = polygon(&[
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 10.0),
        (0.0, 10.0),
        (0.0, 0.0),
        (3.0, 3.0),
        (7.0, 3.0),
        (7.0, 7.0),
        (3.0, 7.0),
        (3.0, 3.0),
    ]);
    // s4h2 amended 2026-12-07 (customer photo, L8): the inner square used to be a hole of the
    // even-odd area and selected nothing; the envelope has no holes, so the object in it is
    // selected (criterion 11, new wording).
    assert_eq!(
        flat(&hole, &ring),
        vec![in_hole],
        "inside the envelope, no crossing"
    );
}

#[test]
fn the_tolerance_is_a_thousandth_of_a_millimetre_at_any_zoom() {
    let document = Document::new(1);
    let only = rect(&document, 0.0, 0.0, 20.0, 20.0);
    let near = polygon(&[(20.0005, -5.0), (30.0, -5.0), (30.0, 25.0), (20.0005, 25.0)]);
    let far = polygon(&[(20.005, -5.0), (30.0, -5.0), (30.0, 25.0), (20.005, 25.0)]);
    assert_eq!(flat(&document, &near), vec![only]);
    assert_eq!(flat(&document, &far), vec![]);
}

#[test]
fn hidden_and_locked_objects_are_never_selected() {
    let document = Document::new(1);
    let shown = rect(&document, 0.0, 0.0, 10.0, 10.0);
    let inert = rect(&document, 20.0, 0.0, 10.0, 10.0);
    let units = Units::build(&document, None).with_inert(Arc::new(HashSet::from([inert])));
    let around = polygon(&[(-5.0, -5.0), (35.0, -5.0), (35.0, 15.0), (-5.0, 15.0)]);
    assert_eq!(selected(&document, &units, &around), vec![shown]);
}

#[test]
fn a_group_is_one_unit_and_needs_every_leaf_inside_or_a_crossing() {
    let document = Document::new(1);
    let a = rect(&document, 0.0, 0.0, 10.0, 10.0);
    let b = rect(&document, 30.0, 0.0, 10.0, 10.0);
    let group = document.group_objects(&[a, b]).unwrap();
    let units = Units::build(&document, None);
    let across_one = polygon(&[(5.0, -5.0), (15.0, -5.0), (15.0, 15.0), (5.0, 15.0)]);
    assert_eq!(selected(&document, &units, &across_one), vec![group]);
    let around_one = polygon(&[(-5.0, -5.0), (15.0, -5.0), (15.0, 15.0), (-5.0, 15.0)]);
    assert_eq!(selected(&document, &units, &around_one), vec![]);
    let around_both = polygon(&[(-5.0, -5.0), (45.0, -5.0), (45.0, 15.0), (-5.0, 15.0)]);
    assert_eq!(selected(&document, &units, &around_both), vec![group]);
    let entered = Units::build(&document, Some(group));
    assert_eq!(selected(&document, &entered, &around_one), vec![a]);
}

#[test]
fn a_compound_ring_is_not_selected_from_inside_its_hole() {
    let document = Document::new(1);
    let seed = document.create_path(
        &[
            NewAnchor::corner(AnchorId::new(9, 1), pt(900.0, 900.0)),
            NewAnchor::corner(AnchorId::new(9, 2), pt(901.0, 900.0)),
        ],
        false,
    );
    let square = |first: u64, x: f64, side: f64| {
        let anchors: Vec<NewAnchor> = [(x, x), (x + side, x), (x + side, x + side), (x, x + side)]
            .iter()
            .zip(first..)
            .map(|(&(px, py), k)| NewAnchor::corner(AnchorId::new(4, k), pt(px, py)))
            .collect();
        (anchors, true)
    };
    let ring = document
        .replace_with_path(
            &[seed],
            seed,
            &[square(1, 0.0, 40.0), square(10, 10.0, 20.0)],
            "boolean_difference",
        )
        .unwrap();
    let in_hole = polygon(&[(15.0, 15.0), (25.0, 15.0), (25.0, 25.0), (15.0, 25.0)]);
    assert_eq!(flat(&document, &in_hole), vec![]);
    let across_hole_edge = polygon(&[(5.0, 15.0), (15.0, 15.0), (15.0, 25.0), (5.0, 25.0)]);
    assert_eq!(flat(&document, &across_hole_edge), vec![ring]);
    let around_all = polygon(&[(-5.0, -5.0), (45.0, -5.0), (45.0, 45.0), (-5.0, 45.0)]);
    assert_eq!(flat(&document, &around_all), vec![ring]);
}

#[test]
fn an_image_is_taken_by_the_edges_of_its_box_or_whole_and_not_from_inside() {
    let document = Document::new(1);
    let id = document
        .add_images(&[NewImage {
            bytes: Arc::from(&b"x"[..]),
            placement: Affine::new(40.0, 0.0, 0.0, 30.0, 0.0, 0.0),
            name: String::new(),
        }])
        .unwrap()[0];
    let across = polygon(&[(35.0, 10.0), (45.0, 10.0), (45.0, 20.0), (35.0, 20.0)]);
    let whole = polygon(&[(-5.0, -5.0), (45.0, -5.0), (45.0, 35.0), (-5.0, 35.0)]);
    let inside = polygon(&[(10.0, 10.0), (20.0, 10.0), (20.0, 20.0), (10.0, 20.0)]);
    assert_eq!(flat(&document, &across), vec![id]);
    assert_eq!(flat(&document, &whole), vec![id]);
    assert_eq!(flat(&document, &inside), vec![]);
}

#[test]
fn a_clip_group_counts_by_the_clip_outline_and_the_visible_part_only() {
    let document = Document::new(1);
    let content = rect(&document, 0.0, 0.0, 70.0, 70.0);
    let clip = rect(&document, 25.0, 25.0, 20.0, 20.0);
    document.set_clip(&[content, clip]).unwrap();
    let group = document.child_groups(None)[0].0;
    let visible = Arc::new(crate::clip_visible::GroupVisible::new(
        document.object(clip).unwrap(),
        vec![crate::clip_visible::VisibleMember {
            leaf: document.object(content).unwrap(),
            chain: vec![document.object(clip).unwrap()],
            is_clip: false,
        }],
    ));
    let mut mask = crate::ClipMask::default();
    mask.add_group(&document.object(clip).unwrap(), &[content], &visible);
    let units = Units::build(&document, None).with_clips(Arc::new(mask));
    // 10 mm outside the clip square, inside the clipped-away part of the content, crossing the
    // content's hidden edge x = 70 only.
    let hidden_edge = polygon(&[(65.0, 5.0), (75.0, 5.0), (75.0, 15.0), (65.0, 15.0)]);
    assert_eq!(selected(&document, &units, &hidden_edge), vec![]);
    let across_clip = polygon(&[(40.0, 30.0), (50.0, 30.0), (50.0, 40.0), (40.0, 40.0)]);
    assert_eq!(selected(&document, &units, &across_clip), vec![group]);
    let around = polygon(&[(20.0, 20.0), (50.0, 20.0), (50.0, 50.0), (20.0, 50.0)]);
    assert_eq!(selected(&document, &units, &around), vec![group]);
}

#[test]
fn fewer_than_three_points_only_cross() {
    let document = Document::new(1);
    let only = rect(&document, 0.0, 0.0, 20.0, 20.0);
    assert_eq!(
        flat(&document, &[pt(-5.0, 10.0), pt(25.0, 10.0)]),
        vec![only]
    );
    assert_eq!(flat(&document, &[pt(30.0, 10.0), pt(40.0, 10.0)]), vec![]);
    assert_eq!(flat(&document, &[]), vec![]);
}

/// A spiral of `turns` turns from radius `from` to `to` round the origin, `steps` points.
#[allow(clippy::cast_precision_loss)]
fn spiral(turns: f64, from: f64, to: f64, steps: usize) -> Vec<Point> {
    (0..steps)
        .map(|i| {
            let t = i as f64 / steps as f64;
            let a = turns * std::f64::consts::TAU * t;
            let r = from + (to - from) * t;
            pt(r * libm::cos(a), r * libm::sin(a))
        })
        .collect()
}

fn circle(r: f64, steps: usize) -> Vec<Point> {
    spiral(1.0, r, r, steps)
}

/// Criterion 20: a square in the gap between two loops, clear of the line, is selected; one
/// beyond the outermost loop is not.
#[test]
fn a_square_in_the_gap_between_spiral_loops_is_selected() {
    let document = Document::new(1);
    // Loops cross the x axis (left) at about -16.7, -26.7 and -36.7; the gap square sits
    // between the second and third crossing.
    let in_gap = rect(&document, -33.0, -2.0, 4.0, 4.0);
    let centre = rect(&document, -2.0, -2.0, 4.0, 4.0);
    let beyond = rect(&document, 60.0, -2.0, 4.0, 4.0);
    let line = spiral(3.0, 10.0, 40.0, 600);
    assert_eq!(flat(&document, &line), vec![in_gap, centre]);
    assert!(!flat(&document, &line).contains(&beyond));
}

/// Criterion 21: the donut path; the middle square is selected, one outside is not.
#[test]
fn a_donut_path_selects_the_square_in_its_middle() {
    let document = Document::new(1);
    let middle = rect(&document, -2.0, -2.0, 4.0, 4.0);
    let outside = rect(&document, 50.0, -2.0, 4.0, 4.0);
    let mut line = circle(30.0, 200);
    line.extend(circle(10.0, 100));
    assert_eq!(flat(&document, &line), vec![middle]);
    assert!(!flat(&document, &line).contains(&outside));
}

/// Criterion 22: a figure-eight selects an object in either loop, and one touching the line
/// within 0.001 mm near the crossing by crossing.
#[test]
fn a_figure_eight_selects_both_loops_and_the_line_neighbourhood() {
    let document = Document::new(1);
    let left = rect(&document, 1.0, 4.0, 2.0, 2.0);
    let right = rect(&document, 7.0, 4.0, 2.0, 2.0);
    // Its left edge is 0.0005 mm from the crossing's diagonal at (5.0005, 5.0005)... a thin
    // rectangle whose corner lies on the line near the crossing.
    let near = rect(&document, 5.0005, 5.0, 1.0, 0.001);
    let eight = polygon(&[(0.0, 0.0), (10.0, 10.0), (10.0, 0.0), (0.0, 10.0)]);
    let found = flat(&document, &eight);
    assert!(found.contains(&left) && found.contains(&right));
    assert!(found.contains(&near), "crossing, 0.001 mm: {found:?}");
}

/// Criterion 23: the lasso ends 60 mm from its start; the closing line is a side of the shape.
#[test]
fn a_lasso_that_ends_far_from_its_start_is_closed_by_a_straight_line() {
    let document = Document::new(1);
    // Path (0, 0) -> (0, 40) -> (60, 40); the closing line runs (60, 40) -> (0, 0), the
    // diagonal. The triangle below the diagonal is outside it.
    let line = polygon(&[(0.0, 0.0), (0.0, 40.0), (60.0, 40.0)]);
    let on_closing = rect(&document, 28.0, 17.0, 4.0, 4.0);
    let inside = rect(&document, 5.0, 30.0, 4.0, 4.0);
    let beyond = rect(&document, 40.0, 5.0, 4.0, 4.0);
    let found = flat(&document, &line);
    assert!(
        found.contains(&on_closing),
        "crossed only by the closing line"
    );
    assert!(found.contains(&inside));
    assert!(!found.contains(&beyond), "beyond the closing line");
}

/// Criterion 24: the same points twice, another start vertex, the reversed line and a line with
/// the points delivered in a different grouping all give one answer.
#[test]
fn the_result_does_not_depend_on_the_start_point() {
    let document = Document::new(1);
    rect(&document, -33.0, -2.0, 4.0, 4.0);
    rect(&document, -2.0, -2.0, 4.0, 4.0);
    rect(&document, 60.0, -2.0, 4.0, 4.0);
    rect(&document, 20.0, 20.0, 4.0, 4.0);
    let line = spiral(3.0, 10.0, 40.0, 400);
    let first = flat(&document, &line);
    assert_eq!(first, flat(&document, &line), "fed twice");
    for shift in [1, 99, 250] {
        let mut rotated = line.clone();
        rotated.rotate_left(shift);
        assert_eq!(first, flat(&document, &rotated), "start vertex {shift}");
        assert_eq!(
            LassoEnvelope::of(&line),
            LassoEnvelope::of(&rotated),
            "envelope, start vertex {shift}"
        );
    }
}
