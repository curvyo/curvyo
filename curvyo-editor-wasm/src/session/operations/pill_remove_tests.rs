//! Removing an object from an operation by its pill symbol (`specs/0165-laser-page-polish`
//! criterion 6): hover, arm, remove in one step, undo, and the disarms.

use curvyo_document_core::{Direction, NodeId, Point, RectBounds};
use curvyo_render_core::Glyph;

use super::super::keys::EscapeStep;
use super::super::{Session, Tool};

/// A laser page with two squares, the first in a Cut and an Engrave operation, the second in the
/// Cut; nothing selected, a frame drawn. The squares and the Cut's id.
fn setup() -> (Session, NodeId, NodeId, NodeId) {
    let mut s = Session::new(420_001);
    s.add_page_of_kind("curvyo.laser", None).unwrap();
    s.resize_viewport(1000.0, 800.0);
    let origin = s.active_page().origin;
    let (sx, sy) = s.view().document_to_screen(origin);
    s.begin_pan(sx, sy);
    s.pan_to(100.0, 100.0);
    s.end_pan();
    let square = |left: f64| {
        RectBounds::from_corners(
            Point::new(origin.x + left, origin.y + 40.0),
            Point::new(origin.x + left + 20.0, origin.y + 60.0),
        )
    };
    let (a, b) = s.recording_unguarded(|this| {
        (
            this.document.create_rect(square(20.0)),
            this.document.create_rect(square(80.0)),
        )
    });
    s.set_tool(Tool::Select);
    s.selection.set(&[a, b]);
    let cut = s.add_test_operation("cut").unwrap();
    s.selection.set(&[a]);
    s.add_test_operation("engrave").unwrap();
    s.selection.set(&[]);
    let _ = s.draw_list();
    (s, a, b, cut)
}

/// The document centre of the cell of `item`'s `glyph`.
fn cell(s: &Session, item: NodeId, glyph: Glyph) -> Point {
    s.pill_cell_centres()
        .into_iter()
        .find(|(i, g, _)| *i == item && *g == glyph)
        .map_or_else(
            || panic!("no cell {glyph:?} of {item:?}: {:?}", s.pill_cell_centres()),
            |(_, _, at)| at,
        )
}

fn members(s: &Session, op: NodeId) -> Vec<Vec<NodeId>> {
    s.active_operations()
        .unwrap()
        .operations
        .into_iter()
        .find(|o| o.id == op)
        .unwrap()
        .members
}

fn click(s: &mut Session, at: Point) {
    s.pointer_down(at, false);
    s.pointer_up(at, false, false);
    let _ = s.draw_list();
}

#[test]
fn hover_shows_the_cross_a_press_arms_and_a_second_press_removes_in_one_step() {
    let (mut s, a, b, cut) = setup();
    let at = cell(&s, a, Glyph::Cut);
    s.pointer_hover(at, false, false);
    assert_eq!(s.pill_hovered(), Some((a, Glyph::Cut)));
    assert!(s.pill_armed().is_none());
    let steps = s.undo_len();
    click(&mut s, at);
    assert_eq!(s.pill_armed(), Some((a, Glyph::Cut)), "armed");
    assert_eq!(s.undo_len(), steps, "arming writes nothing");
    assert!(s.selection.ids().is_empty(), "the press selects nothing");
    click(&mut s, at);
    assert_eq!(s.undo_len(), steps + 1, "one step");
    assert_eq!(
        s.history_target_name(Direction::Undo).as_deref(),
        Some("Remove from Cut 1")
    );
    assert_eq!(
        members(&s, cut),
        vec![vec![b]],
        "only the first square left the Cut"
    );
    assert!(s.pill_armed().is_none());
    assert!(
        s.pill_cell_centres()
            .iter()
            .all(|(i, g, _)| !(*i == a && *g == Glyph::Cut)),
        "the Cut symbol is gone from the pill"
    );
    s.undo();
    assert!(members(&s, cut).contains(&vec![a]), "undo assigns it again");
}

#[test]
fn leaving_the_cell_escape_and_a_press_elsewhere_disarm() {
    let (mut s, a, _, cut) = setup();
    let at = cell(&s, a, Glyph::Cut);
    let away = Point::new(at.x, at.y - 200.0);

    s.pointer_hover(at, false, false);
    click(&mut s, at);
    s.pointer_hover(away, false, false);
    assert!(s.pill_armed().is_none(), "leaving the cell");
    assert!(s.pill_hovered().is_none());

    s.pointer_hover(at, false, false);
    click(&mut s, at);
    assert_eq!(s.escape(), EscapeStep::ClearedState);
    assert!(s.pill_armed().is_none(), "Escape");

    click(&mut s, at);
    s.pointer_leave();
    assert!(s.pill_armed().is_none(), "the pointer off the canvas");

    s.pointer_hover(at, false, false);
    click(&mut s, at);
    click(&mut s, away);
    assert!(s.pill_armed().is_none(), "a press elsewhere");
    assert!(members(&s, cut).contains(&vec![a]), "nothing removed");
}

#[test]
fn one_cell_is_armed_at_a_time() {
    let (mut s, a, b, _) = setup();
    let first = cell(&s, a, Glyph::Engrave);
    let second = cell(&s, b, Glyph::Cut);
    s.pointer_hover(first, false, false);
    click(&mut s, first);
    assert_eq!(s.pill_armed(), Some((a, Glyph::Engrave)));
    s.pointer_hover(second, false, false);
    assert!(s.pill_armed().is_none());
    click(&mut s, second);
    assert_eq!(s.pill_armed(), Some((b, Glyph::Cut)), "only the second");
}

#[test]
fn another_tool_does_not_reach_the_pills() {
    let (mut s, a, _, _) = setup();
    let at = cell(&s, a, Glyph::Cut);
    s.set_tool(Tool::Rectangle);
    s.pointer_hover(at, false, false);
    assert!(s.pill_hovered().is_none());
}
