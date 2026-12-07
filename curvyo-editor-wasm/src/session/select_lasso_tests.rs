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
fn the_lasso_is_the_red_area_with_rings_and_an_object_legend() {
    let (mut session, _) = session_with_five();
    loop_around_two_and_three(&mut session, false, false);
    assert!(matches!(
        session.marquee_overlay(),
        Some(MarqueeOverlay::AreaLasso(ref line)) if line.len() >= 4
    ));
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
