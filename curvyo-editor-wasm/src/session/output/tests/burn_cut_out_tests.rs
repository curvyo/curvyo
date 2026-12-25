//! Cut-out with Burns (`specs/0166-stroke-burn` criteria 7 and 17): the Operations view draws the
//! outer contour of the union of the areas the job unions, and a dashed stroke's pieces each run
//! their own contour.

use curvyo_document_core::{AnchorId, NewAnchor, NodeId, ObjectSnapshot, Point};
use curvyo_ui_core::StyleField;

use super::burn_tests::{
    burn_pieces, drawn_for, laser_with_stroked_square, laser_with_taper, piece_box, size,
};
use crate::session::Session;

/// A Cut-out holding `items` with Burns `burn`.
fn cut_out(s: &mut Session, items: &[NodeId], burn: &str) -> NodeId {
    s.selection.set(items);
    let id = s.press_operation_kind("cut_out", true).unwrap();
    s.selection.set(&[]);
    assert!(s.set_operation_burn(id, burn));
    id
}

/// The outlines of the drawn objects, each as its box (w, h) in mm.
fn drawn_sizes(drawn: &[ObjectSnapshot]) -> Vec<(f64, f64)> {
    drawn
        .iter()
        .flat_map(|object| {
            let path = object.drawn_path().unwrap();
            path.subpaths()
                .map(|sub| {
                    let xs = sub.anchors.iter().map(|a| a.point.x);
                    let ys = sub.anchors.iter().map(|a| a.point.y);
                    (
                        xs.clone().fold(f64::NEG_INFINITY, f64::max)
                            - xs.fold(f64::INFINITY, f64::min),
                        ys.clone().fold(f64::NEG_INFINITY, f64::max)
                            - ys.fold(f64::INFINITY, f64::min),
                    )
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// A laser page with a 30 mm open line, 1 mm butt stroke dashed "2 2": the session and the line.
fn laser_with_dashed_line() -> (Session, NodeId) {
    let mut s = Session::new(166_801);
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
                Point::new(origin.x + 40.0, origin.y + 20.0),
            ),
        ],
        false,
    );
    s.selection.set(&[id]);
    s.set_style_text(StyleField::StrokeWidth, "1").unwrap();
    s.set_stroke_cap(curvyo_document_core::LineCap::Butt);
    s.set_stroke_dash_text("2 2").unwrap();
    s.selection.set(&[]);
    (s, id)
}

/// Criteria 7 and 17: a stroked square in a Cut-out with Both is drawn as the one 22 mm outer
/// contour the job cuts, not the 20 mm path beside the stroke's loops.
#[test]
fn a_cut_out_with_both_draws_the_outer_contour_of_the_union() {
    let (mut s, square) = laser_with_stroked_square();
    cut_out(&mut s, &[square], "both");
    assert_eq!(burn_pieces(&s).len(), 1, "the job: one contour");
    let sizes = drawn_sizes(&drawn_for(&s, square));
    assert_eq!(sizes.len(), 1, "one drawn contour: {sizes:?}");
    assert!(
        (sizes[0].0 - 22.0).abs() < 0.02 && (sizes[0].1 - 22.0).abs() < 0.02,
        "{sizes:?}"
    );
}

/// Criteria 7 and 17: a taper in a Cut-out with Both is drawn as one contour, as the job runs it.
#[test]
fn a_taper_in_a_cut_out_with_both_draws_one_contour() {
    let (mut s, line) = laser_with_taper();
    cut_out(&mut s, &[line], "both");
    assert_eq!(burn_pieces(&s).len(), 1, "the job: one contour");
    let sizes = drawn_sizes(&drawn_for(&s, line));
    assert_eq!(sizes.len(), 1, "one drawn contour: {sizes:?}");
}

/// Criteria 7 and 17, Frage 468 A: each dash of a dashed line in a Cut-out with Stroke or Both
/// is its own area, so each runs its own contour, and the view draws the same pieces.
#[test]
fn each_dash_runs_its_own_contour_in_a_cut_out() {
    let (mut s, line) = laser_with_dashed_line();
    let op = cut_out(&mut s, &[line], "stroke");
    for burn in ["stroke", "both"] {
        assert!(s.set_operation_burn(op, burn) || burn == "stroke");
        let pieces = burn_pieces(&s);
        assert!(
            pieces.len() >= 7,
            "{burn}: one contour per dash, {}",
            pieces.len()
        );
        let drawn = drawn_sizes(&drawn_for(&s, line));
        assert_eq!(
            drawn.len(),
            pieces.len(),
            "{burn}: the view draws the job's pieces"
        );
        for piece in &pieces {
            let (w, h) = size(piece_box(piece));
            assert!(
                w <= 2.0 + 2.0 * 0.6 && h <= 1.0 + 2.0 * 0.6,
                "{burn}: a dash {w} x {h}"
            );
        }
    }
}

/// The view's Cut-out Both contour is memoised on its shapes: a redraw after a pan runs no
/// union, an edit of the stroke runs a new one.
#[test]
fn a_redraw_reuses_the_cut_out_union() {
    let (mut s, square) = laser_with_stroked_square();
    cut_out(&mut s, &[square], "both");
    let _ = drawn_for(&s, square);
    assert_eq!(s.cut_out_unions.borrow().held(square), 1);
    s.begin_pan(100.0, 100.0);
    s.pan_to(140.0, 120.0);
    s.end_pan();
    let _ = drawn_for(&s, square);
    assert_eq!(
        s.cut_out_unions.borrow().held(square),
        1,
        "the pan reuses it"
    );
    s.selection.set(&[square]);
    s.set_style_text(StyleField::StrokeWidth, "3").unwrap();
    s.selection.set(&[]);
    let sizes = drawn_sizes(&drawn_for(&s, square));
    assert!((sizes[0].0 - 23.0).abs() < 0.02, "the new width: {sizes:?}");
    assert_eq!(s.cut_out_unions.borrow().held(square), 2);
}
