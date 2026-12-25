//! Tester acceptance cases of `specs/0166-stroke-burn` at the session, the layer that counts the
//! dash warn (`plan.md` B8) and builds Cut-out items with their strokes: criterion 9b (a dash
//! piece under 1 mm warns on Cut and Cut-out, not on Score) and criterion 7's Cut-out rows (the
//! outer contour of the union, never the inner loop).

use curvyo_document_core::{AnchorId, LineCap, LineJoin, NewAnchor, NodeId, Point};
use curvyo_ui_core::StyleField;

use super::burn_tests::{burn_pieces, laser_with_stroked_square, piece_box, size};
use super::view;
use crate::session::Session;

const DASH_WARN: &str = "1 item has dash pieces under 1 mm that may fall out.";

/// A laser page with the 0.1 mm line (10, 20) to (10.1, 20) and a 0.5 mm butt miter stroke: its
/// one stroke loop's box is 0.1 x 0.5 mm.
fn laser_with_short_dash() -> (Session, NodeId) {
    let mut s = Session::new(166_901);
    s.add_page_of_kind("curvyo.laser", None).unwrap();
    let origin = s
        .active_manufacturing()
        .unwrap()
        .page
        .clone()
        .unwrap()
        .origin;
    let id = s.document.create_path(
        &[
            NewAnchor::corner(
                AnchorId::new(9, 1),
                Point::new(origin.x + 10.0, origin.y + 20.0),
            ),
            NewAnchor::corner(
                AnchorId::new(9, 2),
                Point::new(origin.x + 10.1, origin.y + 20.0),
            ),
        ],
        false,
    );
    s.selection.set(&[id]);
    s.set_style_text(StyleField::StrokeWidth, "0.5").unwrap();
    s.set_stroke_cap(LineCap::Butt);
    s.set_stroke_join(LineJoin::Miter);
    s.selection.set(&[]);
    (s, id)
}

/// An operation of `kind` holding `items` with Burns `burn`.
fn operation(s: &mut Session, kind: &str, items: &[NodeId], burn: &str) -> NodeId {
    s.selection.set(items);
    let id = s.press_operation_kind(kind, true).unwrap();
    s.selection.set(&[]);
    assert!(s.set_operation_burn(id, burn));
    id
}

fn dash_warns(s: &Session) -> usize {
    view(s)["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["text"].as_str().is_some_and(|t| t.contains("dash")))
        .count()
}

#[test]
fn c9b_cut_with_stroke_warns_about_a_dash_piece_under_1_mm_tester() {
    let (mut s, line) = laser_with_short_dash();
    operation(&mut s, "cut", &[line], "stroke");
    assert!(!burn_pieces(&s).is_empty(), "sanity: the stroke loop burns");
    let checks = view(&s)["checks"].as_array().unwrap().clone();
    assert!(
        checks.iter().any(|c| c["text"] == DASH_WARN),
        "one dash warn line on Cut; Checks: {checks:?}"
    );
    assert_eq!(dash_warns(&s), 1, "{checks:?}");
}

#[test]
fn c9b_cut_out_with_stroke_warns_about_a_dash_piece_under_1_mm_tester() {
    let (mut s, line) = laser_with_short_dash();
    operation(&mut s, "cut_out", &[line], "stroke");
    let checks = view(&s)["checks"].as_array().unwrap().clone();
    assert!(
        checks.iter().any(|c| c["text"] == DASH_WARN),
        "one dash warn line on Cut-out; Checks: {checks:?}"
    );
}

#[test]
fn c9b_score_with_stroke_does_not_warn_about_dashes_tester() {
    let (mut s, line) = laser_with_short_dash();
    operation(&mut s, "score", &[line], "stroke");
    assert!(!burn_pieces(&s).is_empty(), "sanity: the stroke loop burns");
    assert_eq!(dash_warns(&s), 0, "no dash warn on Score");
}

/// The size (w, h) in mm of each burn piece of the job.
fn sizes(s: &Session) -> Vec<(f64, f64)> {
    burn_pieces(s).iter().map(|p| size(piece_box(p))).collect()
}

#[test]
fn c7_cut_out_with_stroke_runs_the_outer_22_mm_contour_only_tester() {
    let (mut s, square) = laser_with_stroked_square();
    let op = operation(&mut s, "cut_out", &[square], "path");
    let path = sizes(&s);
    assert_eq!(path.len(), 1, "Path: one contour, {path:?}");
    s.set_operation_burn(op, "stroke");
    let stroke = sizes(&s);
    assert_eq!(stroke.len(), 1, "Stroke: no inner loop, {stroke:?}");
    // The margin grows both alike, so the stroke's contour is 2 mm wider: 22 against 20 mm.
    assert!(
        (stroke[0].0 - path[0].0 - 2.0).abs() < 0.02
            && (stroke[0].1 - path[0].1 - 2.0).abs() < 0.02,
        "Stroke {stroke:?} against Path {path:?}"
    );
    s.set_operation_burn(op, "both");
    let both = sizes(&s);
    assert_eq!(
        both.len(),
        1,
        "Both: one outer contour of the union, {both:?}"
    );
    assert!(
        (both[0].0 - stroke[0].0).abs() < 0.02 && (both[0].1 - stroke[0].1).abs() < 0.02,
        "Both {both:?} against Stroke {stroke:?}"
    );
}
