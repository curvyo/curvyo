//! `clip_region` against `specs/0067-clipping` criteria 8, 15, 18 to 20: the Intersection of
//! `crate::boolean` is the oracle of every closed case.
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

use super::*;
use crate::visible_region::tests::disc;
use crate::{BooleanOp, OutlineTriple, boolean, signed_area_mm2};
use curvyo_document_core::Vec2;

const TOLERANCE: Tolerance = CLIP_TOLERANCE;

fn corners(points: &[(f64, f64)]) -> Vec<OutlineTriple> {
    points
        .iter()
        .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
        .collect()
}

fn rectangle(x: f64, y: f64, w: f64, h: f64) -> Vec<OutlineTriple> {
    corners(&[(x, y), (x + w, y), (x + w, y + h), (x, y + h)])
}

fn reversed(anchors: &[OutlineTriple]) -> Vec<OutlineTriple> {
    anchors.iter().rev().map(|&(p, a, b)| (p, b, a)).collect()
}

fn moved(anchors: &[OutlineTriple], dx: f64, dy: f64) -> Vec<OutlineTriple> {
    anchors
        .iter()
        .map(|&(p, a, b)| (Point::new(p.x + dx, p.y + dy), a, b))
        .collect()
}

fn star(points: usize, outer: f64, inner: f64) -> Vec<OutlineTriple> {
    let tips: Vec<(f64, f64)> = (0..points * 2)
        .map(|i| {
            #[allow(clippy::cast_precision_loss)]
            let angle = std::f64::consts::PI * i as f64 / points as f64;
            let r = if i % 2 == 0 { outer } else { inner };
            (r * libm::cos(angle), r * libm::sin(angle))
        })
        .collect();
    corners(&tips)
}

fn closed(anchors: &[OutlineTriple]) -> Outline<'_> {
    Outline::new(anchors, true)
}

fn area_of(clips: &[&[Outline<'_>]]) -> ClipArea {
    ClipArea::of_chain(clips, TOLERANCE).unwrap()
}

/// Criterion 18's oracle: the clipped content equals the Intersection of content and clip.
fn assert_matches_intersection(content: &[Outline<'_>], clip: &[Outline<'_>]) {
    let area = area_of(&[clip]);
    let clipped = clip_closed(content, &area, TOLERANCE).unwrap();
    let oracle = boolean(BooleanOp::Intersection, &[content, clip], TOLERANCE).unwrap();
    assert_eq!(clipped, oracle.outlines(), "the Intersection node for node");
}

#[test]
fn a_rectangle_clipped_by_a_circle_is_their_intersection() {
    let content = rectangle(-50.0, -25.0, 100.0, 50.0);
    let circle = disc(20.0);
    assert_matches_intersection(&[closed(&content)], &[closed(&circle)]);
}

#[test]
fn a_point_is_inside_a_ring_area_by_the_nonzero_rule() {
    // Criterion 27's dot test, the one point-in-area of every crate (architect review R3).
    let outer = disc(30.0);
    let hole = reversed(&disc(10.0));
    let area = area_of(&[&[closed(&outer), closed(&hole)]]);
    assert!(area.contains(Point::new(20.0, 0.0)), "on the ring");
    assert!(!area.contains(Point::new(0.0, 0.0)), "in the hole");
    assert!(!area.contains(Point::new(40.0, 0.0)), "outside");
    assert!(
        !ClipArea::default().contains(Point::new(0.0, 0.0)),
        "an empty area"
    );
}

#[test]
fn a_ring_clip_shows_a_ring() {
    // Criterion 8: a hole in the clip is a hole in what shows.
    let content = rectangle(-50.0, -50.0, 100.0, 100.0);
    let outer = disc(30.0);
    let hole = reversed(&disc(10.0));
    let ring = [closed(&outer), closed(&hole)];
    assert_matches_intersection(&[closed(&content)], &ring);
    let clipped = clip_closed(&[closed(&content)], &area_of(&[&ring]), TOLERANCE).unwrap();
    assert_eq!(clipped.len(), 2, "an outer outline and its hole");
    assert!(clipped.iter().any(|o| signed_area_mm2(o) < 0.0), "a hole");
}

#[test]
fn a_star_and_compound_content_with_holes_match_the_intersection() {
    let content_outer = rectangle(-40.0, -40.0, 80.0, 80.0);
    let content_hole = reversed(&rectangle(-10.0, -10.0, 20.0, 20.0));
    let compound = [closed(&content_outer), closed(&content_hole)];
    let clip = star(5, 45.0, 20.0);
    assert_matches_intersection(&compound, &[closed(&clip)]);
    let rotated = star(7, 35.0, 30.0);
    assert_matches_intersection(&[closed(&content_outer)], &[closed(&rotated)]);
}

#[test]
fn a_nested_clip_is_the_intersection_of_all_three() {
    // Criterion 15: a rectangle clipped by a circle, clipped again by a smaller square.
    let content = rectangle(-50.0, -25.0, 100.0, 50.0);
    let circle = disc(20.0);
    let square = rectangle(0.0, -30.0, 30.0, 60.0);
    let area = area_of(&[&[closed(&circle)], &[closed(&square)]]);
    let clipped = clip_closed(&[closed(&content)], &area, TOLERANCE).unwrap();
    let oracle = boolean(
        BooleanOp::Intersection,
        &[&[closed(&content)], &[closed(&circle)], &[closed(&square)]],
        TOLERANCE,
    )
    .unwrap();
    assert_eq!(clipped, oracle.outlines());
}

#[test]
fn content_outside_the_clip_gives_nothing() {
    // Criterion 20: an empty visible region is an empty list, not an error.
    let content = rectangle(100.0, 100.0, 10.0, 10.0);
    let circle = disc(20.0);
    let area = area_of(&[&[closed(&circle)]]);
    assert_eq!(
        clip_closed(&[closed(&content)], &area, TOLERANCE).unwrap(),
        Vec::<Vec<Point>>::new()
    );
    let apart = area_of(&[&[closed(&circle)], &[closed(&moved(&circle, 100.0, 0.0))]]);
    assert!(apart.is_empty(), "two clips that share nothing");
    assert_eq!(
        clip_closed(&[closed(&content)], &apart, TOLERANCE).unwrap(),
        Vec::<Vec<Point>>::new()
    );
}

fn length(piece: &[Point]) -> f64 {
    piece
        .windows(2)
        .map(|w| {
            ((w[1].x - w[0].x) * (w[1].x - w[0].x) + (w[1].y - w[0].y) * (w[1].y - w[0].y)).sqrt()
        })
        .sum()
}

#[test]
fn a_line_through_a_circle_gives_one_open_piece_of_its_diameter() {
    // Criterion 19.
    let line = corners(&[(-50.0, 0.0), (50.0, 0.0)]);
    let area = area_of(&[&[closed(&disc(20.0))]]);
    let pieces = clip_open(&[Outline::new(&line, false)], &area, TOLERANCE).unwrap();
    assert_eq!(pieces.len(), 1);
    assert!(
        (length(&pieces[0]) - 40.0).abs() <= 0.01,
        "{}",
        length(&pieces[0])
    );
}

#[test]
fn a_zig_zag_that_enters_three_times_gives_three_pieces() {
    let zig = corners(&[
        (-50.0, -30.0),
        (-10.0, 0.0),
        (-5.0, -30.0),
        (0.0, 0.0),
        (5.0, -30.0),
        (10.0, 0.0),
        (50.0, -30.0),
    ]);
    let area = area_of(&[&[closed(&rectangle(-40.0, -10.0, 80.0, 20.0))]]);
    let pieces = clip_open(&[Outline::new(&zig, false)], &area, TOLERANCE).unwrap();
    assert_eq!(pieces.len(), 3, "{pieces:?}");
}

#[test]
fn an_open_path_wholly_outside_gives_nothing() {
    let line = corners(&[(100.0, 0.0), (150.0, 0.0)]);
    let area = area_of(&[&[closed(&disc(20.0))]]);
    assert_eq!(
        clip_open(&[Outline::new(&line, false)], &area, TOLERANCE).unwrap(),
        Vec::<Vec<Point>>::new()
    );
}

#[test]
fn a_canonical_area_survives_a_round_trip_through_its_outlines() {
    let area = area_of(&[&[closed(&disc(20.0))]]);
    let again = ClipArea::from_outlines(area.outlines().to_vec());
    let content = rectangle(-50.0, -25.0, 100.0, 50.0);
    assert_eq!(
        clip_closed(&[closed(&content)], &area, TOLERANCE).unwrap(),
        clip_closed(&[closed(&content)], &again, TOLERANCE).unwrap()
    );
}

#[test]
fn a_tolerance_inside_the_grid_is_refused() {
    let circle = disc(20.0);
    assert_eq!(
        ClipArea::of_chain(&[&[closed(&circle)]], Tolerance::from_mm(0.001)),
        Err(ClipRegionError::ToleranceTooSmall)
    );
}
