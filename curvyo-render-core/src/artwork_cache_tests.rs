use std::collections::HashSet;

use curvyo_document_core::{
    AnchorId, Color, DashPattern, Document, Length, NewAnchor, ObjectSnapshot, Point, RectBounds,
    StyleEdit, Vec2, ViewTransform,
};

use super::*;
use crate::clip_span::ClipPlan;
use crate::{build_artwork, build_artwork_cached};

fn view(scale: f64) -> ViewTransform {
    ViewTransform::new(scale, Point::new(3.0, -2.0))
}

/// Two filled and stroked curves, a rectangle between them and a dashed line on top.
fn objects() -> Vec<ObjectSnapshot> {
    let document = Document::new(1);
    let curve = |first: u64, x: f64| {
        let anchors: Vec<NewAnchor> = (0..12_u32)
            .map(|n| {
                let angle = std::f64::consts::TAU * f64::from(n) / 12.0;
                let mut anchor = NewAnchor::corner(
                    AnchorId::new(1, first + u64::from(n)),
                    Point::new(x + 10.0 * libm::cos(angle), 10.0 * libm::sin(angle)),
                );
                anchor.handle_out = Vec2::new(-libm::sin(angle), libm::cos(angle));
                anchor
            })
            .collect();
        document.create_path(&anchors, true)
    };
    let red = Color { r: 200, g: 0, b: 0 };
    let filled = |id| {
        document
            .edit_style(&[id], &StyleEdit::FillColor(red))
            .unwrap();
        document
            .edit_style(&[id], &StyleEdit::FillEnabled(true))
            .unwrap();
    };
    filled(curve(1, 0.0));
    let _ = document.create_rect(RectBounds {
        origin: Point::new(5.0, 5.0),
        width: Length::from_mm(8.0),
        height: Length::from_mm(4.0),
    });
    filled(curve(101, 30.0));
    let dashed = document.create_path(
        &[
            NewAnchor::corner(AnchorId::new(1, 201), Point::new(0.0, 20.0)),
            NewAnchor::corner(AnchorId::new(1, 202), Point::new(40.0, 20.0)),
        ],
        false,
    );
    document
        .edit_style(
            &[dashed],
            &StyleEdit::StrokeDash(DashPattern::try_from(vec![2.0, 1.0]).unwrap()),
        )
        .unwrap();
    document
        .object_ids()
        .into_iter()
        .map(|id| document.object(id).unwrap())
        .collect()
}

fn cached(objects: &[ObjectSnapshot], scale: f64, cache: &mut ArtworkCache) -> DrawList {
    build_artwork_cached(
        objects,
        &HashSet::new(),
        &|_| false,
        view(scale),
        &ClipPlan::default(),
        cache,
    )
}

/// `objects` with the first curve moved by `dx`.
fn moved(objects: &[ObjectSnapshot], dx: f64) -> Vec<ObjectSnapshot> {
    let mut objects = objects.to_vec();
    let ObjectSnapshot::Path(path) = &mut objects[0] else {
        panic!("a path");
    };
    for anchor in &mut path.anchors {
        anchor.point.x += dx;
    }
    objects
}

#[test]
fn a_build_with_the_cache_is_the_build_without_it_frame_after_frame() {
    let rest = objects();
    let mut cache = ArtworkCache::default();
    let frames = [
        (rest.clone(), 4.0),
        (rest.clone(), 4.0),
        (moved(&rest, 1.5), 4.0),
        (moved(&rest, 3.0), 4.0),
        (moved(&rest, 3.0), 9.0),
        (rest[1..].to_vec(), 9.0),
        (rest, 9.0),
    ];
    for (index, (objects, scale)) in frames.iter().enumerate() {
        assert_eq!(
            cached(objects, *scale, &mut cache),
            build_artwork(objects, view(*scale)),
            "frame {index}"
        );
    }
}

#[test]
fn an_unchanged_object_is_tessellated_once_and_a_moved_one_again() {
    let rest = objects();
    let mut cache = ArtworkCache::default();
    let _ = cached(&rest, 4.0, &mut cache);
    assert_eq!(
        (cache.hits(), cache.misses()),
        (0, 3),
        "the dashed line is not kept"
    );
    let _ = cached(&rest, 4.0, &mut cache);
    assert_eq!((cache.hits(), cache.misses()), (3, 3));
    let _ = cached(&moved(&rest, 2.0), 4.0, &mut cache);
    assert_eq!(
        (cache.hits(), cache.misses()),
        (5, 4),
        "only the moved curve"
    );
    // A release leaves the object where the last drag frame drew it: nothing is built again.
    let _ = cached(&moved(&rest, 2.0), 4.0, &mut cache);
    assert_eq!((cache.hits(), cache.misses()), (8, 4));
}

#[test]
fn another_scale_tessellates_everything_again() {
    let rest = objects();
    let mut cache = ArtworkCache::default();
    let _ = cached(&rest, 4.0, &mut cache);
    let _ = cached(&rest, 4.5, &mut cache);
    assert_eq!((cache.hits(), cache.misses()), (0, 6));
}

#[test]
fn an_object_a_build_did_not_draw_is_dropped() {
    let rest = objects();
    let mut cache = ArtworkCache::default();
    let _ = cached(&rest, 4.0, &mut cache);
    let _ = cached(&rest[1..], 4.0, &mut cache);
    let _ = cached(&rest, 4.0, &mut cache);
    assert_eq!(
        (cache.hits(), cache.misses()),
        (4, 4),
        "the first curve again"
    );
}

#[test]
fn a_build_with_clip_groups_leaves_the_cache_alone() {
    let rest = objects();
    let mut cache = ArtworkCache::default();
    let mut plan = ClipPlan::default();
    plan.add_group(rest[1].id(), rest[1].clone(), &[rest[0].id()]);
    let list = build_artwork_cached(
        &rest,
        &HashSet::new(),
        &|_| false,
        view(4.0),
        &plan,
        &mut cache,
    );
    assert_eq!((cache.hits(), cache.misses()), (0, 0));
    assert_eq!(
        list,
        crate::build_artwork_clipped(&rest, &HashSet::new(), &|_| false, view(4.0), &plan)
    );
}

/// Two objects of one id in a build (the parts a variable stroke is drawn as) are both kept.
#[test]
fn two_objects_of_one_id_are_both_kept() {
    let rest = objects();
    let mut twice = rest.clone();
    twice.insert(1, moved(&rest, 5.0).remove(0));
    let mut cache = ArtworkCache::default();
    let first = cached(&twice, 4.0, &mut cache);
    assert_eq!(first, build_artwork(&twice, view(4.0)));
    let misses = cache.misses();
    assert_eq!(cached(&twice, 4.0, &mut cache), first);
    assert_eq!(
        cache.misses(),
        misses,
        "both were drawn from their kept layers"
    );
}

/// `objects` with the first curve moved by `offset`, as a move drag previews it.
fn dragged(objects: &[ObjectSnapshot], offset: Vec2) -> Vec<ObjectSnapshot> {
    let mut objects = objects.to_vec();
    objects[0] = objects[0].translated(offset);
    objects
}

/// Asserts that `shifted` is `fresh` within the rounding of the tessellator's `f32` coordinates:
/// the same layers, colours and vertex count, every position within a hundredth of a
/// micrometre per millimetre of coordinate.
fn assert_same_within_rounding(shifted: &DrawList, fresh: &DrawList, frame: &str) {
    assert_eq!(shifted.layers(), fresh.layers(), "{frame}: layers");
    assert_eq!(shifted.triangles.len(), fresh.triangles.len(), "{frame}");
    for (index, (a, b)) in shifted.triangles.iter().zip(&fresh.triangles).enumerate() {
        assert_eq!(a.color, b.color, "{frame}: colour of vertex {index}");
        let tolerance = 1e-5 * (1.0 + b.position.x.abs().max(b.position.y.abs()));
        assert!(
            (a.position.x - b.position.x).abs() <= tolerance
                && (a.position.y - b.position.y).abs() <= tolerance,
            "{frame}: vertex {index} is at {:?}, a fresh build has it at {:?}",
            a.position,
            b.position
        );
    }
}

#[test]
fn a_move_shifts_the_kept_layers_and_tessellates_nothing() {
    let rest = objects();
    let mut cache = ArtworkCache::default();
    let _ = cached(&rest, 4.0, &mut cache);
    let tessellated = cache.misses();
    for (frame, offset) in [
        Vec2::new(1.5, 0.0),
        Vec2::new(3.1, -7.3),
        Vec2::new(-250.123_456_7, 99.000_01),
        Vec2::new(0.1, 0.2),
    ]
    .into_iter()
    .enumerate()
    {
        cache.set_move(Some(offset));
        let now = dragged(&rest, offset);
        let list = cached(&now, 4.0, &mut cache);
        assert_same_within_rounding(
            &list,
            &build_artwork(&now, view(4.0)),
            &format!("frame {frame}"),
        );
    }
    assert_eq!(
        cache.misses(),
        tessellated,
        "no frame of the move tessellates"
    );
    assert_eq!(cache.shifted(), 4);
    // The release: the object where the move left it is tessellated once, as itself.
    cache.set_move(None);
    let end = dragged(&rest, Vec2::new(0.1, 0.2));
    assert_eq!(
        cached(&end, 4.0, &mut cache),
        build_artwork(&end, view(4.0))
    );
    assert_eq!(cache.misses(), tessellated + 1);
}

#[test]
fn a_copy_in_flight_is_drawn_above_its_original_from_the_same_layers() {
    let rest = objects();
    let mut cache = ArtworkCache::default();
    let _ = cached(&rest, 4.0, &mut cache);
    let tessellated = cache.misses();
    let offset = Vec2::new(12.0, 5.0);
    let mut with_copy = rest.clone();
    with_copy.insert(1, rest[0].translated(offset));
    cache.set_move(Some(offset));
    for frame in 0..2 {
        let list = cached(&with_copy, 4.0, &mut cache);
        assert_same_within_rounding(
            &list,
            &build_artwork(&with_copy, view(4.0)),
            &format!("frame {frame}"),
        );
    }
    assert_eq!(cache.misses(), tessellated);
}

#[test]
fn only_a_kept_object_moved_by_the_offset_is_shifted() {
    let rest = objects();
    let mut cache = ArtworkCache::default();
    let _ = cached(&rest, 4.0, &mut cache);
    let tessellated = cache.misses();
    cache.set_move(Some(Vec2::new(2.0, 0.0)));
    // Moved by another amount than the move says, and a changed shape: both tessellated.
    let other = dragged(&rest, Vec2::new(2.0, 1e-9));
    assert_eq!(
        cached(&other, 4.0, &mut cache),
        build_artwork(&other, view(4.0))
    );
    let mut reshaped = dragged(&rest, Vec2::new(2.0, 0.0));
    let ObjectSnapshot::Path(path) = &mut reshaped[0] else {
        panic!("a path");
    };
    path.anchors[3].point.y += 0.5;
    assert_eq!(
        cached(&reshaped, 4.0, &mut cache),
        build_artwork(&reshaped, view(4.0))
    );
    assert_eq!(cache.misses(), tessellated + 2);
    assert_eq!(cache.shifted(), 0);
    // A move that began at another scale has nothing kept to shift.
    let moved = dragged(&rest, Vec2::new(2.0, 0.0));
    assert_eq!(
        cached(&moved, 9.0, &mut cache),
        build_artwork(&moved, view(9.0))
    );
    assert_eq!(cache.shifted(), 0);
}
