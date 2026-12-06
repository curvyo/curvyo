//! The X and Y fields of the Node bar in the session (`specs/0172-node-edit-overhaul` criteria
//! 81, 82, 98): one `move_anchors` step, the shown text records nothing, refused text writes
//! nothing, and an open operation bar refuses.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use curvyo_document_core::{AnchorId, Document, NewAnchor, Point, pack, unpack};
use curvyo_editor_wasm::{KeyInput, Session, Tool};

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn session_with(points: &[(f64, f64)]) -> Session {
    let document = Document::new(1);
    let anchors: Vec<NewAnchor> = points
        .iter()
        .zip(1..)
        .map(|(&(x, y), n)| NewAnchor::corner(AnchorId::new(1, n), pt(x, y)))
        .collect();
    let _ = document.create_path(&anchors, false);
    let mut session = Session::open(2, &pack(&document, "0.1.0").unwrap()).unwrap();
    session.resize_viewport(1200.0, 800.0);
    session.set_tool(Tool::Node);
    session
}

fn point_of(session: &Session, n: u64) -> Point {
    let document = unpack(9, &session.pack("0.1.0").unwrap()).unwrap();
    document
        .object_ids()
        .into_iter()
        .filter_map(|id| document.path(id))
        .flat_map(|path| path.all_anchors().copied().collect::<Vec<_>>())
        .find(|a| a.id == AnchorId::new(1, n))
        .unwrap()
        .point
}

fn click(session: &mut Session, at: Point) {
    session.pointer_hover(at, false, false);
    session.pointer_down(at, false);
    session.pointer_up(at, false, false);
}

fn select_all(session: &mut Session) {
    session.key_down(KeyInput {
        key: "a",
        ctrl: true,
        ..KeyInput::default()
    });
}

/// Criterion 81: one node shows its anchor; X 20 gives (20, 40) as one step; the same text again
/// records nothing; Undo brings it back and the fields follow.
#[test]
fn one_node_types_x_in_one_step() {
    let mut session = session_with(&[(12.5, 40.0), (100.0, 100.0)]);
    assert!(!session.node_position_state().enabled);
    click(&mut session, pt(12.5, 40.0));
    let state = session.node_position_state();
    assert_eq!(
        (state.enabled, state.x.as_str(), state.y.as_str()),
        (true, "12.5", "40")
    );
    let steps = session.undo_len();
    assert_eq!(session.node_position_set("x", "12.5"), "unchanged");
    assert_eq!(session.undo_len(), steps);
    assert_eq!(session.node_position_set("x", "20"), "committed");
    assert_eq!(session.undo_len(), steps + 1);
    assert_eq!(point_of(&session, 1), pt(20.0, 40.0));
    assert_eq!(session.node_position_state().x, "20");
    session.undo();
    assert_eq!(point_of(&session, 1), pt(12.5, 40.0));
    assert_eq!(session.node_position_state().x, "12.5");
}

/// Criterion 81: several nodes show the centre; X 25 moves both by +5 as one step; Y is untouched.
#[test]
fn several_nodes_move_by_the_same_difference() {
    let mut session = session_with(&[(10.0, 10.0), (30.0, 50.0)]);
    select_all(&mut session);
    let state = session.node_position_state();
    assert_eq!(
        (state.x.as_str(), state.y.as_str(), state.count),
        ("20", "30", 2)
    );
    let steps = session.undo_len();
    assert_eq!(session.node_position_set("x", "25"), "committed");
    assert_eq!(session.undo_len(), steps + 1);
    assert_eq!(point_of(&session, 1), pt(15.0, 10.0));
    assert_eq!(point_of(&session, 2), pt(35.0, 50.0));
}

/// Criterion 82: refused text writes nothing and says why; the display unit parses its suffix.
#[test]
fn refused_text_writes_nothing() {
    let mut session = session_with(&[(12.5, 40.0)]);
    click(&mut session, pt(12.5, 40.0));
    let steps = session.undo_len();
    assert_eq!(session.node_position_set("x", "12.5+3"), "invalid:number");
    assert_eq!(session.node_position_set("y", "abc"), "invalid:number");
    assert_eq!(session.node_position_set("x", "10000001"), "invalid:far");
    assert_eq!(session.node_position_set("z", "1"), "refused");
    assert_eq!(session.undo_len(), steps);
    assert_eq!(point_of(&session, 1), pt(12.5, 40.0));
    assert_eq!(session.node_position_set("y", "2 cm"), "committed");
    assert_eq!(point_of(&session, 1), pt(12.5, 20.0));
}

/// Criterion 98: with an operation bar open the setter refuses and nothing is written.
#[test]
fn an_open_operation_bar_refuses_the_setter() {
    let mut session = session_with(&[(10.0, 10.0), (30.0, 50.0), (60.0, 20.0)]);
    select_all(&mut session);
    assert!(session.simplify_open());
    let steps = session.undo_len();
    assert_eq!(session.node_position_set("x", "99"), "refused");
    assert_eq!(session.undo_len(), steps);
    session.simplify_cancel();
    assert_eq!(session.node_position_set("x", "99"), "committed");
}

/// Criterion 81: a nudge refreshes the shown value.
#[test]
fn a_nudge_refreshes_the_shown_value() {
    let mut session = session_with(&[(12.5, 40.0)]);
    click(&mut session, pt(12.5, 40.0));
    session.key_down(KeyInput {
        key: "ArrowRight",
        ..KeyInput::default()
    });
    assert_eq!(session.node_position_state().x, "13.5");
}
