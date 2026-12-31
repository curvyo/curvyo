//! The Node tool's lasso as the session shows and does it (`specs/0175-editing-basics/`
//! criteria 23 to 26, 28): the closed area overlay, rings, legend, cursor, badge and Escape.

use curvyo_document_core::{AnchorId, NewAnchor, NodeId, Point};
use curvyo_render_core::MarqueeOverlay;

use super::{EscapeStep, Session, Tool};

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

/// Five nodes on a row at x = 0, 100, 200, 300, 400, far enough apart for the hit radius.
fn session_with_row() -> (Session, NodeId) {
    let mut session = Session::new(1);
    let anchors: Vec<NewAnchor> = (0_u32..5)
        .map(|i| {
            NewAnchor::corner(
                AnchorId::new(1, u64::from(i)),
                pt(100.0 * f64::from(i), 0.0),
            )
        })
        .collect();
    let path = session.document.create_path(&anchors, false);
    session.set_tool(Tool::Node);
    (session, path)
}

/// Alt down, press on nothing, a loop around nodes 1 and 2 (x 100 and 200), in the order the
/// pointer would move.
fn loop_around_one_and_two(session: &mut Session, shift: bool, ctrl: bool) {
    session.modifiers_changed(shift, ctrl, true);
    session.pointer_hover(pt(60.0, -60.0), shift, ctrl);
    session.pointer_down(pt(60.0, -60.0), shift);
    for to in [pt(240.0, -60.0), pt(240.0, 60.0), pt(60.0, 60.0)] {
        session.pointer_hover(to, shift, ctrl);
    }
}

#[test]
fn alt_arms_the_lasso_and_the_cursor_follows() {
    let (mut session, _) = session_with_row();
    session.modifiers_changed(false, false, true);
    session.pointer_hover(pt(60.0, -60.0), false, false);
    assert_eq!(session.cursor_hint(), "lasso", "Alt over nothing, no drag");
    session.pointer_hover(pt(100.0, 0.0), false, false);
    assert_ne!(session.cursor_hint(), "lasso", "never over a node");
    session.pointer_hover(pt(60.0, -60.0), false, false);
    session.pointer_down(pt(60.0, -60.0), false);
    session.modifiers_changed(false, false, false);
    session.pointer_hover(pt(240.0, 60.0), false, false);
    assert_eq!(
        session.cursor_hint(),
        "lasso",
        "decided at the press, Alt let go"
    );
}

#[test]
fn the_lasso_shows_area_rings_legend_and_badge_while_it_runs() {
    let (mut session, path) = session_with_row();
    session.node.select_nodes(vec![
        (path, AnchorId::new(1, 0)),
        (path, AnchorId::new(1, 1)),
    ]);
    let steps = session.document.own_step_count();
    loop_around_one_and_two(&mut session, false, true);
    assert!(
        matches!(
            session.node_marquee_overlay(),
            Some(MarqueeOverlay::AreaLasso { ref line, ref envelope, contain: true })
                if line.len() >= 4 && !envelope.is_empty()
        ),
        "the Node lasso stays red (contain)"
    );
    assert_eq!(session.decoration_input().ringed_nodes.len(), 2);
    assert_eq!(
        session.live_readout().map(|r| r.text),
        Some("2 nodes \u{b7} \u{2212}Remove".to_string())
    );
    assert!(
        session.move_indicators().remove_badge,
        "the minus badge for Ctrl"
    );
    session.pointer_up(pt(60.0, 60.0), false, true);
    assert_eq!(
        session.node.selection().node_pairs(),
        &[(path, AnchorId::new(1, 0))],
        "Ctrl removed exactly the two enclosed"
    );
    assert_eq!(session.node_marquee_overlay(), None, "cleared on release");
    assert_eq!(session.live_readout(), None);
    assert_eq!(session.document.own_step_count(), steps, "no History step");
}

#[test]
fn escape_cancels_the_lasso_and_keeps_the_selection() {
    let (mut session, path) = session_with_row();
    session.node.select_nodes(vec![(path, AnchorId::new(1, 4))]);
    loop_around_one_and_two(&mut session, false, false);
    assert!(session.node_marquee_overlay().is_some());
    assert_eq!(session.escape(), EscapeStep::CancelledDrag);
    assert_eq!(session.node_marquee_overlay(), None);
    assert_eq!(session.live_readout(), None);
    session.pointer_up(pt(60.0, 60.0), false, false);
    assert_eq!(
        session.node.selection().node_pairs(),
        &[(path, AnchorId::new(1, 4))]
    );
}

#[test]
fn a_plain_lasso_replaces_and_alt_on_a_node_is_a_normal_press() {
    let (mut session, path) = session_with_row();
    loop_around_one_and_two(&mut session, false, false);
    session.pointer_up(pt(60.0, 60.0), false, false);
    assert_eq!(
        session.node.selection().node_pairs(),
        &[(path, AnchorId::new(1, 1)), (path, AnchorId::new(1, 2))]
    );
    session.modifiers_changed(false, false, true);
    session.pointer_down(pt(400.0, 0.0), false);
    assert_eq!(session.node_marquee_overlay(), None);
    session.pointer_up(pt(400.0, 0.0), false, false);
    assert_eq!(
        session.node.selection().node_pairs(),
        &[(path, AnchorId::new(1, 4))],
        "a node press selects the node, Alt has no effect"
    );
}

/// `0175` criteria 23 and 25 (amended 2026-12-07, customer photo; was even-odd): the node in a
/// hole made by three overlapping loops is inside, the lasso stays red, a node beyond the last
/// loop is not.
#[test]
fn a_node_in_the_hole_of_overlapping_loops_is_taken_and_the_lasso_stays_red() {
    let mut session = Session::new(1);
    // Three loops from radius 20 to 80 round the origin, starting at the top (0, 20); the
    // loops cross the negative x axis at about -30, -50 and -70.
    let spiral: Vec<Point> = (0..=600)
        .map(|i| {
            let t = f64::from(i) / 600.0;
            let a = std::f64::consts::FRAC_PI_2 + 3.0 * std::f64::consts::TAU * t;
            let r = 20.0 + 60.0 * t;
            pt(r * libm::cos(a), r * libm::sin(a))
        })
        .collect();
    let path = session.document.create_path(
        &[
            NewAnchor::corner(AnchorId::new(1, 0), pt(0.0, 0.0)),
            NewAnchor::corner(AnchorId::new(1, 1), pt(-60.0, 0.0)),
            NewAnchor::corner(AnchorId::new(1, 2), pt(160.0, 0.0)),
        ],
        false,
    );
    session.set_tool(Tool::Node);
    session.modifiers_changed(false, false, true);
    session.pointer_hover(spiral[0], false, false);
    session.pointer_down(spiral[0], false);
    for &p in &spiral[1..] {
        session.pointer_hover(p, false, false);
    }
    assert!(matches!(
        session.node_marquee_overlay(),
        Some(MarqueeOverlay::AreaLasso { contain: true, .. })
    ));
    session.pointer_up(*spiral.last().unwrap(), false, false);
    assert_eq!(
        session.node.selection().node_pairs(),
        &[(path, AnchorId::new(1, 0)), (path, AnchorId::new(1, 1))],
        "the centre and the gap between two loops, not the node beyond the last loop"
    );
}
