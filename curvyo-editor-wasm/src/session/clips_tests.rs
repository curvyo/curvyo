//! Session-level tests of `specs/0067-clipping` slice 1: Set clip and Release clip with their
//! refusals, a click on a clip group, the canvas plan, the selection box of the visible region and
//! the clip area of a laser leaf.

use curvyo_document_core::{
    AnchorId, Length, NewAnchor, NodeId, ObjectSnapshot, Point, RectBounds,
};

use super::super::Session;
use super::ClipKind;

fn set(ids: &[NodeId]) -> std::collections::HashSet<NodeId> {
    ids.iter().copied().collect()
}

fn rect(session: &Session, x: f64, size: f64) -> NodeId {
    session.document.create_rect(RectBounds {
        origin: Point::new(x, 0.0),
        width: Length::from_mm(size),
        height: Length::from_mm(size),
    })
}

fn click(session: &mut Session, at: Point) {
    session.pointer_hover(at, false, false);
    session.pointer_down(at, false);
    session.pointer_up(at, false, false);
}

fn clipped() -> (Session, NodeId, NodeId, NodeId) {
    let mut session = Session::new(1);
    let content = rect(&session, 0.0, 100.0);
    let clip = rect(&session, 30.0, 40.0);
    session.selection.set(&[content, clip]);
    session.sync_context();
    let result = session.set_clip_selection();
    assert_eq!(result.kind, ClipKind::Clipped);
    assert!(result.notice.is_empty(), "no success notice");
    let group = session.document.parent_group(content).unwrap();
    (session, group, content, clip)
}

#[test]
fn set_clip_selects_the_clip_group_and_release_clip_gives_both_back() {
    // Criteria 1, 2, 5.
    let (mut session, group, content, clip) = clipped();
    assert_eq!(session.document.clip_of(group), Some(clip));
    assert_eq!(
        set(session.selection.ids()),
        set(&session.document.leaves_of(group))
    );
    let availability = session.clip_availability();
    assert!(!availability.set_clip && availability.release_clip);
    assert_eq!(session.release_clip_selection().kind, ClipKind::Released);
    assert!(!session.document.contains_node(group));
    assert_eq!(session.document.children(None), vec![content, clip]);
}

#[test]
fn an_open_path_on_top_is_refused_with_the_sentence_and_its_outline() {
    // Criterion 3.
    let mut session = Session::new(1);
    let content = rect(&session, 0.0, 100.0);
    let line = session.document.create_path(
        &[
            NewAnchor::corner(AnchorId::new(1, 1), Point::new(0.0, 0.0)),
            NewAnchor::corner(AnchorId::new(1, 2), Point::new(10.0, 0.0)),
        ],
        false,
    );
    session.selection.set(&[content, line]);
    session.sync_context();
    let result = session.set_clip_selection();
    assert_eq!(result.kind, ClipKind::Refused);
    assert_eq!(
        result.notice,
        "Set clip needs a closed shape or a text on top. Nothing was changed."
    );
    assert!(
        session.command_refusal.is_some(),
        "the offender is outlined"
    );
    assert_eq!(session.document.children(None), vec![content, line]);
}

#[test]
fn a_click_on_the_hidden_part_hits_nothing_and_inside_selects_the_group() {
    // Criterion 9.
    let (mut session, group, _, _) = clipped();
    session.selection.clear();
    session.sync_context();
    click(&mut session, Point::new(5.0, 5.0));
    assert!(session.selection.ids().is_empty(), "the hidden part");
    click(&mut session, Point::new(50.0, 0.0));
    assert!(
        !session.selection.ids().is_empty(),
        "the visible edge of the content"
    );
    assert_eq!(
        set(session.selection.ids()),
        set(&session.document.leaves_of(group)),
        "the whole clip group"
    );
}

#[test]
fn the_canvas_plan_hides_the_clip_and_wraps_the_content() {
    // Criteria 6, 8, 9.
    let (session, _, _, clip) = clipped();
    let (plan, marked) = session.clip_plan(&session.objects());
    assert!(plan.hides(clip));
    assert!(marked.is_empty(), "not entered");
    let list = session.draw_list();
    assert!(
        list.clip_marks().is_empty(),
        "a rectangle is clipped as geometry (Frage 527), not by the stencil"
    );
}

#[test]
fn a_laser_leaf_gets_its_clip_area() {
    // Criterion 18: the session hands the job builder each leaf's clip area.
    let (session, _, content, _) = clipped();
    let area = session.clip_area_for(content).expect("a clipped leaf");
    assert!(!area.is_empty());
    let (min, max) = curvyo_ui_core::pieces_box(area.outlines()).unwrap();
    assert!((min.x - 30.0).abs() < 0.01 && (max.x - 70.0).abs() < 0.01);
}

#[test]
fn the_node_tool_on_a_whole_clip_group_shows_the_entered_look() {
    // UX notes 3.3 (P13).
    let (mut session, group, _, clip) = clipped();
    session.set_tool(super::super::Tool::Node);
    session.selection.set(&session.document.leaves_of(group));
    let (plan, marked) = session.clip_plan(&session.objects());
    assert_eq!(marked, vec![clip], "the clip as a marking-style line");
    assert!(!plan.hides(clip));
}

/// The area of the Intersection of `content` and `clip` (criterion 18's oracle), and of the
/// visible region the session computes for `content` in its clip group.
fn oracle_and_visible(
    session: &Session,
    content: NodeId,
    clip: &curvyo_document_core::ObjectSnapshot,
) -> (f64, f64) {
    use curvyo_geometry_core::{BooleanOp, Outline, boolean, signed_area_mm2};
    let object = session
        .document_read()
        .leaves
        .iter()
        .find(|o| o.id() == content)
        .cloned()
        .unwrap();
    let area = session.clip_area_for(content).unwrap();
    let visible: f64 = curvyo_ui_core::visible_pieces(&[&object], &area)
        .iter()
        .map(|p| signed_area_mm2(p))
        .sum();
    let content_outlines = curvyo_ui_core::clip_outlines(&object);
    let clip_outlines = curvyo_ui_core::clip_outlines(clip);
    let a: Vec<Outline<'_>> = content_outlines
        .iter()
        .map(|o| Outline::new(o, true))
        .collect();
    let b: Vec<Outline<'_>> = clip_outlines
        .iter()
        .map(|o| Outline::new(o, true))
        .collect();
    let oracle: f64 = boolean(
        BooleanOp::Intersection,
        &[&a, &b],
        curvyo_geometry_core::CLIP_TOLERANCE,
    )
    .map_or(0.0, |r| {
        r.outlines().iter().map(|p| signed_area_mm2(p)).sum()
    });
    (oracle, visible)
}

fn laid_out(session: &Session, id: NodeId) -> curvyo_document_core::ObjectSnapshot {
    session
        .document_read()
        .leaves
        .iter()
        .find(|o| o.id() == id)
        .cloned()
        .unwrap()
}

#[test]
fn c3a_the_word_curvyo_clips_with_its_real_glyphs_and_object_to_path_keeps_the_region() {
    // Criteria 3a, 3d, 18: a real face from the included fonts; counters are holes.
    let mut session = super::super::text_tests::with_text("CURVYO");
    let word = session.document.object_ids()[0];
    let glyphs = laid_out(&session, word);
    let ObjectSnapshot::Text(text) = &glyphs else {
        panic!("a text")
    };
    assert!(text.outline.is_some(), "laid out in the real face");
    let (min, max) = curvyo_ui_core::pieces_box(
        &curvyo_ui_core::clip_outlines(&glyphs)
            .iter()
            .map(|o| o.iter().map(|t| t.0).collect())
            .collect::<Vec<Vec<Point>>>(),
    )
    .unwrap();
    // A rectangle under the word, its right half cut away: the word is clipped mid-way.
    let rect = session.document.create_rect(RectBounds {
        origin: Point::new(min.x - 5.0, min.y - 5.0),
        width: Length::from_mm((max.x - min.x) / 2.0 + 5.0),
        height: Length::from_mm(max.y - min.y + 10.0),
    });
    session
        .document
        .move_nodes(&curvyo_document_core::MovePlan {
            nodes: vec![rect],
            target: curvyo_document_core::MoveTarget::BackOf(None),
        })
        .unwrap();
    session.set_tool(super::super::Tool::Select);
    session.selection.set(&[rect, word]);
    session.sync_context();
    assert_eq!(session.set_clip_selection().kind, ClipKind::Clipped);
    let group = session.document.parent_group(rect).unwrap();
    assert_eq!(
        session.document.clip_of(group),
        Some(word),
        "the text stays the clip"
    );
    let (oracle, visible) = oracle_and_visible(&session, rect, &glyphs);
    assert!(oracle > 1.0, "the glyphs cover part of the rectangle");
    assert!((oracle - visible).abs() < 0.05, "{oracle} vs {visible}");
    // Object to path on the text clip: one compound path, the same region.
    session.enter_group(group, Some(word));
    session.selection.set(&[word]);
    let _ = session.object_to_path();
    let clip = session.document.clip_of(group).expect("still a clip group");
    assert!(session.document.path(clip).is_some(), "one compound path");
    let after = session.clip_area_for(rect).unwrap();
    let after_area: f64 = after
        .outlines()
        .iter()
        .map(|p| curvyo_geometry_core::signed_area_mm2(p))
        .sum();
    let before_area: f64 = curvyo_ui_core::clip_area_of(&[&glyphs])
        .outlines()
        .iter()
        .map(|p| curvyo_geometry_core::signed_area_mm2(p))
        .sum();
    let rect_obj = laid_out(&session, rect);
    let region_after: f64 = curvyo_ui_core::visible_pieces(&[&rect_obj], &after)
        .iter()
        .map(|p| curvyo_geometry_core::signed_area_mm2(p))
        .sum();
    assert!(after_area > 0.0 && before_area > 0.0);
    assert!(
        (region_after - visible).abs() < 0.05,
        "{region_after} vs {visible}"
    );
}

fn path_of(session: &Session, points: &[(f64, f64)], first: u64) -> NodeId {
    let anchors: Vec<NewAnchor> = points
        .iter()
        .enumerate()
        .map(|(i, &(x, y))| NewAnchor::corner(AnchorId::new(7, first + i as u64), Point::new(x, y)))
        .collect();
    session.document.create_path(&anchors, true)
}

#[test]
fn c18_a_rotated_clip_group_and_a_clone_as_clip_and_content_match_the_intersection() {
    // Criterion 18's fixtures: a turned clip group, a linked clone as the clip, as the content.
    let turn = |x: f64, y: f64| {
        let (s, c) = libm::sincos(30f64 * (core::f64::consts::PI / 180.0));
        (x * c - y * s + 100.0, x * s + y * c + 100.0)
    };
    let mut session = Session::new(1);
    let content = path_of(
        &session,
        &[
            turn(0.0, 0.0),
            turn(60.0, 0.0),
            turn(60.0, 30.0),
            turn(0.0, 30.0),
        ],
        0,
    );
    let clip = path_of(
        &session,
        &[turn(20.0, -10.0), turn(80.0, 10.0), turn(30.0, 50.0)],
        10,
    );
    session.selection.set(&[content, clip]);
    session.sync_context();
    assert_eq!(session.set_clip_selection().kind, ClipKind::Clipped);
    let (oracle, visible) = oracle_and_visible(&session, content, &laid_out(&session, clip));
    assert!(
        oracle > 1.0 && (oracle - visible).abs() < 0.01,
        "{oracle} vs {visible}"
    );

    let original = path_of(
        &session,
        &[(300.0, 0.0), (340.0, 0.0), (340.0, 40.0), (300.0, 40.0)],
        20,
    );
    let clone = session.document.linked_clone(&[original], &[]).unwrap()[0];
    let target = rect(&session, 310.0, 40.0);
    session
        .document
        .move_nodes(&curvyo_document_core::MovePlan {
            nodes: vec![target],
            target: curvyo_document_core::MoveTarget::BackOf(None),
        })
        .unwrap();
    session.selection.set(&[target, clone]);
    session.sync_context();
    assert_eq!(
        session.set_clip_selection().kind,
        ClipKind::Clipped,
        "a clone clips"
    );
    let (oracle, visible) = oracle_and_visible(&session, target, &laid_out(&session, clone));
    assert!(
        oracle > 1.0 && (oracle - visible).abs() < 0.01,
        "{oracle} vs {visible}"
    );

    let other = session.document.linked_clone(&[original], &[]).unwrap()[0];
    let cover = rect(&session, 320.0, 10.0);
    session.selection.set(&[other, cover]);
    session.sync_context();
    assert_eq!(
        session.set_clip_selection().kind,
        ClipKind::Clipped,
        "a clone is content"
    );
    let (oracle, visible) = oracle_and_visible(&session, other, &laid_out(&session, cover));
    assert!(
        oracle > 1.0 && (oracle - visible).abs() < 0.01,
        "{oracle} vs {visible}"
    );
}

#[test]
fn c32_the_image_group_shows_only_for_the_picture_itself() {
    // Slice 2, criterion 32: a clip group holding a picture shows the clip buttons, not the
    // picture's own kind group; entered, the picture alone shows it.
    let mut session = Session::new(1);
    let picture = session
        .document
        .add_images(&[curvyo_document_core::NewImage {
            bytes: std::sync::Arc::from(&b"picture"[..]),
            placement: curvyo_document_core::Affine::new(40.0, 0.0, 0.0, 20.0, 0.0, 0.0),
            name: "p.png".to_owned(),
        }])
        .unwrap()[0];
    let clip = rect(&session, 5.0, 10.0);
    let group = session.document.set_clip(&[picture, clip]).unwrap();
    session.selection.set(&session.document.leaves_of(group));
    session.sync_context();
    assert!(!session.selection_kinds().contains(&"image") || session.selection_kinds().len() > 1);
    assert!(session.clip_availability().release_clip);
    session.enter_group(group, Some(picture));
    session.selection.set(&[picture]);
    assert_eq!(session.selection_kinds(), vec!["image"]);
}

#[test]
fn the_visible_boxes_are_cached_per_read_and_follow_a_move() {
    // ADR 0109 §5: one entry per clip group, kept for the read, translated with a move.
    let (session, group, content, _) = clipped();
    let read = session.document_read();
    let first = session.clip_boxes(&read);
    let again = session.clip_boxes(&read);
    assert!(std::sync::Arc::ptr_eq(&first[&group], &again[&group]));
    assert!(
        !first[&group].is_computed(),
        "nothing runs before a consumer asks"
    );
    let Some(curvyo_ui_core::LeafBox::Box(min, _)) =
        first[&group].leaf_box(&session.document.object(content).unwrap())
    else {
        panic!("a visible box");
    };
    assert!((min.x - 30.0).abs() < 0.01);
    session
        .document
        .translate_objects(
            &session.document.leaves_of(group),
            curvyo_document_core::Vec2::new(10.0, 0.0),
        )
        .unwrap();
    let moved = session.clip_boxes(&session.document_read());
    assert!(moved[&group].is_computed(), "a move reuses the boxes");
    let Some(curvyo_ui_core::LeafBox::Box(min, _)) =
        moved[&group].leaf_box(&session.document.object(content).unwrap())
    else {
        panic!("a visible box");
    };
    assert!((min.x - 40.0).abs() < 0.01);
}

fn content_box(session: &Session, id: NodeId) -> (Point, Point) {
    curvyo_ui_core::object_outline_bounds(&session.document.object(id).unwrap())
}

fn near(a: Point, b: Point) -> bool {
    (a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() < 0.01
}

fn group_handle(session: &Session, wanted: curvyo_ui_core::EditHandle) -> Point {
    let group = session.group_of(&session.objects()).expect("a group box");
    curvyo_ui_core::group_handles(
        &group,
        group.bounds(),
        &session.transform_handle_tolerances(),
        false,
    )
    .into_iter()
    .find(|(handle, _)| *handle == wanted)
    .unwrap_or_else(|| panic!("no {wanted:?} handle"))
    .1
}

fn handle_drag(session: &mut Session, from: Point, path: &[Point]) {
    session.pointer_hover(from, false, false);
    session.pointer_down(from, false);
    for &at in path {
        session.pointer_hover(at, false, false);
    }
    let end = *path.last().unwrap();
    session.pointer_up(end, false, false);
}

#[test]
fn the_selection_box_of_a_clip_group_is_its_visible_region() {
    // Criterion 9: content 0..100 squared, clip 30..70 x 0..40.
    let (session, _, _, _) = clipped();
    let group = session.group_of(&session.objects()).expect("a group box");
    let bounds = group.bounds();
    assert!(near(bounds.min, Point::new(30.0, 0.0)), "{bounds:?}");
    assert!(near(bounds.max, Point::new(70.0, 40.0)), "{bounds:?}");
}

#[test]
fn a_corner_scale_maps_the_hidden_content_whole() {
    // Criterion 9 and ADR 0109 §5: the box changes, never the objects.
    let (mut session, _, content, clip) = clipped();
    let se = group_handle(
        &session,
        curvyo_ui_core::EditHandle::Resize(curvyo_ui_core::ResizeDirection::Se),
    );
    assert!(near(se, Point::new(70.0, 40.0)), "{se:?}");
    handle_drag(
        &mut session,
        se,
        &[Point::new(75.0, 45.0), Point::new(110.0, 80.0)],
    );
    assert_eq!(session.release_clip_selection().kind, ClipKind::Released);
    // Twice the size about the visible box's top-left corner (30, 0).
    let (min, max) = content_box(&session, content);
    assert!(near(min, Point::new(-30.0, 0.0)), "{min:?}");
    assert!(near(max, Point::new(170.0, 200.0)), "{max:?}");
    let (min, max) = content_box(&session, clip);
    assert!(near(min, Point::new(30.0, 0.0)) && near(max, Point::new(110.0, 80.0)));
}

#[test]
fn a_rotate_turns_the_hidden_content_whole_about_the_visible_centre() {
    // Criterion 9 and ADR 0109 §5.
    let (mut session, _, content, _) = clipped();
    let handle = group_handle(
        &session,
        curvyo_ui_core::EditHandle::Rotate(curvyo_ui_core::ResizeDirection::Ne),
    );
    let pivot = Point::new(50.0, 20.0);
    let turned = |degrees: f64| {
        let v = pivot.vector_to(handle);
        let angle = libm::atan2(v.y, v.x) + degrees * (core::f64::consts::PI / 180.0);
        let distance = libm::hypot(v.x, v.y);
        Point::new(
            pivot.x + distance * libm::cos(angle),
            pivot.y + distance * libm::sin(angle),
        )
    };
    handle_drag(&mut session, handle, &[turned(40.0), turned(90.0)]);
    assert_eq!(session.release_clip_selection().kind, ClipKind::Released);
    let (min, max) = content_box(&session, content);
    assert!(
        (max.x - min.x - 100.0).abs() < 0.01 && (max.y - min.y - 100.0).abs() < 0.01,
        "the content stays a whole 100 mm square: {min:?} {max:?}"
    );
    // Its centre (50, 50) turned a quarter about (50, 20).
    let centre = Point::new(f64::midpoint(min.x, max.x), f64::midpoint(min.y, max.y));
    assert!(near(centre, Point::new(20.0, 20.0)), "{centre:?}");
}

#[test]
fn align_left_lines_up_the_visible_edges() {
    // Criterion 9: the clip group counts by its visible box (left edge 30).
    let (mut session, group, content, _) = clipped();
    let free = rect(&session, 200.0, 10.0);
    let mut selected = session.document.leaves_of(group);
    selected.push(free);
    session.selection.set(&selected);
    session.sync_context();
    assert_eq!(
        session.align_selection(curvyo_ui_core::AlignCommand::Left),
        curvyo_ui_core::AlignOutcome::Aligned
    );
    assert!((content_box(&session, free).0.x - 30.0).abs() < 0.01);
    assert!(
        content_box(&session, content).0.x.abs() < 0.01,
        "the clip group stays"
    );
}

#[test]
fn fit_document_measures_the_visible_region() {
    // Criterion 9: Fit page reads the visible box, not the hidden content.
    let (mut session, _, _, _) = clipped();
    assert_eq!(session.fit_document(), super::super::FitOutcome::Fitted);
    let size = session.document.size();
    assert!((size.width.as_mm() - 40.0).abs() < 0.01, "{size:?}");
    assert!((size.height.as_mm() - 40.0).abs() < 0.01, "{size:?}");
}

#[test]
fn a_clip_group_goes_with_the_page_of_its_visible_centre() {
    // Criterion 9 and ADR 0109 §5: page ownership by the visible centre; the clip goes along.
    let mut session = Session::new(1);
    session.document.add_page();
    let pages = session.document.pages();
    let (first, second) = (&pages[0], &pages[1]);
    let edge = first.origin.x + first.size.width.as_mm();
    assert!(second.origin.x >= edge, "the second page lies to the right");
    let far = second.origin.x + 300.0;
    let content = session.document.create_rect(RectBounds::from_corners(
        Point::new(edge - 50.0, 10.0),
        Point::new(far, 50.0),
    ));
    let clip = session.document.create_rect(RectBounds::from_corners(
        Point::new(edge - 40.0, 0.0),
        Point::new(edge - 10.0, 60.0),
    ));
    session.selection.set(&[content, clip]);
    session.sync_context();
    assert_eq!(session.set_clip_selection().kind, ClipKind::Clipped);
    let contents = session.page_contents().expect("no variable stroke");
    let owned = contents.get(&first.id).cloned().unwrap_or_default();
    assert!(
        owned.contains(&content) && owned.contains(&clip),
        "{contents:?}"
    );
    assert!(contents.get(&second.id).is_none_or(Vec::is_empty));
}

#[test]
fn a_clip_group_is_not_offered_linked_clone_alone_or_in_a_selection() {
    // Criterion 16: a clip group is not offered Linked clone (`0049` criterion 4).
    let (mut session, group, _content, _clip) = clipped();
    session.sync_context();
    assert!(!session.linked_clone_shown(), "the clip group alone");
    let other = rect(&session, 200.0, 10.0);
    let mut both = session.document.leaves_of(group);
    both.push(other);
    session.selection.set(&both);
    assert!(!session.linked_clone_shown(), "a clip group among others");
    session.selection.set(&[other]);
    assert!(
        session.linked_clone_shown(),
        "a plain object is still offered"
    );
}
