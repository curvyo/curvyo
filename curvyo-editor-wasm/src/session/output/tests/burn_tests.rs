//! Burns: path, stroke or both (`specs/0166-stroke-burn` slice 1), the session's job, its rows
//! and the Operations view. Criterion 1's proof (the build before the story burnt the centre line
//! and the view drew two red items) was committed first and is turned into criteria 10 and 17
//! here.

#![allow(clippy::assert_is_empty)]

use curvyo_document_core::{AnchorId, Direction, NewAnchor, NodeId, ObjectSnapshot, Point};
use curvyo_laser_core::job::MoveKind;
use curvyo_render_core::{OperationLook, restyled};
use curvyo_ui_core::{StyleField, WidthPreset};

use super::{cut, laser_with_square, rows, view};
use crate::session::Session;

/// A laser page with a 30 mm open line, 4 mm stroke, Taper both (criterion 1): the session and
/// the line.
pub(super) fn laser_with_taper() -> (Session, NodeId) {
    let mut s = Session::new(166_001);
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
    s.set_style_text(StyleField::StrokeWidth, "4").unwrap();
    s.apply_width_preset(WidthPreset::TaperBoth).unwrap();
    s.selection.set(&[]);
    assert!(!s.document.width_points(id).unwrap().is_empty());
    (s, id)
}

/// The 20 mm square of `laser_with_square` with a 2 mm miter stroke.
pub(super) fn laser_with_stroked_square() -> (Session, NodeId) {
    let (mut s, square) = laser_with_square();
    s.selection.set(&[square]);
    s.set_style_text(StyleField::StrokeWidth, "2").unwrap();
    s.selection.set(&[]);
    (s, square)
}

/// The burn pieces of the job: each run of burn moves, as points in µm.
pub(super) fn burn_pieces(s: &Session) -> Vec<Vec<(i64, i64)>> {
    let job = s.laser_job().unwrap();
    let moves = &job.built.job.moves;
    let mut pieces: Vec<Vec<(i64, i64)>> = Vec::new();
    let mut open = false;
    for (at, m) in moves.iter().enumerate() {
        if matches!(m.kind, MoveKind::Burn { .. }) {
            if !open {
                let from = at.checked_sub(1).map_or(m.to, |b| moves[b].to);
                pieces.push(vec![(from.x, from.y)]);
                open = true;
            }
            pieces.last_mut().unwrap().push((m.to.x, m.to.y));
        } else {
            open = false;
        }
    }
    pieces
}

/// A box (min x, min y, max x, max y) in mm.
pub(super) type Box4 = (f64, f64, f64, f64);

pub(super) fn piece_box(piece: &[(i64, i64)]) -> Box4 {
    #[allow(clippy::cast_precision_loss)]
    let mm = |v: i64| v as f64 / 1000.0;
    let xs = piece.iter().map(|p| p.0);
    let ys = piece.iter().map(|p| p.1);
    (
        mm(xs.clone().min().unwrap()),
        mm(ys.clone().min().unwrap()),
        mm(xs.max().unwrap()),
        mm(ys.max().unwrap()),
    )
}

pub(super) fn size(b: Box4) -> (f64, f64) {
    (b.2 - b.0, b.3 - b.1)
}

/// The objects the Operations view draws for `id`, through the canvas's own steps: the width
/// expansion of everything but the looked items (`draw.rs`), then the look.
pub(super) fn drawn_for(s: &Session, id: NodeId) -> Vec<ObjectSnapshot> {
    let objects = s.render_objects();
    let looked = s.burn_looked_ids().unwrap_or_default();
    let mut expanded = Vec::new();
    for object in objects.iter() {
        if looked.contains(&object.id()) {
            expanded.push(object.clone());
            continue;
        }
        crate::session::width_outlines::push_width_expanded(
            object,
            &|path| s.width_artwork(path),
            &mut expanded,
        );
    }
    let (looked, _) = s.operation_looked_artwork(&expanded, s.view()).unwrap();
    looked.into_iter().filter(|o| o.id() == id).collect()
}

/// The box of a drawn object's anchors in page mm.
fn drawn_box(s: &Session, object: &ObjectSnapshot) -> Box4 {
    let origin = s
        .active_manufacturing()
        .unwrap()
        .page
        .clone()
        .unwrap()
        .origin;
    let path = object.drawn_path().unwrap();
    let points: Vec<Point> = path
        .subpaths()
        .flat_map(|sub| sub.anchors.iter().map(|a| a.point))
        .collect();
    let xs = points.iter().map(|p| p.x - origin.x);
    let ys = points.iter().map(|p| p.y - origin.y);
    (
        xs.clone().fold(f64::INFINITY, f64::min),
        ys.clone().fold(f64::INFINITY, f64::min),
        xs.fold(f64::NEG_INFINITY, f64::max),
        ys.fold(f64::NEG_INFINITY, f64::max),
    )
}

fn near(a: Box4, b: Box4, tolerance: f64) -> bool {
    (a.0 - b.0).abs() <= tolerance
        && (a.1 - b.1).abs() <= tolerance
        && (a.2 - b.2).abs() <= tolerance
        && (a.3 - b.3).abs() <= tolerance
}

fn red(s: &Session, object: &ObjectSnapshot) -> curvyo_document_core::Color {
    restyled(object, OperationLook::SolidLine, s.view())
        .unwrap()
        .style()
        .stroke
        .color
}

fn undo_label(s: &mut Session) -> String {
    s.history_target_name(Direction::Undo).unwrap_or_default()
}

pub(super) fn row(s: &Session, op: NodeId) -> serde_json::Value {
    rows(s)["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == serde_json::to_value(op).unwrap())
        .cloned()
        .unwrap()
}

pub(super) fn unfold(s: &mut Session, op: NodeId) {
    assert!(s.unfold_operation_row(op));
}

/// Criteria 10 and 17 (was criterion 1): with Burns untouched the taper burns its closed outline
/// (Stroke, Frage 465 B) and the view draws that one outline, no longer the base shape too; with
/// Path on the operation the centre line burns and is drawn; with Both both.
#[test]
fn criteria_10_17_a_taper_burns_and_shows_its_outline_by_default() {
    let (mut s, line) = laser_with_taper();
    let op = cut(&mut s, &[line]);
    let pieces = burn_pieces(&s);
    assert_eq!(pieces.len(), 1, "one closed outline: {pieces:?}");
    assert_eq!(pieces[0].first(), pieces[0].last(), "closed");
    let (w, h) = size(piece_box(&pieces[0]));
    assert!(
        (w - 30.0).abs() < 0.05 && (h - 4.0).abs() < 0.05,
        "{w} x {h}"
    );
    let drawn = drawn_for(&s, line);
    assert_eq!(drawn.len(), 1, "only the outline: {drawn:?}");
    assert!(drawn[0].drawn_path().unwrap().closed);
    assert_eq!(drawn[0].style().stroke.color, red(&s, &drawn[0]));
    assert!(
        near(drawn_box(&s, &drawn[0]), piece_box(&pieces[0]), 0.01),
        "criterion 17: the drawn outline is what burns"
    );

    assert!(s.set_operation_burn(op, "path"));
    assert_eq!(undo_label(&mut s), "Edit settings");
    let pieces = burn_pieces(&s);
    assert_eq!(pieces.len(), 1);
    assert_eq!(pieces[0].len(), 2, "the centre line as before");
    let drawn = drawn_for(&s, line);
    assert_eq!(drawn.len(), 1);
    let centre = drawn[0].drawn_path().unwrap();
    assert!(
        !centre.closed && centre.width_points.is_empty(),
        "the centre line"
    );
    assert!(near(drawn_box(&s, &drawn[0]), piece_box(&pieces[0]), 0.01));

    assert!(s.set_operation_burn(op, "both"));
    assert_eq!(burn_pieces(&s).len(), 2);
    assert_eq!(drawn_for(&s, line).len(), 2, "outline and centre line");

    assert!(
        s.set_operation_burn(op, ""),
        "Automatic burn: back to unset"
    );
    assert_eq!(burn_pieces(&s).len(), 1);
    assert!(!s.set_operation_burn(op, ""), "already unset");
}

/// Criterion 4: the row's strip, unset by default with the built-in values marked.
#[test]
fn criterion_4_the_strip_is_unset_and_marks_the_built_in_values() {
    let (mut s, line) = laser_with_taper();
    let op = cut(&mut s, &[line]);
    unfold(&mut s, op);
    let burn = &row(&s, op)["burn"];
    assert!(burn["value"].is_null());
    assert_eq!(burn["defaults"], serde_json::json!(["stroke"]));
    s.set_operation_burn(op, "both");
    assert_eq!(row(&s, op)["burn"]["value"], "both");
    let (mut s, square) = laser_with_square();
    let op = cut(&mut s, &[square]);
    unfold(&mut s, op);
    assert_eq!(row(&s, op)["burn"]["defaults"], serde_json::json!(["path"]));
}

/// Criterion 6: an Image row shows no Burns.
#[test]
fn criterion_6_an_image_row_has_no_burns() {
    let (mut s, square) = laser_with_square();
    s.selection.set(&[square]);
    let op = s.press_operation_kind("image", true).unwrap();
    s.selection.set(&[]);
    unfold(&mut s, op);
    assert!(row(&s, op)["burn"].is_null());
    assert!(!s.set_operation_burn(op, "stroke"));
}

/// Criterion 5: an own value per item, its pill and strip, the undo names and the way back.
#[test]
fn criterion_5_an_item_carries_its_own_burn() {
    let (mut s, line) = laser_with_taper();
    let op = cut(&mut s, &[line]);
    unfold(&mut s, op);
    s.selection.set(&[line]);
    let item = &row(&s, op)["item_burn"];
    assert_eq!(item["own"], false);
    assert_eq!(item["values"], serde_json::json!(["stroke"]));
    assert!(s.set_selection_burn(op, "path"));
    assert_eq!(undo_label(&mut s), "Own burn");
    assert_eq!(row(&s, op)["item_burn"]["value"], "path");
    assert_eq!(
        burn_pieces(&s)[0].len(),
        2,
        "the own Path burns the centre line"
    );
    assert!(s.set_selection_burn(op, "both"));
    assert_eq!(undo_label(&mut s), "Edit settings", "a press while Own");
    assert!(s.set_selection_burn_own(op, false));
    assert_eq!(undo_label(&mut s), "Back to the operation's");
    assert_eq!(burn_pieces(&s).len(), 1, "the built-in Stroke again");
    s.set_operation_burn(op, "path");
    assert!(
        s.set_selection_burn_own(op, true),
        "Own copies the effective value"
    );
    assert_eq!(undo_label(&mut s), "Own burn");
    assert_eq!(row(&s, op)["item_burn"]["value"], "path");
}

/// Criterion 5: a group gives each leaf its level's value.
#[test]
fn criterion_5_a_group_gives_its_leaves_its_value() {
    let (mut s, square) = laser_with_stroked_square();
    let origin = s
        .active_manufacturing()
        .unwrap()
        .page
        .clone()
        .unwrap()
        .origin;
    let other = crate::session::align_test_support::draw_rect(
        &mut s,
        (origin.x + 50.0, origin.y + 10.0),
        (origin.x + 70.0, origin.y + 30.0),
    );
    s.selection.set(&[other]);
    s.set_style_text(StyleField::StrokeWidth, "2").unwrap();
    let group = s.document.group_objects(&[square, other]).unwrap();
    let op = cut(&mut s, &[group]);
    assert_eq!(burn_pieces(&s).len(), 2, "Path: the two squares");
    s.selection.set(&[group]);
    assert!(s.set_selection_burn(op, "stroke"));
    assert_eq!(burn_pieces(&s).len(), 4, "each leaf its two stroke loops");
}

/// Criterion 7 in the session: a 2 mm stroked square cuts 22 and 18 mm with Stroke.
#[test]
fn criterion_7_a_stroked_square_cuts_its_two_loops() {
    let (mut s, square) = laser_with_stroked_square();
    let op = cut(&mut s, &[square]);
    s.set_operation_burn(op, "stroke");
    let sizes: Vec<(f64, f64)> = burn_pieces(&s).iter().map(|p| size(piece_box(p))).collect();
    assert_eq!(sizes.len(), 2, "{sizes:?}");
    assert!(
        (sizes[0].0 - 18.0).abs() < 0.01,
        "the hole first: {sizes:?}"
    );
    assert!((sizes[1].0 - 22.0).abs() < 0.01, "{sizes:?}");
    let drawn = drawn_for(&s, square);
    assert_eq!(drawn.len(), 1);
    assert_eq!(drawn[0].drawn_path().unwrap().subpaths().count(), 2);
}

/// Criteria 9: an item without a stroke burns nothing with Stroke, is drawn muted, one warn line.
#[test]
fn criterion_9_no_stroke_burns_nothing_and_warns() {
    let (mut s, square) = laser_with_square();
    s.selection.set(&[square]);
    s.set_stroke_paint(false);
    s.selection.set(&[]);
    let op = cut(&mut s, &[square]);
    s.set_operation_burn(op, "stroke");
    assert!(burn_pieces(&s).is_empty());
    let checks = view(&s)["checks"].as_array().unwrap().clone();
    assert!(
        checks
            .iter()
            .any(|c| c["text"] == "1 item has no stroke and burns nothing."),
        "{checks:?}"
    );
    let drawn = drawn_for(&s, square);
    let muted = restyled(&drawn[0], OperationLook::MutedDashed, s.view()).unwrap();
    assert_eq!(
        drawn[0].style().stroke,
        muted.style().stroke,
        "the muted look"
    );
    s.set_operation_burn(op, "both");
    assert_eq!(burn_pieces(&s).len(), 1, "Both burns its path");
}

/// Criterion 9b: dash pieces under 1 mm in a Cut warn once.
#[test]
fn criterion_9b_small_dash_pieces_warn() {
    let (mut s, square) = laser_with_square();
    s.selection.set(&[square]);
    s.set_style_text(StyleField::StrokeWidth, "0.2").unwrap();
    s.set_stroke_dash_text("2 2").unwrap();
    s.selection.set(&[]);
    let op = cut(&mut s, &[square]);
    s.set_operation_burn(op, "stroke");
    assert!(burn_pieces(&s).len() > 10, "the dashes as drawn");
    let checks = view(&s)["checks"].as_array().unwrap().clone();
    assert!(
        checks
            .iter()
            .any(|c| c["text"] == "1 item has dash pieces under 1 mm that may fall out."),
        "{checks:?}"
    );
}

/// Criterion 13: a stroke width edit moves the job in the same step.
#[test]
fn criterion_13_a_width_edit_moves_the_stroke_loops() {
    let (mut s, square) = laser_with_stroked_square();
    let op = cut(&mut s, &[square]);
    s.set_operation_burn(op, "stroke");
    s.selection.set(&[square]);
    s.set_style_text(StyleField::StrokeWidth, "4").unwrap();
    let sizes: Vec<f64> = burn_pieces(&s)
        .iter()
        .map(|p| size(piece_box(p)).0)
        .collect();
    assert!(
        (sizes[0] - 16.0).abs() < 0.01 && (sizes[1] - 24.0).abs() < 0.01,
        "{sizes:?}"
    );
}

/// Criterion 11: Stroke writes the same moves as Stroke to path with Path.
#[test]
fn criterion_11_stroke_equals_stroke_to_path() {
    let (mut s, square) = laser_with_stroked_square();
    let op = cut(&mut s, &[square]);
    s.set_operation_burn(op, "stroke");
    let stroke = burn_pieces(&s);
    s.set_operation_burn(op, "path");
    s.selection.set(&[square]);
    s.apply_stroke_to_path();
    assert_eq!(burn_pieces(&s), stroke, "the same moves");
}

/// Criterion 18: the normal drawing view keeps the stroke as styled.
#[test]
fn criterion_18_the_drawing_view_keeps_the_styled_stroke() {
    let (mut s, line) = laser_with_taper();
    let op = cut(&mut s, &[line]);
    let page = s.active_page().id;
    assert!(s.toggle_operations_view(&page));
    assert!(s.burn_looked_ids().is_none(), "nothing is left unexpanded");
    let _ = op;
}
