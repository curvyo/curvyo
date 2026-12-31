//! Burns on the Engrave kinds (`specs/0166-stroke-burn` slice 2, criteria 9, 14 to 17) and the
//! parity of a stroke burn with Stroke to path beyond the rectangle (criterion 11): an open line
//! with round caps, a taper, a dashed stroke and a text.

#![allow(clippy::assert_is_empty)]

use curvyo_document_core::{AnchorId, LineCap, NewAnchor, NodeId, Point};
use curvyo_laser_core::job::MoveKind;
use curvyo_laser_core::settings::Role;
use curvyo_render_core::OP_ENGRAVE_HATCH;
use curvyo_ui_core::StyleField;

use super::burn_tests::{burn_pieces, laser_with_stroked_square, laser_with_taper, row, unfold};
use super::{cut, laser_with_square, view};
use crate::session::{Session, Tool};

/// An operation of `kind` (`engrave`, `engrave_outline`) holding `items`.
fn engrave(s: &mut Session, kind: &str, items: &[NodeId]) -> NodeId {
    s.selection.set(items);
    let id = s.press_operation_kind(kind, true).unwrap();
    s.selection.set(&[]);
    id
}

/// The burnt length of `role` in the job, mm.
fn burnt_mm(s: &Session, role: Role) -> f64 {
    let job = s.laser_job().unwrap();
    let moves = &job.built.job.moves;
    moves
        .iter()
        .enumerate()
        .filter(|(_, m)| matches!(m.kind, MoveKind::Burn { role: r, .. } if r == role))
        .map(|(at, m)| {
            at.checked_sub(1)
                .map_or(0.0, |b| moves[b].to.distance_mm(m.to))
        })
        .sum()
}

/// The hatch lines of the Operations view's overlay, longer than 1 mm: (rising, falling), where
/// rising runs at 45 degrees (x and y grow together) and falling at 135 degrees.
fn hatch_slants(s: &Session) -> (usize, usize) {
    let objects = s.render_objects();
    let (_, overlay) = s.operation_looked_artwork(&objects, s.view()).unwrap();
    let mut out = (0, 0);
    // Each hatch line is one quad, two triangles: its first edge runs along the line.
    for quad in overlay.triangles.as_chunks::<6>().0 {
        if quad[0].color != OP_ENGRAVE_HATCH {
            continue;
        }
        let (dx, dy) = (
            quad[1].position.x - quad[0].position.x,
            quad[1].position.y - quad[0].position.y,
        );
        if libm::hypot(dx, dy) < 1.0 {
            continue;
        }
        if dx * dy > 0.0 {
            out.0 += 1;
        } else {
            out.1 += 1;
        }
    }
    out
}

/// Criteria 14, 15 in the session: an Engrave of the stroked square hatches the band with Stroke
/// (160 mm2), the square with Path (400 mm2) and both with Both (560 mm2), by the interval.
#[test]
fn criteria_14_15_an_engrave_hatches_the_band_and_both() {
    let (mut s, square) = laser_with_stroked_square();
    let op = engrave(&mut s, "engrave", &[square]);
    let interval = s.laser_job().unwrap().built.job.blocks[0]
        .numbers
        .interval
        .mm();
    let area = |s: &Session| burnt_mm(s, Role::Main) * interval;
    let within = |have: f64, want: f64| (have - want).abs() <= want * 0.03;
    let path = area(&s);
    assert!(within(path, 400.0), "Path by default: {path}");
    assert!(s.set_operation_burn(op, "stroke"));
    let stroke = area(&s);
    assert!(within(stroke, 160.0), "{stroke}");
    assert!(s.set_operation_burn(op, "both"));
    let both = area(&s);
    assert!(
        within(both, 560.0),
        "two hatches, the overlap twice: {both}"
    );
}

/// Criterion 16 in the session: Engrave + Outline with Stroke traces the 22 and 18 mm loops.
#[test]
fn criterion_16_engrave_outline_traces_the_stroke_loops() {
    let (mut s, square) = laser_with_stroked_square();
    let op = engrave(&mut s, "engrave_outline", &[square]);
    assert!((burnt_mm(&s, Role::Outline) - 80.0).abs() < 0.05, "Path");
    assert!(s.set_operation_burn(op, "stroke"));
    assert!((burnt_mm(&s, Role::Outline) - 160.0).abs() < 0.05);
    assert!(s.set_operation_burn(op, "both"));
    assert!((burnt_mm(&s, Role::Outline) - 240.0).abs() < 0.05);
}

/// Criterion 4 and Frage 465 B on Engrave: the row has the strip, a taper's default is Stroke and
/// it hatches its tapered area.
#[test]
fn criterion_4_an_engrave_row_has_burns_and_a_taper_defaults_to_stroke() {
    let (mut s, line) = laser_with_taper();
    let op = engrave(&mut s, "engrave", &[line]);
    unfold(&mut s, op);
    assert_eq!(
        row(&s, op)["burn"]["defaults"],
        serde_json::json!(["stroke"])
    );
    s.selection.set(&[line]);
    assert_eq!(
        row(&s, op)["item_burn"]["values"],
        serde_json::json!(["stroke"])
    );
    assert!(
        burnt_mm(&s, Role::Main) > 0.0,
        "the taper's area is hatched"
    );
}

/// Criterion 17, UX notes 4 (B8): the view hatches the path's area at 45 degrees and the stroke's
/// at 135 degrees, so Both shows both slants.
#[test]
fn criterion_17_the_stroke_hatch_runs_at_135_degrees() {
    let (mut s, square) = laser_with_stroked_square();
    let op = engrave(&mut s, "engrave", &[square]);
    let path = hatch_slants(&s);
    assert!(s.set_operation_burn(op, "stroke"));
    let stroke = hatch_slants(&s);
    assert!(s.set_operation_burn(op, "both"));
    let both = hatch_slants(&s);
    assert!(path.0 > 10 && path.1 == 0, "Path: 45 degrees only {path:?}");
    assert!(
        stroke.1 > 10 && stroke.0 == 0,
        "Stroke: 135 degrees only {stroke:?}"
    );
    assert_eq!(both, (path.0, stroke.1), "Both: the two hatches");
}

/// Criterion 9 on Engrave: an item without a stroke burns nothing with Stroke, is not hatched,
/// and the Checks warn.
#[test]
fn criterion_9_an_engrave_with_stroke_and_no_stroke_burns_nothing() {
    let (mut s, square) = laser_with_square();
    s.selection.set(&[square]);
    s.set_stroke_paint(false);
    s.selection.set(&[]);
    let op = engrave(&mut s, "engrave", &[square]);
    assert!(s.set_operation_burn(op, "stroke"));
    assert!(burn_pieces(&s).is_empty());
    assert_eq!(hatch_slants(&s), (0, 0), "the muted look, no hatch");
    let checks = view(&s)["checks"].as_array().unwrap().clone();
    assert!(
        checks
            .iter()
            .any(|c| c["text"] == "1 item has no stroke and burns nothing."),
        "{checks:?}"
    );
}

/// Criterion 11: `id` in a Cut with Stroke writes the same moves as after Stroke to path with
/// Path. A text becomes new paths that leave the operation (`0085`): with `reassign` they go into
/// a Cut of the same numbers, as the maker would put them.
fn assert_stroke_to_path_parity(mut s: Session, id: NodeId, reassign: bool) {
    let op = cut(&mut s, &[id]);
    assert!(s.set_operation_burn(op, "stroke"));
    let stroke = burn_pieces(&s);
    assert!(!stroke.is_empty());
    assert!(s.set_operation_burn(op, "path"));
    s.selection.set(&[id]);
    s.apply_stroke_to_path();
    if reassign {
        let result = s.selection.ids().to_vec();
        assert!(!result.is_empty());
        cut(&mut s, &result);
    }
    assert_eq!(burn_pieces(&s), stroke, "the same moves");
}

/// Criterion 11, an open 30 mm line with a 2 mm round-cap stroke.
#[test]
fn criterion_11_an_open_line_with_round_caps() {
    let (mut s, _) = laser_with_square();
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
                Point::new(origin.x + 10.0, origin.y + 50.0),
            ),
            NewAnchor::corner(
                AnchorId::new(9, 2),
                Point::new(origin.x + 40.0, origin.y + 50.0),
            ),
        ],
        false,
    );
    s.selection.set(&[id]);
    s.set_style_text(StyleField::StrokeWidth, "2").unwrap();
    s.set_stroke_cap(LineCap::Round);
    s.selection.set(&[]);
    assert_stroke_to_path_parity(s, id, false);
}

/// Criterion 11, the taper of criterion 1 (width profile).
#[test]
fn criterion_11_a_taper() {
    let (s, line) = laser_with_taper();
    assert_stroke_to_path_parity(s, line, false);
}

/// Criterion 11, a dashed stroke (Frage 468 A: the dashes as drawn).
#[test]
fn criterion_11_a_dashed_stroke() {
    let (mut s, square) = laser_with_square();
    s.selection.set(&[square]);
    s.set_style_text(StyleField::StrokeWidth, "1").unwrap();
    s.set_stroke_dash_text("4 2").unwrap();
    s.selection.set(&[]);
    assert_stroke_to_path_parity(s, square, false);
}

/// Criterion 11, a text with an outline stroke.
#[test]
fn criterion_11_a_text() {
    let mut s = crate::session::text_tests::session();
    s.add_page_of_kind("curvyo.laser", None).unwrap();
    let origin = s
        .active_manufacturing()
        .unwrap()
        .page
        .clone()
        .unwrap()
        .origin;
    s.set_tool(Tool::Text);
    crate::session::text_tests::click(&mut s, Point::new(origin.x + 10.0, origin.y + 30.0));
    crate::session::text_tests::type_text(&mut s, "Hi");
    s.escape();
    crate::session::text_tests::load_wanted(&mut s);
    let id = crate::session::text_tests::texts(&s)[0].id;
    s.set_tool(Tool::Select);
    s.selection.set(&[id]);
    s.set_stroke_paint(true);
    s.set_fill_paint(false);
    s.set_style_text(StyleField::StrokeWidth, "0.5").unwrap();
    s.selection.set(&[]);
    assert_stroke_to_path_parity(s, id, true);
}
