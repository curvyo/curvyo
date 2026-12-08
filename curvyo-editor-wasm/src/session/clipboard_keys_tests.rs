//! The locked, hidden and target refusals of Ctrl+C, Ctrl+D and Ctrl+V (`specs/0175-editing-basics`
//! criterion 9): the facts only a session test can set up, because the Layers tab drops a
//! locked object from the selection and a collaborator's lock arrives behind it.

use curvyo_document_core::{Document, Length, NodeId, Point, RectBounds, pack};

use super::keys::{KeyInput, KeyOutcome};
use super::{Session, Tool};

fn rect(d: &Document, x: f64) -> NodeId {
    d.create_rect(RectBounds {
        origin: Point::new(x, 20.0),
        width: Length::from_mm(30.0),
        height: Length::from_mm(30.0),
    })
}

fn open(d: &Document) -> Session {
    let mut s = Session::open(2, &pack(d, "0.1.0").unwrap()).unwrap();
    s.set_tool(Tool::Select);
    s.resize_viewport(1600.0, 1000.0);
    s.key_down(KeyInput {
        key: "a",
        ctrl: true,
        ..KeyInput::default()
    });
    s
}

fn chord(s: &mut Session, key: &str) -> KeyOutcome {
    s.key_down(KeyInput {
        key,
        ctrl: true,
        ..KeyInput::default()
    })
}

fn text(s: &mut Session) -> String {
    let json = s.take_clipboard_notice();
    let value: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
    value["text"].as_str().unwrap_or_default().to_owned()
}

#[test]
fn locked_and_hidden_objects_are_skipped_and_counted() {
    let d = Document::new(1);
    let (kept, locked, hidden) = (rect(&d, 0.0), rect(&d, 40.0), rect(&d, 80.0));
    let mut s = open(&d);
    assert_eq!(s.selected_object_count(), 3);
    s.document.set_node_locked(&[locked], true).unwrap();
    s.document.set_node_visible(&[hidden], false).unwrap();
    assert_eq!(chord(&mut s, "c"), KeyOutcome::CopiedMarker);
    assert_eq!(
        text(&mut s),
        "1 locked and 1 hidden object were not copied."
    );
    let steps = s.history_len();
    assert_eq!(chord(&mut s, "d"), KeyOutcome::Duplicated);
    assert_eq!(
        text(&mut s),
        "1 locked and 1 hidden object were not duplicated."
    );
    assert_eq!(
        s.history_len(),
        steps + 1,
        "the others were duplicated in one step"
    );
    let ids = s.document.object_ids();
    assert_eq!(ids.len(), 4);
    assert!(ids.contains(&kept));
}

#[test]
fn a_selection_that_is_all_skipped_writes_nothing() {
    let d = Document::new(1);
    let a = rect(&d, 0.0);
    let mut s = open(&d);
    s.document.set_node_locked(&[a], true).unwrap();
    let steps = s.history_len();
    assert_eq!(chord(&mut s, "d"), KeyOutcome::Duplicated);
    assert_eq!(
        text(&mut s),
        "Locked objects cannot be duplicated. Nothing was changed."
    );
    assert_eq!(chord(&mut s, "c"), KeyOutcome::CopyRefused);
    assert_eq!(
        text(&mut s),
        "Locked objects cannot be copied. Nothing was copied."
    );
    assert_eq!(s.history_len(), steps);
    assert_eq!(s.clipboard_marker(), "");
}

#[test]
fn a_paste_into_a_locked_layer_is_refused_with_its_name() {
    let d = Document::new(1);
    let layer = d.new_layer(None);
    let a = rect(&d, 0.0);
    d.move_nodes(&curvyo_document_core::MovePlan {
        nodes: vec![a],
        target: curvyo_document_core::MoveTarget::FrontOf(Some(layer)),
    })
    .unwrap();
    d.rename_node(layer, "Cut").unwrap();
    let mut s = open(&d);
    chord(&mut s, "c");
    let _ = text(&mut s);
    s.document.set_node_locked(&[layer], true).unwrap();
    let steps = s.history_len();
    chord(&mut s, "v");
    assert!(!s.paste_held());
    assert_eq!(text(&mut s), "The layer Cut is locked. Nothing was pasted.");
    assert_eq!(s.history_len(), steps);
}

// `specs/0175-editing-basics` addendum 2026-12-08: Ctrl+V and Ctrl+D centre on the pointer.

fn centre_of(s: &Session) -> Point {
    let (low, high) = s.selection_extent().unwrap();
    Point::new(f64::midpoint(low.x, high.x), f64::midpoint(low.y, high.y))
}

fn near(a: Point, x: f64, y: f64) {
    assert!(
        (a.x - x).abs() < 0.001 && (a.y - y).abs() < 0.001,
        "{a:?} != ({x}, {y})"
    );
}

fn select_one(d: &Document, x: f64) -> Session {
    let id = rect(d, x);
    let mut s = Session::open(2, &pack(d, "0.1.0").unwrap()).unwrap();
    s.set_tool(Tool::Select);
    s.resize_viewport(1600.0, 1000.0);
    s.selection.select_single(id);
    s
}

fn shift_chord(s: &mut Session, key: &str) -> KeyOutcome {
    s.key_down(KeyInput {
        key,
        ctrl: true,
        shift: true,
        ..KeyInput::default()
    })
}

/// A1: Ctrl+V puts the centre of the copies' joint box at the pointer; one undo step.
#[test]
fn paste_centres_the_copies_on_the_pointer() {
    let d = Document::new(1);
    let mut s = select_one(&d, 0.0);
    chord(&mut s, "c");
    s.pointer_hover(Point::new(200.0, 150.0), false, false);
    let steps = s.history_len();
    assert_eq!(chord(&mut s, "v"), KeyOutcome::PasteArmed);
    assert!(s.paste_held());
    assert_eq!(s.history_len(), steps + 1);
    near(centre_of(&s), 200.0, 150.0);
    assert_eq!(s.selected_object_count(), 1);
}

/// A1: several objects are placed by the centre of their joint box.
#[test]
fn paste_of_several_objects_uses_the_joint_box() {
    let d = Document::new(1);
    rect(&d, 0.0);
    rect(&d, 100.0);
    let mut s = open(&d);
    chord(&mut s, "c");
    s.pointer_hover(Point::new(-40.0, 60.0), false, false);
    chord(&mut s, "v");
    assert!(s.paste_held());
    near(centre_of(&s), -40.0, 60.0);
    assert_eq!(s.selected_object_count(), 2);
}

/// A2: Ctrl+D centres the copies on the pointer; the originals stay; one step.
#[test]
fn duplicate_centres_the_copies_on_the_pointer() {
    let d = Document::new(1);
    let mut s = select_one(&d, 0.0);
    s.pointer_hover(Point::new(120.0, 90.0), false, false);
    let steps = s.history_len();
    let objects = s.document.object_ids().len();
    assert_eq!(chord(&mut s, "d"), KeyOutcome::Duplicated);
    assert_eq!(s.history_len(), steps + 1);
    near(centre_of(&s), 120.0, 90.0);
    assert_eq!(s.document.object_ids().len(), objects + 1);
}

/// A3: with no pointer over the canvas both keys keep the old place.
#[test]
fn without_a_pointer_the_place_is_kept() {
    let d = Document::new(1);
    let mut s = select_one(&d, 0.0);
    let before = centre_of(&s);
    chord(&mut s, "c");
    s.pointer_hover(Point::new(200.0, 150.0), false, false);
    s.pointer_leave();
    chord(&mut s, "v");
    assert!(s.paste_held());
    near(centre_of(&s), before.x, before.y);
    chord(&mut s, "d");
    near(centre_of(&s), before.x, before.y);
}

/// A4: Ctrl+Shift+V pastes in place whatever the pointer does.
#[test]
fn paste_in_place_ignores_the_pointer() {
    let d = Document::new(1);
    let mut s = select_one(&d, 0.0);
    let before = centre_of(&s);
    chord(&mut s, "c");
    s.pointer_hover(Point::new(200.0, 150.0), false, false);
    assert_eq!(shift_chord(&mut s, "v"), KeyOutcome::PasteArmed);
    assert!(s.paste_held());
    near(centre_of(&s), before.x, before.y);
}
