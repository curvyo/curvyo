//! Arrow-key nudge of selected nodes in the Node tool (`specs/0172-node-edit-overhaul`
//! criteria 10 to 15): 1 mm and 10 mm, one step per held key, compound outlines, the refusal far
//! from the document, objects never moving in the Node tool, the Select tool unchanged.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::float_cmp)]

use curvyo_document_core::{AnchorId, Document, NewAnchor, NodeId, Point, pack, unpack};
use curvyo_editor_wasm::{KeyHint, KeyInput, KeyOutcome, Session, Tool};

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn id(n: u64) -> AnchorId {
    AnchorId::new(1, n)
}

fn open_path(document: &Document, points: &[(f64, f64)]) -> NodeId {
    let anchors: Vec<NewAnchor> = points
        .iter()
        .zip(1..)
        .map(|(&(x, y), n)| NewAnchor::corner(id(n), pt(x, y)))
        .collect();
    document.create_path(&anchors, false)
}

fn session_of(document: &Document, tool: Tool) -> Session {
    let mut session = Session::open(2, &pack(document, "0.1.0").unwrap()).unwrap();
    session.resize_viewport(1200.0, 800.0);
    session.set_tool(tool);
    session
}

fn click(session: &mut Session, at: Point) {
    session.pointer_hover(at, false, false);
    session.pointer_down(at, false);
    session.pointer_up(at, false, false);
}

fn arrow(session: &mut Session, key: &str, shift: bool, repeat: bool, time_ms: f64) -> KeyOutcome {
    session.key_down(KeyInput {
        key,
        shift,
        repeat,
        time_ms,
        ..KeyInput::default()
    })
}

fn point_of(session: &Session, n: u64) -> Point {
    let document = unpack(9, &session.pack("0.1.0").unwrap()).unwrap();
    document
        .object_ids()
        .into_iter()
        .filter_map(|object| document.path(object))
        .flat_map(|path| path.all_anchors().cloned().collect::<Vec<_>>())
        .find(|a| a.id == id(n))
        .unwrap()
        .point
}

fn path_session() -> Session {
    let document = Document::new(1);
    open_path(&document, &[(50.0, 50.0), (150.0, 50.0), (150.0, 150.0)]);
    let mut session = session_of(&document, Tool::Node);
    click(&mut session, pt(50.0, 50.0));
    session
}

/// Criteria 10, 15: right and down are positive, Shift moves 10 mm, the readout shows the run.
#[test]
fn arrows_move_the_selected_node_one_or_ten_millimetres() {
    let mut session = path_session();
    assert_eq!(
        arrow(&mut session, "ArrowRight", false, false, 0.0),
        KeyOutcome::Nudged { new_run: true }
    );
    assert_eq!(point_of(&session, 1), pt(51.0, 50.0));
    arrow(&mut session, "ArrowDown", true, false, 1000.0);
    assert_eq!(point_of(&session, 1), pt(51.0, 60.0));
    assert_eq!(point_of(&session, 2), pt(150.0, 50.0), "other nodes stay");
    assert_eq!(session.nudge_readout().unwrap().text, "Δ 0.0, 10.0 mm");
}

/// Criterion 11: a held key is one step, each repeat moves once more.
#[test]
fn a_held_key_is_one_history_step() {
    let mut session = path_session();
    let steps = session.undo_len();
    arrow(&mut session, "ArrowRight", false, false, 0.0);
    arrow(&mut session, "ArrowRight", false, true, 30.0);
    arrow(&mut session, "ArrowRight", false, true, 60.0);
    assert_eq!(point_of(&session, 1), pt(53.0, 50.0));
    assert_eq!(session.nudge_readout().unwrap().text, "Δ 3.0, 0.0 mm");
    assert_eq!(session.undo_len(), steps + 1);
    session.undo();
    assert_eq!(point_of(&session, 1), pt(50.0, 50.0));
}

/// Criterion 10: Ctrl or Alt with an arrow does nothing and is not consumed.
#[test]
fn ctrl_and_alt_arrows_are_not_consumed() {
    let mut session = path_session();
    for (ctrl, alt) in [(true, false), (false, true)] {
        let outcome = session.key_down(KeyInput {
            key: "ArrowRight",
            ctrl,
            alt,
            ..KeyInput::default()
        });
        assert_eq!(outcome, KeyOutcome::Ignored);
    }
    assert_eq!(point_of(&session, 1), pt(50.0, 50.0));
}

/// Criterion 12: a node of a compound path's outline nudges like any other.
#[test]
fn a_compound_outline_node_nudges() {
    let document = Document::new(1);
    let base = open_path(&document, &[(900.0, 900.0), (901.0, 900.0)]);
    let square = |first: u64, a: f64, b: f64| {
        (
            [(a, a), (b, a), (b, b), (a, b)]
                .iter()
                .zip(first..)
                .map(|(&(x, y), n)| NewAnchor::corner(id(n), pt(x, y)))
                .collect::<Vec<_>>(),
            true,
        )
    };
    document
        .replace_with_path(
            &[base],
            base,
            &[square(100, 0.0, 100.0), square(200, 40.0, 60.0)],
            "combine_paths",
        )
        .unwrap();
    let mut session = session_of(&document, Tool::Node);
    click(&mut session, pt(40.0, 40.0));
    arrow(&mut session, "ArrowLeft", false, false, 0.0);
    assert_eq!(point_of(&session, 200), pt(39.0, 40.0));
    assert_eq!(point_of(&session, 100), pt(0.0, 0.0));
}

/// Criterion 12: a selected segment and no node: the arrow does nothing and is not consumed.
#[test]
fn a_selected_segment_alone_is_not_nudged() {
    let document = Document::new(1);
    open_path(&document, &[(50.0, 50.0), (150.0, 50.0), (150.0, 150.0)]);
    let mut session = session_of(&document, Tool::Node);
    click(&mut session, pt(100.0, 50.0));
    let steps = session.undo_len();
    assert_eq!(
        arrow(&mut session, "ArrowRight", false, false, 0.0),
        KeyOutcome::Ignored
    );
    assert_eq!(session.undo_len(), steps);
    assert_eq!(point_of(&session, 1), pt(50.0, 50.0));
}

/// Criterion 13: beyond 1e7 mm nothing moves and the notice is asked for.
#[test]
fn a_nudge_beyond_the_limit_writes_nothing() {
    let document = Document::new(1);
    open_path(&document, &[(0.0, 0.0), (9_999_999.5, 0.0)]);
    let mut session = session_of(&document, Tool::Node);
    session.key_down(KeyInput {
        key: "a",
        ctrl: true,
        ..KeyInput::default()
    });
    let steps = session.undo_len();
    assert_eq!(
        arrow(&mut session, "ArrowRight", false, false, 0.0),
        KeyOutcome::Hint(KeyHint::TooFar)
    );
    assert_eq!(session.undo_len(), steps);
    assert_eq!(point_of(&session, 2), pt(9_999_999.5, 0.0));
}

/// Criterion 14: with objects selected and no node selected the Node tool's arrow does nothing;
/// the Select tool still moves the objects.
#[test]
fn objects_move_in_the_select_tool_only() {
    let document = Document::new(1);
    open_path(&document, &[(50.0, 50.0), (150.0, 50.0), (150.0, 150.0)]);
    let mut session = session_of(&document, Tool::Select);
    click(&mut session, pt(100.0, 50.0));
    session.set_tool(Tool::Node);
    assert_eq!(
        arrow(&mut session, "ArrowRight", false, false, 0.0),
        KeyOutcome::Ignored
    );
    assert_eq!(point_of(&session, 1), pt(50.0, 50.0));
    session.set_tool(Tool::Select);
    click(&mut session, pt(100.0, 50.0));
    assert_eq!(
        arrow(&mut session, "ArrowRight", false, false, 2000.0),
        KeyOutcome::Nudged { new_run: true }
    );
    assert_eq!(point_of(&session, 1), pt(51.0, 50.0));
}
