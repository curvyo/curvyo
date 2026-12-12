//! Session tests of `specs/0160-embroidery` slices 3 and 4 (criteria 34, 39, 40, 46, 48, 50, 51):
//! the Select bar's line stitches, their numbers and picks, and their stitches under the
//! Operations view.

use curvyo_document_core::{AnchorId, Direction, NewAnchor, NodeId, Point};
use curvyo_render_core::DrawList;
use serde_json::Value;

use super::super::Session;
use super::super::operations::KindView;

fn embroidery() -> Session {
    let mut s = Session::new(160_301);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind("curvyo.embroidery", None).unwrap();
    s
}

/// A path through `points`, mm from the work-area centre.
fn path(s: &mut Session, points: &[(f64, f64)]) -> NodeId {
    let c = s.active_embroidery().unwrap().centre();
    let anchors: Vec<NewAnchor> = points
        .iter()
        .zip(1..)
        .map(|(&(x, y), k)| NewAnchor::corner(AnchorId::new(1, k), Point::new(c.x + x, c.y + y)))
        .collect();
    s.document.create_path(&anchors, false)
}

fn view(s: &Session) -> Value {
    serde_json::from_str(&s.embroidery_view_json()).unwrap()
}

/// The thread-coloured quads (6 vertices each) of `list`.
fn thread_quads(list: &DrawList, thread: (u8, u8, u8)) -> usize {
    list.triangles
        .iter()
        .filter(|v| (v.color.r, v.color.g, v.color.b) == thread)
        .count()
        / 6
}

#[test]
fn c34_the_select_bar_offers_the_line_stitches_after_running_and_a_press_creates_them() {
    let mut s = embroidery();
    let line = path(&mut s, &[(-20.0, 0.0), (20.0, 0.0)]);
    s.selection.set(&[line]);
    let kinds: Vec<KindView> = s
        .operations_view()
        .unwrap()
        .select_bar_kinds
        .unwrap()
        .iter()
        .map(|k| k.kind)
        .collect();
    assert_eq!(
        kinds,
        [
            KindView::RunningStitch,
            KindView::BeanStitch,
            KindView::TatamiFill,
            KindView::Contour,
            KindView::Satin,
            KindView::SatinColumn,
            KindView::ManualStitch,
            KindView::ZigzagStitch,
            KindView::EStitch,
            KindView::Ripple,
            KindView::PatternStitch,
            KindView::Guided,
            KindView::Meander,
            KindView::Circular,
            KindView::Gradient,
            KindView::CrossStitch,
            KindView::Tartan,
            KindView::Lettering
        ]
    );
    let bean = s.press_operation_kind("bean_stitch", false).unwrap();
    let zigzag = s.press_operation_kind("zigzag_stitch", true).unwrap();
    let page = s.active_embroidery().unwrap();
    let named: Vec<(&str, Option<&str>)> = page
        .operations
        .iter()
        .map(|op| (op.name.as_str(), op.kind.as_deref()))
        .collect();
    assert_eq!(
        named,
        [("Bean 1", Some("bean")), ("Zigzag 1", Some("zigzag"))]
    );
    assert_ne!(bean, zigzag);
    let rows = view(&s)["operations"].clone();
    assert_eq!(rows[0]["line3"], "2.5 mm, 1 ×");
    assert_eq!(rows[1]["line3"], "2 mm, 2 mm");
    assert_eq!(rows[1]["numbers"]["width_mm"], 2.0);
}

#[test]
fn c39_the_numbers_are_refused_out_of_range_and_each_change_is_one_step() {
    let mut s = embroidery();
    let line = path(&mut s, &[(-20.0, 0.0), (20.0, 0.0)]);
    s.selection.set(&[line]);
    let bean = s.press_embroidery_kind("bean", false).unwrap();
    let zigzag = s.press_embroidery_kind("zigzag", true).unwrap();
    assert_eq!(
        s.edit_embroidery_setting(bean, "repeats", "4"),
        Err("Repeats is 1 to 3.".to_owned())
    );
    assert_eq!(
        s.edit_embroidery_setting(zigzag, "width_mm", "11"),
        Err("Width is 0.3 to 10.0 mm.".to_owned())
    );
    let steps = s.undo_len();
    assert_eq!(s.edit_embroidery_setting(bean, "repeats", "2"), Ok(true));
    assert_eq!(s.undo_len(), steps + 1);
    assert_eq!(
        s.history_target_name(Direction::Undo).as_deref(),
        Some("Edit settings")
    );
    assert_eq!(view(&s)["operations"][0]["numbers"]["repeats"], 2);
}

#[test]
fn c40_a_zigzag_draws_its_stitch_lines_and_a_manual_its_needle_dots() {
    let mut s = embroidery();
    let line = path(&mut s, &[(-20.0, 0.0), (20.0, 0.0)]);
    s.selection.set(&[line]);
    let zigzag = s.press_embroidery_kind("zigzag", false).unwrap();
    assert!(s.set_embroidery_thread(zigzag, "#C8102E"));
    s.selection.set(&[]);
    let list = s
        .family_looked_artwork(&s.render_objects(), s.view())
        .unwrap()
        .1;
    // 41 points between the ties (criterion 37), 4 + 4 tie points: 48 stitch lines, 40 of them
    // between the stations.
    assert_eq!(thread_quads(&list, (0xC8, 0x10, 0x2E)), 48);
    let mut s = embroidery();
    let nodes = path(
        &mut s,
        &[
            (-10.0, 0.0),
            (-5.0, 5.0),
            (0.0, 0.0),
            (5.0, 5.0),
            (10.0, 0.0),
        ],
    );
    s.selection.set(&[nodes]);
    let manual = s.press_embroidery_kind("manual", false).unwrap();
    assert!(s.set_embroidery_thread(manual, "#1F4E9C"));
    s.selection.set(&[]);
    let list = s
        .family_looked_artwork(&s.render_objects(), s.view())
        .unwrap()
        .1;
    // Four stitches between the five nodes, then a dot at each node (UX 18.3).
    assert_eq!(thread_quads(&list, (0x1F, 0x4E, 0x9C)), 4 + 5);
}

/// A closed square of side `side` mm centred on the work-area centre.
fn square(s: &mut Session, side: f64) -> NodeId {
    let c = s.active_embroidery().unwrap().centre();
    let h = side / 2.0;
    s.document
        .create_rect(curvyo_document_core::RectBounds::from_corners(
            Point::new(c.x - h, c.y - h),
            Point::new(c.x + h, c.y + h),
        ))
}

#[test]
fn c46_a_press_creates_an_e_stitch_and_shift_a_ripple() {
    let mut s = embroidery();
    let line = path(&mut s, &[(-20.0, 0.0), (20.0, 0.0)]);
    s.selection.set(&[line]);
    s.press_operation_kind("e_stitch", false).unwrap();
    s.press_operation_kind("ripple", true).unwrap();
    let page = s.active_embroidery().unwrap();
    let named: Vec<(&str, Option<&str>)> = page
        .operations
        .iter()
        .map(|op| (op.name.as_str(), op.kind.as_deref()))
        .collect();
    assert_eq!(
        named,
        [
            ("E-stitch 1", Some("e_stitch")),
            ("Ripple 1", Some("ripple"))
        ]
    );
    let rows = view(&s)["operations"].clone();
    assert_eq!(rows[0]["line3"], "2.5 mm, 2 mm, Inside", "UX 19.4");
    assert_eq!(
        rows[0]["numbers"]["spacing_mm"], 2.5,
        "the E-stitch's own Spacing"
    );
    assert_eq!(rows[1]["line3"], "5 lines, 2 mm, Inward, 2.5 mm");
    assert_eq!(rows[1]["numbers"]["lines"], 5);
}

#[test]
fn c50_a_pick_is_one_step_and_an_unknown_word_is_refused() {
    let mut s = embroidery();
    let line = path(&mut s, &[(-20.0, 0.0), (20.0, 0.0)]);
    s.selection.set(&[line]);
    let e = s.press_embroidery_kind("e_stitch", false).unwrap();
    assert_eq!(
        s.edit_embroidery_setting(e, "side", "left"),
        Err("Side is Inside or Outside.".to_owned())
    );
    assert_eq!(
        s.edit_embroidery_setting(e, "spacing_mm", "25"),
        Err("Spacing is 0.5 to 20.0 mm.".to_owned())
    );
    let steps = s.undo_len();
    assert_eq!(s.edit_embroidery_setting(e, "side", "outside"), Ok(true));
    assert_eq!(s.undo_len(), steps + 1);
    assert_eq!(
        s.history_target_name(Direction::Undo).as_deref(),
        Some("Edit settings")
    );
    let row = view(&s)["operations"][0].clone();
    assert_eq!(row["numbers"]["side"], "outside");
    assert_eq!(row["line3"], "2.5 mm, 2 mm, Outside");
}

#[test]
fn c48_a_ripple_that_places_fewer_lines_says_so_in_its_row() {
    let mut s = embroidery();
    let small = square(&mut s, 10.0);
    s.selection.set(&[small]);
    let ripple = s.press_embroidery_kind("ripple", false).unwrap();
    let row = view(&s)["operations"][0].clone();
    assert_eq!(row["placed"], "Placed: 3 lines", "10, 6 and 2 mm");
    assert_eq!(s.edit_embroidery_setting(ripple, "lines", "3"), Ok(true));
    assert_eq!(
        view(&s)["operations"][0]["placed"],
        Value::Null,
        "all placed"
    );
    assert!(s.unfold_operation_row(ripple));
    let body = s.operations_view().unwrap().rows[0].body.clone();
    assert!(body.is_some(), "the row unfolds");
}

#[test]
fn c51_e_stitch_and_ripple_items_draw_every_stitch_of_their_plan() {
    let mut s = embroidery();
    let line = path(&mut s, &[(-20.0, 0.0), (20.0, 0.0)]);
    s.selection.set(&[line]);
    let e = s.press_embroidery_kind("e_stitch", false).unwrap();
    assert!(s.set_embroidery_thread(e, "#C8102E"));
    let ring = square(&mut s, 20.0);
    s.selection.set(&[ring]);
    let ripple = s.press_embroidery_kind("ripple", false).unwrap();
    assert!(s.set_embroidery_thread(ripple, "#1F4E9C"));
    s.selection.set(&[]);
    let list = s
        .family_looked_artwork(&s.render_objects(), s.view())
        .unwrap()
        .1;
    // 51 needle points between the ties (criterion 47) and 4 + 4 tie points: 58 stitch lines.
    assert_eq!(thread_quads(&list, (0xC8, 0x10, 0x2E)), 58);
    // The ripple's copies and joins are one block: every stitch of it is drawn (criterion 51).
    let page = s.active_embroidery().unwrap();
    let job = s.embroidery_job(&page, super::job::PlanBuild::Cached);
    let block = job.plan.blocks.iter().find(|b| b.operation == 1).unwrap();
    let normal = job.plan.stitches[block.stitches.clone()]
        .iter()
        .filter(|st| st.kind == curvyo_embroidery_core::StitchKind::Normal)
        .count();
    assert_eq!(thread_quads(&list, (0x1F, 0x4E, 0x9C)), normal - 1);
    assert_eq!(
        job.plan.blocks.iter().filter(|b| b.operation == 1).count(),
        1
    );
}
