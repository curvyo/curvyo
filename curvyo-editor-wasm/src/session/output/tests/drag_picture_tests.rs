//! The dot picture of an image on a laser page follows a Select drag (`specs/7v46-add-page-plus`
//! criteria 21 to 24, 27, 28; ADR items 6 to 8): the cached picture is moved by the drag's offset,
//! never remade, and Escape and the drawing page are as before.

#![allow(clippy::unwrap_used)]

use curvyo_document_core::{AssetHash, NodeId, ObjectSnapshot, Point};
use curvyo_render_core::DrawList;

use super::raster_tests::{engraved_image, half_black_png, image_op, laser_page, place_image};
use crate::session::{Session, Tool};

/// The corner of the frame's top-left and the asset of every image quad of the frame.
fn quads(s: &Session) -> Vec<(AssetHash, Point)> {
    let list: DrawList = s.draw_list();
    list.images
        .iter()
        .map(|q| (q.asset.clone(), q.corners[0]))
        .collect()
}

/// The drawn picture quads that are no document asset: the dot pictures.
fn dots(s: &Session, image: NodeId) -> Vec<Point> {
    let Some(ObjectSnapshot::Image(own)) = s.document.object(image) else {
        panic!("an image")
    };
    quads(s)
        .into_iter()
        .filter(|(asset, _)| *asset != own.asset)
        .map(|(_, corner)| corner)
        .collect()
}

/// The middle of the image's frame.
fn middle(s: &Session, image: NodeId) -> Point {
    let Some(ObjectSnapshot::Image(own)) = s.document.object(image) else {
        panic!("an image")
    };
    let c = own.corners();
    Point::new(f64::midpoint(c[0].x, c[2].x), f64::midpoint(c[0].y, c[2].y))
}

/// Presses the image's middle and drags it by `(dx, dy)` mm; the press point.
fn drag(s: &mut Session, image: NodeId, by: (f64, f64)) -> Point {
    let from = middle(s, image);
    drag_at(s, image, from, by)
}

/// Presses at `from` on `object` and drags it by `(dx, dy)` mm.
fn drag_at(s: &mut Session, object: NodeId, from: Point, (dx, dy): (f64, f64)) -> Point {
    s.set_tool(Tool::Select);
    s.selection.set(&[object]);
    s.pointer_down(from, false);
    s.pointer_hover(Point::new(from.x + dx, from.y + dy), false, false);
    from
}

fn assert_moved(before: &[Point], after: &[Point], (dx, dy): (f64, f64)) {
    assert_eq!(before.len(), after.len());
    assert!(!before.is_empty(), "the dots are drawn");
    for (b, a) in before.iter().zip(after) {
        assert!(
            (a.x - b.x - dx).abs() < 0.01 && (a.y - b.y - dy).abs() < 0.01,
            "{b:?} -> {a:?}"
        );
    }
}

#[test]
fn criterion_21_the_dots_move_by_the_drag_offset_without_a_remake() {
    let (mut s, image, _) = engraved_image();
    s.resize_viewport(1200.0, 900.0);
    let before = dots(&s, image);
    let rendered = s.output.raster.rendered.get();
    drag(&mut s, image, (10.0, 5.0));
    assert_moved(&before, &dots(&s, image), (10.0, 5.0));
    // A second pointer move: still moved by the offset from the committed place.
    let from = s.pointer_position.unwrap();
    s.pointer_hover(Point::new(from.x + 5.0, from.y + 5.0), false, false);
    assert_moved(&before, &dots(&s, image), (15.0, 10.0));
    assert_eq!(
        s.output.raster.rendered.get(),
        rendered,
        "no picture is made again during the drag"
    );
}

#[test]
fn criterion_27_escape_restores_the_dots_and_writes_nothing() {
    let (mut s, image, _) = engraved_image();
    s.resize_viewport(1200.0, 900.0);
    let before = dots(&s, image);
    let steps = s.undo_len();
    drag(&mut s, image, (10.0, 5.0));
    s.escape();
    assert_eq!(dots(&s, image), before);
    assert_eq!(s.undo_len(), steps);
}

#[test]
fn criterion_22_the_dots_are_at_the_dropped_place_after_the_release() {
    let (mut s, image, _) = engraved_image();
    s.resize_viewport(1200.0, 900.0);
    let before = dots(&s, image);
    let from = drag(&mut s, image, (10.0, 5.0));
    s.pointer_up(Point::new(from.x + 10.0, from.y + 5.0), false, false);
    assert_moved(&before, &dots(&s, image), (10.0, 5.0));
}

#[test]
fn criterion_24_a_clone_of_the_image_moves_its_dots() {
    let mut s = laser_page();
    let image = place_image(
        &s,
        &half_black_png(8, 8),
        "Photo 1",
        (50.0, 50.0, 20.0, 10.0),
    );
    s.selection.set(&[image]);
    s.linked_clone();
    let clone = s.selection.ids()[0];
    s.document
        .translate_objects(&[clone], curvyo_document_core::Vec2::new(30.0, 0.0))
        .unwrap();
    image_op(&mut s, &[image, clone]);
    s.resize_viewport(1200.0, 900.0);
    let before = dots(&s, image);
    assert_eq!(before.len(), 2, "one picture each");
    // The picture covers 20 x 10 mm from the dots' corner.
    let from = Point::new(before[0].x + 10.0, before[0].y + 5.0);
    drag_at(&mut s, clone, from, (0.0, 12.0));
    let after = dots(&s, image);
    let moved = before
        .iter()
        .zip(&after)
        .filter(|(b, a)| (a.y - b.y - 12.0).abs() < 0.01 && (a.x - b.x).abs() < 0.01)
        .count();
    assert_eq!(
        moved, 1,
        "only the dragged clone's dots move: {before:?} {after:?}"
    );
}

#[test]
fn a_copy_drag_leaves_the_original_dots_and_adds_the_moved_copy() {
    let (mut s, image, _) = engraved_image();
    s.resize_viewport(1200.0, 900.0);
    let before = dots(&s, image);
    let from = middle(&s, image);
    s.set_tool(Tool::Select);
    s.selection.set(&[image]);
    s.pointer_down(from, false);
    s.modifiers_changed(false, true, false);
    s.pointer_hover(Point::new(from.x + 10.0, from.y), false, true);
    let after = dots(&s, image);
    assert_eq!(after.len(), 2 * before.len());
    assert!(after.contains(&before[0]), "the original stays");
}

#[test]
fn the_dots_are_drawn_the_same_on_two_frames_without_a_drag() {
    let (mut s, image, _) = engraved_image();
    s.resize_viewport(1200.0, 900.0);
    let first = dots(&s, image);
    assert_ne!(first.len(), 0);
    assert_eq!(first, dots(&s, image));
}
