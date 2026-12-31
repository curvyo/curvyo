//! Independent tester acceptance tests for `specs/0172-node-edit-overhaul` (axis lock 1 to 8,
//! nudge 10 to 15, reverse 28 to 33, Simplify 34 to 46, Remove small paths 47 to 56, operation
//! bars 59, 77, 78, Smart simplify 61 to 79) at the `Session` level. Written from the
//! specification and the public API before the implementation diff was read.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::float_cmp)]
#![allow(
    clippy::too_many_lines,
    clippy::cast_precision_loss,
    clippy::similar_names,
    clippy::many_single_char_names
)]
#![allow(missing_docs, clippy::doc_markdown, clippy::needless_pass_by_value)]

use std::f64::consts::TAU;

use curvyo_document_core::{
    AnchorId, AnchorKind, Document, NewAnchor, NodeId, PathSnapshot, Point, Vec2, pack, unpack,
};
use curvyo_editor_wasm::{KeyInput, KeyOutcome, Session, Tool};

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn id(peer: u64, n: u64) -> AnchorId {
    AnchorId::new(peer, n)
}

fn corner(peer: u64, n: u64, x: f64, y: f64) -> NewAnchor {
    NewAnchor::corner(id(peer, n), pt(x, y))
}

fn open_session(d: &Document, tool: Tool) -> Session {
    let mut s = Session::open(2, &pack(d, "0.1.0").unwrap()).unwrap();
    s.resize_viewport(1600.0, 1000.0);
    s.set_tool(tool);
    s
}

fn reread(s: &Session) -> Document {
    unpack(99, &s.pack("0.1.0").unwrap()).unwrap()
}

fn path_at(s: &Session, index: usize) -> PathSnapshot {
    let d = reread(s);
    d.path(d.object_ids()[index]).expect("a path")
}

fn first_path(s: &Session) -> PathSnapshot {
    path_at(s, 0)
}

fn press(s: &mut Session, p: Point, shift: bool) {
    s.pointer_hover(p, shift, false);
    s.pointer_down(p, shift);
}

fn mv(s: &mut Session, p: Point, shift: bool) {
    s.pointer_hover(p, shift, false);
}

fn release(s: &mut Session, p: Point, shift: bool) {
    s.pointer_up(p, shift, false);
}

fn click(s: &mut Session, p: Point) {
    press(s, p, false);
    release(s, p, false);
}

fn key(k: &str) -> KeyInput<'_> {
    KeyInput {
        key: k,
        ..KeyInput::default()
    }
}

fn ctrl_a(s: &mut Session) {
    assert_eq!(
        s.key_down(KeyInput {
            key: "a",
            ctrl: true,
            ..KeyInput::default()
        }),
        KeyOutcome::SelectedAll
    );
}

fn near(a: Point, x: f64, y: f64) -> bool {
    (a.x - x).abs() < 1e-6 && (a.y - y).abs() < 1e-6
}

fn assert_pt(label: &str, a: Point, x: f64, y: f64) {
    assert!(
        near(a, x, y),
        "{label}: got ({}, {}), want ({x}, {y})",
        a.x,
        a.y
    );
}

fn assert_vec(label: &str, a: Vec2, x: f64, y: f64) {
    assert!(
        (a.x - x).abs() < 1e-6 && (a.y - y).abs() < 1e-6,
        "{label}: got ({}, {}), want ({x}, {y})",
        a.x,
        a.y
    );
}

/// A node at (50, 50) with a handle out, two more nodes far away.
fn drag_doc() -> Document {
    let d = Document::new(1);
    let _ = d.create_path(
        &[
            NewAnchor {
                id: id(1, 0),
                point: pt(50.0, 50.0),
                handle_in: Vec2::ZERO,
                handle_out: Vec2::new(10.0, 5.0),
                kind: AnchorKind::Corner,
            },
            corner(1, 1, 250.0, 50.0),
            corner(1, 2, 250.0, 250.0),
        ],
        false,
    );
    d
}

// ---------------------------------------------------------------------------------------------
// 1 to 3, 7: axis lock on a node drag
// ---------------------------------------------------------------------------------------------

#[test]
fn ac1_spec_test_80_53_then_82_90_with_shift_chooses_the_axis_on_every_move() {
    let mut s = open_session(&drag_doc(), Tool::Node);
    press(&mut s, pt(50.0, 50.0), false);
    mv(&mut s, pt(80.0, 53.0), true);
    mv(&mut s, pt(82.0, 90.0), true);
    release(&mut s, pt(82.0, 90.0), true);
    let p = first_path(&s);
    assert_pt("node", p.anchors[0].point, 50.0, 90.0);
    assert_vec(
        "handle offset kept (criterion 2)",
        p.anchors[0].handle_out,
        10.0,
        5.0,
    );
    assert_pt("other nodes stay", p.anchors[1].point, 250.0, 50.0);
    assert_pt("other nodes stay", p.anchors[2].point, 250.0, 250.0);
}

#[test]
fn ac1_horizontal_result_and_one_commit() {
    let mut s = open_session(&drag_doc(), Tool::Node);
    let steps = s.undo_len();
    press(&mut s, pt(50.0, 50.0), false);
    mv(&mut s, pt(80.0, 53.0), true);
    release(&mut s, pt(80.0, 53.0), true);
    assert_pt("node", first_path(&s).anchors[0].point, 80.0, 50.0);
    assert_eq!(s.undo_len(), steps + 1, "criterion 7: one commit");
}

#[test]
fn ac1_tie_with_no_previous_axis_is_horizontal() {
    let mut s = open_session(&drag_doc(), Tool::Node);
    press(&mut s, pt(50.0, 50.0), false);
    mv(&mut s, pt(70.0, 70.0), true);
    release(&mut s, pt(70.0, 70.0), true);
    assert_pt("tie", first_path(&s).anchors[0].point, 70.0, 50.0);
}

#[test]
fn ac1_tie_keeps_the_previous_axis() {
    let mut s = open_session(&drag_doc(), Tool::Node);
    press(&mut s, pt(50.0, 50.0), false);
    mv(&mut s, pt(52.0, 90.0), true); // vertical
    mv(&mut s, pt(90.0, 90.0), true); // dx = dy = 40: the previous axis (vertical) stays
    release(&mut s, pt(90.0, 90.0), true);
    assert_pt(
        "tie after vertical",
        first_path(&s).anchors[0].point,
        50.0,
        90.0,
    );

    let mut s = open_session(&drag_doc(), Tool::Node);
    press(&mut s, pt(50.0, 50.0), false);
    mv(&mut s, pt(90.0, 52.0), true); // horizontal
    mv(&mut s, pt(90.0, 90.0), true); // tie: horizontal stays
    release(&mut s, pt(90.0, 90.0), true);
    assert_pt(
        "tie after horizontal",
        first_path(&s).anchors[0].point,
        90.0,
        50.0,
    );
}

#[test]
fn ac3_shift_released_mid_drag_unlocks_on_the_next_move() {
    let mut s = open_session(&drag_doc(), Tool::Node);
    press(&mut s, pt(50.0, 50.0), false);
    mv(&mut s, pt(80.0, 53.0), true);
    mv(&mut s, pt(80.0, 53.0), false);
    release(&mut s, pt(80.0, 53.0), false);
    assert_pt("unlocked", first_path(&s).anchors[0].point, 80.0, 53.0);
}

#[test]
fn ac3_shift_at_the_press_alone_does_not_lock() {
    // Shift on the press adds to the selection (0002 criterion 10); moves without Shift are free.
    let mut s = open_session(&drag_doc(), Tool::Node);
    press(&mut s, pt(50.0, 50.0), true);
    mv(&mut s, pt(80.0, 53.0), false);
    release(&mut s, pt(80.0, 53.0), false);
    assert_pt("free move", first_path(&s).anchors[0].point, 80.0, 53.0);
}

#[test]
fn ac7_escape_cancels_and_a_net_zero_lock_drag_writes_nothing() {
    let mut s = open_session(&drag_doc(), Tool::Node);
    let steps = s.undo_len();
    press(&mut s, pt(50.0, 50.0), false);
    mv(&mut s, pt(90.0, 52.0), true);
    s.key_down(key("Escape"));
    release(&mut s, pt(90.0, 52.0), true);
    assert_pt("escape", first_path(&s).anchors[0].point, 50.0, 50.0);
    assert_eq!(s.undo_len(), steps, "Escape writes nothing");

    press(&mut s, pt(50.0, 50.0), false);
    mv(&mut s, pt(90.0, 52.0), true);
    mv(&mut s, pt(50.0, 50.0), true);
    release(&mut s, pt(50.0, 50.0), true);
    assert_eq!(s.undo_len(), steps, "net zero writes nothing");
}

#[test]
fn ac1_every_selected_node_moves_by_the_limited_displacement() {
    let mut s = open_session(&drag_doc(), Tool::Node);
    // Marquee the two far nodes, then drag one of them with Shift.
    press(&mut s, pt(200.0, 20.0), false);
    mv(&mut s, pt(300.0, 280.0), false);
    release(&mut s, pt(300.0, 280.0), false);
    press(&mut s, pt(250.0, 50.0), false);
    mv(&mut s, pt(280.0, 56.0), true);
    release(&mut s, pt(280.0, 56.0), true);
    let p = first_path(&s);
    assert_pt("dragged", p.anchors[1].point, 280.0, 50.0);
    assert_pt("selected companion", p.anchors[2].point, 280.0, 250.0);
    assert_pt("unselected", p.anchors[0].point, 50.0, 50.0);
}

#[test]
fn ac4_handle_drag_with_shift_locks_one_axis_and_the_symmetric_partner_follows() {
    let d = Document::new(1);
    let _ = d.create_path(
        &[
            corner(1, 0, 0.0, 100.0),
            NewAnchor {
                id: id(1, 1),
                point: pt(100.0, 100.0),
                handle_in: Vec2::new(-10.0, -10.0),
                handle_out: Vec2::new(10.0, 10.0),
                kind: AnchorKind::Symmetric,
            },
            corner(1, 2, 200.0, 100.0),
        ],
        false,
    );
    let mut s = open_session(&d, Tool::Node);
    click(&mut s, pt(100.0, 100.0));
    press(&mut s, pt(110.0, 110.0), false);
    mv(&mut s, pt(125.0, 112.0), true);
    release(&mut s, pt(125.0, 112.0), true);
    let p = first_path(&s);
    assert_vec("out", p.anchors[1].handle_out, 25.0, 10.0);
    assert_vec("in", p.anchors[1].handle_in, -25.0, -10.0);
    assert_pt("node stays", p.anchors[1].point, 100.0, 100.0);
}

// ---------------------------------------------------------------------------------------------
// 10 to 15: nudge
// ---------------------------------------------------------------------------------------------

fn nudge_key(k: &str, shift: bool, repeat: bool, t: f64) -> KeyInput<'_> {
    KeyInput {
        key: k,
        shift,
        repeat,
        time_ms: t,
        ..KeyInput::default()
    }
}

fn node_selected_session() -> Session {
    let mut s = open_session(&drag_doc(), Tool::Node);
    click(&mut s, pt(50.0, 50.0));
    assert_eq!(s.node_toolbar_state().selected_nodes, 1);
    s
}

#[test]
fn ac10_arrow_nudges_1_mm_and_shift_10_mm_in_every_direction() {
    let mut s = node_selected_session();
    for (k, shift, dx, dy, t) in [
        ("ArrowRight", false, 1.0, 0.0, 0.0),
        ("ArrowDown", false, 0.0, 1.0, 1000.0),
        ("ArrowLeft", true, -10.0, 0.0, 2000.0),
        ("ArrowUp", true, 0.0, -10.0, 3000.0),
    ] {
        let before = first_path(&s).anchors[0].point;
        let out = s.key_down(nudge_key(k, shift, false, t));
        assert!(matches!(out, KeyOutcome::Nudged { .. }), "{k}: {out:?}");
        let after = first_path(&s).anchors[0].point;
        assert_pt(k, after, before.x + dx, before.y + dy);
        assert_vec(
            "handle offset",
            first_path(&s).anchors[0].handle_out,
            10.0,
            5.0,
        );
        assert_pt("others", first_path(&s).anchors[1].point, 250.0, 50.0);
    }
}

#[test]
fn ac10_ctrl_alt_arrows_and_a_blocked_dom_do_nothing_and_are_not_consumed() {
    let mut s = node_selected_session();
    let steps = s.undo_len();
    for input in [
        KeyInput {
            key: "ArrowRight",
            ctrl: true,
            ..KeyInput::default()
        },
        KeyInput {
            key: "ArrowRight",
            alt: true,
            ..KeyInput::default()
        },
        KeyInput {
            key: "ArrowRight",
            dom_blocked: true,
            ..KeyInput::default()
        },
    ] {
        assert_eq!(s.key_down(input), KeyOutcome::Ignored);
    }
    assert_pt("unchanged", first_path(&s).anchors[0].point, 50.0, 50.0);
    assert_eq!(s.undo_len(), steps);
}

#[test]
fn ac11_a_held_key_is_one_step_and_each_repeat_moves_once_more() {
    let mut s = node_selected_session();
    let steps = s.undo_len();
    let first = s.key_down(nudge_key("ArrowRight", false, false, 0.0));
    assert_eq!(first, KeyOutcome::Nudged { new_run: true });
    for t in [30.0, 60.0, 90.0] {
        assert_eq!(
            s.key_down(nudge_key("ArrowRight", false, true, t)),
            KeyOutcome::Nudged { new_run: false }
        );
    }
    assert_pt("4 mm", first_path(&s).anchors[0].point, 54.0, 50.0);
    assert_eq!(s.undo_len(), steps + 1, "one step for the held key");
    // 15 (Amended): the readout the Select tool's nudge shows.
    let readout = s.nudge_readout().expect("a readout");
    assert!(
        readout.text.contains("4.0") && readout.text.contains("0.0"),
        "{}",
        readout.text
    );
    // A later press is a second step, and Ctrl+Z undoes only it.
    let again = s.key_down(nudge_key("ArrowRight", false, false, 5000.0));
    assert_eq!(again, KeyOutcome::Nudged { new_run: true });
    assert_eq!(s.undo_len(), steps + 2);
    s.undo();
    assert_pt("back to 4 mm", first_path(&s).anchors[0].point, 54.0, 50.0);
}

#[test]
fn ac14_node_tool_with_objects_selected_but_no_node_does_nothing() {
    let mut s = open_session(&drag_doc(), Tool::Select);
    ctrl_a(&mut s);
    s.set_tool(Tool::Node);
    assert_eq!(s.node_toolbar_state().selected_nodes, 0);
    let steps = s.undo_len();
    let out = s.key_down(nudge_key("ArrowRight", false, false, 0.0));
    assert!(!matches!(out, KeyOutcome::Nudged { .. }), "{out:?}");
    assert_pt(
        "object not moved",
        first_path(&s).anchors[0].point,
        50.0,
        50.0,
    );
    assert_eq!(s.undo_len(), steps);
}

#[test]
fn ac14_select_tool_nudge_still_moves_objects() {
    let mut s = open_session(&drag_doc(), Tool::Select);
    ctrl_a(&mut s);
    let out = s.key_down(nudge_key("ArrowRight", false, false, 0.0));
    assert!(matches!(out, KeyOutcome::Nudged { .. }));
    assert_pt("moved", first_path(&s).anchors[0].point, 51.0, 50.0);
}

#[test]
fn ac12_a_selected_segment_alone_does_not_nudge() {
    let mut s = open_session(&drag_doc(), Tool::Node);
    click(&mut s, pt(150.0, 50.0)); // mid of the first segment
    assert_eq!(s.node_toolbar_state().selected_nodes, 0);
    let out = s.key_down(nudge_key("ArrowRight", false, false, 0.0));
    assert!(!matches!(out, KeyOutcome::Nudged { .. }), "{out:?}");
    assert_pt("unchanged", first_path(&s).anchors[0].point, 50.0, 50.0);
}

// ---------------------------------------------------------------------------------------------
// 28 to 33: reverse through the session
// ---------------------------------------------------------------------------------------------

#[test]
fn ac28_reverse_is_enabled_for_a_path_and_one_press_is_one_step() {
    let mut s = open_session(&drag_doc(), Tool::Select);
    assert!(!s.reverse_enabled(), "nothing selected");
    ctrl_a(&mut s);
    assert!(s.reverse_enabled());
    let steps = s.undo_len();
    let out = s.reverse_direction();
    assert_eq!(out.reversed, 1);
    assert_eq!(
        (out.locked, out.hidden, out.not_paths),
        (0, 0, 0),
        "a clean reverse has no notice"
    );
    assert_eq!(s.undo_len(), steps + 1);
    let p = first_path(&s);
    assert_pt("first", p.anchors[0].point, 250.0, 250.0);
    assert_pt("last", p.anchors[2].point, 50.0, 50.0);
    assert_vec(
        "handle swapped to the incoming side",
        p.anchors[2].handle_in,
        10.0,
        5.0,
    );
    s.undo();
    assert_pt("undo", first_path(&s).anchors[0].point, 50.0, 50.0);
}

#[test]
fn ac28_a_rectangle_alone_leaves_reverse_dimmed() {
    let d = Document::new(1);
    let _ = d.create_rect(curvyo_document_core::RectBounds {
        origin: pt(0.0, 0.0),
        width: curvyo_document_core::Length::from_mm(10.0),
        height: curvyo_document_core::Length::from_mm(10.0),
    });
    let mut s = open_session(&d, Tool::Select);
    ctrl_a(&mut s);
    assert!(!s.reverse_enabled());
    assert_eq!(s.reverse_direction().reversed, 0);
}

#[test]
fn ac33_a_locked_path_inside_a_group_is_skipped_and_counted() {
    let d = Document::new(1);
    let a = d.create_path(
        &[
            corner(1, 0, 0.0, 0.0),
            corner(1, 1, 10.0, 0.0),
            corner(1, 2, 10.0, 10.0),
        ],
        false,
    );
    let b = d.create_path(
        &[
            corner(2, 0, 0.0, 50.0),
            corner(2, 1, 10.0, 50.0),
            corner(2, 2, 10.0, 60.0),
        ],
        false,
    );
    d.group_objects(&[a, b]).unwrap();
    d.set_node_locked(&[b], true).unwrap();
    let mut s = open_session(&d, Tool::Select);
    ctrl_a(&mut s);
    let out = s.reverse_direction();
    assert_eq!(out.reversed, 1);
    assert_eq!(out.locked, 1);
    assert_eq!(
        reread(&s).path(b).unwrap().anchors[0].id,
        id(2, 0),
        "locked path untouched"
    );
    assert_eq!(reread(&s).path(a).unwrap().anchors[0].id, id(1, 2));
}

#[test]
fn ac20_direction_view_is_not_a_history_entry() {
    let mut s = open_session(&drag_doc(), Tool::Node);
    let steps = s.undo_len();
    let doc_before = s.pack("0.1.0").unwrap();
    s.set_show_direction(true);
    s.set_show_direction(false);
    assert_eq!(s.undo_len(), steps);
    assert_eq!(
        s.pack("0.1.0").unwrap(),
        doc_before,
        "nothing is written to the file"
    );
}

// ---------------------------------------------------------------------------------------------
// Operation bars: 59, 77, 78
// ---------------------------------------------------------------------------------------------

fn noisy_closed(peer: u64, n: usize, r: f64, amp: f64) -> Vec<NewAnchor> {
    (0..n)
        .map(|i| {
            let a = TAU * i as f64 / n as f64;
            let rr = r + amp * libm::sin(7.0 * a) + amp * 0.5 * libm::cos(13.0 * a + 1.0);
            corner(
                peer,
                i as u64,
                300.0 + rr * libm::cos(a),
                300.0 + rr * libm::sin(a),
            )
        })
        .collect()
}

fn big_doc(n: usize) -> Document {
    let d = Document::new(1);
    let _ = d.create_path(&noisy_closed(1, n, 100.0, 0.2), true);
    d
}

fn run_simplify(s: &mut Session) {
    for _ in 0..100_000 {
        if !s.simplify_state().working {
            return;
        }
        s.simplify_step();
    }
    panic!("simplify never finished");
}

fn run_smart(s: &mut Session) {
    for _ in 0..100_000 {
        if !s.smart_state().working {
            return;
        }
        s.smart_step();
    }
    panic!("smart never finished");
}

#[test]
fn ac34_to_44_simplify_apply_is_one_step_cancel_writes_nothing_and_stays_in_tolerance() {
    let d = big_doc(300);
    let mut s = open_session(&d, Tool::Select);
    ctrl_a(&mut s);
    let original = first_path(&s).anchors;
    let steps = s.undo_len();
    assert!(s.simplify_open());
    s.simplify_set_tolerance(0.2);
    run_simplify(&mut s);
    let state = s.simplify_state();
    assert_eq!(state.nodes_before, 300);
    assert!(state.nodes_after < 300, "{state:?}");
    s.simplify_cancel();
    assert!(!s.simplify_is_open());
    assert_eq!(s.undo_len(), steps, "Cancel writes nothing");

    assert!(s.simplify_open());
    s.simplify_set_tolerance(0.2);
    run_simplify(&mut s);
    let want = s.simplify_state().nodes_after;
    let applied = s.simplify_apply();
    assert!(applied.applied);
    assert_eq!(s.undo_len(), steps + 1, "exactly one commit");
    let p = first_path(&s);
    assert_eq!(p.anchors.len(), want, "the readout is the result");
    assert!(p.closed);
    assert_eq!(
        p.anchors[0].point, original[0].point,
        "first node stays first and in place"
    );
    assert!(p.anchors.len() < 300);
    // Every old node lies within the tolerance of the new curve (one side of criterion 36).
    let new = sample(&p.anchors, true);
    for a in &original {
        let best = new
            .iter()
            .map(|q| libm::hypot(q.0 - a.point.x, q.1 - a.point.y))
            .fold(f64::INFINITY, f64::min);
        assert!(
            best <= 0.2 + 1e-3,
            "old node {best} mm from the new outline"
        );
    }
    s.undo();
    assert_eq!(first_path(&s).anchors.len(), 300);
}

fn sample(anchors: &[NewAnchor], closed: bool) -> Vec<(f64, f64)> {
    let n = anchors.len();
    let segs = if closed { n } else { n - 1 };
    let mut out = Vec::new();
    for i in 0..segs {
        let (a, b) = (&anchors[i], &anchors[(i + 1) % n]);
        let p0 = (a.point.x, a.point.y);
        let p1 = (a.point.x + a.handle_out.x, a.point.y + a.handle_out.y);
        let p2 = (b.point.x + b.handle_in.x, b.point.y + b.handle_in.y);
        let p3 = (b.point.x, b.point.y);
        for j in 0..=400 {
            let t = f64::from(j) / 400.0;
            let u = 1.0 - t;
            let w = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
            out.push((
                w.0 * p0.0 + w.1 * p1.0 + w.2 * p2.0 + w.3 * p3.0,
                w.0 * p0.1 + w.1 * p1.1 + w.2 * p2.1 + w.3 * p3.1,
            ));
        }
    }
    out
}

#[test]
fn ac59_ac78_bars_close_on_selection_tool_or_history_change_without_writing() {
    // Something to undo first, so that a leaked Ctrl+Z would be visible.
    let d = big_doc(120);
    let mut s = open_session(&d, Tool::Select);
    ctrl_a(&mut s);
    assert_eq!(s.reverse_direction().reversed, 1);
    let steps = s.undo_len();
    let reversed_first = first_path(&s).anchors[0].id;

    // Ctrl+Z with a bar open: consumed, no history change, the bar closes.
    assert!(s.simplify_open());
    let out = s.key_down(KeyInput {
        key: "z",
        ctrl: true,
        ..KeyInput::default()
    });
    assert!(!s.simplify_is_open(), "the bar closed ({out:?})");
    assert_eq!(s.undo_len(), steps, "undo did not run under the preview");
    assert_eq!(first_path(&s).anchors[0].id, reversed_first);

    // A selection change closes the bar.
    assert!(s.small_paths_open());
    click(&mut s, pt(5.0, 5.0)); // empty canvas: selection cleared
    assert!(!s.small_paths_is_open());
    ctrl_a(&mut s);

    // Another tool closes it.
    assert!(s.smart_open());
    s.set_tool(Tool::Rectangle);
    assert!(!s.smart_is_open());
    assert_eq!(s.undo_len(), steps, "nothing written by closing");
}

// ---------------------------------------------------------------------------------------------
// 47 to 56: remove small paths bar
// ---------------------------------------------------------------------------------------------

fn rect(peer: u64, x: f64, y: f64, w: f64, h: f64) -> Vec<NewAnchor> {
    vec![
        corner(peer, 0, x, y),
        corner(peer, 1, x + w, y),
        corner(peer, 2, x + w, y + h),
        corner(peer, 3, x, y + h),
    ]
}

fn small_doc() -> (Document, [NodeId; 4]) {
    let d = Document::new(1);
    let a = d.create_path(&rect(1, 10.0, 10.0, 0.3, 0.3), true); // diagonal 0.424
    let b = d.create_path(&rect(2, 20.0, 10.0, 3.0, 4.0), true); // diagonal exactly 5
    let c = d.create_path(&corner_line(3), false); // 200 mm line
    let e = d.create_path(&[corner(4, 0, 50.0, 50.0)], false); // one node, diagonal 0
    (d, [a, b, c, e])
}

fn corner_line(peer: u64) -> Vec<NewAnchor> {
    vec![corner(peer, 0, 0.0, 100.0), corner(peer, 1, 200.0, 100.0)]
}

#[test]
fn ac47_nothing_selected_opens_nothing() {
    let (d, _) = small_doc();
    let mut s = open_session(&d, Tool::Select);
    assert!(!s.small_paths_open());
}

#[test]
fn ac49_ac56_threshold_is_strict_and_a_single_node_goes_at_any_threshold() {
    let (d, [a, b, c, e]) = small_doc();
    let mut s = open_session(&d, Tool::Select);
    ctrl_a(&mut s);
    assert!(s.small_paths_open());

    // Equal stays: the 3 x 4 mm rectangle has diagonal exactly 5 mm.
    s.small_paths_set_threshold(5.0);
    let st = s.small_paths_state();
    assert_eq!(st.total, 4);
    assert_eq!(
        st.removed, 2,
        "the 0.3 square and the single node, not the 3 x 4 rectangle: {st:?}"
    );
    s.small_paths_set_threshold(5.000_001);
    assert_eq!(
        s.small_paths_state().removed,
        3,
        "5 < 5.000001: the rectangle goes too"
    );
    s.small_paths_set_threshold(0.001);
    assert_eq!(
        s.small_paths_state().removed,
        1,
        "a single node has diagonal 0"
    );

    s.small_paths_set_threshold(0.5);
    assert_eq!(s.small_paths_state().removed, 2);
    let steps = s.undo_len();
    let applied = s.small_paths_apply();
    assert!(applied.applied);
    assert_eq!(s.undo_len(), steps + 1, "one commit");
    let left = reread(&s);
    assert!(left.path(a).is_none() && left.path(e).is_none());
    assert!(left.path(b).is_some() && left.path(c).is_some());
    s.undo();
    let back = reread(&s);
    assert!(
        back.path(a).is_some() && back.path(e).is_some(),
        "undo restores both in one step"
    );
    assert_eq!(back.object_ids().len(), 4);
}

#[test]
fn ac49_the_measure_is_the_true_extent_of_a_curve_not_its_control_points() {
    let d = Document::new(1);
    let _ = d.create_path(
        &[
            NewAnchor {
                id: id(1, 0),
                point: pt(0.0, 0.0),
                handle_in: Vec2::ZERO,
                handle_out: Vec2::new(0.0, 3.0),
                kind: AnchorKind::Corner,
            },
            NewAnchor {
                id: id(1, 1),
                point: pt(4.0, 0.0),
                handle_in: Vec2::new(0.0, 3.0),
                handle_out: Vec2::ZERO,
                kind: AnchorKind::Corner,
            },
        ],
        false,
    );
    let mut s = open_session(&d, Tool::Select);
    ctrl_a(&mut s);
    assert!(s.small_paths_open());
    // True box 4 x 2.25: diagonal 4.59. The control hull is 4 x 3: diagonal 5.
    s.small_paths_set_threshold(4.8);
    assert_eq!(
        s.small_paths_state().removed,
        1,
        "the curve's true extent decides"
    );
    s.small_paths_set_threshold(4.5);
    assert_eq!(s.small_paths_state().removed, 0);
}

#[test]
fn ac52_ac53_groups_are_never_removed_for_size_hidden_and_locked_are_skipped_and_counted() {
    let d = Document::new(1);
    let a = d.create_path(&rect(1, 0.0, 0.0, 0.2, 0.2), true);
    let b = d.create_path(&rect(2, 5.0, 0.0, 0.2, 0.2), true);
    let big = d.create_path(&rect(3, 20.0, 0.0, 40.0, 40.0), true);
    let locked = d.create_path(&rect(4, 70.0, 0.0, 0.2, 0.2), true);
    let hidden = d.create_path(&rect(5, 80.0, 0.0, 0.2, 0.2), true);
    let small_group = d.group_objects(&[a, b]).unwrap();
    d.set_node_locked(&[locked], true).unwrap();
    d.set_node_visible(&[hidden], false).unwrap();
    let mut s = open_session(&d, Tool::Select);
    ctrl_a(&mut s);
    assert!(s.small_paths_open());
    s.small_paths_set_threshold(0.5);
    let st = s.small_paths_state();
    assert_eq!(st.removed, 2, "{st:?}");
    assert_eq!(st.groups_emptied, 1, "{st:?}");
    let applied = s.small_paths_apply();
    assert!(applied.applied);
    let after = reread(&s);
    assert!(after.path(big).is_some());
    assert!(!after.contains_node(small_group), "the emptied group goes");
    assert!(after.path(locked).is_some(), "locked stays");
    assert!(after.path(hidden).is_some(), "hidden stays");
    assert_eq!(applied.groups_emptied, 1);
}

#[test]
fn ac52_a_group_of_small_members_with_a_big_member_stays_and_loses_only_the_small() {
    let d = Document::new(1);
    let a = d.create_path(&rect(1, 0.0, 0.0, 0.2, 0.2), true);
    let big = d.create_path(&rect(2, 20.0, 0.0, 40.0, 40.0), true);
    let group = d.group_objects(&[a, big]).unwrap();
    let mut s = open_session(&d, Tool::Select);
    ctrl_a(&mut s);
    assert!(s.small_paths_open());
    s.small_paths_set_threshold(0.5);
    assert_eq!(s.small_paths_state().removed, 1);
    s.small_paths_apply();
    let after = reread(&s);
    assert!(after.contains_node(group));
    assert!(after.path(a).is_none() && after.path(big).is_some());
}

// ---------------------------------------------------------------------------------------------
// 61 to 79: Smart simplify bar
// ---------------------------------------------------------------------------------------------

#[test]
fn ac62_amount_removes_the_rounded_share_and_nodes_field_sets_the_amount() {
    let d = big_doc(100);
    let mut s = open_session(&d, Tool::Select);
    ctrl_a(&mut s);
    assert!(s.smart_open());
    run_smart(&mut s);
    s.smart_set_amount(30.0);
    run_smart(&mut s);
    let st = s.smart_state();
    assert_eq!(st.nodes_before, 100);
    assert_eq!(st.nodes_after, 70, "{st:?}");
    assert!(st.single_path);
    s.smart_set_nodes(40);
    run_smart(&mut s);
    let st = s.smart_state();
    assert_eq!(st.nodes_after, 40, "typing N gives exactly N: {st:?}");
    assert!((st.amount_percent - 60.0).abs() < 1e-6, "{st:?}");
    // A closed path never goes under 3: the highest reachable amount.
    s.smart_set_amount(100.0);
    run_smart(&mut s);
    let st = s.smart_state();
    assert!(st.nodes_after >= 3, "{st:?}");
    assert_eq!(
        st.nodes_after, st.reachable_nodes,
        "100 percent stops at the highest reachable amount: {st:?}"
    );
}

#[test]
fn ac63_amount_zero_has_nothing_to_do_and_apply_writes_nothing() {
    let d = big_doc(60);
    let mut s = open_session(&d, Tool::Select);
    ctrl_a(&mut s);
    assert!(s.smart_open());
    run_smart(&mut s);
    s.smart_set_amount(0.0);
    run_smart(&mut s);
    let steps = s.undo_len();
    let applied = s.smart_apply();
    assert!(!applied.applied);
    assert_eq!(s.undo_len(), steps);
    assert_eq!(first_path(&s).anchors.len(), 60);
}

#[test]
fn ac76_a_path_with_fewer_than_four_nodes_is_too_few() {
    let d = Document::new(1);
    let _ = d.create_path(
        &[
            corner(1, 0, 0.0, 0.0),
            corner(1, 1, 10.0, 0.0),
            corner(1, 2, 10.0, 10.0),
        ],
        true,
    );
    let mut s = open_session(&d, Tool::Select);
    ctrl_a(&mut s);
    assert!(s.smart_open());
    run_smart(&mut s);
    assert!(s.smart_state().too_few);
}

#[test]
fn ac65_ac73_slider_back_and_forth_is_stable_and_apply_is_one_commit() {
    let d = big_doc(150);
    let mut s = open_session(&d, Tool::Select);
    ctrl_a(&mut s);
    let original = first_path(&s).anchors;
    assert!(s.smart_open());
    run_smart(&mut s);
    let steps = s.undo_len();
    s.smart_set_amount(50.0);
    run_smart(&mut s);
    s.smart_set_amount(20.0);
    s.smart_set_amount(50.0);
    run_smart(&mut s);
    let st = s.smart_state();
    let want = st.nodes_after;
    let dev = st.max_deviation_mm;
    assert_eq!(want, 75);
    let applied = s.smart_apply();
    assert!(applied.applied);
    assert_eq!(s.undo_len(), steps + 1);
    let p = first_path(&s);
    assert_eq!(p.anchors.len(), want);
    // Survivors are a subset of the original ids and keep their positions (criterion 65, 70).
    let originals: std::collections::HashMap<_, _> =
        original.iter().map(|a| (a.id, a.point)).collect();
    for a in &p.anchors {
        let o = originals.get(&a.id).expect("a survivor was a node before");
        assert_eq!(*o, a.point, "a surviving node never moves");
    }
    assert_eq!(p.anchors[0].id, original[0].id, "first node stays first");
    // Criterion 68: the readout is never below the true one-sided distance of the old nodes.
    let new = sample(&p.anchors, true);
    let true_dist = original
        .iter()
        .map(|a| {
            new.iter()
                .map(|q| libm::hypot(q.0 - a.point.x, q.1 - a.point.y))
                .fold(f64::INFINITY, f64::min)
        })
        .fold(0.0, f64::max);
    assert!(
        dev + 1e-3 >= true_dist,
        "readout {dev} below true {true_dist}"
    );
}

#[test]
fn ac66_corners_stay_until_every_other_node_is_gone_then_go_and_are_counted() {
    // A pentagon with four collinear nodes per edge: 5 corners and 20 mid nodes.
    let tips: Vec<(f64, f64)> = (0..5)
        .map(|i| {
            let a = TAU * f64::from(i) / 5.0 + 0.3;
            (300.0 + 100.0 * libm::cos(a), 300.0 + 100.0 * libm::sin(a))
        })
        .collect();
    let mut anchors = Vec::new();
    let mut corner_pts = Vec::new();
    for i in 0..5 {
        let (x0, y0) = tips[i];
        let (x1, y1) = tips[(i + 1) % 5];
        corner_pts.push((x0, y0));
        anchors.push(corner(1, anchors.len() as u64, x0, y0));
        for k in 1..=4 {
            let t = f64::from(k) / 5.0;
            anchors.push(corner(
                1,
                anchors.len() as u64,
                x0 + (x1 - x0) * t,
                y0 + (y1 - y0) * t,
            ));
        }
    }
    let d = Document::new(1);
    let _ = d.create_path(&anchors, true);
    let mut s = open_session(&d, Tool::Select);
    ctrl_a(&mut s);
    assert!(s.smart_open());
    run_smart(&mut s);
    s.smart_set_amount(60.0); // 25 -> 10 nodes
    run_smart(&mut s);
    let st = s.smart_state();
    assert_eq!(st.nodes_after, 10, "{st:?}");
    assert_eq!(st.corners_removed, 0);
    let applied = s.smart_apply();
    assert!(applied.applied);
    let p = first_path(&s);
    for (x, y) in &corner_pts {
        assert!(
            p.anchors.iter().any(|a| near(a.point, *x, *y)),
            "corner ({x}, {y}) moved or went"
        );
    }

    // Down to 3 nodes: 2 corners go and are counted.
    s.undo();
    assert!(s.smart_open());
    run_smart(&mut s);
    s.smart_set_nodes(3);
    run_smart(&mut s);
    let st = s.smart_state();
    assert_eq!(st.nodes_after, 3, "{st:?}");
    assert_eq!(st.corners_removed, 2, "{st:?}");
    assert_eq!(s.smart_apply().corners_removed, 2);
}

#[test]
fn ac79_twelve_corner_polygon_depends_on_the_corner_field() {
    let anchors: Vec<NewAnchor> = (0..12)
        .map(|i| {
            let a = TAU * f64::from(i) / 12.0;
            corner(
                1,
                u64::try_from(i).unwrap(),
                300.0 + 100.0 * libm::cos(a),
                300.0 + 100.0 * libm::sin(a),
            )
        })
        .collect();
    let d = Document::new(1);
    let _ = d.create_path(&anchors, true);
    let mut s = open_session(&d, Tool::Select);
    ctrl_a(&mut s);
    assert!(s.smart_open());
    s.smart_set_corners(true, 35.0);
    run_smart(&mut s);
    assert!(
        !s.smart_state().only_corners,
        "30 degree turns are no corners at 35"
    );
    s.smart_set_corners(true, 25.0);
    run_smart(&mut s);
    assert!(s.smart_state().only_corners, "every turn is a corner at 25");
}

#[test]
fn ac74_smart_result_is_deterministic_across_sessions() {
    let run = || {
        let d = big_doc(200);
        let mut s = open_session(&d, Tool::Select);
        ctrl_a(&mut s);
        assert!(s.smart_open());
        run_smart(&mut s);
        s.smart_set_amount(45.0);
        run_smart(&mut s);
        assert!(s.smart_apply().applied);
        first_path(&s)
            .anchors
            .iter()
            .map(|a| (a.point, a.handle_in, a.handle_out))
            .collect::<Vec<_>>()
    };
    assert_eq!(run(), run());
}
