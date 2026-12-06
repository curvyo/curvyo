//! Tab, Shift+Tab and Enter in the Node tool (`specs/0172-node-edit-overhaul` criteria 83, 84,
//! 98), driven through the key table.

#![allow(clippy::unwrap_used, clippy::cast_precision_loss)]

use curvyo_document_core::{AnchorId, Document, NewAnchor, Point, pack};
use curvyo_editor_wasm::{KeyInput, KeyOutcome, Session, Tool};

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn path_of(count: u64, closed: bool) -> Session {
    let document = Document::new(1);
    let anchors: Vec<NewAnchor> = (0..count)
        .map(|k| NewAnchor::corner(AnchorId::new(1, k + 1), pt(20.0 + 20.0 * k as f64, 50.0)))
        .collect();
    let _ = document.create_path(&anchors, closed);
    let mut session = Session::open(2, &pack(&document, "0.1.0").unwrap()).unwrap();
    session.resize_viewport(1200.0, 800.0);
    session.set_tool(Tool::Node);
    session
}

fn press(session: &mut Session, key: &str, shift: bool) -> KeyOutcome {
    session.key_down(KeyInput {
        key,
        shift,
        ..KeyInput::default()
    })
}

fn click(session: &mut Session, at: Point) {
    session.pointer_hover(at, false, false);
    session.pointer_down(at, false);
    session.pointer_up(at, false, false);
}

/// Criterion 83: Tab walks the stored order of a 20-node path, Shift+Tab back, an open path stops
/// at its ends (consumed, nothing changes) and says so.
#[test]
fn tab_walks_the_stored_order_and_stops_at_the_ends_of_an_open_path() {
    let mut session = path_of(20, false);
    click(&mut session, pt(20.0, 50.0));
    for k in 2..=20 {
        assert_eq!(press(&mut session, "Tab", false), KeyOutcome::NodeStepped);
        assert_eq!(
            session.node_selection_announcement(),
            format!("Node {k} of 20")
        );
    }
    assert_eq!(press(&mut session, "Tab", false), KeyOutcome::Consumed);
    assert_eq!(
        session.node_selection_announcement(),
        "Node 20 of 20, end of path"
    );
    for k in (1..=19).rev() {
        assert_eq!(press(&mut session, "Tab", true), KeyOutcome::NodeStepped);
        assert_eq!(
            session.node_selection_announcement(),
            format!("Node {k} of 20")
        );
    }
    assert_eq!(press(&mut session, "Tab", true), KeyOutcome::Consumed);
}

/// Criterion 83: a closed path wraps from the last node to the first.
#[test]
fn a_closed_path_wraps() {
    let mut session = path_of(5, true);
    click(&mut session, pt(100.0, 50.0));
    assert_eq!(press(&mut session, "Tab", false), KeyOutcome::NodeStepped);
    assert_eq!(session.node_selection_announcement(), "Node 1 of 5");
}

/// Criterion 83: with no node selected Tab selects the first node, Shift+Tab the last.
#[test]
fn nothing_selected_starts_at_the_first_or_the_last_node() {
    let mut session = path_of(5, false);
    assert_eq!(press(&mut session, "Tab", false), KeyOutcome::NodeStepped);
    assert_eq!(session.node_selection_announcement(), "Node 1 of 5");
    let mut session = path_of(5, false);
    assert_eq!(press(&mut session, "Tab", true), KeyOutcome::NodeStepped);
    assert_eq!(session.node_selection_announcement(), "Node 5 of 5");
}

/// Criterion 83: the canvas scrolls by the smallest pan when the node is outside; never a zoom.
#[test]
fn a_node_outside_the_canvas_is_panned_in_without_zoom() {
    let mut session = path_of(100, false);
    click(&mut session, pt(20.0, 50.0));
    let zoom = session.zoom_percent();
    for _ in 0..80 {
        press(&mut session, "Tab", false);
    }
    let (x, y) = session
        .view()
        .document_to_screen(pt(20.0 + 20.0 * 80.0, 50.0));
    assert!((24.0 - 1e-6..=1200.0 - 24.0 + 1e-6).contains(&x), "x {x}");
    assert!((0.0..=800.0).contains(&y));
    assert_eq!(session.zoom_percent(), zoom);
}

/// Criterion 83: Tab keeps its page meaning where the gates say so.
#[test]
fn the_gates_of_tab() {
    let mut session = path_of(5, false);
    click(&mut session, pt(20.0, 50.0));
    let tab = |ctrl, alt, dom_blocked| session_key(ctrl, alt, dom_blocked);
    fn session_key(ctrl: bool, alt: bool, dom_blocked: bool) -> KeyInput<'static> {
        KeyInput {
            key: "Tab",
            ctrl,
            alt,
            dom_blocked,
            ..KeyInput::default()
        }
    }
    assert_eq!(
        session.key_down(tab(true, false, false)),
        KeyOutcome::Ignored
    );
    assert_eq!(
        session.key_down(tab(false, true, false)),
        KeyOutcome::Ignored
    );
    assert_eq!(
        session.key_down(tab(false, false, true)),
        KeyOutcome::Ignored
    );
    // A held key walks again.
    let repeat = KeyInput {
        key: "Tab",
        repeat: true,
        ..KeyInput::default()
    };
    assert_eq!(session.key_down(repeat), KeyOutcome::NodeStepped);
    // An operation bar open: Tab moves the focus as everywhere.
    assert!(session.simplify_open());
    assert_eq!(press(&mut session, "Tab", false), KeyOutcome::Ignored);
    session.simplify_cancel();
    // A button held: consumed, nothing selected.
    session.pointer_hover(pt(500.0, 400.0), false, false);
    session.pointer_down(pt(500.0, 400.0), false);
    assert_eq!(press(&mut session, "Tab", false), KeyOutcome::Consumed);
    session.pointer_up(pt(500.0, 400.0), false, false);
    // Other tools keep Tab.
    session.set_tool(Tool::Select);
    assert_eq!(press(&mut session, "Tab", false), KeyOutcome::Ignored);
}

/// Criterion 83: an empty editing set leaves the canvas.
#[test]
fn an_empty_editing_set_leaves_the_canvas() {
    let document = Document::new(1);
    let mut session = Session::open(2, &pack(&document, "0.1.0").unwrap()).unwrap();
    session.set_tool(Tool::Node);
    assert_eq!(press(&mut session, "Tab", false), KeyOutcome::Ignored);
}

/// Criterion 84: Enter focuses X with a node selected; with none, or under a bar, it is not handled.
#[test]
fn enter_focuses_the_position_only_with_a_node_selected() {
    let mut session = path_of(5, false);
    assert_eq!(press(&mut session, "Enter", false), KeyOutcome::Ignored);
    click(&mut session, pt(20.0, 50.0));
    assert_eq!(
        press(&mut session, "Enter", false),
        KeyOutcome::FocusPosition
    );
    assert!(session.simplify_open());
    assert_eq!(press(&mut session, "Enter", false), KeyOutcome::Ignored);
}
