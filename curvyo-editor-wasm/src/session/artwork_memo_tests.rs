use std::collections::HashSet;
use std::sync::Arc;

use curvyo_document_core::{
    AnchorId, DashPattern, Length, MarkerShape, NewAnchor, NodeId, Point, StyleEdit, ViewTransform,
};
use curvyo_render_core::DrawList;
use proptest::prelude::*;

use super::super::{Session, Tool};

/// A session on a canvas of 800 x 600 CSS pixels at the default view, with artwork in and
/// around the view: plain, dashed and arrow-marked strokes, a guide, a linked clone, a clone of
/// a group and a gradient fill, in a grid that reaches past every edge.
fn session() -> Session {
    let mut session = Session::new(1);
    session.show_default_view();
    session.resize_viewport(800.0, 600.0);
    let min = session.screen_to_document(0.0, 0.0);
    let max = session.screen_to_document(800.0, 600.0);
    let (width, height) = (max.x - min.x, max.y - min.y);
    let mut ids = Vec::new();
    for gx in -3..=3 {
        for gy in -3..=3 {
            let n = ids.len() as u64 + 1;
            let x = min.x + width * (f64::from(gx) / 3.0 + 0.5);
            let y = min.y + height * (f64::from(gy) / 3.0 + 0.5);
            ids.push(path(
                &session,
                &[(x, y), (x + 9.0, y + 1.0), (x + 1.0, y + 7.0)],
                n.is_multiple_of(3),
                n,
            ));
        }
    }
    let dashed = DashPattern::new(vec![2.0, 1.0]).unwrap();
    for (i, &id) in ids.iter().enumerate() {
        let edit = match i % 5 {
            0 => StyleEdit::StrokeDash(dashed.clone()),
            1 => StyleEdit::MarkerEnd(MarkerShape::Arrow),
            2 => StyleEdit::StrokeWidth(Length::from_mm(3.0)),
            _ => continue,
        };
        session.document.edit_style(&[id], &edit).unwrap();
    }
    session.document.set_guide(&[ids[8]], true).unwrap();
    for edit in [
        StyleEdit::FillEnabled(true),
        StyleEdit::FillPaint(curvyo_document_core::FillPaint::Gradient),
    ] {
        session.document.edit_style(&[ids[24]], &edit).unwrap();
    }
    session.selection.set(&[ids[16], ids[30]]);
    assert_eq!(
        session.linked_clone().kind,
        super::super::clones::CloneKind::Done
    );
    // A clone of a group: it draws the group's leaves.
    session.selection.set(&[ids[18], ids[19]]);
    let _ = session.group_selection();
    assert_eq!(
        session.linked_clone().kind,
        super::super::clones::CloneKind::Done
    );
    assert!(
        session
            .render_objects()
            .iter()
            .any(|object| object.picture().is_some()),
        "a clone of a group"
    );
    session.selection.set(&[]);
    session
}

/// A path through `points`, stroked 0.5 mm wide.
fn path(session: &Session, points: &[(f64, f64)], closed: bool, n: u64) -> NodeId {
    let anchors: Vec<NewAnchor> = points
        .iter()
        .enumerate()
        .map(|(i, &(x, y))| {
            NewAnchor::corner(AnchorId::new(9, n * 16 + i as u64), Point::new(x, y))
        })
        .collect();
    let id = session.document.create_path(&anchors, closed);
    session
        .document
        .edit_style(&[id], &StyleEdit::StrokeWidth(Length::from_mm(0.5)))
        .unwrap();
    id
}

/// The frame as a session without a kept artwork, kept layers or a kept ghost builds it; all
/// three are left as they were.
fn fresh_frame(session: &Session) -> DrawList {
    let held = std::mem::take(&mut *session.artwork_memo.borrow_mut());
    let layers = std::mem::take(&mut *session.artwork_cache.borrow_mut());
    let ghost = session.drag_ghost.borrow_mut().take();
    let list = session.frame_draw_list();
    *session.artwork_memo.borrow_mut() = held;
    *session.artwork_cache.borrow_mut() = layers;
    *session.drag_ghost.borrow_mut() = ghost;
    list
}

/// The artwork as the uncached path builds it: the read culled by `in_view` and tessellated.
fn uncached_artwork(session: &Session) -> DrawList {
    let guides = Arc::clone(&session.document_read().guides);
    let read = session.render_objects();
    let kept = super::super::view_cull::in_view(&read, &guides, session.visible_rect());
    session.artwork_of(&kept, &guides, session.view(), false)
}

/// How many plain objects the frames tessellated so far.
fn tessellated(session: &Session) -> u64 {
    session.artwork_cache.borrow().misses()
}

/// Whether `point` is well inside the canvas of 800 x 600.
fn on_canvas(session: &Session, point: Point) -> bool {
    let (x, y) = session.view().document_to_screen(point);
    (100.0..700.0).contains(&x) && (80.0..520.0).contains(&y)
}

/// The session zoomed in on a plain path, that path selected,
/// and that path's id and a point on its
/// second segment.
fn with_a_plain_path_selected() -> (Session, NodeId, Point) {
    let mut session = session();
    let guides = Arc::clone(&session.document_read().guides);
    let object = session
        .render_objects()
        .iter()
        .find(|object| {
            let stroke = &object.style().stroke;
            matches!(object, curvyo_document_core::ObjectSnapshot::Path(_))
                && stroke.dash.is_solid()
                && stroke.markers == curvyo_document_core::Markers::default()
                && (stroke.width.as_mm() - 0.5).abs() < 1e-9
                && object.style().fill.painted_gradient().is_none()
                && !guides.contains(&object.id())
                && on_canvas(&session, curvyo_ui_core::object_bounds(object).0)
        })
        .unwrap()
        .clone();
    session.selection.set(&[object.id()]);
    let path = session.document.path(object.id()).unwrap();
    // A quarter along the second segment: on the stroke, away from the handles of the box.
    let (a, b) = (path.anchors[1].point, path.anchors[2].point);
    let centre = Point::new(a.x + (b.x - a.x) / 4.0, a.y + (b.y - a.y) / 4.0);
    // Near enough that a press on the segment moves the path and grabs no handle.
    let at = session.view().document_to_screen(centre);
    session.wheel(0.0, -300.0, at.0, at.1, false, true);
    (session, object.id(), centre)
}

/// How many objects the frames drew from kept layers shifted by a move so far.
fn shifted(session: &Session) -> u64 {
    session.artwork_cache.borrow().shifted()
}

/// Asserts that `frame`, with layers shifted by a move, is `fresh` within the rounding of the
/// tessellator's `f32` coordinates: the same layers, images, colours and vertex count, every
/// position within a hundredth of a micrometre per millimetre of coordinate.
fn assert_alike(frame: &DrawList, fresh: &DrawList, name: &str) {
    assert_eq!(frame.layers(), fresh.layers(), "{name}: layers");
    assert_eq!(frame.images, fresh.images, "{name}: images");
    assert_eq!(frame.triangles.len(), fresh.triangles.len(), "{name}");
    for (index, (a, b)) in frame.triangles.iter().zip(&fresh.triangles).enumerate() {
        assert_eq!(a.color, b.color, "{name}: colour of vertex {index}");
        let tolerance = 1e-5 * (1.0 + b.position.x.abs().max(b.position.y.abs()));
        assert!(
            (a.position.x - b.position.x).abs() <= tolerance
                && (a.position.y - b.position.y).abs() <= tolerance,
            "{name}: vertex {index} is at {:?}, a fresh build has it at {:?}",
            a.position,
            b.position
        );
    }
}

/// A move with the Select tool tessellates nothing: the object it moves is drawn from the
/// layers kept before the press, shifted, and every frame is the frame a session without kept
/// layers builds, within the tessellator's rounding. The frame after the release tessellates
/// what the move moved once and is that session's frame bit for bit.
#[test]
fn a_select_move_tessellates_nothing() {
    let (mut session, id, centre) = with_a_plain_path_selected();
    let rest = session.frame_draw_list();
    session.pointer_hover(centre, false, false);
    session.pointer_down(centre, false);
    let start = tessellated(&session);
    let moved = shifted(&session);
    let mut last = rest.clone();
    for step in 1..=8 {
        let to = Point::new(
            centre.x + 2.5 * f64::from(step),
            centre.y + 1.5 * f64::from(step),
        );
        session.pointer_hover(to, false, false);
        let frame = session.frame_draw_list();
        assert_alike(&frame, &fresh_frame(&session), &format!("frame {step}"));
        last = frame;
    }
    assert_ne!(last, rest, "the drag moved the object");
    assert_eq!(
        tessellated(&session),
        start,
        "a frame of the move tessellated"
    );
    // The first moves may stay inside the dead zone of the press: nothing moves yet.
    assert!(
        shifted(&session) - moved >= 4,
        "the moved object is drawn from its kept layers"
    );
    let steps = session.undo_len();
    session.pointer_up(Point::new(centre.x + 20.0, centre.y + 12.0), false, false);
    assert_eq!(session.undo_len(), steps + 1, "the release moved {id:?}");
    let before = tessellated(&session);
    let frame = session.frame_draw_list();
    // The moved path and the linked clone that follows it, each as itself where it now is.
    assert!(
        tessellated(&session) - before <= 2,
        "the commit drew everything again"
    );
    assert_eq!(frame, fresh_frame(&session));
    session.undo();
    assert_eq!(session.frame_draw_list(), fresh_frame(&session));
}

/// A Select drag zoomed in, where most objects are out of view: the cull by the read's boxes
/// leaves out what a cull that measures every object leaves out.
#[test]
fn a_select_drag_zoomed_in_draws_as_a_fresh_build() {
    let (mut session, _, centre) = with_a_plain_path_selected();
    let at = session.view().document_to_screen(centre);
    session.wheel(0.0, -500.0, at.0, at.1, false, true);
    let _ = session.frame_draw_list();
    session.pointer_hover(centre, false, false);
    session.pointer_down(centre, false);
    for step in 1..=4 {
        let to = Point::new(
            centre.x + 0.8 * f64::from(step),
            centre.y - 0.6 * f64::from(step),
        );
        session.pointer_hover(to, false, false);
        let frame = session.frame_draw_list();
        assert_alike(&frame, &fresh_frame(&session), &format!("frame {step}"));
        let guides = Arc::clone(&session.document_read().guides);
        // The read with one object far away: out of view from the second step on.
        let mut live = session.render_objects().to_vec();
        let curvyo_document_core::ObjectSnapshot::Path(path) = &mut live[3] else {
            panic!("a path");
        };
        for anchor in &mut path.anchors {
            anchor.point.x += 400.0 * f64::from(step - 1);
        }
        let visible = session.visible_rect().unwrap();
        assert_eq!(
            session.in_view_of_read(&live, &guides, visible).as_ref(),
            super::super::view_cull::in_view(&live, &guides, Some(visible)).as_ref(),
            "frame {step}"
        );
    }
    session.escape();
}

/// The Node tool: a hover and a node drag draw as a session without kept layers does, and a
/// frame tessellates at most the path being edited.
#[test]
fn the_node_tool_tessellates_at_most_the_path_it_edits() {
    let (mut session, id, _) = with_a_plain_path_selected();
    session.set_tool(Tool::Node);
    let node = session.document.path(id).unwrap().anchors[1].point;
    let _ = session.frame_draw_list();
    for step in 1..=4 {
        let at = Point::new(node.x + 6.0 * f64::from(step), node.y + 4.0);
        session.pointer_hover(at, false, false);
        let before = tessellated(&session);
        let frame = session.frame_draw_list();
        assert_eq!(
            tessellated(&session),
            before,
            "a hover tessellated in frame {step}"
        );
        assert_eq!(frame, fresh_frame(&session), "hover {step}");
    }
    session.pointer_hover(node, false, false);
    session.pointer_down(node, false);
    let rest = session.frame_draw_list();
    let mut last = rest.clone();
    for step in 1..=8 {
        let to = Point::new(
            node.x + 1.5 * f64::from(step),
            node.y - 2.0 * f64::from(step),
        );
        session.pointer_hover(to, false, false);
        let before = tessellated(&session);
        let frame = session.frame_draw_list();
        assert!(tessellated(&session) - before <= 1, "drag {step}");
        assert_eq!(frame, fresh_frame(&session), "drag {step}");
        last = frame;
    }
    assert_ne!(last, rest, "the drag reshaped the path");
    session.pointer_up(Point::new(node.x + 12.0, node.y - 16.0), false, false);
    assert_ne!(session.document.path(id).unwrap().anchors[1].point, node);
    assert_eq!(session.frame_draw_list(), fresh_frame(&session));
}

/// A hover that lights another object, and a selection change, tessellate nothing: only the
/// decorations are new.
#[test]
fn a_hover_and_a_selection_change_tessellate_nothing() {
    let (mut session, _, centre) = with_a_plain_path_selected();
    let _ = session.frame_draw_list();
    let before = tessellated(&session);
    session.pointer_hover(centre, false, false);
    let frame = session.frame_draw_list();
    assert_eq!(frame, fresh_frame(&session));
    let other = session.render_objects()[7].id();
    session.selection.set(&[other]);
    let frame = session.frame_draw_list();
    assert_eq!(frame, fresh_frame(&session));
    assert_eq!(tessellated(&session), before);
}

/// The artwork the session's own read path builds now (kept or built).
fn read_artwork(session: &Session) -> DrawList {
    let guides = Arc::clone(&session.document_read().guides);
    session.read_artwork_list(
        &session.render_objects(),
        &guides,
        session.view(),
        session.visible_rect(),
    )
}

fn hits(session: &Session) -> u64 {
    session.artwork_memo.borrow().hits
}

fn pan(session: &mut Session, dx: f64, dy: f64) {
    session.begin_pan(400.0, 300.0);
    session.pan_to(400.0 + dx, 300.0 + dy);
    session.end_pan();
}

/// The precondition of the memo: the tessellation reads the view's scale only. The same
/// objects at the same scale and another origin give the same list, bit for bit.
#[test]
fn the_artwork_does_not_depend_on_the_view_origin() {
    let session = session();
    let objects = session.render_objects();
    let guides = Arc::clone(&session.document_read().guides);
    let scale = session.view().scale();
    let at = |x, y| {
        session.artwork_list(
            &objects,
            &guides,
            ViewTransform::new(scale, Point::new(x, y)),
            None,
        )
    };
    let here = at(0.0, 0.0);
    assert!(here.triangle_count() > 0);
    assert_eq!(here, at(123.456_789, -98.765_432_1));
    assert_eq!(here, at(-1.0e5, 3.3e4));
}

/// A pan at the scale of the frames before draws the kept artwork, and the frame equals the
/// one a session without a kept list builds: the same triangles, layers, depths and overlay.
#[test]
fn a_pan_draws_the_kept_artwork_as_a_fresh_build_does() {
    let mut session = session();
    // Zoom out so that every object is in view: a small pan keeps them all.
    session.wheel(0.0, 300.0, 400.0, 300.0, false, true);
    // The first frame of a view keeps nothing (a zoom would copy its list in vain), the second
    // keeps its list.
    let _ = session.frame_draw_list();
    let _ = session.frame_draw_list();
    assert_eq!(
        hits(&session),
        0,
        "nothing was kept before the second frame"
    );
    pan(&mut session, 7.25, -3.5);
    let frame = session.frame_draw_list();
    assert_eq!(hits(&session), 1, "a pan draws the kept list");
    let fresh = fresh_frame(&session);
    assert_eq!(frame, fresh);
    assert_eq!(frame.vertex_depths(), fresh.vertex_depths());
    assert_eq!(read_artwork(&session), uncached_artwork(&session));
    pan(&mut session, -30.0, 12.5);
    let frame = session.frame_draw_list();
    assert_eq!(
        hits(&session),
        3,
        "the read path above and the next pan draw the kept list"
    );
    assert_eq!(frame, fresh_frame(&session));
}

/// Anything but a pan builds the artwork afresh: a zoom, a document edit, a selection, a tool,
/// a hover or a canvas size; each frame still equals a fresh build.
#[test]
fn anything_but_a_pan_builds_the_artwork_afresh() {
    type Change = fn(&mut Session, NodeId);
    let mut session = session();
    session.wheel(0.0, 300.0, 400.0, 300.0, false, true);
    let first = session.render_objects()[0].id();
    let changes: [(&str, Change); 6] = [
        ("zoom", |s, _| {
            s.wheel(0.0, -100.0, 400.0, 300.0, false, true);
        }),
        ("edit", |s, id| {
            s.document
                .edit_style(&[id], &StyleEdit::StrokeWidth(Length::from_mm(1.25)))
                .unwrap();
        }),
        ("selection", |s, id| s.selection.set(&[id])),
        ("tool", |s, _| s.tool = Tool::Node),
        ("hover", |s, _| {
            let at = s.screen_to_document(401.0, 301.0);
            s.pointer_hover(at, false, false);
        }),
        ("size", |s, _| s.resize_viewport(790.0, 600.0)),
    ];
    for (name, change) in changes {
        let start = hits(&session);
        for _ in 0..3 {
            let _ = session.frame_draw_list();
        }
        let before = hits(&session);
        assert!(before > start, "a list was kept before the {name}");
        change(&mut session, first);
        let frame = session.frame_draw_list();
        assert_eq!(hits(&session), before, "{name} drew the kept artwork");
        assert_eq!(frame, fresh_frame(&session), "{name}");
        session.tool = Tool::Select;
    }
}

/// A style preview (a panel drag) draws other objects than the read: never the kept list.
#[test]
fn a_style_preview_never_draws_the_kept_artwork() {
    let mut session = session();
    let id = session.render_objects()[0].id();
    let _ = session.frame_draw_list();
    let _ = session.frame_draw_list();
    let before = hits(&session);
    session.selection.set(&[id]);
    for _ in 0..3 {
        let _ = session.frame_draw_list();
    }
    let before_preview = hits(&session);
    assert!(before_preview > before);
    session.preview_style_hsv(curvyo_ui_core::StyleField::StrokeColor, 200.0, 0.8, 0.6);
    let frame = session.frame_draw_list();
    assert_eq!(
        hits(&session),
        before_preview,
        "the preview drew the kept artwork"
    );
    assert_eq!(frame, fresh_frame(&session));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// Over random pans at random zooms, every frame equals a fresh build bit for bit, and
    /// the read path's artwork equals the uncached one (`in_view` and the tessellation). Three
    /// small pans follow each jump, so the kept list is drawn and compared too.
    #[test]
    fn every_pan_frame_equals_a_fresh_build(
        zoom in -400.0..300.0_f64,
        pans in prop::collection::vec((-900.0..900.0_f64, -700.0..700.0_f64), 1..10),
    ) {
        let mut session = session();
        session.wheel(0.0, zoom, 400.0, 300.0, false, true);
        let _ = session.frame_draw_list();
        let start = hits(&session);
        for (dx, dy) in pans {
            pan(&mut session, dx, dy);
            let frame = session.frame_draw_list();
            prop_assert_eq!(&frame, &fresh_frame(&session));
            prop_assert_eq!(read_artwork(&session), uncached_artwork(&session));
            // Small pans of the same view: the case the memo serves most. Three, so one pan
            // that moves an object across the edge of the view still leaves two alike.
            for _ in 0..3 {
                pan(&mut session, dx.signum() * 0.75, dy.signum() * 0.5);
                let frame = session.frame_draw_list();
                prop_assert_eq!(&frame, &fresh_frame(&session));
            }
        }
        prop_assert!(hits(&session) > start, "no frame drew the kept list");
    }
}

/// The read holds one guide set between frames, so the memo's key can compare it by identity.
#[test]
fn the_read_keeps_one_guide_set_between_frames() {
    let session = Session::new(1);
    let guides: Arc<HashSet<NodeId>> = Arc::clone(&session.document_read().guides);
    assert!(Arc::ptr_eq(&guides, &session.document_read().guides));
}
