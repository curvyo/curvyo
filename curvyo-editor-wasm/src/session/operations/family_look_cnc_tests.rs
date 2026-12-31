//! Session tests of slice 2 of `specs/0161-cnc-output` (criteria 24 to 30): a Profile's item is
//! drawn as the band its tool sweeps between the item and its offset by the diameter, from the
//! cache the job reads.

#![allow(clippy::cast_precision_loss, clippy::many_single_char_names)]

use curvyo_document_core::{AnchorId, NewAnchor, NodeId, ObjectSnapshot, Point, RectBounds, Vec2};
use curvyo_render_core::{DrawList, OP_CUT, OP_INK};

use super::super::Session;
use super::super::cnc::job::CncBuild;

fn cnc(seed: u64) -> Session {
    let mut s = Session::new(seed);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind("curvyo.cnc", None).unwrap();
    s
}

fn at(s: &Session, x: f64, y: f64) -> Point {
    let o = s.active_page().origin;
    Point::new(o.x + x, o.y + y)
}

fn rect(s: &mut Session, x: f64, y: f64, width: f64, height: f64) -> NodeId {
    let (a, b) = (at(s, x, y), at(s, x + width, y + height));
    s.document.create_rect(RectBounds::from_corners(a, b))
}

fn anchors(s: &Session, points: &[(f64, f64)], first: u64) -> Vec<NewAnchor> {
    points
        .iter()
        .zip(first..)
        .map(|(&(x, y), k)| NewAnchor::corner(AnchorId::new(1, k), at(s, x, y)))
        .collect()
}

fn gon(cx: f64, cy: f64, r: f64, n: usize) -> Vec<(f64, f64)> {
    (0..n)
        .map(|k| {
            let a = k as f64 * std::f64::consts::TAU / n as f64;
            (cx + r * libm::cos(a), cy + r * libm::sin(a))
        })
        .collect()
}

fn press(s: &mut Session, side: &str, items: &[NodeId]) -> NodeId {
    s.selection.set(items);
    let op = s.press_cnc_profile(side, false).unwrap();
    s.selection.set(&[]);
    op
}

fn looked(s: &Session) -> (Vec<ObjectSnapshot>, DrawList) {
    s.family_looked_artwork(&s.render_objects(), s.view())
        .unwrap()
}

/// The band rings of the page's cuts in page mm.
fn bands(s: &Session) -> Vec<Vec<Point>> {
    let page = s.active_cnc().unwrap();
    let checked = s.cnc_effects(&page, None).unwrap();
    checked
        .ops
        .iter()
        .flatten()
        .flat_map(|p| p.effect.band.clone())
        .collect()
}

fn diameter(s: &Session) -> f64 {
    s.active_cnc().unwrap().tools[0].diameter.get()
}

/// The distance of `p` to the boundary of the axis-aligned rectangle `(x0, y0)` to `(x1, y1)`,
/// negative inside.
fn to_rect(p: Point, (x0, y0, x1, y1): (f64, f64, f64, f64)) -> f64 {
    let dx = (x0 - p.x).max(p.x - x1);
    let dy = (y0 - p.y).max(p.y - y1);
    if dx <= 0.0 && dy <= 0.0 {
        dx.max(dy)
    } else {
        libm::hypot(dx.max(0.0), dy.max(0.0))
    }
}

#[test]
fn c24_an_outside_band_lies_between_the_rectangle_and_the_diameter_outside_it() {
    let mut s = cnc(161_301);
    let item = rect(&mut s, 20.0, 20.0, 50.0, 30.0);
    press(&mut s, "outside", &[item]);
    let d = diameter(&s);
    let rings = bands(&s);
    assert_eq!(rings.len(), 2);
    let inner = rings[0]
        .iter()
        .map(|&p| to_rect(p, (20.0, 20.0, 70.0, 50.0)).abs());
    assert!(inner.fold(0.0, f64::max) < 0.01, "on the rectangle");
    for &p in &rings[1] {
        assert!(
            (to_rect(p, (20.0, 20.0, 70.0, 50.0)) - d).abs() < 0.01,
            "{p:?}"
        );
    }
    let (artwork, overlay) = looked(&s);
    assert!(artwork.iter().all(|o| o.id() != item), "no own drawing");
    let has = |c| overlay.triangles.iter().any(|v| v.color == c);
    assert!(has(OP_CUT) && has(OP_INK) && has(OP_CUT.with_alpha(51)));
}

#[test]
fn c24_an_inside_band_of_a_20_mm_circle_ends_at_13_65_mm() {
    let mut s = cnc(161_302);
    let points = gon(50.0, 50.0, 10.0, 128);
    let anchors = anchors(&s, &points, 1);
    let item = s.document.create_path(&anchors, true);
    press(&mut s, "inside", &[item]);
    let d = diameter(&s);
    let rings = bands(&s);
    let radius = |p: &Point| libm::hypot(p.x - 50.0, p.y - 50.0);
    assert_eq!(rings.len(), 2);
    assert!(rings[0].iter().all(|p| (radius(p) - 10.0).abs() < 0.01));
    assert!(
        rings[1]
            .iter()
            .all(|p| (radius(p) - (10.0 - d)).abs() < 0.01)
    );
    assert!((2.0 * (10.0 - d) - 13.65).abs() < 0.01, "a 3.175 mm tool");
}

#[test]
fn c25_c26_a_square_with_a_hole_has_two_bands_and_the_cached_job_is_the_files() {
    let mut s = cnc(161_303);
    let square = anchors(
        &s,
        &[(10.0, 10.0), (60.0, 10.0), (60.0, 60.0), (10.0, 60.0)],
        1,
    );
    let hole = anchors(&s, &gon(35.0, 35.0, 10.0, 64), 10);
    let seed = s.document.create_path(&square, true);
    let item = s
        .document
        .replace_with_path(
            &[seed],
            seed,
            &[(square, true), (hole, true)],
            "combine_paths",
        )
        .unwrap();
    press(&mut s, "outside", &[item]);
    assert_eq!(
        bands(&s).len(),
        4,
        "outer, its offset, the hole, its offset inward"
    );
    let page = s.active_cnc().unwrap();
    let cached = s.cnc_job(&page, CncBuild::Cached).job;
    assert_eq!(cached, s.cnc_job(&page, CncBuild::Export).job);
}

#[test]
fn c27_an_open_path_is_muted_and_a_too_narrow_item_shows_its_outline_only() {
    let mut s = cnc(161_304);
    let line = anchors(&s, &[(10.0, 10.0), (60.0, 20.0)], 1);
    let open = s.document.create_path(&line, false);
    let slot = rect(&mut s, 10.0, 40.0, 40.0, 2.0);
    press(&mut s, "inside", &[open, slot]);
    let (artwork, overlay) = looked(&s);
    assert!(
        artwork.iter().any(|o| o.id() == open),
        "the Output-off look"
    );
    assert!(artwork.iter().all(|o| o.id() != slot), "the block look");
    assert!(overlay.triangles.iter().any(|v| v.color == OP_INK));
    assert!(
        !overlay.triangles.iter().any(|v| v.color == OP_CUT),
        "nothing cut"
    );
}

#[test]
fn c29_side_and_diameter_change_the_band_depth_does_not_and_undo_restores() {
    let mut s = cnc(161_305);
    let item = rect(&mut s, 20.0, 20.0, 50.0, 30.0);
    let op = press(&mut s, "outside", &[item]);
    let max_x = |s: &Session| {
        bands(s)
            .iter()
            .flatten()
            .map(|p| p.x)
            .fold(f64::NEG_INFINITY, f64::max)
    };
    let outside = max_x(&s);
    assert_eq!(s.edit_cnc_setting(op, "side", "inside"), Ok(true));
    assert!(max_x(&s) <= 70.0 + 1e-6, "the band inside");
    let _ = s.undo();
    assert!((max_x(&s) - outside).abs() < 1e-9);
    // Since slice 5 the built-ins are read-only: the operation takes an own tool to edit.
    let own = s.add_cnc_tool("flat", [6; 16]).unwrap();
    assert_eq!(s.edit_cnc_setting(op, "tool", &own), Ok(true));
    assert_eq!(s.edit_cnc_tool(&own, "diameter_mm", "6"), Ok(true));
    assert!((max_x(&s) - 76.0).abs() < 0.01, "6 mm wide");
    let _ = s.cnc_regenerations_for_tests();
    assert_eq!(s.edit_cnc_setting(op, "depth_mm", "3"), Ok(true));
    let _ = bands(&s);
    assert_eq!(s.cnc_regenerations_for_tests(), 0, "depth leaves the look");
}

/// Whether `a` and `b` hold the same triangles, positions within `tol` mm.
fn same_triangles(a: &DrawList, b: &DrawList, tol: f64) -> bool {
    a.triangles.len() == b.triangles.len()
        && a.triangles.iter().zip(&b.triangles).all(|(u, v)| {
            u.color == v.color
                && (u.position.x - v.position.x).abs() <= tol
                && (u.position.y - v.position.y).abs() <= tol
        })
}

#[test]
fn c32_a_held_frame_and_a_moved_frame_equal_a_fresh_build() {
    let mut s = cnc(161_332);
    let items: Vec<NodeId> = (0..6)
        .map(|i| rect(&mut s, 10.0 + f64::from(i) * 30.0, 20.0, 15.0, 10.0))
        .collect();
    let outside = press(&mut s, "outside", &items[..3]);
    press(&mut s, "inside", &items[3..]);
    let fresh = |s: &Session, objects: &[ObjectSnapshot]| {
        s.forget_held_look();
        s.family_looked_artwork(objects, s.view()).unwrap().1
    };
    let first = looked(&s).1;
    let held = looked(&s).1;
    assert_eq!(held, first, "a frame without an edit draws the held list");
    // A move drag of two items: the held list with their ranges translated.
    let mut live = s.render_objects().to_vec();
    for (item, by) in [
        (items[1], Vec2::new(4.0, 1.5)),
        (items[4], Vec2::new(-2.0, 3.0)),
    ] {
        let at = live.iter().position(|o| o.id() == item).unwrap();
        live[at] = live[at].translated(by);
    }
    let _ = s.cnc_regenerations_for_tests();
    let moved = s.family_looked_artwork(&live, s.view()).unwrap().1;
    assert_eq!(s.cnc_regenerations_for_tests(), 0, "moved, not rebuilt");
    let rebuilt = fresh(&s, &live);
    // The band is filled in f32 (lyon): a fill built in place differs by its rounding.
    assert!(
        same_triangles(&moved, &rebuilt, 1e-5),
        "moved as built there"
    );
    assert!(!same_triangles(&moved, &held, 1e-3), "the items moved");
    // A Side change draws that Profile again and keeps the other's list.
    let _ = looked(&s);
    let _ = s.cnc_regenerations_for_tests();
    assert_eq!(s.edit_cnc_setting(outside, "side", "inside"), Ok(true));
    let edited = looked(&s).1;
    assert_eq!(
        s.cnc_regenerations_for_tests(),
        3,
        "that Profile's items only"
    );
    assert_eq!(edited, fresh(&s, &s.render_objects()), "as built afresh");
    // A page move with its items keeps their cuts; the lists are drawn at the new origin.
    let _ = looked(&s);
    let page = s.active_page();
    let to = Point::new(page.origin.x + 40.0, page.origin.y + 25.0);
    assert!(s.move_page_to(&page.id, to));
    let carried = looked(&s).1;
    assert_eq!(
        s.cnc_regenerations_for_tests(),
        0,
        "the same cuts in page mm"
    );
    assert!(
        !same_triangles(&carried, &edited, 1e-3),
        "drawn where the page is"
    );
    assert!(same_triangles(
        &carried,
        &fresh(&s, &s.render_objects()),
        1e-9
    ));
}
