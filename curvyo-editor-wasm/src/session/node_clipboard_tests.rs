//! Copy and paste of nodes on the session (`specs/0175-editing-basics` criteria 29 to 40): what
//! Ctrl+C takes in the Node tool, Ctrl+V into the object, Ctrl+Shift+V as a new object, the
//! refusals and the `0172` operation bars that consume the paste keys.

use curvyo_document_core::{
    AnchorId, AnchorKind, Document, Length, NewAnchor, NodeId, PathSnapshot, Point, RectBounds,
    Style, Vec2, pack,
};

use super::keys::{KeyInput, KeyOutcome};
use super::{Session, Tool};

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

/// A closed square of four corner nodes with ids (1, 0..3), x and y from `at` to `at + 100`.
fn square(d: &Document, tag: u64, at: f64) -> NodeId {
    let corners = [(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0)];
    let anchors: Vec<NewAnchor> = corners
        .iter()
        .enumerate()
        .map(|(i, &(x, y))| NewAnchor::corner(AnchorId::new(tag, i as u64), pt(at + x, at + y)))
        .collect();
    d.create_path(&anchors, true)
}

/// A session over `d` in the Node tool with `path` selected.
fn node_session(d: &Document, path: NodeId) -> Session {
    let mut s = Session::open(2, &pack(d, "0.1.0").unwrap()).unwrap();
    s.resize_viewport(1600.0, 1000.0);
    s.set_tool(Tool::Select);
    s.selection.select_single(path);
    s.set_tool(Tool::Node);
    s
}

fn key(s: &mut Session, key: &str, ctrl: bool, shift: bool) -> KeyOutcome {
    s.key_down(KeyInput {
        key,
        shift,
        ctrl,
        ..KeyInput::default()
    })
}

fn chord(s: &mut Session, k: &str) -> KeyOutcome {
    key(s, k, true, false)
}

fn paste(s: &mut Session, as_new: bool) -> bool {
    assert_eq!(key(s, "v", true, as_new), KeyOutcome::PasteArmed);
    s.paste_held()
}

fn notice(s: &mut Session) -> (String, String) {
    let json = s.take_clipboard_notice();
    let value: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
    let get = |k: &str| value[k].as_str().unwrap_or_default().to_owned();
    (get("kind"), get("text"))
}

fn select(s: &mut Session, path: NodeId, tag: u64, indices: &[u64]) {
    let pairs = indices
        .iter()
        .map(|&i| (path, AnchorId::new(tag, i)))
        .collect();
    s.node.select_nodes(pairs);
}

fn snapshot(s: &Session, path: NodeId) -> PathSnapshot {
    s.document.path(path).unwrap()
}

#[test]
fn copy_then_paste_adds_the_run_to_the_path_and_selects_it() {
    let d = Document::new(1);
    let path = square(&d, 1, 0.0);
    let mut s = node_session(&d, path);
    let before = snapshot(&s, path);
    select(&mut s, path, 1, &[0, 1]);
    assert_eq!(chord(&mut s, "c"), KeyOutcome::CopiedMarker);
    assert_eq!(notice(&mut s), ("status".to_owned(), String::new()));
    let steps = s.history_len();
    assert!(paste(&mut s, false));
    let after = snapshot(&s, path);
    assert_eq!(
        after.anchors, before.anchors,
        "the 4 old nodes are unchanged"
    );
    assert_eq!(after.closed, before.closed);
    assert_eq!(after.extra_subpaths.len(), 1);
    let pasted = &after.extra_subpaths[0];
    assert!(!pasted.closed);
    assert_eq!(
        pasted.anchors.iter().map(|a| a.point).collect::<Vec<_>>(),
        vec![pt(0.0, 0.0), pt(100.0, 0.0)],
        "at the copied position"
    );
    assert!(
        pasted
            .anchors
            .iter()
            .all(|a| before.anchors.iter().all(|b| a.id != b.id))
    );
    let selected: Vec<AnchorId> = s.node.selection().nodes();
    assert_eq!(
        selected,
        pasted.anchors.iter().map(|a| a.id).collect::<Vec<_>>()
    );
    assert_eq!(s.history_len(), steps + 1, "one step");
    // Undo takes the pasted nodes away in one step and brings the earlier node selection back.
    s.undo();
    assert_eq!(snapshot(&s, path).extra_subpaths.len(), 0);
    assert_eq!(
        s.node.selection().nodes(),
        vec![AnchorId::new(1, 0), AnchorId::new(1, 1)]
    );
    s.redo();
    assert_eq!(snapshot(&s, path).extra_subpaths.len(), 1);
}

#[test]
fn the_last_copy_wins_between_nodes_and_objects() {
    let d = Document::new(1);
    let path = square(&d, 1, 0.0);
    let rect = d.create_rect(RectBounds {
        origin: pt(300.0, 300.0),
        width: Length::from_mm(20.0),
        height: Length::from_mm(20.0),
    });
    let mut s = node_session(&d, path);
    select(&mut s, path, 1, &[0, 1]);
    chord(&mut s, "c");
    let nodes_marker = s.clipboard_marker();
    // With no node selected, an object selected: Ctrl+C copies the object.
    s.node.clear_selection();
    s.selection.select_single(rect);
    assert_eq!(chord(&mut s, "c"), KeyOutcome::CopiedMarker);
    assert_ne!(
        s.clipboard_marker(),
        nodes_marker,
        "the object copy replaced the nodes"
    );
    let objects = s.document.object_ids().len();
    assert!(paste(&mut s, false));
    assert_eq!(
        s.document.object_ids().len(),
        objects + 1,
        "Ctrl+V pastes the object"
    );
}

#[test]
fn nothing_selected_and_single_nodes_leave_the_clipboard_alone() {
    let d = Document::new(1);
    let path = square(&d, 1, 0.0);
    let mut s = node_session(&d, path);
    select(&mut s, path, 1, &[0, 1]);
    chord(&mut s, "c");
    let held = s.clipboard_marker();
    let _ = notice(&mut s);
    // Two nodes with no neighbour: nothing to copy.
    select(&mut s, path, 1, &[0, 2]);
    assert_eq!(chord(&mut s, "c"), KeyOutcome::CopyRefused);
    assert_eq!(
        notice(&mut s),
        (
            "hint".to_owned(),
            "Select at least two connected nodes.".to_owned()
        )
    );
    assert_eq!(s.clipboard_marker(), held, "the clipboard is as before");
    // Nothing selected at all.
    s.node.clear_selection();
    s.selection.clear();
    assert!(matches!(chord(&mut s, "c"), KeyOutcome::Hint(_)));
    assert_eq!(s.clipboard_marker(), held);
    // On the closed square nodes 3, 0, 1 are neighbours over the closing segment: one run.
    s.selection.select_single(path);
    select(&mut s, path, 1, &[0, 1, 3]);
    assert_eq!(chord(&mut s, "c"), KeyOutcome::CopiedMarker);
    assert_eq!(notice(&mut s), ("status".to_owned(), String::new()));
}

#[test]
fn a_run_and_a_single_node_copy_the_run_and_count_the_single() {
    let d = Document::new(1);
    let anchors: Vec<NewAnchor> = (0_u32..5)
        .map(|i| {
            NewAnchor::corner(
                AnchorId::new(1, u64::from(i)),
                pt(100.0 * f64::from(i), 0.0),
            )
        })
        .collect();
    let path = d.create_path(&anchors, false);
    let mut s = node_session(&d, path);
    select(&mut s, path, 1, &[0, 1, 3]);
    assert_eq!(chord(&mut s, "c"), KeyOutcome::CopiedMarker);
    assert_eq!(
        notice(&mut s),
        (
            "status".to_owned(),
            "1 single node was not copied.".to_owned()
        )
    );
}

#[test]
fn shift_v_and_v_outside_the_node_tool_make_a_new_selected_object() {
    let d = Document::new(1);
    let path = square(&d, 1, 0.0);
    let mut s = node_session(&d, path);
    chord(&mut s, "a");
    assert_eq!(s.node.selection().node_pairs().len(), 4);
    chord(&mut s, "c");
    let steps = s.history_len();
    assert!(paste(&mut s, true));
    assert_eq!(s.history_len(), steps + 1);
    let new = s.selection.ids()[0];
    assert_ne!(new, path);
    let (old, copy) = (snapshot(&s, path), snapshot(&s, new));
    // A whole-path copy pastes as an identical path: same anchors, kinds, handles, direction.
    assert_eq!(copy.closed, old.closed);
    assert_eq!(copy.anchors.len(), 4);
    for (a, b) in old.anchors.iter().zip(&copy.anchors) {
        assert_eq!(
            (a.point, a.handle_in, a.handle_out, a.kind),
            (b.point, b.handle_in, b.handle_out, b.kind)
        );
    }
    assert_eq!(copy.style, Style::default(), "the Pen's default style");
    assert_eq!(
        s.node.selection().node_pairs().len(),
        4,
        "the Node tool edits it, all nodes selected"
    );
    assert!(
        s.node
            .selection()
            .node_pairs()
            .iter()
            .all(|&(p, _)| p == new)
    );
    // Another tool: Ctrl+V is a new object too, and the tool stays.
    s.set_tool(Tool::Select);
    let objects = s.document.object_ids().len();
    assert!(paste(&mut s, false));
    assert_eq!(s.document.object_ids().len(), objects + 1);
    assert_eq!(s.tool, Tool::Select);
}

#[test]
fn with_no_editable_path_ctrl_v_in_the_node_tool_makes_a_new_object() {
    let d = Document::new(1);
    let path = square(&d, 1, 0.0);
    let mut s = node_session(&d, path);
    select(&mut s, path, 1, &[0, 1]);
    chord(&mut s, "c");
    s.node.clear_selection();
    s.selection.clear();
    let objects = s.document.object_ids().len();
    assert!(paste(&mut s, false));
    assert_eq!(s.document.object_ids().len(), objects + 1);
    assert_eq!(
        snapshot(&s, path).extra_subpaths.len(),
        0,
        "the old path is untouched"
    );
}

#[test]
fn a_locked_target_path_is_refused_and_nothing_changes() {
    let d = Document::new(1);
    let path = square(&d, 1, 0.0);
    let mut s = node_session(&d, path);
    select(&mut s, path, 1, &[0, 1]);
    chord(&mut s, "c");
    s.document.set_node_locked(&[path], true).unwrap();
    let version = s.document.version();
    assert!(!paste(&mut s, false));
    assert_eq!(
        notice(&mut s),
        (
            "refusal".to_owned(),
            "The path is locked. Nothing was pasted.".to_owned()
        )
    );
    assert_eq!(s.document.version(), version);
    s.document.set_node_locked(&[path], false).unwrap();
    s.document.set_node_visible(&[path], false).unwrap();
    assert!(!paste(&mut s, false));
    assert_eq!(notice(&mut s).1, "The path is hidden. Nothing was pasted.");
}

#[test]
fn a_node_paste_keeps_the_selection_of_the_pasted_nodes_for_tab() {
    let d = Document::new(1);
    let path = square(&d, 1, 0.0);
    let mut s = node_session(&d, path);
    select(&mut s, path, 1, &[0, 1, 2]);
    chord(&mut s, "c");
    assert!(paste(&mut s, false));
    let pasted: Vec<AnchorId> = snapshot(&s, path).extra_subpaths[0]
        .anchors
        .iter()
        .map(|a| a.id)
        .collect();
    assert_eq!(
        s.node.selection().active().map(|(_, a)| a),
        pasted.last().copied()
    );
    // Tab walks from the last pasted node within its subpath: forward is the end of the open
    // run, backward steps to the node before it.
    assert_eq!(key(&mut s, "Tab", false, false), KeyOutcome::Consumed);
    assert_eq!(key(&mut s, "Tab", false, true), KeyOutcome::NodeStepped);
    assert_eq!(s.node.selection().nodes(), vec![pasted[pasted.len() - 2]]);
}

#[test]
fn a_bar_open_consumes_v_shift_v_and_d_and_copy_still_works() {
    let d = Document::new(1);
    let path = square(&d, 1, 0.0);
    let mut s = node_session(&d, path);
    select(&mut s, path, 1, &[0, 1]);
    chord(&mut s, "c");
    let _ = notice(&mut s);
    chord(&mut s, "a");
    assert!(s.simplify_open());
    let version = s.document.version();
    for (k, shift) in [("v", false), ("v", true), ("d", false)] {
        assert_eq!(
            key(&mut s, k, true, shift),
            KeyOutcome::Consumed,
            "{k} {shift}"
        );
        assert_eq!(s.document.version(), version, "{k} {shift} writes nothing");
        assert!(s.simplify_is_open(), "the bar is still open");
    }
    assert!(!s.paste_held() || s.document.version() == version);
    assert_eq!(
        chord(&mut s, "c"),
        KeyOutcome::CopiedMarker,
        "Ctrl+C copies the selected nodes"
    );
}

#[test]
fn ctrl_d_in_the_node_tool_duplicates_the_object_and_drops_the_node_selection() {
    let d = Document::new(1);
    let path = square(&d, 1, 0.0);
    let mut s = node_session(&d, path);
    select(&mut s, path, 1, &[0, 1]);
    let objects = s.document.object_ids().len();
    assert_eq!(chord(&mut s, "d"), KeyOutcome::Duplicated);
    assert_eq!(
        s.document.object_ids().len(),
        objects + 1,
        "the object, never nodes"
    );
    assert_eq!(snapshot(&s, path).anchors.len(), 4);
    assert_eq!(s.node.selection().node_pairs(), &[]);
    assert_ne!(s.selection.ids()[0], path, "the copy is selected");
}

#[test]
fn nodes_of_a_path_with_a_handle_keep_it_as_an_offset_when_pasted() {
    let d = Document::new(1);
    let id = d.create_path(
        &[
            NewAnchor {
                id: AnchorId::new(1, 0),
                point: pt(10.0, 10.0),
                handle_in: Vec2::ZERO,
                handle_out: Vec2::new(5.0, 5.0),
                kind: AnchorKind::Corner,
            },
            NewAnchor::corner(AnchorId::new(1, 1), pt(60.0, 10.0)),
        ],
        false,
    );
    let mut s = node_session(&d, id);
    chord(&mut s, "a");
    chord(&mut s, "c");
    assert!(paste(&mut s, true));
    let copy = snapshot(&s, s.selection.ids()[0]);
    assert_eq!(
        copy.anchors[0].handle_in,
        Vec2::ZERO,
        "a retracted handle stays retracted"
    );
    assert_eq!(copy.anchors[0].handle_out, Vec2::new(5.0, 5.0));
}

#[test]
fn the_0172_fields_work_on_pasted_nodes_and_undo_restores_the_node_selection() {
    let d = Document::new(1);
    let path = square(&d, 1, 0.0);
    let mut s = node_session(&d, path);
    select(&mut s, path, 1, &[0, 1]);
    chord(&mut s, "c");
    assert!(paste(&mut s, false));
    let state = s.node_position_state();
    assert!(state.enabled);
    assert_eq!(state.count, 2, "X and Y show the pasted nodes' centre");
    assert_eq!(s.node_position_set("x", "80"), "committed");
    let after = snapshot(&s, path);
    assert_eq!(after.anchors[0].point, pt(0.0, 0.0), "the old nodes stay");
    assert_eq!(after.extra_subpaths[0].anchors[0].point, pt(30.0, 0.0));
    s.undo();
    s.undo();
    assert_eq!(snapshot(&s, path).extra_subpaths.len(), 0);
    assert_eq!(
        s.node.selection().nodes(),
        vec![AnchorId::new(1, 0), AnchorId::new(1, 1)]
    );
}

#[test]
fn shift_v_into_a_locked_layer_is_refused() {
    let d = Document::new(1);
    let path = square(&d, 1, 0.0);
    let layer = d.new_layer(None);
    d.move_nodes(&curvyo_document_core::MovePlan {
        nodes: vec![path],
        target: curvyo_document_core::MoveTarget::FrontOf(Some(layer)),
    })
    .unwrap();
    d.rename_node(layer, "Cut").unwrap();
    let mut s = node_session(&d, path);
    chord(&mut s, "a");
    chord(&mut s, "c");
    let _ = notice(&mut s);
    s.document.set_node_locked(&[layer], true).unwrap();
    let version = s.document.version();
    assert!(!paste(&mut s, true));
    assert_eq!(
        notice(&mut s).1,
        "The layer Cut is locked. Nothing was pasted."
    );
    assert_eq!(s.document.version(), version);
}

#[test]
fn the_clipboard_says_whether_it_holds_nodes() {
    // The canvas menu shows Paste as new object only while nodes are held (`0178` criterion 5).
    let d = Document::new(1);
    let path = square(&d, 1, 0.0);
    let mut s = node_session(&d, path);
    assert!(!s.clipboard_holds_nodes(), "empty");
    select(&mut s, path, 1, &[0, 1]);
    assert_eq!(chord(&mut s, "c"), KeyOutcome::CopiedMarker);
    assert!(s.clipboard_holds_nodes(), "nodes held");
    s.node.select_nodes(Vec::new());
    assert_eq!(chord(&mut s, "c"), KeyOutcome::CopiedMarker);
    assert!(!s.clipboard_holds_nodes(), "the object copy replaced it");
}
