//! Session tests of the canvas part of `specs/0160-embroidery` slice 9 (criteria 105, 107, 108,
//! 113; `ux-notes.md` 23.1, 23.3, 23.4): the start dot and chevrons of a selected line item, the
//! Toolpath view's block-start arrowheads, the closed-line start marker and the fill Start and End
//! markers with their drags, each one step and redrawn live.

use curvyo_document_core::{AnchorId, Direction, ItemRecord, NewAnchor, NodeId, Point};
use curvyo_embroidery_core::StitchKind;

use super::super::Session;
use super::super::keys::KeyInput;
use super::job::PlanBuild;
use super::markers::{MarkerShape, SewingMarker};

fn embroidery() -> Session {
    let mut s = Session::new(160_905);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind("curvyo.embroidery", None).unwrap();
    s
}

/// A path through `points` (offsets from the work-area centre in document mm, Y down), selected.
fn path(s: &mut Session, points: &[(f64, f64)], closed: bool) -> NodeId {
    let c = s.active_embroidery().unwrap().centre();
    let anchors: Vec<NewAnchor> = points
        .iter()
        .zip(1..)
        .map(|(&(x, y), n)| NewAnchor::corner(AnchorId::new(9, n), Point::new(c.x + x, c.y + y)))
        .collect();
    let id = s.document.create_path(&anchors, closed);
    s.selection.set(&[id]);
    id
}

/// The point `(x, y)` offset from the work-area centre in document mm.
fn at(s: &Session, x: f64, y: f64) -> Point {
    let c = s.active_embroidery().unwrap().centre();
    Point::new(c.x + x, c.y + y)
}

/// The needle points of the Operations view's plan as document offsets from the centre (Y down).
fn needles(s: &Session) -> Vec<(f64, f64)> {
    let page = s.active_embroidery().unwrap();
    let job = s.embroidery_job(&page, PlanBuild::Cached);
    job.plan
        .stitches
        .iter()
        .filter(|st| st.kind == StitchKind::Normal)
        .map(|st| (st.at.x.mm(), -st.at.y.mm()))
        .collect()
}

/// The needle points of item `id`'s blocks, as [`needles`].
fn item_needles(s: &Session, id: NodeId) -> Vec<(f64, f64)> {
    let page = s.active_embroidery().unwrap();
    let job = s.embroidery_job(&page, PlanBuild::Cached);
    job.plan
        .blocks
        .iter()
        .filter(|b| job.nodes[b.operation][b.item] == Some(id))
        .flat_map(|b| &job.plan.stitches[b.stitches.clone()])
        .filter(|st| st.kind == StitchKind::Normal)
        .map(|st| (st.at.x.mm(), -st.at.y.mm()))
        .collect()
}

fn undo_name(s: &mut Session) -> String {
    s.history_target_name(Direction::Undo).unwrap_or_default()
}

fn drag(s: &mut Session, from: Point, to: Point) {
    s.pointer_down(from, false);
    s.pointer_hover(
        Point::new(f64::midpoint(from.x, to.x), f64::midpoint(from.y, to.y)),
        false,
        false,
    );
    s.pointer_hover(to, false, false);
    s.pointer_up(to, false, false);
}

fn marker(s: &Session, shape: MarkerShape) -> SewingMarker {
    s.sewing_marks()
        .markers
        .into_iter()
        .find(|m| m.shape == shape)
        .unwrap()
}

#[test]
fn c105_a_running_line_shows_its_start_dot_where_the_job_enters_and_chevrons_its_way() {
    let mut s = embroidery();
    let _ = path(&mut s, &[(-50.0, 0.0), (50.0, 0.0)], false);
    let op = s.press_embroidery_kind("running", false).unwrap();
    for (word, x, sign) in [("as_drawn", -50.0, 1.0), ("reversed", 50.0, -1.0)] {
        assert_eq!(s.edit_operation_field(op, "item_direction", word), Ok(true));
        let marks = s.sewing_marks();
        assert_eq!(marks.dots.len(), 1, "{word}");
        let dot = marks.dots[0];
        assert!(
            dot.vector_to(at(&s, x, 0.0)).length() < 0.2,
            "{word}: {dot:?}"
        );
        assert!(marks.chevrons.len() >= 3, "every 96 px and the end");
        assert!(
            marks.chevrons.iter().all(|(_, d)| d.x * sign > 0.9),
            "{word}: the needle's way"
        );
        let last = marks.chevrons.last().unwrap().0;
        assert!(last.vector_to(at(&s, -x, 0.0)).length() < 0.2, "{word}");
        assert!(marks.markers.is_empty(), "no start marker on an open line");
    }
    // Drawn in the Operations view: the dot's ink disc and casing and the chevrons.
    let marks = s.sewing_marks();
    let drawn = s.sewing_marks_draw_list().triangles.len();
    assert!(drawn >= 72 + marks.chevrons.len() * 24, "{drawn}");
    let page = s.active_embroidery().unwrap();
    assert!(s.toggle_toolpath_view(&page.page.id));
    assert_eq!(s.sewing_marks_draw_list().triangles.len(), 0);
    assert!(s.toggle_toolpath_view(&page.page.id));
    s.selection.set(&[]);
    assert!(s.sewing_marks().dots.is_empty(), "only while selected");
}

#[test]
fn c105_the_toolpath_view_draws_an_arrowhead_at_every_block_start() {
    let mut s = embroidery();
    let a = path(&mut s, &[(-50.0, -10.0), (0.0, -10.0)], false);
    let b = path(&mut s, &[(10.0, 10.0), (50.0, 10.0)], false);
    s.selection.set(&[a, b]);
    let _ = s.press_embroidery_kind("running", false).unwrap();
    let page = s.active_embroidery().unwrap();
    let job = s.embroidery_job(&page, PlanBuild::Cached);
    let arrows = super::draw::block_arrows(&job.plan, page.centre());
    assert_eq!(arrows.len(), job.plan.blocks.len());
    assert_eq!(arrows.len(), 2);
    for (arrow, block) in arrows.iter().zip(&job.plan.blocks) {
        let first = job.plan.stitches[block.stitches.start].at;
        let p = Point::new(
            page.centre().x + first.x.mm(),
            page.centre().y - first.y.mm(),
        );
        assert!(arrow.at.vector_to(p).length() < 1e-9);
        assert!(
            arrow.direction.x.abs() > 0.9,
            "along the line, past the tie-in"
        );
    }
    s.selection.set(&[]);
    assert!(s.toggle_toolpath_view(&page.page.id));
    let list = s.embroidery_toolpath(s.view()).unwrap();
    // Each arrowhead is four casing and ink lines over the stitches.
    let page = s.active_embroidery().unwrap();
    let look = curvyo_render_core::ToolpathLook {
        arrows: super::draw::block_arrows(&job.plan, page.centre()),
        ..curvyo_render_core::ToolpathLook::default()
    };
    let marks = curvyo_render_core::toolpath_marks(&look, s.view()).triangles;
    assert_ne!(marks.len(), 0);
    assert!(
        marks.iter().all(|m| list.triangles.contains(m)),
        "the arrowheads are drawn"
    );
    s.manufacturing.embroidery.play = Some(0);
    let before_head = s.embroidery_toolpath(s.view()).unwrap();
    assert!(list.triangles.len() > before_head.triangles.len());
}

#[test]
fn c107_a_closed_line_start_marker_drags_along_the_path_in_one_step_and_deletes_to_automatic() {
    let mut s = embroidery();
    let _ = path(
        &mut s,
        &[(-20.0, -20.0), (20.0, -20.0), (20.0, 20.0), (-20.0, 20.0)],
        true,
    );
    let op = s.press_embroidery_kind("running", false).unwrap();
    let marks = s.sewing_marks();
    assert!(marks.dots.is_empty(), "the marker stands at the entry");
    let start = marker(&s, MarkerShape::Triangle);
    assert!(!start.set);
    assert!(start.point.vector_to(at(&s, -20.0, -20.0)).length() < 1e-6);
    let first = needles(&s)[0];
    assert!(
        libm::hypot(first.0 + 20.0, first.1 + 20.0) < 0.1,
        "{first:?}"
    );
    // Drag to just off the middle of the right side: the start slides onto the path.
    let steps = s.undo_len();
    s.pointer_down(start.point, false);
    s.pointer_hover(at(&s, 0.0, 0.0), false, false);
    s.pointer_hover(at(&s, 20.6, 5.0), false, false);
    let live = needles(&s)[0];
    assert!(
        libm::hypot(live.0 - 20.0, live.1 - 5.0) < 0.1,
        "live: {live:?}"
    );
    assert_eq!(s.undo_len(), steps, "nothing written during the drag");
    assert!(s.tab_readout().unwrap().text.starts_with("Start · "));
    s.pointer_up(at(&s, 20.6, 5.0), false, false);
    assert_eq!(s.undo_len(), steps + 1);
    assert_eq!(undo_name(&mut s), "Move start point");
    let first = needles(&s)[0];
    assert!(
        libm::hypot(first.0 - 20.0, first.1 - 5.0) < 0.1,
        "{first:?}"
    );
    let points = needles(&s);
    let last = points[points.len() - 1];
    assert!(
        libm::hypot(last.0 - 20.0, last.1 - 5.0) < 1.0,
        "runs round back: {last:?}"
    );
    let set = marker(&s, MarkerShape::Triangle);
    assert!(set.set && set.point.vector_to(at(&s, 20.0, 5.0)).length() < 0.05);
    // Delete on the current set marker: Automatic again, the item stays.
    s.pointer_down(set.point, false);
    s.pointer_up(set.point, false, false);
    s.key_down(KeyInput {
        key: "Delete",
        ..KeyInput::default()
    });
    assert_eq!(undo_name(&mut s), "Automatic start");
    assert!(
        s.document
            .operation_records(op, ItemRecord::Entry)
            .unwrap()
            .is_empty()
    );
    assert_eq!(s.selection.ids().len(), 1, "the item stays");
}

#[test]
fn c108_fill_start_and_end_markers_drag_live_and_hold_at_the_area() {
    let mut s = embroidery();
    let id = path(
        &mut s,
        &[(-25.0, -15.0), (25.0, -15.0), (25.0, 15.0), (-25.0, 15.0)],
        true,
    );
    let other = path(
        &mut s,
        &[(40.0, -15.0), (60.0, -15.0), (60.0, 15.0), (40.0, 15.0)],
        true,
    );
    s.selection.set(&[id, other]);
    let op = s.press_embroidery_kind("tatami", false).unwrap();
    assert_eq!(s.edit_operation_field(op, "travel", "false"), Ok(true));
    s.selection.set(&[id]);
    let start = marker(&s, MarkerShape::Triangle);
    let end = marker(&s, MarkerShape::Square);
    assert!(!start.set && !end.set);
    // Automatic: at the plan's real entry and exit of the item.
    let points = item_needles(&s, id);
    let (first, last) = (points[0], points[points.len() - 1]);
    assert!(start.point.vector_to(at(&s, first.0, first.1)).length() < 1e-6);
    assert!(end.point.vector_to(at(&s, last.0, last.1)).length() < 1e-6);
    let page = s.active_embroidery().unwrap();
    // Start to the bottom-left corner: live, then one step for that item only.
    let steps = s.undo_len();
    s.pointer_down(start.point, false);
    s.pointer_hover(at(&s, -20.0, 10.0), false, false);
    s.pointer_hover(at(&s, -25.0, 15.0), false, false);
    let first = item_needles(&s, id)[0];
    assert!(
        libm::hypot(first.0 + 25.0, first.1 - 15.0) <= 0.35,
        "live: {first:?}"
    );
    assert_eq!(s.undo_len(), steps);
    s.pointer_up(at(&s, -25.0, 15.0), false, false);
    assert_eq!(s.undo_len(), steps + 1);
    assert_eq!(undo_name(&mut s), "Move start point");
    let records = s
        .document
        .operation_records(op, ItemRecord::FillEnds)
        .unwrap();
    assert_eq!(records.len(), 1, "only the dragged item");
    // End dragged outside the area holds at the nearest area point, the top-right corner.
    let end = marker(&s, MarkerShape::Square);
    let outside = at(&s, 32.0, -15.0);
    drag(&mut s, end.point, outside);
    assert_eq!(undo_name(&mut s), "Move end point");
    let end = marker(&s, MarkerShape::Square);
    assert!(end.set && end.point.vector_to(at(&s, 25.0, -15.0)).length() < 0.05);
    let points = item_needles(&s, id);
    let last = points[points.len() - 1];
    assert!((last.1 + 15.0).abs() <= 0.35, "the top edge: {last:?}");
    // Delete on the current set End: "Automatic end".
    s.pointer_down(end.point, false);
    s.pointer_up(end.point, false, false);
    s.key_down(KeyInput {
        key: "Delete",
        ..KeyInput::default()
    });
    assert_eq!(undo_name(&mut s), "Automatic end");
    assert!(!marker(&s, MarkerShape::Square).set);
    // Delete on the current Automatic End writes nothing and keeps the item.
    let steps = s.undo_len();
    let end = marker(&s, MarkerShape::Square);
    s.pointer_down(end.point, false);
    s.pointer_up(end.point, false, false);
    s.key_down(KeyInput {
        key: "Delete",
        ..KeyInput::default()
    });
    assert_eq!(s.undo_len(), steps);
    assert!(s.document.object(id).is_some(), "the item stays");
    assert!(marker(&s, MarkerShape::Triangle).set);
    // None in the Toolpath view.
    assert!(s.toggle_toolpath_view(&page.page.id));
    assert_eq!(s.sewing_marks().markers, Vec::new());
}
