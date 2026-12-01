//! Session tests of slice 2 of `specs/0159-cutting-plotter` (criteria 23 to 30) and
//! `specs/0160-embroidery` (criteria 24 to 31): the Operations view draws each item as its
//! operation's effect, from the cache the job reads.

#![allow(clippy::many_single_char_names, clippy::cast_precision_loss)]

use curvyo_document_core::{
    AnchorId, NewAnchor, NodeId, ObjectSnapshot, OperationSwitch, Point, RectBounds, Vec2,
};
use curvyo_render_core::{DrawList, OP_CUT, OP_INK, RgbaColor};

use super::super::Session;
use super::super::embroidery::job::PlanBuild;
use super::super::plotter::job::JobBuild;

fn page(process: &str, seed: u64) -> Session {
    let mut s = Session::new(seed);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind(process, None).unwrap();
    s
}

/// A rectangle `w` x `h` at `(x, y)` mm from the page's corner.
fn rect(s: &mut Session, x: f64, y: f64, w: f64, h: f64) -> NodeId {
    let o = s.active_page().origin;
    s.document.create_rect(RectBounds::from_corners(
        Point::new(o.x + x, o.y + y),
        Point::new(o.x + x + w, o.y + y + h),
    ))
}

/// A path through `points` (mm from the page's corner).
fn path(s: &mut Session, points: &[(f64, f64)], closed: bool) -> NodeId {
    let o = s.active_page().origin;
    let anchors: Vec<NewAnchor> = points
        .iter()
        .zip(1..)
        .map(|(&(x, y), k)| NewAnchor::corner(AnchorId::new(1, k), Point::new(o.x + x, o.y + y)))
        .collect();
    s.document.create_path(&anchors, closed)
}

fn press(s: &mut Session, kind: &str, items: &[NodeId]) -> NodeId {
    s.selection.set(items);
    let op = if s.active_plotter().is_some() {
        s.press_plotter_kind(kind, false)
    } else {
        s.press_embroidery_kind(kind, false)
    };
    s.selection.set(&[]);
    op.unwrap()
}

fn looked(s: &Session) -> (Vec<ObjectSnapshot>, DrawList) {
    s.family_looked_artwork(&s.render_objects(), s.view())
        .unwrap()
}

fn has(list: &DrawList, color: RgbaColor) -> bool {
    list.triangles.iter().any(|v| v.color == color)
}

fn drawn(objects: &[ObjectSnapshot], id: NodeId) -> Option<&ObjectSnapshot> {
    objects.iter().find(|o| o.id() == id)
}

const PLOTTER: &str = "curvyo.cutter";
const EMBROIDERY: &str = "curvyo.embroidery";

#[test]
fn c23_c24_a_draw_item_is_its_ink_line_a_cut_item_its_red_line_on_the_job_moves() {
    let mut s = page(PLOTTER, 159_301);
    assert!(s.pick_plotter_profile(curvyo_cutter_core::GENERIC_HPGL_CUTTER.id));
    let drawn_item = rect(&mut s, 20.0, 20.0, 30.0, 20.0);
    let cut_item = path(&mut s, &[(70.0, 20.0), (100.0, 20.0), (85.0, 45.0)], true);
    press(&mut s, "draw", &[drawn_item]);
    let (artwork, overlay) = looked(&s);
    assert!(
        drawn(&artwork, drawn_item).is_none(),
        "no fill, no own stroke"
    );
    assert!(has(&overlay, OP_INK) && !has(&overlay, OP_CUT));
    press(&mut s, "cut", &[cut_item]);
    let (_, overlay) = looked(&s);
    assert!(has(&overlay, OP_CUT), "the Cut item in red");
    // Every work move of the job is a segment of a drawn path and every drawn segment a move.
    let page = s.active_plotter().unwrap();
    let job = s.plotter_job(&page, JobBuild::Cached).job;
    let checked = s.plotter_effects(&page, None).unwrap();
    let mut drawn_segments = Vec::new();
    for placed in checked.ops.iter().flatten() {
        for p in placed.effect.iter() {
            let n = p.points.len();
            let closing = usize::from(p.closed);
            for k in 0..n - 1 + closing {
                drawn_segments.push((p.points[k], p.points[(k + 1) % n]));
            }
        }
    }
    let mut work: Vec<_> = job
        .moves()
        .into_iter()
        .filter(|m| matches!(m.kind, curvyo_cutter_core::MoveKind::Work { .. }))
        .map(|m| (m.from, m.to))
        .collect();
    let key = |s: &(curvyo_geometry_core::PointUm, curvyo_geometry_core::PointUm)| {
        let (a, b) = ((s.0.x, s.0.y), (s.1.x, s.1.y));
        let (a, b) = (a.min(b), a.max(b));
        (a.0, a.1, b.0, b.1)
    };
    let mut drawn_keys: Vec<_> = drawn_segments.iter().map(key).collect();
    let mut work_keys: Vec<_> = work.iter_mut().map(|s| key(s)).collect();
    drawn_keys.sort_unstable();
    work_keys.sort_unstable();
    assert_eq!(drawn_keys, work_keys);
    assert_eq!(
        job,
        s.plotter_job(&page, JobBuild::Export).job,
        "the cache's job is the file's (OV6, HPGL in page mm)"
    );
}

#[test]
fn c25_not_assigned_is_muted_show_off_hides_output_off_mutes_and_unpressed_is_own() {
    let mut s = page(PLOTTER, 159_302);
    let free = rect(&mut s, 10.0, 10.0, 10.0, 10.0);
    let item = rect(&mut s, 40.0, 10.0, 10.0, 10.0);
    let op = press(&mut s, "cut", &[item]);
    let (artwork, _) = looked(&s);
    let original = s.document.object(free).unwrap();
    let free_drawn = drawn(&artwork, free).unwrap();
    assert_ne!(*free_drawn, original, "the Not assigned look");
    s.document
        .set_operation_switch(op, OperationSwitch::Output, false)
        .unwrap();
    let (artwork, overlay) = looked(&s);
    assert!(drawn(&artwork, item).is_some() && !has(&overlay, OP_CUT));
    s.document
        .set_operation_switch(op, OperationSwitch::Show, false)
        .unwrap();
    let (artwork, _) = looked(&s);
    assert!(drawn(&artwork, item).is_none(), "Show off draws nothing");
    let id = s.active_page().id;
    s.toggle_operations_view(&id);
    assert!(
        s.family_looked_artwork(&s.render_objects(), s.view())
            .is_none()
    );
}

#[test]
fn c26_passes_do_not_change_the_look() {
    let mut s = page(PLOTTER, 159_303);
    let item = rect(&mut s, 10.0, 10.0, 10.0, 10.0);
    let op = press(&mut s, "cut", &[item]);
    let before = looked(&s).1.triangles.len();
    assert_eq!(s.edit_plotter_setting(op, "passes", "3"), Ok(true));
    assert_eq!(looked(&s).1.triangles.len(), before);
}

#[test]
fn c28_c29_an_assign_shows_red_in_its_frame_undo_the_old_look_and_outside_is_drawn() {
    let mut s = page(PLOTTER, 159_304);
    let size = s.active_page().size;
    let outside = rect(&mut s, size.width.as_mm() - 5.0, 10.0, 20.0, 10.0);
    s.selection.set(&[outside]);
    let _ = s.press_plotter_kind("cut", false).unwrap();
    s.selection.set(&[]);
    let (artwork, overlay) = looked(&s);
    assert!(
        drawn(&artwork, outside).is_none() && has(&overlay, OP_CUT),
        "not clipped"
    );
    let _ = s.undo();
    let (artwork, overlay) = looked(&s);
    assert!(drawn(&artwork, outside).is_some() && !has(&overlay, OP_CUT));
}

#[test]
fn c30_only_the_changed_item_is_rebuilt_and_a_move_drag_carries_its_paths() {
    let mut s = page(PLOTTER, 159_305);
    let items: Vec<NodeId> = (0..20)
        .map(|i| rect(&mut s, 5.0 + f64::from(i) * 12.0, 10.0, 10.0, 10.0))
        .collect();
    press(&mut s, "cut", &items);
    let _ = looked(&s);
    let _ = s.plotter_regenerations_for_tests();
    let _ = looked(&s);
    assert_eq!(
        s.plotter_regenerations_for_tests(),
        0,
        "a frame without an edit"
    );
    // A move drag: the artwork carries the item moved, the held paths follow it.
    let mut live = s.render_objects().to_vec();
    let at = live.iter().position(|o| o.id() == items[3]).unwrap();
    live[at] = live[at].translated(Vec2::new(5.0, 0.0));
    let _ = s.family_looked_artwork(&live, s.view()).unwrap();
    assert_eq!(s.plotter_regenerations_for_tests(), 0, "moved, not rebuilt");
    let page = s.active_plotter().unwrap();
    let checked = s.plotter_effects(&page, Some(&live)).unwrap();
    assert!(
        checked
            .ops
            .iter()
            .flatten()
            .any(|p| (p.shift.x - 5.0).abs() < 1e-9)
    );
    // The release commits the move: one item rebuilt.
    s.document
        .translate_objects(&[items[3]], Vec2::new(5.0, 0.0))
        .unwrap();
    let _ = looked(&s);
    assert_eq!(s.plotter_regenerations_for_tests(), 1);
}

#[test]
fn c27_the_toolpath_view_rings_carry_their_row_digit() {
    let mut s = page(PLOTTER, 159_306);
    let a = rect(&mut s, 10.0, 10.0, 10.0, 10.0);
    let b = rect(&mut s, 40.0, 10.0, 10.0, 10.0);
    press(&mut s, "cut", &[a]);
    press(&mut s, "draw", &[b]);
    let id = s.active_page().id;
    s.toggle_toolpath_view(&id);
    let digits: Vec<Option<u32>> = s.toolpath_ring_labels().iter().map(|l| l.digit).collect();
    assert_eq!(digits, vec![Some(1), Some(2)], "Draw runs first: Cuts last");
}

// ---- embroidery ---------------------------------------------------------------------------------

#[test]
fn c24_a_tatami_draws_rows_a_quarter_mm_apart_and_a_running_stitch_its_stitches() {
    let mut s = page(EMBROIDERY, 160_301);
    let item = rect(&mut s, 20.0, 20.0, 50.0, 30.0);
    let op = press(&mut s, "tatami", &[item]);
    assert!(s.set_embroidery_thread(op, "#C8102E"));
    let (artwork, overlay) = looked(&s);
    assert!(drawn(&artwork, item).is_none());
    assert!(
        has(&overlay, RgbaColor::opaque(0xC8, 0x10, 0x2E)),
        "in the thread"
    );
    let page = s.active_embroidery().unwrap();
    let checked = s.embroidery_effects(&page, None).unwrap();
    let points: Vec<_> = checked
        .ops
        .iter()
        .flatten()
        .flat_map(|p| p.effect.runs.concat())
        .collect();
    let mut rows: Vec<i32> = points.iter().map(|p| p.y.get()).collect();
    rows.sort_unstable();
    rows.dedup();
    let spacing = f64::from(rows[rows.len() - 1] - rows[0]) / 10.0 / (rows.len() - 1) as f64;
    assert!((spacing - 0.25).abs() < 0.02, "{spacing}");
}

#[test]
fn c25_c32_the_drawn_stitches_are_the_plans_and_the_cached_plan_is_the_files() {
    let mut s = page(EMBROIDERY, 160_302);
    let a = rect(&mut s, 20.0, 20.0, 30.0, 20.0);
    let b = path(&mut s, &[(70.0, 20.0), (110.0, 40.0)], false);
    let fill = press(&mut s, "tatami", &[a]);
    let line = press(&mut s, "running", &[b]);
    assert!(s.set_embroidery_thread(fill, "#1E50A0"));
    assert!(s.set_embroidery_thread(line, "#C8102E"));
    let page = s.active_embroidery().unwrap();
    let cached = s.embroidery_job(&page, PlanBuild::Cached).plan;
    assert_eq!(cached, s.embroidery_job(&page, PlanBuild::Export).plan);
    let checked = s.embroidery_effects(&page, None).unwrap();
    let drawn: Vec<_> = page
        .operations
        .iter()
        .zip(&checked.ops)
        .filter(|(op, _)| op.output)
        .flat_map(|(_, items)| items.iter().flat_map(|p| p.effect.runs.concat()))
        .collect();
    let normal: Vec<_> = cached
        .blocks
        .iter()
        .flat_map(|b| cached.stitches[b.stitches.clone()].iter().map(|s| s.at))
        .collect();
    let mut drawn_sorted = drawn.clone();
    let mut normal_sorted = normal.clone();
    drawn_sorted.sort_unstable_by_key(|p| (p.x, p.y));
    normal_sorted.sort_unstable_by_key(|p| (p.x, p.y));
    assert_eq!(drawn_sorted, normal_sorted);
}

#[test]
fn c27_an_open_path_in_a_tatami_is_drawn_in_the_output_off_look() {
    let mut s = page(EMBROIDERY, 160_303);
    let open = path(&mut s, &[(20.0, 20.0), (60.0, 30.0)], false);
    press(&mut s, "tatami", &[open]);
    let (artwork, _) = looked(&s);
    assert!(drawn(&artwork, open).is_some(), "it does not vanish");
}

#[test]
fn c30_c31_a_node_change_rebuilds_one_item_a_thread_none_and_a_move_carries_the_stitches() {
    let mut s = page(EMBROIDERY, 160_304);
    let items: Vec<NodeId> = (0..20)
        .map(|i| rect(&mut s, 5.0 + f64::from(i) * 7.0, 10.0, 5.0, 5.0))
        .collect();
    let op = press(&mut s, "running", &items);
    let _ = looked(&s);
    let _ = s.stitch_regenerations_for_tests();
    // A node drag step of one item: its live artwork is another shape.
    let other = path(&mut s, &[(5.0, 10.0), (10.0, 10.0), (12.0, 18.0)], true);
    let mut live = s.render_objects().to_vec();
    let reshaped = live.iter().find(|o| o.id() == other).unwrap().clone();
    let at = live.iter().position(|o| o.id() == items[0]).unwrap();
    let ObjectSnapshot::Path(mut shape) = reshaped else {
        panic!("a path")
    };
    shape.id = items[0];
    live[at] = ObjectSnapshot::Path(shape);
    let _ = s.stitch_regenerations_for_tests();
    let _ = s.family_looked_artwork(&live, s.view()).unwrap();
    assert_eq!(s.stitch_regenerations_for_tests(), 1, "one item rebuilt");
    let _ = looked(&s);
    assert!(s.set_embroidery_thread(op, "#00A000"));
    let _ = s.stitch_regenerations_for_tests();
    let (_, overlay) = looked(&s);
    assert_eq!(
        s.stitch_regenerations_for_tests(),
        0,
        "a thread change recolours"
    );
    assert!(has(&overlay, RgbaColor::opaque(0, 0xA0, 0)));
    let mut live = s.render_objects().to_vec();
    let at = live.iter().position(|o| o.id() == items[5]).unwrap();
    live[at] = live[at].translated(Vec2::new(3.0, 1.0));
    let _ = s.family_looked_artwork(&live, s.view()).unwrap();
    assert_eq!(
        s.stitch_regenerations_for_tests(),
        0,
        "a move drag carries them"
    );
}

#[test]
fn c30_a_held_frame_and_a_moved_frame_equal_a_fresh_build_and_an_edit_draws_its_operation() {
    let mut s = page(PLOTTER, 159_306);
    let items: Vec<NodeId> = (0..6)
        .map(|i| rect(&mut s, 10.0 + f64::from(i) * 30.0, 20.0, 15.0, 10.0))
        .collect();
    let tri = path(&mut s, &[(20.0, 50.0), (40.0, 50.0), (30.0, 65.0)], true);
    let mut cut = items[..3].to_vec();
    cut.push(tri);
    press(&mut s, "cut", &cut);
    let perforate = press(&mut s, "perforate", &items[3..]);
    let fresh = |s: &Session, objects: &[ObjectSnapshot]| {
        s.forget_held_look();
        s.family_looked_artwork(objects, s.view()).unwrap().1
    };
    let first = looked(&s).1;
    assert_eq!(
        looked(&s).1,
        first,
        "a frame without an edit draws the held list"
    );
    // A move drag of two items, one per operation: the held lists with their ranges translated.
    let mut live = s.render_objects().to_vec();
    for (item, by) in [
        (items[1], Vec2::new(4.0, 1.5)),
        (items[4], Vec2::new(-2.0, 3.0)),
    ] {
        let at = live.iter().position(|o| o.id() == item).unwrap();
        live[at] = live[at].translated(by);
    }
    let _ = s.plotter_regenerations_for_tests();
    let moved = s.family_looked_artwork(&live, s.view()).unwrap().1;
    assert_eq!(s.plotter_regenerations_for_tests(), 0, "moved, not rebuilt");
    let rebuilt = fresh(&s, &live);
    assert_eq!(moved.triangles.len(), rebuilt.triangles.len());
    assert!(
        moved
            .triangles
            .iter()
            .zip(&rebuilt.triangles)
            .all(|(u, v)| u.color == v.color
                && (u.position.x - v.position.x).abs() <= 1e-9
                && (u.position.y - v.position.y).abs() <= 1e-9),
        "moved as built there"
    );
    assert_ne!(moved, first, "the items moved");
    // A live edit of one item's shape (a node drag): its ranges drawn afresh, the rest kept.
    let _ = looked(&s);
    let mut live = s.render_objects().to_vec();
    let at = live.iter().position(|o| o.id() == tri).unwrap();
    let ObjectSnapshot::Path(p) = &live[at] else {
        panic!("a path")
    };
    live[at] = ObjectSnapshot::Path(p.scaled(p.anchors[0].point, 1.5, 1.2));
    let _ = s.plotter_regenerations_for_tests();
    let reshaped = s.family_looked_artwork(&live, s.view()).unwrap().1;
    assert_eq!(
        s.plotter_regenerations_for_tests(),
        1,
        "the edited item only"
    );
    assert_eq!(reshaped, fresh(&s, &live), "as built afresh");
    // A dash change draws that operation again, as built afresh.
    let _ = looked(&s);
    let _ = s.plotter_regenerations_for_tests();
    assert_eq!(
        s.edit_plotter_setting(perforate, "cut_length_mm", "3.5"),
        Ok(true)
    );
    let edited = looked(&s).1;
    assert_eq!(
        s.plotter_regenerations_for_tests(),
        3,
        "that operation's items only"
    );
    assert_eq!(edited, fresh(&s, &s.render_objects()), "as built afresh");
}
