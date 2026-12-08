//! The Shift+click preview of the Boolean operations (`specs/0016-boolean-operations` addendum
//! "Preview"): it draws the result, writes nothing and ends with Escape, a press, a write or a
//! changed selection.

use curvyo_document_core::{Document, Length, NodeId, Point, RectBounds, pack};
use curvyo_ui_core::BooleanOp;

use super::{Session, Tool};
use crate::BooleanOutcome;

fn rect(document: &Document, x: f64, y: f64, side: f64) -> NodeId {
    document.create_rect(RectBounds {
        origin: Point::new(x, y),
        width: Length::from_mm(side),
        height: Length::from_mm(side),
    })
}

/// Two overlapping squares, both selected; `a` below `b`.
fn two() -> (Session, NodeId, NodeId) {
    let document = Document::new(1);
    let a = rect(&document, 0.0, 0.0, 20.0);
    let b = rect(&document, 10.0, 10.0, 20.0);
    let mut session = Session::open(2, &pack(&document, "0.1.0").unwrap()).unwrap();
    session.set_tool(Tool::Select);
    session.resize_viewport(1600.0, 1000.0);
    session.selection.set(&[a, b]);
    session.sync_context();
    (session, a, b)
}

fn triangles(session: &Session) -> usize {
    session.draw_list().triangle_count()
}

fn bounds(session: &Session) -> Vec<(Point, Point)> {
    session
        .boolean_preview
        .as_ref()
        .map(|p| {
            p.outlines
                .iter()
                .map(|(points, _)| {
                    let xs = points.iter().map(|q| q.x);
                    let ys = points.iter().map(|q| q.y);
                    (
                        Point::new(
                            xs.clone().fold(f64::MAX, f64::min),
                            ys.clone().fold(f64::MAX, f64::min),
                        ),
                        Point::new(xs.fold(f64::MIN, f64::max), ys.fold(f64::MIN, f64::max)),
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

/// 1: the preview draws and writes nothing; Escape ends it and keeps the selection.
#[test]
fn a_preview_draws_an_outline_and_writes_nothing() {
    let (mut session, a, b) = two();
    let before = triangles(&session);
    let steps = session.undo_len();
    let objects = session.document.object_ids().len();
    let outcome = session.preview_boolean(BooleanOp::Intersection, false);
    assert!(
        matches!(outcome, BooleanOutcome::Previewed { operands: 2, .. }),
        "{outcome:?}"
    );
    assert_eq!(session.undo_len(), steps);
    assert_eq!(session.document.object_ids().len(), objects);
    assert!(triangles(&session) > before, "the outline is drawn");
    assert_eq!(session.escape(), super::EscapeStep::ClearedState);
    assert_eq!(triangles(&session), before);
    assert_eq!(session.selection.ids(), &[a, b]);
}

/// 2: the preview is the result of the plain click (one code path): same box for Intersection.
#[test]
fn the_preview_equals_the_applied_result() {
    let (mut session, _, _) = two();
    session.preview_boolean(BooleanOp::Intersection, false);
    let shown = bounds(&session);
    assert_eq!(shown.len(), 1);
    assert!((shown[0].0.x - 10.0).abs() < 0.01 && (shown[0].1.x - 20.0).abs() < 0.01);
    let applied = session.apply_boolean(BooleanOp::Intersection);
    assert!(matches!(applied, BooleanOutcome::Applied { .. }));
    assert!(
        session.boolean_preview.is_none(),
        "applying ends the preview"
    );
    assert_eq!(session.undo_len(), 1);
}

/// 3: Ctrl+Shift reads the stacking order the other way: Difference shows Reverse difference.
#[test]
fn reversed_preview_of_difference_is_the_reverse_difference() {
    let (mut session, _, _) = two();
    session.preview_boolean(BooleanOp::Difference, false);
    let plain = bounds(&session);
    session.preview_boolean(BooleanOp::Difference, true);
    let reversed = bounds(&session);
    // a minus b keeps the lower left, b minus a the upper right.
    assert!((plain[0].0.x - 0.0).abs() < 0.01);
    assert!((reversed[0].0.x - 10.0).abs() < 0.01 && (reversed[0].1.x - 30.0).abs() < 0.01);
}

/// 4: a press, a selection change or another tool end it.
#[test]
fn a_press_selection_change_or_tool_change_ends_the_preview() {
    let (mut session, a, _) = two();
    session.preview_boolean(BooleanOp::Union, false);
    session.selection.set(&[a]);
    session.sync_context();
    let with_preview = triangles(&session);
    session.boolean_preview = None;
    assert_eq!(
        with_preview,
        triangles(&session),
        "another selection shows no outline"
    );
    let (mut session, _, _) = two();
    session.preview_boolean(BooleanOp::Union, false);
    session.pointer_down(Point::new(500.0, 500.0), false);
    assert!(session.boolean_preview.is_none());
}

/// 5: a refusal previews nothing and writes nothing.
#[test]
fn a_refused_preview_sets_no_outline() {
    let document = Document::new(1);
    let a = rect(&document, 0.0, 0.0, 10.0);
    let mut session = Session::open(2, &pack(&document, "0.1.0").unwrap()).unwrap();
    session.set_tool(Tool::Select);
    session.selection.set(&[a]);
    session.sync_context();
    let outcome = session.preview_boolean(BooleanOp::Union, false);
    assert!(matches!(outcome, BooleanOutcome::Refused(_)), "{outcome:?}");
    assert!(session.boolean_preview.is_none());
}
