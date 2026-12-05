//! Session tests of the clip groups' canvas after the UX review of `specs/0067-clipping`: the drag
//! preview follows the live clip (criteria 9, 10), hover, member boxes and the drag ghost go by
//! the visible region (criterion 9, UX notes 3.1), the subject line (UX notes 2.8), the red box of
//! a text without glyphs (UX P17), Combine on a clip group with a picture (criterion 17) and the
//! gradient handles of a selected clip group.

use curvyo_document_core::{Length, NodeId, ObjectSnapshot, Point, RectBounds};
use curvyo_render_core::DrawList;

use super::super::Session;
use super::ClipKind;

fn rect(session: &Session, x: f64, size: f64) -> NodeId {
    session.document.create_rect(RectBounds {
        origin: Point::new(x, 0.0),
        width: Length::from_mm(size),
        height: Length::from_mm(size),
    })
}

/// Content 0..100 squared, clip 30..70 x 0..40, the clip group selected.
fn clipped() -> (Session, NodeId, NodeId, NodeId) {
    let mut session = Session::new(1);
    session.resize_viewport(1200.0, 800.0);
    let content = rect(&session, 0.0, 100.0);
    let clip = rect(&session, 30.0, 40.0);
    session.selection.set(&[content, clip]);
    session.sync_context();
    assert_eq!(session.set_clip_selection().kind, ClipKind::Clipped);
    let group = session.document.parent_group(content).unwrap();
    (session, group, content, clip)
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.05
}

fn corners_box(corners: &[Point]) -> (Point, Point) {
    let xs = corners.iter().map(|p| p.x);
    let ys = corners.iter().map(|p| p.y);
    (
        Point::new(
            xs.clone().fold(f64::MAX, f64::min),
            ys.clone().fold(f64::MAX, f64::min),
        ),
        Point::new(xs.fold(f64::MIN, f64::max), ys.fold(f64::MIN, f64::max)),
    )
}

/// The box of the visible region in `list`: the clip triangles of the last clip span opened in it
/// (content drawn through the stencil, as inside an entered group), else the box of the black
/// geometry of the clipped content less its half stroke width (a vector leaf is drawn as its
/// clipped geometry, Frage 527 A; the 0.25 mm default stroke, so 0.125 mm each side).
fn clip_box(list: &DrawList) -> (Point, Point) {
    let Some(mark) = list.clip_marks().iter().rev().find(|m| m.open) else {
        let end = list.layers().last().copied().unwrap_or(0);
        let points: Vec<Point> = list.triangles[..end]
            .iter()
            .filter(|v| v.color == curvyo_render_core::RgbaColor::opaque(0, 0, 0))
            .map(|v| v.position)
            .collect();
        let (min, max) = corners_box(&points);
        return (
            Point::new(min.x + 0.125, min.y + 0.125),
            Point::new(max.x - 0.125, max.y - 0.125),
        );
    };
    let points: Vec<Point> = list.triangles[mark.clip.clone()]
        .iter()
        .map(|v| v.position)
        .collect();
    corners_box(&points)
}

/// Presses at `from` and moves the pointer through `path` without releasing.
fn drag_to(session: &mut Session, from: Point, path: &[Point]) {
    session.pointer_hover(from, false, false);
    session.pointer_down(from, false);
    for &at in path {
        session.pointer_hover(at, false, false);
    }
}

#[test]
fn a_moved_clip_group_takes_its_clip_along_every_frame() {
    // Criterion 9, ux-notes 3.1: the visible region moves with the drag, not on release.
    let (mut session, _, _, _) = clipped();
    let (min, max) = clip_box(&session.draw_list());
    assert!(near(min.x, 30.0) && near(max.x, 70.0), "{min:?} {max:?}");
    // The content has no fill: it is grabbed by its visible edge, away from the handles.
    drag_to(
        &mut session,
        Point::new(40.0, 0.0),
        &[Point::new(45.0, 0.0), Point::new(50.0, 0.0)],
    );
    let (min, max) = clip_box(&session.draw_list());
    assert!(near(min.x, 40.0) && near(max.x, 80.0), "{min:?} {max:?}");
}

#[test]
fn a_clip_moved_inside_its_entered_group_moves_the_region_every_frame() {
    // Criterion 10, ux-notes 3.2: the region follows the clip while it is dragged.
    let (mut session, group, _, clip) = clipped();
    session.enter_group(group, Some(clip));
    session.selection.set(&[clip]);
    drag_to(
        &mut session,
        Point::new(50.0, 30.0),
        &[Point::new(45.0, 30.0), Point::new(40.0, 30.0)],
    );
    let (min, max) = clip_box(&session.draw_list());
    assert!(near(min.x, 20.0) && near(max.x, 60.0), "{min:?} {max:?}");
}

#[test]
fn the_hidden_part_shows_no_hover_and_the_hover_box_is_the_visible_region() {
    // Criterion 9, ux-notes 3.1.
    let (mut session, _, _, _) = clipped();
    session.selection.clear();
    session.sync_context();
    // The content's top edge (it has no fill): hidden at x 10, visible at x 50.
    session.pointer_hover(Point::new(10.0, 0.0), false, false);
    assert_eq!(session.hovered_object, None, "the hidden part");
    assert!(session.select_decoration_input().hovered.is_none());
    session.pointer_hover(Point::new(50.0, 0.0), false, false);
    let (_, corners) = session
        .select_decoration_input()
        .hovered
        .expect("the visible part hovers");
    let (min, max) = corners_box(&corners);
    assert!(near(min.x, 30.0) && near(min.y, 0.0), "{min:?}");
    assert!(near(max.x, 70.0) && near(max.y, 40.0), "{max:?}");
}

#[test]
fn a_multi_selection_draws_the_clip_group_box_of_its_visible_region() {
    // Criterion 9: the member box of a clip group in a multi-selection.
    let (mut session, group, _, _) = clipped();
    let free = rect(&session, 200.0, 10.0);
    let mut both = session.document.leaves_of(group);
    both.push(free);
    session.selection.set(&both);
    session.sync_context();
    let input = session
        .group_decoration_input_in(&session.objects())
        .expect("a group box");
    let boxes: Vec<(Point, Point)> = input.members.iter().map(|c| corners_box(c)).collect();
    assert!(
        boxes
            .iter()
            .any(|(min, max)| near(min.x, 30.0) && near(max.x, 70.0) && near(max.y, 40.0)),
        "{boxes:?}"
    );
    assert!(
        !boxes.iter().any(|(min, _)| near(min.x, 0.0)),
        "no box of the hidden content: {boxes:?}"
    );
}

#[test]
fn the_drag_ghost_of_a_clip_group_is_its_visible_region() {
    // Criterion 9, ux-notes 3.1: the ghost left at the origin outlines what showed there.
    let (mut session, _, content, clip) = clipped();
    drag_to(
        &mut session,
        Point::new(40.0, 0.0),
        &[Point::new(45.0, 0.0), Point::new(50.0, 0.0)],
    );
    let objects = session.objects();
    let shown = session.ghost_shown(objects.to_vec());
    assert!(
        shown.iter().all(|o| o.id() != clip),
        "the clip draws no ghost"
    );
    let points: Vec<Point> = shown
        .iter()
        .filter(|o| o.id() == content)
        .filter_map(ObjectSnapshot::drawn_path)
        .flat_map(|path| {
            path.subpaths()
                .flat_map(|s| s.anchors.iter().map(|a| a.point))
                .collect::<Vec<_>>()
        })
        .collect();
    let (min, max) = corners_box(&points);
    assert!(near(min.x, 30.0) && near(max.x, 70.0), "{min:?} {max:?}");
    assert!(near(min.y, 0.0) && near(max.y, 40.0), "{min:?} {max:?}");
}

#[test]
fn the_subject_line_of_a_selected_clip_group_reads_clip_group() {
    // UX notes 2.8 (P9): no count of the content.
    let (mut session, group, _, _) = clipped();
    assert_eq!(session.style_scope().subject, "Clip group");
    let content = rect(&session, 200.0, 50.0);
    let clip = rect(&session, 210.0, 10.0);
    session.selection.set(&[content, clip]);
    session.sync_context();
    assert_eq!(session.set_clip_selection().kind, ClipKind::Clipped);
    let other = session.document.parent_group(content).unwrap();
    let mut both = session.document.leaves_of(group);
    both.extend(session.document.leaves_of(other));
    session.selection.set(&both);
    session.sync_context();
    assert_eq!(session.style_scope().subject, "2 clip groups");
}

#[test]
fn a_spaces_only_text_on_top_is_refused_with_its_box_outlined() {
    // Criterion 3c, UX notes 2.4 (P17): there is no glyph to outline, so its box is.
    let mut session = super::super::text_tests::with_text("   ");
    let text = session.document.object_ids()[0];
    let under = session.document.create_rect(RectBounds {
        origin: Point::new(0.0, 0.0),
        width: Length::from_mm(50.0),
        height: Length::from_mm(50.0),
    });
    session
        .document
        .move_nodes(&curvyo_document_core::MovePlan {
            nodes: vec![under],
            target: curvyo_document_core::MoveTarget::BackOf(None),
        })
        .unwrap();
    session.set_tool(super::super::Tool::Select);
    session.selection.set(&[under, text]);
    session.sync_context();
    let result = session.set_clip_selection();
    assert_eq!(result.kind, ClipKind::Refused);
    let outlined = session.refusal_objects(&session.objects());
    assert_eq!(outlined.len(), 1);
    assert_eq!(outlined[0].id(), text);
    let anchors: usize = outlined[0]
        .drawn_path()
        .map_or(0, |path| path.subpaths().map(|s| s.anchors.len()).sum());
    assert_eq!(anchors, 4, "the text's box as the red outline");
}

#[test]
fn combine_on_a_clip_group_with_a_picture_names_release_clip() {
    // Criterion 17: the group refusal, not the picture refusal.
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
    let free = rect(&session, 100.0, 10.0);
    let group = session.document.set_clip(&[picture, clip]).unwrap();
    let mut selected = session.document.leaves_of(group);
    selected.push(free);
    session.selection.set(&selected);
    session.sync_context();
    assert!(
        !session.refuse_images_before_groups(),
        "the group refusal comes first"
    );
    assert!(matches!(
        session.apply_combine(),
        super::super::CombineOutcome::Refused(curvyo_ui_core::CombineRefusal::Groups { .. })
    ));
    // A picture outside a clip group is still refused as a picture.
    let loose = session
        .document
        .add_images(&[curvyo_document_core::NewImage {
            bytes: std::sync::Arc::from(&b"other"[..]),
            placement: curvyo_document_core::Affine::new(40.0, 0.0, 0.0, 20.0, 200.0, 0.0),
            name: "q.png".to_owned(),
        }])
        .unwrap()[0];
    session.selection.set(&[loose, free]);
    session.sync_context();
    assert!(session.refuse_images_before_groups());
}

#[test]
fn a_selected_clip_group_hides_the_gradient_handles_of_its_content() {
    // UX notes 4: the handles show for the shape itself inside the entered clip group only.
    let mut session = Session::new(1);
    session.resize_viewport(1200.0, 800.0);
    let id = super::super::align_test_support::draw_rect(&mut session, (10.0, 10.0), (110.0, 50.0));
    session.set_tool(super::super::Tool::Select);
    super::super::align_test_support::select_all(&mut session);
    session.set_fill_paint(true);
    assert!(session.set_fill_kind("gradient"));
    let clip = session.document.create_rect(RectBounds {
        origin: Point::new(40.0, 20.0),
        width: Length::from_mm(20.0),
        height: Length::from_mm(20.0),
    });
    session.selection.set(&[id, clip]);
    session.sync_context();
    assert_eq!(session.set_clip_selection().kind, ClipKind::Clipped);
    assert!(!session.gradient_handles().shown, "not entered");
    let group = session.document.parent_group(id).unwrap();
    session.enter_group(group, Some(id));
    session.selection.set(&[id]);
    assert!(
        session.gradient_handles().shown,
        "the shape itself, entered"
    );
}

/// Criterion 8 (Frage 527, CLIP-STROKE): a rectangle with a 4 mm stroke clipped by a 40 mm circle
/// is drawn as its clipped geometry with its own stroke, so the stroke runs along the cut and
/// reaches half a stroke width outside the circle; it is not cut off at the circle's edge.
#[test]
fn the_stroke_of_a_clipped_rectangle_follows_the_cut_and_leaves_the_circle() {
    use curvyo_document_core::{EllipseFrame, Length, StyleEdit};
    let mut session = Session::new(1);
    session.resize_viewport(1200.0, 800.0);
    let content = session.document.create_rect(RectBounds {
        origin: Point::new(0.0, 0.0),
        width: Length::from_mm(100.0),
        height: Length::from_mm(100.0),
    });
    session
        .document
        .edit_style(&[content], &StyleEdit::StrokeWidth(Length::from_mm(4.0)))
        .unwrap();
    let circle = session.document.create_ellipse(EllipseFrame::from_corners(
        Point::new(30.0, 30.0),
        Point::new(70.0, 70.0),
    ));
    session.selection.set(&[content, circle]);
    session.sync_context();
    assert_eq!(session.set_clip_selection().kind, ClipKind::Clipped);
    let list = session.draw_list();
    assert!(
        list.clip_marks().is_empty(),
        "a vector leaf is clipped as geometry, not by the stencil"
    );
    let end = list.layers().last().copied().unwrap_or(0);
    let centre = Point::new(50.0, 50.0);
    let radii: Vec<f64> = list.triangles[..end]
        .iter()
        .filter(|v| v.color == curvyo_render_core::RgbaColor::opaque(0, 0, 0))
        .map(|v| centre.vector_to(v.position).length())
        .filter(|r| *r < 30.0)
        .collect();
    assert!(!radii.is_empty(), "the stroke is drawn");
    let (low, high) = radii
        .iter()
        .fold((f64::MAX, 0.0_f64), |(l, h), r| (l.min(*r), h.max(*r)));
    assert!(
        (high - 22.0).abs() < 0.1,
        "the stroke reaches 2 mm outside the circle edge: {high}"
    );
    assert!(
        (low - 18.0).abs() < 0.1,
        "and 2 mm inside, along the whole cut: {low}"
    );
}

/// A picture keeps the stencil: it has no stroke to follow.
#[test]
fn a_picture_in_a_clip_group_keeps_the_stencil() {
    use curvyo_document_core::Affine;
    let mut session = Session::new(1);
    session.resize_viewport(1200.0, 800.0);
    let png = curvyo_image_core::encode_png(&curvyo_image_core::WorkingImage {
        width: 2,
        height: 2,
        pixels: vec![255; 16],
        original_size: (2, 2),
        truncated: false,
        animated: false,
    })
    .unwrap();
    let picture = session
        .document
        .add_images(&[curvyo_document_core::NewImage {
            bytes: std::sync::Arc::from(png),
            placement: Affine::new(100.0, 0.0, 0.0, 100.0, 0.0, 0.0),
            name: "p.png".to_owned(),
        }])
        .unwrap()[0];
    let clip = rect(&session, 30.0, 40.0);
    session.selection.set(&[picture, clip]);
    session.sync_context();
    assert_eq!(session.set_clip_selection().kind, ClipKind::Clipped);
    assert_eq!(session.draw_list().clip_marks().len(), 2);
}
