//! Session tests of a Circular item's own centre (`specs/0160-embroidery` criteria 84, 89, 92;
//! `ux-notes.md` 21.7) and of the guide line look (21.8): the handle at the centroid, a drag
//! that redraws the rows live and writes one step "Move centre", Reset centre from the item part
//! and by Delete, a copy that keeps none, and a damaged centre read as the centroid with the
//! notice.

use curvyo_document_core::{
    Direction, ItemRecord, NodeId, Point, member_key_text, own_centres::OwnCentre,
};
use curvyo_embroidery_core::StitchPoint;
use serde_json::{Value, json};

use super::super::Session;
use super::super::keys::KeyInput;

fn embroidery() -> Session {
    let mut s = Session::new(160_701);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind("curvyo.embroidery", None).unwrap();
    s
}

/// A closed 50 x 30 mm rectangle centred on the work-area centre, selected, in a new Circular
/// operation with Row spacing 1 mm.
fn circular(s: &mut Session) -> (NodeId, NodeId) {
    let c = s.active_embroidery().unwrap().centre();
    let corners = [(-25.0, -15.0), (25.0, -15.0), (25.0, 15.0), (-25.0, 15.0)];
    let anchors: Vec<_> = corners
        .iter()
        .zip(1..)
        .map(|(&(x, y), n)| {
            curvyo_document_core::NewAnchor::corner(
                curvyo_document_core::AnchorId::new(8, n),
                Point::new(c.x + x, c.y + y),
            )
        })
        .collect();
    let id = s.document.create_path(&anchors, true);
    s.selection.set(&[id]);
    let op = s.press_operation_kind("circular", false).unwrap();
    assert_eq!(s.edit_operation_field(op, "row_spacing_mm", "1"), Ok(true));
    (id, op)
}

/// How far, per mm of stitch, the needle points' distance from `centre` (DST frame, mm) changes
/// along the Circular item's runs in the Operations view: small for the rows' own centre.
fn radial_drift(s: &Session, centre: (f64, f64)) -> f64 {
    let page = s.active_embroidery().unwrap();
    let checked = s.embroidery_effects(&page, None).unwrap();
    let r = |p: StitchPoint| libm::hypot(p.x.mm() - centre.0, p.y.mm() - centre.1);
    let (mut drift, mut length) = (0.0, 0.0);
    for run in &checked.ops[0][0].effect.runs {
        for pair in run.windows(2) {
            let step = libm::hypot(
                pair[1].x.mm() - pair[0].x.mm(),
                pair[1].y.mm() - pair[0].y.mm(),
            );
            if step > 0.5 {
                drift += (r(pair[1]) - r(pair[0])).abs();
                length += step;
            }
        }
    }
    drift / length
}

fn undo_name(s: &mut Session) -> String {
    s.history_target_name(Direction::Undo).unwrap_or_default()
}

fn centres(s: &Session, op: NodeId) -> usize {
    s.document
        .operation_records(op, ItemRecord::Centre)
        .unwrap()
        .len()
}

#[test]
fn c84_a_dragged_centre_moves_the_rows_live_and_one_undo_brings_them_back() {
    let mut s = embroidery();
    let (_, op) = circular(&mut s);
    let c = s.active_embroidery().unwrap().centre();
    let handles = s.centre_handles();
    assert_eq!(handles.len(), 1);
    assert!(handles[0].point.vector_to(c).length() < 1e-6 && !handles[0].own);
    assert!(radial_drift(&s, (0.0, 0.0)) < 0.2);
    assert!(radial_drift(&s, (10.0, 0.0)) > 0.3);
    assert_eq!(s.item_centre_view(op), Some(json!({ "own": false })));
    let steps = s.undo_len();
    let to = Point::new(c.x + 10.0, c.y);
    s.pointer_down(c, false);
    s.pointer_hover(Point::new(c.x + 5.0, c.y), false, false);
    s.pointer_hover(to, false, false);
    // Live: the rows follow the pointer before the release, and nothing is written yet.
    assert!(radial_drift(&s, (10.0, 0.0)) < 0.2);
    assert_eq!(s.undo_len(), steps);
    let looked = s.family_looked_artwork(&s.render_objects(), s.view());
    assert!(looked.is_some());
    s.pointer_up(to, false, false);
    assert_eq!(s.undo_len(), steps + 1);
    assert_eq!(undo_name(&mut s), "Move centre");
    assert!(radial_drift(&s, (10.0, 0.0)) < 0.2);
    assert!(s.centre_handles()[0].point.vector_to(to).length() < 1e-3);
    assert_eq!(s.item_centre_view(op), Some(json!({ "own": true })));
    // The export sews what the view draws.
    let page = s.active_embroidery().unwrap();
    let cached = s.embroidery_job(&page, super::job::PlanBuild::Cached);
    let export = s.embroidery_job(&page, super::job::PlanBuild::Export);
    assert_eq!(cached.plan.stitches, export.plan.stitches);
    assert!(s.undo().changed);
    assert!(radial_drift(&s, (0.0, 0.0)) < 0.2);
    assert_eq!(centres(&s, op), 0);
}

#[test]
fn c84_reset_centre_from_the_item_part_and_by_delete_is_one_step() {
    let mut s = embroidery();
    let (_, op) = circular(&mut s);
    let c = s.active_embroidery().unwrap().centre();
    let to = Point::new(c.x - 8.0, c.y + 4.0);
    s.pointer_down(c, false);
    s.pointer_hover(to, false, false);
    s.pointer_up(to, false, false);
    assert_eq!(centres(&s, op), 1);
    assert_eq!(s.edit_operation_field(op, "reset_centre", ""), Ok(true));
    assert_eq!(undo_name(&mut s), "Reset centre");
    assert_eq!(centres(&s, op), 0);
    assert!(radial_drift(&s, (0.0, 0.0)) < 0.2);
    assert!(s.undo().changed);
    assert_eq!(centres(&s, op), 1);
    // A press on the handle makes it current; Delete resets it and keeps the item.
    let at = s.centre_handles()[0].point;
    s.pointer_down(at, false);
    s.pointer_up(at, false, false);
    s.key_down(KeyInput {
        key: "Delete",
        ..KeyInput::default()
    });
    assert_eq!(undo_name(&mut s), "Reset centre");
    assert_eq!(centres(&s, op), 0);
    assert_eq!(s.selection.ids().len(), 1, "the item stays");
    // A handle made current and then left by a selection change does not take Delete.
    let at = s.centre_handles()[0].point;
    s.pointer_down(at, false);
    s.pointer_up(at, false, false);
    let other = s
        .document
        .create_rect(curvyo_document_core::RectBounds::from_corners(
            Point::new(at.x + 40.0, at.y),
            Point::new(at.x + 45.0, at.y + 5.0),
        ));
    s.selection.set(&[other]);
    s.key_down(KeyInput {
        key: "Delete",
        ..KeyInput::default()
    });
    assert!(
        s.document.object(other).is_none(),
        "the selection is deleted"
    );
    assert_ne!(undo_name(&mut s), "Reset centre");
}

#[test]
fn c84_a_copy_keeps_no_own_centre_and_the_handle_hides_in_the_toolpath_view() {
    let mut s = embroidery();
    let (id, op) = circular(&mut s);
    let c = s.active_embroidery().unwrap().centre();
    let to = Point::new(c.x + 6.0, c.y);
    s.pointer_down(c, false);
    s.pointer_hover(to, false, false);
    s.pointer_up(to, false, false);
    let _ = s.duplicate_layer_target();
    let copy = s.selection.ids()[0];
    assert_ne!(copy, id);
    let records = s
        .document
        .operation_records(op, ItemRecord::Centre)
        .unwrap();
    assert_eq!(records.len(), 1);
    assert!(records.contains_key(&member_key_text(&[id])));
    let page = s.active_embroidery().unwrap();
    assert!(s.toggle_toolpath_view(&page.page.id));
    assert_eq!(s.centre_handles(), Vec::new());
}

#[test]
fn c92_a_centre_outside_the_box_reads_as_the_centroid_with_the_notice() {
    let mut s = embroidery();
    let (id, op) = circular(&mut s);
    let key = member_key_text(&[id]);
    let bad = json!({ "u": 1.5, "v": 0.5 }).as_object().unwrap().clone();
    s.document
        .write_operation_records(op, &[(ItemRecord::Centre, key.clone(), Some(bad))], "x")
        .unwrap();
    assert!(radial_drift(&s, (0.0, 0.0)) < 0.2);
    let view: Value = serde_json::from_str(&s.embroidery_view_json()).unwrap();
    assert_eq!(
        view["notice"],
        "Some stored values could not be read and show their defaults."
    );
    assert_eq!(centres(&s, op), 1, "kept unchanged");
    let good = OwnCentre::new(1.0, 0.5).unwrap().to_map();
    s.document
        .write_operation_records(op, &[(ItemRecord::Centre, key, Some(good))], "x")
        .unwrap();
    assert!(radial_drift(&s, (25.0, 0.0)) < 0.2, "on the right edge");
}

/// Criterion 89, UX 21.8: a guide line is drawn in the Operations view as thread-colour dashes
/// from the same builder, not as an item that runs nothing.
#[test]
fn c89_a_guide_line_draws_dashed_in_the_thread_colour() {
    let mut s = embroidery();
    let c = s.active_embroidery().unwrap().centre();
    let anchors: Vec<_> = [(-30.0, 0.0), (30.0, 0.0)]
        .iter()
        .zip(1..)
        .map(|(&(x, y), n)| {
            curvyo_document_core::NewAnchor::corner(
                curvyo_document_core::AnchorId::new(9, n),
                Point::new(c.x + x, c.y + y),
            )
        })
        .collect();
    let guide = s.document.create_path(&anchors, false);
    s.selection.set(&[guide]);
    let op = s.press_operation_kind("guided", false).unwrap();
    assert!(s.set_embroidery_thread(op, "#1F4E9C"));
    s.selection.set(&[]);
    let (artwork, list) = s
        .family_looked_artwork(&s.render_objects(), s.view())
        .unwrap();
    assert!(
        artwork.iter().all(|o| o.id() != guide),
        "not drawn as an item that runs nothing"
    );
    let quads = list
        .triangles
        .iter()
        .filter(|v| (v.color.r, v.color.g, v.color.b) == (0x1F, 0x4E, 0x9C))
        .count()
        / 6;
    // 60 mm in dashes of 8 on 4 screen px.
    let dash_mm = 12.0 / s.view().scale();
    let expected = (60.0 / dash_mm).ceil();
    #[allow(clippy::cast_precision_loss)]
    let quads = quads as f64;
    assert!((quads - expected).abs() <= 1.0, "{quads} vs {expected}");
}
