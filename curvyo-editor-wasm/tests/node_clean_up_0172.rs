//! Clean up (`specs/0172-node-edit-overhaul` criteria 87, 88, 98).

#![allow(clippy::unwrap_used, clippy::cast_precision_loss)]

use curvyo_document_core::{AnchorId, Document, NewAnchor, Point, pack};
use curvyo_editor_wasm::{KeyInput, Session, Tool};

fn select_all(session: &mut Session) {
    session.key_down(KeyInput {
        key: "a",
        ctrl: true,
        ..KeyInput::default()
    });
}

fn anchors(first: u64, xs: &[f64]) -> Vec<NewAnchor> {
    xs.iter()
        .zip(first..)
        .map(|(&x, n)| NewAnchor::corner(AnchorId::new(1, n), Point::new(x, 50.0)))
        .collect()
}

fn session() -> Session {
    let document = Document::new(1);
    let _ = document.create_path(&anchors(1, &[0.0, 30.0, 30.0, 60.0]), false);
    let _ = document.create_path(&anchors(20, &[100.0]), false);
    let mut session = Session::open(2, &pack(&document, "0.1.0").unwrap()).unwrap();
    session.resize_viewport(1200.0, 800.0);
    session.set_tool(Tool::Select);
    session
}

#[test]
fn clean_up_is_one_step_and_a_second_press_makes_none() {
    let mut session = session();
    assert!(!session.clean_up_available(), "nothing selected");
    select_all(&mut session);
    assert!(session.clean_up_available());
    let steps = session.undo_len();
    let first = session.clean_up();
    assert!(first.changed);
    assert_eq!(session.undo_len(), steps + 1);
    let second = session.clean_up();
    assert!(second.nothing && !second.changed);
    assert_eq!(session.undo_len(), steps + 1);
    session.undo();
    assert_eq!(session.undo_len(), steps);
}

#[test]
fn an_open_bar_refuses_clean_up() {
    let mut session = session();
    select_all(&mut session);
    assert!(session.simplify_open());
    assert!(!session.clean_up_available());
    let steps = session.undo_len();
    let outcome = session.clean_up();
    assert!(!outcome.changed && !outcome.nothing);
    assert_eq!(session.undo_len(), steps);
    session.simplify_cancel();
}
