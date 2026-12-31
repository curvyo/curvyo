//! The Select tool's lasso as the session shows and does it (`specs/s4h2-select-lasso-area/`
//! criteria 2 to 6, 13, 15 to 18): the red area, the rings, the legend, the sentence after the
//! release, Escape and the selection steps.

use curvyo_document_core::{Length, NodeId, Point, RectBounds};
use curvyo_render_core::MarqueeOverlay;

use super::{EscapeStep, Session, Tool};

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

/// Five 40 mm squares at x = 0, 100, 200, 300, 400.
fn session_with_five() -> (Session, Vec<NodeId>) {
    let mut session = Session::new(1);
    let ids = (0..5)
        .map(|i| {
            session.document.create_rect(RectBounds {
                origin: pt(f64::from(i) * 100.0, 0.0),
                width: Length::from_mm(40.0),
                height: Length::from_mm(40.0),
            })
        })
        .collect();
    session.set_tool(Tool::Select);
    (session, ids)
}

/// Alt held, a loop around squares 2 and 3 (x 100 to 240), the pointer left at its last corner.
fn loop_around_two_and_three(session: &mut Session, shift: bool, ctrl: bool) {
    session.modifiers_changed(shift, ctrl, true);
    session.pointer_hover(pt(80.0, -30.0), shift, ctrl);
    session.pointer_down(pt(80.0, -30.0), shift);
    for to in [pt(260.0, -30.0), pt(260.0, 70.0), pt(80.0, 70.0)] {
        session.pointer_hover(to, shift, ctrl);
    }
}

fn release(session: &mut Session, shift: bool, ctrl: bool) {
    session.pointer_up(pt(80.0, 70.0), shift, ctrl);
}

#[test]
fn the_lasso_is_the_green_area_with_rings_and_an_object_legend() {
    let (mut session, _) = session_with_five();
    loop_around_two_and_three(&mut session, false, false);
    assert!(
        matches!(
            session.marquee_overlay(),
            Some(MarqueeOverlay::AreaLasso { ref line, ref envelope, contain: false })
                if line.len() >= 4 && !envelope.is_empty()
        ),
        "s4h2 amended 2026-12-07: green (touch colour), envelope filled"
    );
    assert_eq!(session.select_decoration_input().history_hovered.len(), 2);
    assert_eq!(
        session.live_readout().map(|r| r.text),
        Some("2 objects \u{b7} Replace".to_string())
    );
    session.modifiers_changed(false, true, true);
    assert_eq!(
        session.live_readout().map(|r| r.text),
        Some("2 objects \u{b7} \u{2212}Remove".to_string())
    );
    assert!(
        session.move_indicators().remove_badge,
        "minus badge, also with Alt"
    );
    session.modifiers_changed(false, false, true);
    release(&mut session, false, false);
    assert_eq!(session.marquee_overlay(), None, "gone on release");
    assert_eq!(session.select_decoration_input().history_hovered.len(), 0);
}

#[test]
fn the_release_combines_and_says_what_happened_once() {
    let (mut session, ids) = session_with_five();
    session.selection.set(&ids[..1]);
    let steps = session.document.own_step_count();
    loop_around_two_and_three(&mut session, false, false);
    release(&mut session, false, false);
    assert_eq!(session.selection.ids(), &ids[1..3]);
    assert_eq!(session.take_lasso_announcement(), "Selected 2 objects.");
    assert_eq!(session.take_lasso_announcement(), "");
    loop_around_two_and_three(&mut session, false, true);
    release(&mut session, false, true);
    assert_eq!(session.selection.ids(), &[] as &[NodeId]);
    assert_eq!(
        session.take_lasso_announcement(),
        "Removed 2 objects from the selection."
    );
    loop_around_two_and_three(&mut session, true, false);
    release(&mut session, true, false);
    assert_eq!(session.selection.ids(), &ids[1..3]);
    assert_eq!(session.take_lasso_announcement(), "Selected 2 objects.");
    loop_around_two_and_three(&mut session, true, false);
    release(&mut session, true, false);
    assert_eq!(
        session.take_lasso_announcement(),
        "",
        "Shift with no change says nothing"
    );
    assert_eq!(session.document.own_step_count(), steps, "no History step");
}

#[test]
fn a_plain_lasso_around_nothing_clears_and_says_so() {
    let (mut session, ids) = session_with_five();
    session.selection.set(&ids[..2]);
    session.modifiers_changed(false, false, true);
    session.pointer_hover(pt(1000.0, 1000.0), false, false);
    session.pointer_down(pt(1000.0, 1000.0), false);
    for to in [pt(1100.0, 1000.0), pt(1100.0, 1100.0)] {
        session.pointer_hover(to, false, false);
    }
    session.pointer_up(pt(1100.0, 1100.0), false, false);
    assert_eq!(session.selection.ids(), &[] as &[NodeId]);
    assert_eq!(session.take_lasso_announcement(), "Selection cleared.");
}

#[test]
fn escape_restores_the_selection_and_the_overlay_goes_at_once() {
    let (mut session, ids) = session_with_five();
    session.selection.set(&ids[..1]);
    loop_around_two_and_three(&mut session, false, false);
    assert_eq!(session.escape(), EscapeStep::CancelledDrag);
    assert_eq!(session.marquee_overlay(), None);
    assert_eq!(session.live_readout(), None);
    assert_eq!(session.select_decoration_input().history_hovered.len(), 0);
    release(&mut session, false, false);
    assert_eq!(session.selection.ids(), &ids[..1]);
    assert_eq!(session.take_lasso_announcement(), "");
}

/// `s4h2` criterion 2 (amended 2026-12-07): the fill is the whole envelope, painted once. A point
/// in the gap between two loops of a spiral lies in exactly one fill triangle (no gap, and no
/// darker patch where loops overlap), and the line itself still shows every loop.
#[test]
fn the_spiral_fill_has_no_gap_and_no_double_patch() {
    let (mut session, _) = session_with_five();
    session.modifiers_changed(false, false, true);
    let spiral: Vec<Point> = (0..=600)
        .map(|i| {
            let t = f64::from(i) / 600.0;
            let a = 3.0 * std::f64::consts::TAU * t;
            let r = 10.0 + 30.0 * t;
            pt(1000.0 + r * libm::cos(a), 500.0 + r * libm::sin(a))
        })
        .collect();
    session.pointer_hover(spiral[0], false, false);
    session.pointer_down(spiral[0], false);
    for &p in &spiral[1..] {
        session.pointer_hover(p, false, false);
    }
    let overlay = session.marquee_overlay().unwrap();
    let list = curvyo_render_core::build_marquee_overlay(
        curvyo_document_core::ViewTransform::identity(),
        &overlay,
        1.0,
    );
    // The fill is drawn first, the dashed line after it in the other colour.
    let fill = list.triangles[0].color;
    assert_ne!(fill, list.triangles.last().unwrap().color);
    let covering = |at: Point| -> usize {
        list.triangles
            .chunks(3)
            .filter(|t| t.iter().all(|v| v.color == fill))
            .filter(|t| {
                let side =
                    |a: Point, b: Point| (b.x - a.x) * (at.y - a.y) - (b.y - a.y) * (at.x - a.x);
                let (a, b, c) = (t[0].position, t[1].position, t[2].position);
                let signs = [side(a, b), side(b, c), side(c, a)];
                signs.iter().all(|s| *s >= 0.0) || signs.iter().all(|s| *s <= 0.0)
            })
            .count()
    };
    // The centre (inner hole), the gap between the second and third loop, and a point beyond.
    assert_eq!(covering(pt(1001.3, 500.7)), 1, "centre");
    assert_eq!(covering(pt(970.3, 500.7)), 1, "gap between two loops");
    assert_eq!(covering(pt(1100.0, 500.0)), 0, "outside the envelope");
}
