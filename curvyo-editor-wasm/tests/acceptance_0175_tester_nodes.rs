//! Independent tester acceptance tests for `specs/0175-editing-basics/` slices 3 and 4 (criteria
//! 23 to 25, 28 and 29 to 40): the Node tool's lasso and the copy and paste of nodes. Written
//! from the specification and the public `Session` API before the implementation was read.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines,
    missing_docs
)]
#![allow(
    unused_variables,
    unused_must_use,
    clippy::many_single_char_names,
    clippy::fn_params_excessive_bools,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]
#![allow(clippy::float_cmp, clippy::doc_markdown, clippy::similar_names)]

use std::collections::HashSet;

use curvyo_document_core::{
    AnchorId, AnchorKind, CurveKind, Document, NewAnchor, NodeId, Point, Vec2, pack, unpack,
};
use curvyo_editor_wasm::{KeyInput, KeyOutcome, Session, Tool};

type M = (bool, bool, bool);
const NONE: M = (false, false, false);
const SHIFT: M = (true, false, false);
const CTRL: M = (false, true, false);
const ALT: M = (false, false, true);
const SHIFT_CTRL: M = (true, true, false);

fn peer(id: AnchorId) -> u64 {
    let p = (id.as_u128() >> 64) as u64;
    assert_eq!(id, AnchorId::new(p, id.as_u128() as u64), "peer decode");
    p
}

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn na(tag: u64, i: u64, x: f64, y: f64) -> NewAnchor {
    NewAnchor::corner(AnchorId::new(tag, i), pt(x, y))
}

fn open(d: &Document) -> Session {
    let mut s = Session::open(2, &pack(d, "0.1.0").unwrap()).unwrap();
    s.resize_viewport(1400.0, 1000.0);
    s.set_tool(Tool::Node);
    s
}

fn doc_of(s: &Session) -> Document {
    unpack(99, &s.pack("0.1.0").unwrap()).unwrap()
}

fn hold(s: &mut Session, at: Point, m: M) {
    s.modifiers_changed(m.0, m.1, m.2);
    s.pointer_hover(at, m.0, m.1);
}

fn gesture(s: &mut Session, verts: &[Point], press: M, release: M, escape_midway: bool) {
    hold(s, verts[0], press);
    s.pointer_down(verts[0], press.0);
    for (i, v) in verts.iter().enumerate().skip(1) {
        hold(s, *v, release);
        if escape_midway && i == verts.len() / 2 {
            s.key_down(KeyInput {
                key: "Escape",
                ..KeyInput::default()
            });
        }
    }
    let last = *verts.last().unwrap();
    s.pointer_up(last, release.0, release.1);
    hold(s, last, NONE);
}

fn marquee(s: &mut Session, a: (f64, f64), b: (f64, f64), m: M) {
    gesture(s, &[pt(a.0, a.1), pt(b.0, b.1)], m, m, false);
}

fn key(s: &mut Session, k: &str, ctrl: bool, shift: bool) -> KeyOutcome {
    s.key_down(KeyInput {
        key: k,
        ctrl,
        shift,
        ..KeyInput::default()
    })
}

fn count(s: &Session) -> usize {
    s.node_toolbar_state().selected_nodes
}

fn all_anchor_ids(d: &Document) -> HashSet<AnchorId> {
    d.object_ids()
        .into_iter()
        .filter_map(|id| d.path(id))
        .flat_map(|p| p.all_anchors().map(|a| a.id).collect::<Vec<_>>())
        .collect()
}

/// Which anchors are selected, read by deleting them (destructive: call last).
fn selected_ids(s: &mut Session) -> HashSet<AnchorId> {
    let before = all_anchor_ids(&doc_of(s));
    key(s, "Delete", false, false);
    let after = all_anchor_ids(&doc_of(s));
    before.difference(&after).copied().collect()
}

fn notice(s: &mut Session) -> String {
    let t = s.take_clipboard_notice();
    if t.is_empty() {
        return String::new();
    }
    let v: serde_json::Value = serde_json::from_str(&t).unwrap();
    v["text"].as_str().unwrap_or_default().to_owned()
}

fn last_step_is(s: &mut Session, name: &str) -> bool {
    s.history_rows_json(0, 1).contains(name)
}

// ---- the lasso (criteria 23 to 25, 28) -----------------------------------------------------------

/// Path L: Na (150,200) Nx (250,200) Nb (250,120) Nc (250,280) Nfar (400,200); path M: Ne
/// (200,200) and Mfar (400,400). The C-shaped lasso below has a notch around Nx, and Ne lies on
/// the notch's left edge.
fn lasso_doc() -> Document {
    let d = Document::new(1);
    d.create_path(
        &[
            na(10, 0, 150., 200.),
            na(10, 1, 250., 200.),
            na(10, 2, 250., 120.),
            na(10, 3, 250., 280.),
            na(10, 4, 400., 200.),
        ],
        false,
    );
    d.create_path(
        &[
            na(11, 0, 200., 200.),
            na(11, 1, 400., 400.),
            na(11, 2, 450., 450.),
        ],
        false,
    );
    d
}

fn c_shape() -> Vec<Point> {
    vec![
        pt(100., 100.),
        pt(300., 100.),
        pt(300., 180.),
        pt(200., 180.),
        pt(200., 220.),
        pt(300., 220.),
        pt(300., 300.),
        pt(100., 300.),
    ]
}

fn ids(list: &[(u64, u64)]) -> HashSet<AnchorId> {
    list.iter().map(|&(p, i)| AnchorId::new(p, i)).collect()
}

#[test]
fn acceptance_0175_tester_lasso_inside_rule_on_a_concave_polygon_edge_counts_and_writes_no_step() {
    let mut s = open(&lasso_doc());
    let steps = s.undo_len();
    gesture(&mut s, &c_shape(), ALT, ALT, false);
    assert_eq!(
        count(&s),
        4,
        "Na, Nb, Nc and the node on the edge; not the notch node"
    );
    assert_eq!(s.undo_len(), steps, "a selection writes no document step");
    assert_eq!(
        selected_ids(&mut s),
        ids(&[(10, 0), (10, 2), (10, 3), (11, 0)]),
        "Nx in the notch, Nfar and Mfar outside"
    );
}

#[test]
fn acceptance_0175_tester_lasso_combines_with_shift_ctrl_and_ctrl_wins() {
    // Replace drops what was selected before.
    let mut s = open(&lasso_doc());
    marquee(&mut s, (350., 150.), (450., 250.), NONE);
    assert_eq!(count(&s), 1);
    gesture(&mut s, &c_shape(), ALT, ALT, false);
    assert_eq!(count(&s), 4, "replace");
    // Shift adds.
    let mut s = open(&lasso_doc());
    marquee(&mut s, (350., 150.), (450., 250.), NONE);
    gesture(&mut s, &c_shape(), ALT, (true, false, true), false);
    assert_eq!(count(&s), 5, "add: the earlier node and the four");
    // Ctrl removes exactly the enclosed ones.
    for release in [(false, true, true), (true, true, true)] {
        let mut s = open(&lasso_doc());
        key(&mut s, "a", true, false);
        assert_eq!(count(&s), 8);
        gesture(&mut s, &c_shape(), ALT, release, false);
        assert_eq!(count(&s), 4, "remove (Ctrl wins over Shift): {release:?}");
    }
    let _ = (SHIFT, CTRL, SHIFT_CTRL);
}

#[test]
fn acceptance_0175_tester_an_empty_lasso_keeps_or_clears_and_escape_restores_the_selection() {
    let around_nothing = [pt(500., 500.), pt(560., 500.), pt(560., 560.)];
    let mut s = open(&lasso_doc());
    marquee(&mut s, (350., 150.), (450., 250.), NONE);
    gesture(&mut s, &around_nothing, ALT, (true, false, true), false);
    assert_eq!(count(&s), 1, "Add of nothing keeps the selection");
    gesture(&mut s, &around_nothing, ALT, (false, true, true), false);
    assert_eq!(count(&s), 1, "Remove of nothing keeps the selection");
    gesture(&mut s, &around_nothing, ALT, ALT, false);
    assert_eq!(count(&s), 0, "Replace of nothing is empty");
    // Escape mid-gesture leaves the selection as it was before the press.
    marquee(&mut s, (350., 150.), (450., 250.), NONE);
    gesture(&mut s, &c_shape(), ALT, ALT, true);
    assert_eq!(count(&s), 1, "Escape cancelled the lasso");
}

#[test]
fn acceptance_0175_tester_alt_after_the_press_is_a_rectangle_and_alt_on_a_node_is_no_lasso() {
    let mut s = open(&lasso_doc());
    hold(&mut s, pt(100., 100.), NONE);
    s.pointer_down(pt(100., 100.), false);
    hold(&mut s, pt(200., 200.), ALT);
    hold(&mut s, pt(300., 300.), ALT);
    s.pointer_up(pt(300., 300.), false, false);
    hold(&mut s, pt(300., 300.), NONE);
    assert_eq!(
        count(&s),
        5,
        "the rectangle (100,100)-(300,300) takes Nx too"
    );
    // Alt on a node: the node is pressed as usual.
    let mut s = open(&lasso_doc());
    hold(&mut s, pt(150., 200.), ALT);
    s.pointer_down(pt(150., 200.), false);
    s.pointer_up(pt(150., 200.), false, false);
    hold(&mut s, pt(150., 200.), NONE);
    assert_eq!(
        selected_ids(&mut s),
        ids(&[(10, 0)]),
        "only the pressed node"
    );
}

// ---- copy and paste of nodes (criteria 29 to 40) ------------------------------------------------------

/// A: open, five nodes with handles and kinds; B: closed square; C: open, three nodes.
fn paste_doc() -> Document {
    let d = Document::new(1);
    let mut a0 = na(1, 0, 100., 100.);
    a0.handle_out = Vec2::new(15.0, -15.0);
    let mut a1 = na(1, 1, 200., 100.);
    a1.kind = AnchorKind::Symmetric;
    a1.handle_in = Vec2::new(-20.0, 0.0);
    a1.handle_out = Vec2::new(20.0, 0.0);
    let mut a2 = na(1, 2, 300., 100.);
    a2.kind = AnchorKind::Asymmetric;
    a2.handle_in = Vec2::new(-10.0, 10.0);
    a2.handle_out = Vec2::new(30.0, 0.0);
    d.create_path(
        &[a0, a1, a2, na(1, 3, 400., 100.), na(1, 4, 500., 100.)],
        false,
    );
    d.create_path(
        &[
            na(3, 0, 100., 300.),
            na(3, 1, 200., 300.),
            na(3, 2, 200., 400.),
            na(3, 3, 100., 400.),
        ],
        true,
    );
    d.create_path(
        &[
            na(5, 0, 100., 600.),
            na(5, 1, 200., 600.),
            na(5, 2, 300., 600.),
        ],
        false,
    );
    d
}

fn path_with(d: &Document, tag: u64) -> (NodeId, curvyo_document_core::PathSnapshot) {
    d.object_ids()
        .into_iter()
        .filter_map(|id| d.path(id).map(|p| (id, p)))
        .find(|(_, p)| p.all_anchors().any(|a| peer(a.id) == tag))
        .unwrap()
}

#[test]
fn acceptance_0175_tester_node_paste_into_the_object_keeps_handles_kinds_and_position_in_one_step()
{
    let mut s = open(&paste_doc());
    marquee(&mut s, (150., 50.), (450., 150.), NONE);
    assert_eq!(count(&s), 3);
    assert_eq!(key(&mut s, "c", true, false), KeyOutcome::CopiedMarker);
    let before = path_with(&doc_of(&s), 1).1;
    let steps = s.undo_len();
    assert_eq!(key(&mut s, "v", true, false), KeyOutcome::PasteArmed);
    assert!(s.paste_held());
    assert_eq!(s.undo_len(), steps + 1);
    assert!(
        last_step_is(&mut s, "Paste nodes"),
        "{}",
        s.history_rows_json(0, 2)
    );
    let after = path_with(&doc_of(&s), 1).1;
    assert_eq!(
        format!("{:?}", after.anchors),
        format!("{:?}", before.anchors),
        "old nodes unchanged"
    );
    assert_eq!(after.extra_subpaths.len(), 1);
    let pasted = &after.extra_subpaths[0];
    assert!(!pasted.closed);
    assert_eq!(pasted.anchors.len(), 3);
    for (new, old) in pasted.anchors.iter().zip(&before.anchors[1..4]) {
        assert!(
            (new.point.x - old.point.x).abs() < 0.001 && (new.point.y - old.point.y).abs() < 0.001
        );
        assert_eq!(new.kind, old.kind);
        assert_eq!(new.handle_in, old.handle_in);
        assert_eq!(new.handle_out, old.handle_out);
        assert_ne!(new.id, old.id);
    }
    assert_eq!(count(&s), 3, "the pasted nodes are selected");
    let ids_sel: HashSet<AnchorId> = pasted.anchors.iter().map(|a| a.id).collect();
    // Undo restores the earlier selection in one step.
    s.undo();
    let back = path_with(&doc_of(&s), 1).1;
    assert_eq!(back.extra_subpaths.len(), 0);
    assert_eq!(count(&s), 3, "the earlier node selection is back");
    s.redo();
    assert_eq!(path_with(&doc_of(&s), 1).1.extra_subpaths.len(), 1);
    assert_eq!(selected_ids(&mut s), ids_sel, "exactly the pasted ones");
}

#[test]
fn acceptance_0175_tester_runs_wrap_around_a_closed_path_and_a_full_closed_path_copies_closed() {
    // All four nodes of the square: a closed subpath, as a new object.
    let mut s = open(&paste_doc());
    marquee(&mut s, (50., 250.), (250., 450.), NONE);
    assert_eq!(count(&s), 4);
    key(&mut s, "c", true, false);
    let objects = doc_of(&s).object_ids().len();
    assert_eq!(key(&mut s, "v", true, true), KeyOutcome::PasteArmed);
    assert!(s.paste_held());
    let d = doc_of(&s);
    assert_eq!(d.object_ids().len(), objects + 1);
    assert_eq!(s.selected_object_count(), 1, "the new object is selected");
    let square = path_with(&d, 3).1;
    let new = d
        .object_ids()
        .into_iter()
        .filter_map(|id| d.path(id))
        .find(|p| {
            p.all_anchors()
                .all(|a| peer(a.id) != 1 && peer(a.id) != 3 && peer(a.id) != 5)
        })
        .expect("a new path");
    assert!(new.closed, "closed flag copied");
    assert_eq!(
        new.anchors
            .iter()
            .map(|a| (a.point.x, a.point.y))
            .collect::<Vec<_>>(),
        square
            .anchors
            .iter()
            .map(|a| (a.point.x, a.point.y))
            .collect::<Vec<_>>(),
        "same anchors, same order"
    );
    // Three nodes 3, 0, 1: one open run in path order across the closing segment.
    let mut s = open(&paste_doc());
    marquee(&mut s, (90., 390.), (110., 410.), NONE);
    marquee(&mut s, (90., 290.), (110., 310.), SHIFT);
    marquee(&mut s, (190., 290.), (210., 310.), SHIFT);
    assert_eq!(count(&s), 3);
    key(&mut s, "c", true, false);
    key(&mut s, "v", true, true);
    assert!(s.paste_held());
    let d = doc_of(&s);
    let new = d
        .object_ids()
        .into_iter()
        .filter_map(|id| d.path(id))
        .find(|p| {
            p.all_anchors()
                .all(|a| peer(a.id) != 1 && peer(a.id) != 3 && peer(a.id) != 5)
        })
        .expect("a new path");
    assert!(!new.closed);
    assert_eq!(
        new.anchors
            .iter()
            .map(|a| (a.point.x, a.point.y))
            .collect::<Vec<_>>(),
        vec![(100., 400.), (100., 300.), (200., 300.)]
    );
}

#[test]
fn acceptance_0175_tester_separate_runs_single_nodes_and_unconnected_nodes() {
    // Runs 0-1 and 3-4 of A: two subpaths.
    let mut s = open(&paste_doc());
    marquee(&mut s, (50., 50.), (250., 150.), NONE);
    marquee(&mut s, (350., 50.), (550., 150.), SHIFT);
    assert_eq!(count(&s), 4);
    key(&mut s, "c", true, false);
    key(&mut s, "v", true, true);
    assert!(s.paste_held());
    let d = doc_of(&s);
    let multi = d
        .object_ids()
        .into_iter()
        .filter_map(|id| d.path(id))
        .find(|p| {
            !p.extra_subpaths.is_empty()
                && p.all_anchors()
                    .all(|a| peer(a.id) > 5 || peer(a.id) == 0 || peer(a.id) == 99)
        });
    let _ = multi;
    let new_paths: Vec<_> = d
        .object_ids()
        .into_iter()
        .filter_map(|id| d.path(id))
        .filter(|p| p.all_anchors().count() == 4)
        .collect();
    assert!(
        new_paths
            .iter()
            .any(|p| p.extra_subpaths.len() == 1 && p.anchors.len() == 2),
        "two runs of two nodes make one path of two subpaths"
    );
    // A run of two plus one isolated node: the single node is skipped with a notice.
    let mut s = open(&paste_doc());
    marquee(&mut s, (50., 50.), (250., 150.), NONE);
    marquee(&mut s, (390., 50.), (410., 150.), SHIFT);
    assert_eq!(count(&s), 3);
    key(&mut s, "c", true, false);
    let t = notice(&mut s);
    assert!(t.contains("single node") && t.contains("not copied"), "{t}");
    key(&mut s, "v", true, true);
    assert!(s.paste_held());
    // Only unconnected nodes: nothing is copied, the clipboard stays as before.
    let mut s = open(&paste_doc());
    marquee(&mut s, (50., 50.), (150., 150.), NONE);
    marquee(&mut s, (250., 50.), (350., 150.), SHIFT);
    assert_eq!(count(&s), 2);
    s.set_copy_marker("curvyo-copy:1234567890abcdef");
    key(&mut s, "c", true, false);
    assert_eq!(notice(&mut s), "Select at least two connected nodes.");
    assert_eq!(
        s.clipboard_marker(),
        "",
        "the clipboard is as before (empty)"
    );
    assert!(!s.paste_held());
}

#[test]
fn acceptance_0175_tester_which_key_copies_what_and_where_nodes_paste() {
    // Nothing selected: the hint, the clipboard as it was.
    let mut s = open(&paste_doc());
    assert_eq!(
        key(&mut s, "c", true, false),
        KeyOutcome::Hint(curvyo_editor_wasm::KeyHint::NothingSelected)
    );
    // Nodes copied, then an object copy: the last copy wins.
    marquee(&mut s, (150., 50.), (450., 150.), NONE);
    key(&mut s, "c", true, false);
    let nodes_marker = s.clipboard_marker();
    s.set_tool(Tool::Select);
    key(&mut s, "a", true, false);
    key(&mut s, "c", true, false);
    assert_ne!(
        s.clipboard_marker(),
        nodes_marker,
        "the object copy replaced the node copy"
    );
    let n0 = doc_of(&s).object_ids().len();
    key(&mut s, "v", true, false);
    assert!(s.paste_held());
    assert_eq!(
        doc_of(&s).object_ids().len(),
        n0 * 2,
        "Ctrl+V pastes the objects"
    );
    // Ctrl+Shift+V with objects held acts as Ctrl+V.
    key(&mut s, "v", true, true);
    assert!(s.paste_held());
    assert_eq!(
        doc_of(&s).object_ids().len(),
        n0 * 3,
        "Ctrl+Shift+V of objects acts as Ctrl+V"
    );
    // Nodes held and the Select tool: Ctrl+V is a new object, the tool does not change.
    let mut s = open(&paste_doc());
    marquee(&mut s, (150., 50.), (450., 150.), NONE);
    key(&mut s, "c", true, false);
    s.set_tool(Tool::Select);
    key(&mut s, "Escape", false, false);
    let n = doc_of(&s).object_ids().len();
    key(&mut s, "v", true, false);
    assert!(s.paste_held());
    assert_eq!(doc_of(&s).object_ids().len(), n + 1);
    assert_eq!(s.tool(), Tool::Select);
    // Nodes held, the Node tool, nothing selected: a new object as well.
    let mut s = open(&paste_doc());
    marquee(&mut s, (150., 50.), (450., 150.), NONE);
    key(&mut s, "c", true, false);
    marquee(&mut s, (800., 800.), (850., 850.), NONE);
    assert_eq!(count(&s), 0);
    assert_eq!(s.selected_object_count(), 0);
    assert_eq!(s.tool(), Tool::Node);
    let n = doc_of(&s).object_ids().len();
    key(&mut s, "v", true, false);
    assert!(s.paste_held());
    assert_eq!(doc_of(&s).object_ids().len(), n + 1);
    assert_eq!(s.tool(), Tool::Node);
}

#[test]
fn acceptance_0175_tester_new_object_has_the_pens_style() {
    let d = paste_doc();
    let mut s = open(&d);
    // The Pen draws a path; its style is the Pen default.
    s.set_tool(Tool::Pen);
    for p in [pt(700., 700.), pt(760., 700.), pt(730., 760.)] {
        s.pointer_hover(p, false, false);
        s.pointer_down(p, false);
        s.pointer_up(p, false, false);
    }
    key(&mut s, "Enter", false, false);
    let drawn = doc_of(&s);
    let pen_path = drawn
        .object_ids()
        .into_iter()
        .filter_map(|id| drawn.path(id))
        .find(|p| p.all_anchors().any(|a| (a.point.x - 700.0).abs() < 0.01))
        .expect("the Pen path");
    s.set_tool(Tool::Node);
    marquee(&mut s, (150., 50.), (450., 150.), NONE);
    key(&mut s, "c", true, false);
    key(&mut s, "v", true, true);
    let pasted = s.paste_held();
    assert!(pasted, "{}", notice(&mut s));
    let d = doc_of(&s);
    let new = d
        .object_ids()
        .into_iter()
        .filter_map(|id| d.path(id))
        .find(|p| {
            p.all_anchors().all(|a| {
                peer(a.id) != 1
                    && peer(a.id) != 3
                    && peer(a.id) != 5
                    && a.id != pen_path.anchors[0].id
            })
        })
        .expect("the new path");
    assert_eq!(
        format!("{:?}", new.style),
        format!("{:?}", pen_path.style),
        "the Pen's default style"
    );
}

#[test]
fn acceptance_0175_tester_spiro_and_b_spline_nodes_are_not_copied_with_a_notice() {
    let d = paste_doc();
    let spiro = d.create_path(
        &[
            na(6, 0, 100., 800.),
            na(6, 1, 200., 800.),
            na(6, 2, 300., 800.),
        ],
        false,
    );
    d.set_curve_kind(spiro, CurveKind::Spiro).unwrap();
    let bs = d.create_path(
        &[
            na(7, 0, 100., 900.),
            na(7, 1, 200., 900.),
            na(7, 2, 300., 900.),
        ],
        false,
    );
    d.set_curve_kind(bs, CurveKind::BSpline).unwrap();
    // The Spiro and B-spline paths alone: their control points select, but none is copied.
    let mut s = open(&d);
    marquee(&mut s, (50., 750.), (350., 950.), NONE);
    assert!(count(&s) > 0);
    let o = key(&mut s, "c", true, false);
    let t = notice(&mut s);
    assert_eq!(s.clipboard_marker(), "", "nothing was copied ({o:?})");
    assert!(t.contains("Spiro"), "a notice says why: {t:?}");
    key(&mut s, "a", true, false);
    assert_eq!(key(&mut s, "c", true, false), KeyOutcome::CopiedMarker);
    let t = notice(&mut s);
    assert!(
        t.contains("Nodes of Spiro, B-spline and width paths were not copied."),
        "{t:?}"
    );
    key(&mut s, "v", true, true);
    assert!(s.paste_held());
    let d = doc_of(&s);
    let new_paths: Vec<_> = d
        .object_ids()
        .into_iter()
        .filter_map(|id| d.path(id))
        .filter(|p| {
            p.all_anchors()
                .all(|a| ![1, 3, 5, 6, 7].contains(&peer(a.id)))
        })
        .collect();
    assert_eq!(new_paths.len(), 1);
    assert_eq!(new_paths[0].curve_kind, CurveKind::Bezier);
}

#[test]
fn acceptance_0175_tester_ctrl_d_in_the_node_tool_duplicates_objects_never_nodes() {
    let d = Document::new(1);
    d.create_path(
        &[
            na(1, 0, 100., 100.),
            na(1, 1, 200., 100.),
            na(1, 2, 200., 200.),
        ],
        false,
    );
    let mut s = Session::open(2, &pack(&d, "0.1.0").unwrap()).unwrap();
    s.resize_viewport(1400.0, 1000.0);
    s.set_tool(Tool::Select);
    key(&mut s, "a", true, false);
    s.set_tool(Tool::Node);
    marquee(&mut s, (50., 50.), (250., 150.), NONE);
    assert_eq!(count(&s), 2);
    let steps = s.undo_len();
    assert_eq!(key(&mut s, "d", true, false), KeyOutcome::Duplicated);
    assert_eq!(s.undo_len(), steps + 1);
    let after = doc_of(&s);
    assert_eq!(after.object_ids().len(), 2, "the object was duplicated");
    assert!(
        after
            .object_ids()
            .into_iter()
            .all(|id| after.path(id).unwrap().anchors.len() == 3)
    );
    assert_eq!(s.selected_object_count(), 1, "the copy is selected");
    assert_eq!(count(&s), 0, "the node selection is dropped");
}

// ---- criterion 37: a 0172 bar open --------------------------------------------------------------------------------------

#[test]
fn acceptance_0175_tester_paste_and_duplicate_are_consumed_with_a_simplify_bar_open_copy_still_works()
 {
    let d = Document::new(1);
    let anchors: Vec<NewAnchor> = (0..300)
        .map(|k| {
            na(
                1,
                k,
                10.0 + k as f64 * 0.3,
                20.0 + 4.0 * libm::sin(k as f64 * 0.05),
            )
        })
        .collect();
    d.create_path(&anchors, false);
    d.create_path(&[na(2, 0, 10., 100.), na(2, 1, 60., 100.)], false);
    let mut s = Session::open(2, &pack(&d, "0.1.0").unwrap()).unwrap();
    s.resize_viewport(1200.0, 800.0);
    s.set_tool(Tool::Select);
    key(&mut s, "a", true, false);
    assert_eq!(key(&mut s, "c", true, false), KeyOutcome::CopiedMarker);
    assert!(s.simplify_open());
    let steps = s.undo_len();
    let before = s.pack("0.1.0").unwrap();
    for (k, shift) in [("v", false), ("v", true), ("d", false)] {
        let o = key(&mut s, k, true, shift);
        assert!(
            !matches!(o, KeyOutcome::Ignored | KeyOutcome::Duplicated),
            "{k} {shift}: {o:?}"
        );
        if o == KeyOutcome::PasteArmed {
            assert!(!s.paste_held(), "no paste with the bar open");
        }
        assert_eq!(s.undo_len(), steps, "{k} {shift}");
        assert!(
            s.simplify_is_open(),
            "the bar is still open after {k} {shift}"
        );
        assert_eq!(s.pack("0.1.0").unwrap(), before);
    }
    assert_eq!(
        key(&mut s, "c", true, false),
        KeyOutcome::CopiedMarker,
        "Ctrl+C stays allowed"
    );
    assert!(s.simplify_is_open());
}
