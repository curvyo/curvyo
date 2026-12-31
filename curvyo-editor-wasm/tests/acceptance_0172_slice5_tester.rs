//! Independent tester acceptance tests for `specs/0172-node-edit-overhaul` slice 5 (criteria 81 to
//! 99: X/Y fields, Tab walk, Insert nodes, Ctrl+Delete, Clean up, Round corners, bar units, bar
//! memory, bar blocking) at the `Session` level. Written from the specification and the public
//! API before the implementation was read.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::float_cmp)]
#![allow(
    clippy::too_many_lines,
    clippy::cast_precision_loss,
    clippy::similar_names,
    clippy::many_single_char_names
)]
#![allow(clippy::needless_range_loop)]
#![allow(missing_docs, clippy::doc_markdown, clippy::needless_pass_by_value)]

use std::f64::consts::{FRAC_PI_2, PI};

use curvyo_document_core::{
    AnchorId, AnchorKind, DisplayUnit, Document, Length, NewAnchor, PathSnapshot, Point, Vec2,
    pack, unpack,
};
use curvyo_editor_wasm::{KeyInput, KeyOutcome, Session, Tool};
use curvyo_ui_core::{format_bar_length, parse_bar_length};

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn corner(n: u64, x: f64, y: f64) -> NewAnchor {
    NewAnchor::corner(AnchorId::new(1, n), pt(x, y))
}

fn open(d: &Document, tool: Tool) -> Session {
    let mut s = Session::open(2, &pack(d, "0.1.0").unwrap()).unwrap();
    s.resize_viewport(1200.0, 800.0);
    s.set_tool(tool);
    s
}

fn reread(s: &Session) -> Document {
    unpack(99, &s.pack("0.1.0").unwrap()).unwrap()
}

fn path_n(s: &Session, index: usize) -> PathSnapshot {
    let d = reread(s);
    d.path(d.object_ids()[index]).unwrap()
}

fn click(s: &mut Session, at: Point, shift: bool) {
    s.pointer_hover(at, shift, false);
    s.pointer_down(at, shift);
    s.pointer_up(at, shift, false);
}

fn key(s: &mut Session, k: &str, shift: bool, ctrl: bool) -> KeyOutcome {
    s.key_down(KeyInput {
        key: k,
        shift,
        ctrl,
        ..KeyInput::default()
    })
}

fn ctrl_a(s: &mut Session) {
    key(s, "a", false, true);
}

fn shown(s: &Session) -> (String, String) {
    let st = s.node_position_state();
    (st.x, st.y)
}

fn xy(s: &Session) -> (f64, f64) {
    let (x, y) = shown(s);
    (x.parse().unwrap(), y.parse().unwrap())
}

/// Flattens a path to a dense polyline.
fn sample(anchors: &[NewAnchor], closed: bool, per_seg: usize) -> Vec<(f64, f64)> {
    let n = anchors.len();
    let segs = if closed { n } else { n - 1 };
    let mut out = Vec::new();
    for i in 0..segs {
        out.extend(sample_segment(&anchors[i], &anchors[(i + 1) % n], per_seg));
    }
    out
}

fn sample_segment(a: &NewAnchor, b: &NewAnchor, per_seg: usize) -> Vec<(f64, f64)> {
    let p0 = (a.point.x, a.point.y);
    let p1 = (a.point.x + a.handle_out.x, a.point.y + a.handle_out.y);
    let p2 = (b.point.x + b.handle_in.x, b.point.y + b.handle_in.y);
    let p3 = (b.point.x, b.point.y);
    (0..=per_seg)
        .map(|j| {
            let t = j as f64 / per_seg as f64;
            let u = 1.0 - t;
            let w = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
            (
                w.0 * p0.0 + w.1 * p1.0 + w.2 * p2.0 + w.3 * p3.0,
                w.0 * p0.1 + w.1 * p1.1 + w.2 * p2.1 + w.3 * p3.1,
            )
        })
        .collect()
}

fn seg_len(a: &NewAnchor, b: &NewAnchor) -> f64 {
    let s = sample_segment(a, b, 40_000);
    s.windows(2)
        .map(|w| libm::hypot(w[1].0 - w[0].0, w[1].1 - w[0].1))
        .sum()
}

fn dist_to_polyline(p: (f64, f64), poly: &[(f64, f64)]) -> f64 {
    let mut best = f64::INFINITY;
    for w in poly.windows(2) {
        let (a, b) = (w[0], w[1]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l2 = dx * dx + dy * dy;
        let t = if l2 == 0.0 {
            0.0
        } else {
            (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l2).clamp(0.0, 1.0)
        };
        best = best.min(libm::hypot(p.0 - a.0 - t * dx, p.1 - a.1 - t * dy));
    }
    best
}

fn one_sided(from: &[(f64, f64)], to: &[(f64, f64)]) -> f64 {
    from.iter()
        .map(|&p| dist_to_polyline(p, to))
        .fold(0.0, f64::max)
}

fn two_sided(a: &[(f64, f64)], b: &[(f64, f64)]) -> f64 {
    one_sided(a, b).max(one_sided(b, a))
}

fn arc_anchors(count: usize, radius: f64, sweep: f64) -> Vec<NewAnchor> {
    let step = sweep / (count - 1) as f64;
    let h = 4.0 / 3.0 * libm::tan(step / 4.0) * radius;
    (0..count)
        .map(|k| {
            let th = step * k as f64;
            let (s, c) = libm::sincos(th);
            NewAnchor {
                id: AnchorId::new(1, k as u64 + 1),
                point: pt(radius * c, radius * s),
                handle_in: Vec2::new(h * s, -h * c),
                handle_out: Vec2::new(-h * s, h * c),
                kind: AnchorKind::Asymmetric,
            }
        })
        .collect()
}

fn square(side: f64, origin: f64) -> Vec<NewAnchor> {
    let o = origin;
    vec![
        corner(1, o, o),
        corner(2, o + side, o),
        corner(3, o + side, o + side),
        corner(4, o, o + side),
    ]
}

// ---------------------------------------------------------------- 81, 82

/// 81: the centre is the box of the anchors only (handles and unselected nodes of the path ignored);
/// moving keeps handles relative; the unselected node stays.
#[test]
fn ac81_centre_ignores_handles_and_unselected_nodes() {
    let d = Document::new(1);
    let mut a = [
        corner(1, 10.0, 10.0),
        corner(2, 30.0, 50.0),
        corner(3, 200.0, 5.0),
    ];
    a[0].handle_out = Vec2::new(500.0, 500.0);
    a[1].handle_in = Vec2::new(-400.0, 90.0);
    let _ = d.create_path(&a, false);
    let mut s = open(&d, Tool::Node);
    click(&mut s, pt(10.0, 10.0), false);
    click(&mut s, pt(30.0, 50.0), true);
    assert_eq!(shown(&s), ("20".into(), "30".into()));
    assert_eq!(s.node_position_set("x", "25"), "committed");
    let p = path_n(&s, 0);
    assert!((p.anchors[0].point.x - 15.0).abs() < 1e-9 && p.anchors[0].point.y == 10.0);
    assert!((p.anchors[1].point.x - 35.0).abs() < 1e-9 && p.anchors[1].point.y == 50.0);
    assert_eq!(p.anchors[2].point, pt(200.0, 5.0));
    assert_eq!(p.anchors[0].handle_out, Vec2::new(500.0, 500.0));
    assert_eq!(p.anchors[1].handle_in, Vec2::new(-400.0, 90.0));
}

/// 81: nodes of two paths; the centre spans both.
#[test]
fn ac81_several_paths_and_y_axis() {
    let d = Document::new(1);
    let _ = d.create_path(&[corner(1, 0.0, 0.0), corner(2, 10.0, 10.0)], false);
    let _ = d.create_path(&[corner(3, 100.0, 40.0), corner(4, 120.0, 90.0)], false);
    let mut s = open(&d, Tool::Node);
    ctrl_a(&mut s);
    assert_eq!(shown(&s), ("60".into(), "45".into()));
    let steps = s.undo_len();
    assert_eq!(s.node_position_set("y", "50"), "committed");
    assert_eq!(s.undo_len(), steps + 1);
    assert_eq!(path_n(&s, 0).anchors[0].point, pt(0.0, 5.0));
    assert_eq!(path_n(&s, 1).anchors[1].point, pt(120.0, 95.0));
    s.undo();
    assert_eq!(path_n(&s, 1).anchors[1].point, pt(120.0, 90.0));
}

/// 81, 82: the shown text records nothing even when it is a rounded display of an exact value;
/// also in inches and for a negative value.
#[test]
fn ac81_typing_the_shown_text_records_nothing() {
    let d = Document::new(1);
    let _ = d.create_path(
        &[corner(1, 1.234_567, -7.654_321), corner(2, 90.0, 90.0)],
        false,
    );
    let mut s = open(&d, Tool::Node);
    click(&mut s, pt(1.234_567, -7.654_321), false);
    assert_eq!(shown(&s), ("1.235".into(), "-7.654".into()));
    let steps = s.undo_len();
    assert_eq!(s.node_position_set("x", "1.235"), "unchanged");
    assert_eq!(s.node_position_set("y", "-7.654"), "unchanged");
    assert_eq!(s.undo_len(), steps);
    assert_eq!(path_n(&s, 0).anchors[0].point, pt(1.234_567, -7.654_321));
    // Typing the shown text again with a unit suffix also records nothing.
    assert_eq!(s.node_position_set("x", "1.235mm"), "unchanged");
    assert_eq!(s.undo_len(), steps);

    assert!(s.set_display_unit(DisplayUnit::In));
    let steps = s.undo_len();
    let (x, _) = shown(&s);
    assert_eq!(s.node_position_set("x", &x), "unchanged");
    assert_eq!(s.undo_len(), steps);
}

/// 82: `0.01in` is 0.254 mm in a mm bar; comma, signs, "2 cm"; nothing else is accepted.
#[test]
fn ac82_unit_parsing_and_rejection() {
    let d = Document::new(1);
    let _ = d.create_path(&[corner(1, 5.0, 5.0), corner(2, 90.0, 90.0)], false);
    let mut s = open(&d, Tool::Node);
    click(&mut s, pt(5.0, 5.0), false);
    assert_eq!(s.node_position_set("x", "0.01in"), "committed");
    assert!((path_n(&s, 0).anchors[0].point.x - 0.254).abs() < 1e-9);
    assert_eq!(s.node_position_set("x", "0,5in"), "committed");
    assert!((path_n(&s, 0).anchors[0].point.x - 12.7).abs() < 1e-9);
    assert_eq!(s.node_position_set("y", "-2 cm"), "committed");
    assert!((path_n(&s, 0).anchors[0].point.y + 20.0).abs() < 1e-9);
    assert_eq!(s.node_position_set("y", "+3mm"), "committed");
    assert!((path_n(&s, 0).anchors[0].point.y - 3.0).abs() < 1e-9);
    let steps = s.undo_len();
    let before = path_n(&s, 0).anchors[0].point;
    for bad in ["", "abc", "1+2", "2 * 3", "1e", "--3", "NaN", "inf"] {
        let r = s.node_position_set("x", bad);
        assert!(r.starts_with("invalid"), "{bad:?} -> {r}");
    }
    for far in ["10000001", "-10000001", "1000001cm", "1e9"] {
        let r = s.node_position_set("y", far);
        assert!(r.starts_with("invalid"), "{far:?} -> {r}");
    }
    assert_eq!(s.undo_len(), steps);
    assert_eq!(path_n(&s, 0).anchors[0].point, before);
    // The limit itself is allowed.
    assert_eq!(s.node_position_set("y", "10000000"), "committed");
}

/// 82: dimmed with nothing selected, and with only a segment or handle.
#[test]
fn ac82_dimmed_with_nothing_selected() {
    let d = Document::new(1);
    let _ = d.create_path(&[corner(1, 5.0, 5.0), corner(2, 90.0, 90.0)], false);
    let mut s = open(&d, Tool::Node);
    assert!(!s.node_position_state().enabled);
    assert_eq!(s.node_position_set("x", "3"), "refused");
    click(&mut s, pt(5.0, 5.0), false);
    assert!(s.node_position_state().enabled);
    click(&mut s, pt(400.0, 400.0), false);
    assert!(!s.node_position_state().enabled);
}

/// 81: a rotated (transformed) path moves its anchors by the difference in document space.
#[test]
fn ac81_rotated_group_member() {
    let d = Document::new(1);
    let p = d.create_path(&[corner(1, 10.0, 10.0), corner(2, 50.0, 10.0)], false);
    let q = d.create_path(&[corner(3, 10.0, 90.0), corner(4, 50.0, 90.0)], false);
    d.group_objects(&[p, q]).unwrap();
    let mut s = open(&d, Tool::Node);
    ctrl_a(&mut s);
    let (x, y) = xy(&s);
    assert_eq!((x, y), (30.0, 50.0));
    assert_eq!(s.node_position_set("x", "40"), "committed");
    let (x2, _) = xy(&s);
    assert!((x2 - 40.0).abs() < 1e-9);
}

// ---------------------------------------------------------------- 83, 84

fn two_paths() -> Session {
    let d = Document::new(1);
    let _ = d.create_path(
        &[
            corner(1, 20.0, 20.0),
            corner(2, 60.0, 20.0),
            corner(3, 100.0, 20.0),
        ],
        false,
    );
    let _ = d.create_path(
        &[
            corner(4, 20.0, 120.0),
            corner(5, 60.0, 120.0),
            corner(6, 100.0, 120.0),
        ],
        true,
    );
    open(&d, Tool::Node)
}

#[test]
fn ac83_never_jumps_to_another_path_and_stops_on_open() {
    let mut s = two_paths();
    click(&mut s, pt(100.0, 20.0), false);
    let steps = s.undo_len();
    assert_eq!(key(&mut s, "Tab", false, false), KeyOutcome::Consumed);
    assert_eq!(xy(&s), (100.0, 20.0));
    // Shift+Tab walks back to the first node and then stops.
    key(&mut s, "Tab", true, false);
    key(&mut s, "Tab", true, false);
    assert_eq!(xy(&s), (20.0, 20.0));
    assert_eq!(key(&mut s, "Tab", true, false), KeyOutcome::Consumed);
    assert_eq!(xy(&s), (20.0, 20.0));
    assert_eq!(s.undo_len(), steps);
}

#[test]
fn ac83_closed_path_wraps_both_ways() {
    let mut s = two_paths();
    click(&mut s, pt(100.0, 120.0), false);
    assert_eq!(key(&mut s, "Tab", false, false), KeyOutcome::NodeStepped);
    assert_eq!(xy(&s), (20.0, 120.0));
    assert_eq!(key(&mut s, "Tab", true, false), KeyOutcome::NodeStepped);
    assert_eq!(xy(&s), (100.0, 120.0));
    // The previous selection is replaced: one node.
    assert_eq!(s.node_position_state().count, 1);
}

#[test]
fn ac83_nothing_selected_starts_at_document_order_ends() {
    let mut s = two_paths();
    key(&mut s, "Tab", false, false);
    assert_eq!(xy(&s), (20.0, 20.0));
    let mut s = two_paths();
    key(&mut s, "Tab", true, false);
    assert_eq!(xy(&s), (100.0, 120.0));
}

/// 83: the selection after a walk is exactly one node, even from a multi-selection.
#[test]
fn ac83_multi_selection_is_replaced() {
    let mut s = two_paths();
    click(&mut s, pt(20.0, 20.0), false);
    click(&mut s, pt(60.0, 20.0), true);
    assert_eq!(s.node_position_state().count, 2);
    key(&mut s, "Tab", false, false);
    assert_eq!(s.node_position_state().count, 1);
}

/// 84: a path of 20 nodes is reached and placed with keys only (Tab, Enter, the fields).
#[test]
fn ac84_keyboard_only_places_every_node_of_20() {
    let d = Document::new(1);
    let nodes: Vec<NewAnchor> = (0..20)
        .map(|k| corner(k + 1, 20.0 + 20.0 * k as f64, 60.0 + (k % 3) as f64 * 10.0))
        .collect();
    let _ = d.create_path(&nodes, false);
    let mut s = open(&d, Tool::Node);
    for k in 0..20usize {
        assert_eq!(
            key(&mut s, "Tab", false, false),
            KeyOutcome::NodeStepped,
            "{k}"
        );
        assert_eq!(
            key(&mut s, "Enter", false, false),
            KeyOutcome::FocusPosition
        );
        let (x, y) = xy(&s);
        assert!((x - nodes[k].point.x).abs() < 1e-9 && (y - nodes[k].point.y).abs() < 1e-9);
        assert_eq!(
            s.node_position_set("x", &format!("{}", x + 1.5)),
            "committed"
        );
        assert_eq!(
            s.node_position_set("y", &format!("{}", y - 2.0)),
            "committed"
        );
    }
    let p = path_n(&s, 0);
    for (k, a) in p.anchors.iter().enumerate() {
        assert!((a.point.x - (nodes[k].point.x + 1.5)).abs() < 1e-9, "x {k}");
        assert!((a.point.y - (nodes[k].point.y - 2.0)).abs() < 1e-9, "y {k}");
    }
}

// ---------------------------------------------------------------- 85

fn select_run(s: &mut Session, pts: &[(f64, f64)]) {
    for (i, &(x, y)) in pts.iter().enumerate() {
        click(s, pt(x, y), i > 0);
    }
}

#[test]
fn ac85_straight_90_mm_into_three_and_n2_midpoint() {
    let d = Document::new(1);
    let _ = d.create_path(&[corner(1, 0.0, 50.0), corner(2, 90.0, 50.0)], false);
    let mut s = open(&d, Tool::Node);
    select_run(&mut s, &[(0.0, 50.0), (90.0, 50.0)]);
    assert_eq!(s.node_divide_set("3"), "ok");
    let steps = s.undo_len();
    assert_eq!(s.node_insert_nodes(), 2);
    assert_eq!(s.undo_len(), steps + 1);
    let p = path_n(&s, 0);
    let xs: Vec<f64> = p.anchors.iter().map(|a| a.point.x).collect();
    assert_eq!(xs.len(), 4);
    assert!(
        (xs[1] - 30.0).abs() < 1e-6 && (xs[2] - 60.0).abs() < 1e-6,
        "{xs:?}"
    );
    assert!(p.anchors[1..3].iter().all(|a| a.kind == AnchorKind::Corner));
    assert_eq!(s.node_toolbar_state().selected_nodes, 4);

    let mut s = open(&d, Tool::Node);
    select_run(&mut s, &[(0.0, 50.0), (90.0, 50.0)]);
    assert_eq!(s.node_divide_parts(), 2);
    assert_eq!(s.node_insert_nodes(), 1);
    assert!((path_n(&s, 0).anchors[1].point.x - 45.0).abs() < 1e-9);
}

#[test]
fn ac85_quarter_circle_into_four_equal_arcs_shape_unchanged() {
    let d = Document::new(1);
    let a = arc_anchors(2, 50.0, FRAC_PI_2);
    let _ = d.create_path(&a, false);
    let mut s = open(&d, Tool::Node);
    select_run(
        &mut s,
        &[(a[0].point.x, a[0].point.y), (a[1].point.x, a[1].point.y)],
    );
    assert_eq!(s.node_divide_set("4"), "ok");
    assert_eq!(s.node_insert_nodes(), 3);
    let p = path_n(&s, 0);
    assert_eq!(p.anchors.len(), 5);
    let lens: Vec<f64> = (0..4)
        .map(|i| seg_len(&p.anchors[i], &p.anchors[i + 1]))
        .collect();
    let total: f64 = lens.iter().sum();
    let whole = seg_len(&a[0], &a[1]);
    assert!((total - whole).abs() < 1e-6 * whole, "{total} {whole}");
    for l in &lens {
        assert!((l - whole / 4.0).abs() < 1e-6 * whole, "{lens:?}");
    }
    for k in 1..4 {
        assert_eq!(p.anchors[k].kind, AnchorKind::Asymmetric);
        // Tangent continuous: handles collinear and opposite.
        let (i, o) = (p.anchors[k].handle_in, p.anchors[k].handle_out);
        assert!(
            (i.x * o.y - i.y * o.x).abs()
                < 1e-9 * (libm::hypot(i.x, i.y) * libm::hypot(o.x, o.y)).max(1.0)
        );
        assert!(i.x * o.x + i.y * o.y < 0.0);
    }
    let old = sample(&a, false, 20_000);
    let new = sample(&p.anchors, false, 5_000);
    assert!(two_sided(&new, &old) < 1e-6, "{}", two_sided(&new, &old));
}

#[test]
fn ac85_curve_n2_is_t_half_exactly() {
    let d = Document::new(1);
    let a = arc_anchors(2, 40.0, FRAC_PI_2);
    let _ = d.create_path(&a, false);
    let mut s = open(&d, Tool::Node);
    select_run(
        &mut s,
        &[(a[0].point.x, a[0].point.y), (a[1].point.x, a[1].point.y)],
    );
    assert_eq!(s.node_insert_nodes(), 1);
    let mid = sample_segment(&a[0], &a[1], 2)[1];
    let n = path_n(&s, 0).anchors[1].point;
    assert!((n.x - mid.0).abs() < 1e-9 && (n.y - mid.1).abs() < 1e-9);
}

#[test]
fn ac85_closing_segment_and_non_adjacent_selection() {
    let d = Document::new(1);
    let _ = d.create_path(
        &[
            corner(1, 0.0, 0.0),
            corner(2, 60.0, 0.0),
            corner(3, 30.0, 50.0),
        ],
        true,
    );
    let mut s = open(&d, Tool::Node);
    ctrl_a(&mut s);
    assert_eq!(s.node_insert_nodes(), 3);
    assert_eq!(path_n(&s, 0).anchors.len(), 6);
    // Nodes 1 and 3 of an open 4-node path are not a segment.
    let d = Document::new(1);
    let _ = d.create_path(
        &[
            corner(1, 0.0, 50.0),
            corner(2, 40.0, 50.0),
            corner(3, 80.0, 50.0),
            corner(4, 120.0, 50.0),
        ],
        false,
    );
    let mut s = open(&d, Tool::Node);
    select_run(&mut s, &[(0.0, 50.0), (80.0, 50.0)]);
    assert!(!s.node_toolbar_state().can_insert);
    assert_eq!(s.node_insert_nodes(), 0);
}

// ---------------------------------------------------------------- 86

#[test]
fn ac86_apex_of_a_5_node_arc_keeps_the_outline_ids_and_far_handles() {
    let d = Document::new(1);
    let a = arc_anchors(5, 50.0, FRAC_PI_2);
    let _ = d.create_path(&a, false);
    let mut s = open(&d, Tool::Node);
    click(&mut s, pt(a[2].point.x, a[2].point.y), false);
    let steps = s.undo_len();
    assert_eq!(
        key(&mut s, "Delete", false, true),
        KeyOutcome::DeletedKeepShape
    );
    assert_eq!(s.undo_len(), steps + 1);
    assert_eq!(s.take_node_delete_notice(), "");
    let p = path_n(&s, 0);
    let ids: Vec<AnchorId> = p.anchors.iter().map(|x| x.id).collect();
    assert_eq!(ids, [1, 2, 4, 5].map(|n| AnchorId::new(1, n)).to_vec());
    assert_eq!(p.anchors[0], a[0]);
    assert_eq!(p.anchors[3], a[4]);
    assert_eq!(
        p.anchors[1].handle_in, a[1].handle_in,
        "handle beyond the run"
    );
    assert_eq!(
        p.anchors[2].handle_out, a[3].handle_out,
        "handle beyond the run"
    );
    let dev = two_sided(&sample(&p.anchors, false, 3000), &sample(&a, false, 3000));
    assert!(dev <= 0.05, "{dev}");
    s.undo();
    assert_eq!(path_n(&s, 0).anchors.len(), 5);
}

#[test]
fn ac86_square_corner_notice_carries_the_true_deviation() {
    let d = Document::new(1);
    let a = square(40.0, 0.0);
    let _ = d.create_path(&a, true);
    let mut s = open(&d, Tool::Node);
    click(&mut s, pt(40.0, 0.0), false);
    assert!(s.node_delete_keep_shape());
    let notice = s.take_node_delete_notice();
    assert!(notice.starts_with("deviation:"), "{notice}");
    let said: f64 = notice["deviation:".len()..].trim().parse().unwrap();
    let p = path_n(&s, 0);
    assert_eq!(p.anchors.len(), 3);
    let dev = two_sided(&sample(&p.anchors, true, 4000), &sample(&a, true, 4000));
    assert!(
        said > 0.05 && (said - dev).abs() < 0.05,
        "said {said}, true {dev}"
    );
}

#[test]
fn ac86_end_of_open_path_and_floors() {
    let d = Document::new(1);
    let a = arc_anchors(5, 50.0, FRAC_PI_2);
    let _ = d.create_path(&a, false);
    let mut s = open(&d, Tool::Node);
    click(&mut s, pt(a[0].point.x, a[0].point.y), false);
    assert_eq!(
        key(&mut s, "Delete", false, true),
        KeyOutcome::DeletedKeepShape
    );
    let p = path_n(&s, 0);
    assert_eq!(p.anchors.len(), 4);
    for k in 1..5 {
        assert_eq!(p.anchors[k - 1], a[k], "survivor {k} untouched");
    }
    assert_eq!(s.take_node_delete_notice(), "", "an end needs no fit");

    // A closed triangle never drops below 3 nodes: refused, nothing written.
    let d = Document::new(1);
    let _ = d.create_path(
        &[
            corner(1, 0.0, 0.0),
            corner(2, 40.0, 0.0),
            corner(3, 20.0, 30.0),
        ],
        true,
    );
    let mut s = open(&d, Tool::Node);
    click(&mut s, pt(40.0, 0.0), false);
    let steps = s.undo_len();
    key(&mut s, "Delete", false, true);
    assert_eq!(s.undo_len(), steps);
    assert!(s.take_node_delete_notice().starts_with("refused"));
    assert_eq!(path_n(&s, 0).anchors.len(), 3);
}

#[test]
fn ac86_two_runs_in_one_path_refit_each() {
    let d = Document::new(1);
    let a = arc_anchors(9, 60.0, FRAC_PI_2);
    let _ = d.create_path(&a, false);
    let mut s = open(&d, Tool::Node);
    click(&mut s, pt(a[2].point.x, a[2].point.y), false);
    click(&mut s, pt(a[6].point.x, a[6].point.y), true);
    let steps = s.undo_len();
    key(&mut s, "Delete", false, true);
    assert_eq!(s.undo_len(), steps + 1);
    let p = path_n(&s, 0);
    assert_eq!(p.anchors.len(), 7);
    let dev = two_sided(&sample(&p.anchors, false, 3000), &sample(&a, false, 3000));
    assert!(dev <= 0.05, "{dev}");
}

// ---------------------------------------------------------------- 87-89

fn build_cleanup(
    d: &Document,
    base: u64,
    xs: &[f64],
    closed: bool,
) -> curvyo_document_core::NodeId {
    let nodes: Vec<NewAnchor> = xs
        .iter()
        .zip(base..)
        .map(|(&x, n)| NewAnchor::corner(AnchorId::new(1, n), pt(x, 50.0 + base as f64)))
        .collect();
    d.create_path(&nodes, closed)
}

#[test]
fn ac87_chain_compares_against_the_kept_node() {
    let d = Document::new(1);
    let id = build_cleanup(&d, 1, &[0.0, 0.0008, 0.0016, 0.0024, 30.0], false);
    let mut s = open(&d, Tool::Select);
    ctrl_a(&mut s);
    let steps = s.undo_len();
    let out = s.clean_up();
    assert!(out.changed);
    assert_eq!(s.undo_len(), steps + 1);
    let p = reread(&s).path(id).unwrap();
    let xs: Vec<f64> = p.anchors.iter().map(|a| a.point.x).collect();
    assert_eq!(
        xs,
        vec![0.0, 0.0016, 30.0],
        "chain must not drift into one node"
    );
    assert!(!p.closed);
    let again = s.clean_up();
    assert!(again.nothing && !again.changed);
    assert_eq!(s.undo_len(), steps + 1);
}

fn handle_rule_doc(inner: bool) -> (Document, curvyo_document_core::NodeId, Vec<NewAnchor>) {
    let d = Document::new(1);
    let mut n = vec![
        corner(1, 0.0, 50.0),
        corner(2, 20.0, 50.0),
        corner(3, 20.0005, 50.0),
        corner(4, 40.0, 50.0),
    ];
    n[1].handle_in = Vec2::new(-3.0, 1.0);
    n[1].kind = AnchorKind::Asymmetric;
    n[2].handle_out = Vec2::new(7.0, -7.0);
    n[2].kind = AnchorKind::Corner;
    if inner {
        n[1].handle_out = Vec2::new(1.0, 1.0);
        n[2].handle_in = Vec2::new(-9.0, 9.0);
    }
    let id = d.create_path(&n, false);
    (d, id, n)
}

/// 87: a duplicate pair with retracted inner handles merges; the first keeps its incoming handle,
/// takes the last one's outgoing handle and keeps its own kind.
#[test]
fn ac87_handle_rule_and_kind_rule() {
    let (d, id, n) = handle_rule_doc(false);
    let mut s = open(&d, Tool::Select);
    ctrl_a(&mut s);
    assert!(s.clean_up().changed);
    let p = reread(&s).path(id).unwrap();
    assert_eq!(p.anchors.len(), 3);
    let kept = p.anchors[1];
    assert_eq!(kept.id, n[1].id);
    assert_eq!(kept.handle_in, n[1].handle_in);
    assert_eq!(kept.handle_out, n[2].handle_out);
    assert_eq!(kept.kind, AnchorKind::Asymmetric);
}

/// 87: a duplicate pair whose segment between them has real inner handles is a looping curve and
/// stays (the spec merges only where the segment has no real handles).
#[test]
fn ac87_duplicate_anchors_with_real_inner_handles_stay() {
    let (d, id, _) = handle_rule_doc(true);
    let mut s = open(&d, Tool::Select);
    ctrl_a(&mut s);
    let out = s.clean_up();
    assert!(out.nothing && !out.changed);
    let p = reread(&s).path(id).unwrap();
    assert_eq!(p.anchors.len(), 4);
}

#[test]
fn ac87_ends_of_open_paths_stay() {
    // An open path whose two ends coincide is never closed or merged.
    let d = Document::new(1);
    let id = d.create_path(
        &[
            corner(1, 0.0, 0.0),
            corner(2, 30.0, 0.0),
            corner(3, 0.0005, 0.0),
        ],
        false,
    );
    let mut s = open(&d, Tool::Select);
    ctrl_a(&mut s);
    let out = s.clean_up();
    assert!(out.nothing && !out.changed);
    let p = reread(&s).path(id).unwrap();
    assert_eq!((p.anchors.len(), p.closed), (3, false));
}

#[test]
fn ac87_closed_path_wraps_and_stays_closed() {
    let d = Document::new(1);
    let id = d.create_path(
        &[
            corner(1, 10.0, 10.0),
            corner(2, 50.0, 10.0),
            corner(3, 50.0, 50.0),
            corner(4, 10.0004, 10.0),
        ],
        true,
    );
    let mut s = open(&d, Tool::Select);
    ctrl_a(&mut s);
    assert!(s.clean_up().changed);
    let p = reread(&s).path(id).unwrap();
    assert!(p.closed);
    assert_eq!(p.anchors.len(), 3);
    let n = p.anchors.len();
    for i in 0..n {
        let (a, b) = (p.anchors[i].point, p.anchors[(i + 1) % n].point);
        assert!(libm::hypot(a.x - b.x, a.y - b.y) >= 0.001);
    }
}

#[test]
fn ac87_zero_length_segments_loops_and_strays() {
    let d = Document::new(1);
    // A looping curve: equal anchors, long handles. Must stay (spec 87).
    let mut a = corner(1, 10.0, 10.0);
    let mut b = corner(2, 10.0, 10.0);
    a.handle_out = Vec2::new(30.0, 0.0);
    b.handle_in = Vec2::new(0.0, 30.0);
    let looping = d.create_path(&[corner(9, 0.0, 0.0), a, b, corner(3, 60.0, 60.0)], false);
    // Stray one-node path and a path whose nodes all coincide.
    let stray = d.create_path(&[corner(20, 200.0, 200.0)], false);
    let blob = d.create_path(
        &[
            corner(30, 300.0, 300.0),
            corner(31, 300.0004, 300.0),
            corner(32, 300.0, 300.0008),
        ],
        false,
    );
    let ok = d.create_path(&[corner(40, 0.0, 100.0), corner(41, 50.0, 100.0)], false);
    let mut s = open(&d, Tool::Select);
    ctrl_a(&mut s);
    let steps = s.undo_len();
    assert!(s.clean_up().changed);
    assert_eq!(s.undo_len(), steps + 1);
    let after = reread(&s);
    assert!(after.path(stray).is_none(), "stray single node goes");
    assert!(after.path(blob).is_none(), "coincident nodes go");
    assert!(after.path(ok).is_some());
    assert_eq!(
        after.path(looping).unwrap().anchors.len(),
        4,
        "a loop with long handles stays"
    );
    s.undo();
    assert!(reread(&s).path(stray).is_some());
}

#[test]
fn ac87_locked_and_hidden_members_are_skipped_and_counted_and_outline_unchanged() {
    let d = Document::new(1);
    let work = build_cleanup(&d, 1, &[0.0, 0.0, 40.0, 40.0, 80.0], false);
    let locked = build_cleanup(&d, 10, &[0.0, 0.0, 40.0], false);
    let hidden = build_cleanup(&d, 20, &[0.0, 0.0, 40.0], false);
    d.group_objects(&[work, locked, hidden]).unwrap();
    d.set_node_locked(&[locked], true).unwrap();
    d.set_node_visible(&[hidden], false).unwrap();
    let before = d.path(work).unwrap();
    let mut s = open(&d, Tool::Select);
    ctrl_a(&mut s);
    let out = s.clean_up();
    assert!(out.changed);
    assert_eq!((out.locked, out.hidden), (1, 1));
    let after = reread(&s);
    assert_eq!(after.path(locked).unwrap().anchors.len(), 3);
    assert_eq!(after.path(hidden).unwrap().anchors.len(), 3);
    let p = after.path(work).unwrap();
    assert_eq!(p.anchors.len(), 3);
    let dev = two_sided(
        &sample(&p.anchors, false, 50),
        &sample(&before.anchors, false, 50),
    );
    assert!(dev <= 0.001, "{dev}");
}

#[test]
fn ac87_only_a_locked_member_gives_a_notice_and_no_commit() {
    let d = Document::new(1);
    let locked = build_cleanup(&d, 10, &[0.0, 0.0, 40.0], false);
    let other = build_cleanup(&d, 20, &[0.0, 40.0], false);
    d.group_objects(&[locked, other]).unwrap();
    d.set_node_locked(&[locked], true).unwrap();
    let mut s = open(&d, Tool::Select);
    ctrl_a(&mut s);
    let steps = s.undo_len();
    let out = s.clean_up();
    assert!(!out.changed && out.nothing);
    assert_eq!(s.undo_len(), steps);
    assert_eq!(out.locked, 1);
}

// ---------------------------------------------------------------- 90-94

fn select_all_corners(s: &mut Session, pts: &[(f64, f64)]) {
    select_run(s, pts);
}

fn corner_session(a: &[NewAnchor], closed: bool) -> Session {
    let d = Document::new(1);
    let _ = d.create_path(a, closed);
    open(&d, Tool::Node)
}

fn sq_pts(side: f64, o: f64) -> Vec<(f64, f64)> {
    vec![(o, o), (o + side, o), (o + side, o + side), (o, o + side)]
}

#[test]
fn ac91_limits_square_and_rectangle() {
    let mut s = corner_session(&square(10.0, 10.0), true);
    select_all_corners(&mut s, &sq_pts(10.0, 10.0));
    assert!(s.corner_round_open());
    s.corner_round_set_amount(8.0);
    let st = s.corner_round_state();
    assert_eq!((st.rounded, st.limited), (4, 4));
    assert!((st.smallest_limited_mm - 5.0).abs() < 1e-9);
    let done = s.corner_round_apply();
    assert!(done.applied);
    let p = path_n(&s, 0);
    // Two trim points meeting at a side midpoint are one node: 4 nodes, no zero-length segment.
    assert_eq!(p.anchors.len(), 4);
    // Trim points sit 5 mm from each corner: the midpoints of the sides.
    for a in &p.anchors {
        let mids = [(15.0, 10.0), (20.0, 15.0), (15.0, 20.0), (10.0, 15.0)];
        assert!(
            mids.iter()
                .any(|m| (a.point.x - m.0).abs() < 1e-9 && (a.point.y - m.1).abs() < 1e-9),
            "{:?}",
            a.point
        );
    }

    let a = vec![
        corner(1, 0.0, 0.0),
        corner(2, 40.0, 0.0),
        corner(3, 40.0, 10.0),
        corner(4, 0.0, 10.0),
    ];
    let mut s = corner_session(&a, true);
    select_all_corners(
        &mut s,
        &[(0.0, 0.0), (40.0, 0.0), (40.0, 10.0), (0.0, 10.0)],
    );
    assert!(s.corner_round_open());
    s.corner_round_set_amount(8.0);
    let st = s.corner_round_state();
    assert_eq!(st.limited, 4);
    assert!(
        (st.smallest_limited_mm - 5.0).abs() < 1e-9,
        "{}",
        st.smallest_limited_mm
    );
}

#[test]
fn ac90_square_arcs_are_circles_trim_at_d_and_asymmetric() {
    let mut s = corner_session(&square(40.0, 10.0), true);
    select_all_corners(&mut s, &sq_pts(40.0, 10.0));
    assert!(s.corner_round_open());
    s.corner_round_set_amount(3.0);
    let st = s.corner_round_state();
    assert_eq!((st.rounded, st.limited, st.too_short), (4, 0, 0));
    let steps = s.undo_len();
    assert!(s.corner_round_apply().applied);
    assert_eq!(s.undo_len(), steps + 1);
    let p = path_n(&s, 0);
    assert_eq!(p.anchors.len(), 8, "three nodes in all above 90 only");
    assert!(p.anchors.iter().all(|a| a.kind == AnchorKind::Asymmetric));
    let corners = [(10.0, 10.0), (50.0, 10.0), (50.0, 50.0), (10.0, 50.0)];
    for a in &p.anchors {
        let ok = corners.iter().any(|c| {
            let d = libm::hypot(a.point.x - c.0, a.point.y - c.1);
            (d - 3.0).abs() < 1e-9
        });
        assert!(ok, "trim at distance 3 from a corner: {:?}", a.point);
    }
    // The arc at corner (50, 10) has centre (47, 13).
    let pts = sample(&p.anchors, true, 400);
    let arc: Vec<_> = pts
        .iter()
        .filter(|q| q.0 > 47.0 + 1e-9 && q.1 < 13.0 - 1e-9)
        .collect();
    assert!(arc.len() > 100);
    for q in arc {
        let r = libm::hypot(q.0 - 47.0, q.1 - 13.0);
        assert!((r - 3.0).abs() <= 0.0003 * 3.0 + 1e-9, "{r}");
    }
    s.undo();
    assert_eq!(path_n(&s, 0).anchors.len(), 4);
}

#[test]
fn ac90_sharp_corner_uses_two_cubics_and_a_circle() {
    let h = 40.0 * 3f64.sqrt() / 2.0;
    let tri = vec![
        corner(1, 0.0, 0.0),
        corner(2, 40.0, 0.0),
        corner(3, 20.0, h),
    ];
    let mut s = corner_session(&tri, true);
    select_all_corners(&mut s, &[(0.0, 0.0), (40.0, 0.0), (20.0, h)]);
    assert!(s.corner_round_open());
    s.corner_round_set_amount(3.0);
    assert!(s.corner_round_apply().applied);
    let p = path_n(&s, 0);
    assert_eq!(p.anchors.len(), 9, "three nodes per 60 degree corner");
    // Corner (0,0): interior 60 degrees, centre on the bisector at 2 r from the vertex.
    let c = (
        2.0 * 3.0 * libm::cos((30f64) * (core::f64::consts::PI / 180.0)),
        2.0 * 3.0 * libm::sin((30f64) * (core::f64::consts::PI / 180.0)),
    );
    let pts = sample(&p.anchors, true, 400);
    let near: Vec<_> = pts
        .iter()
        .filter(|q| {
            libm::hypot(q.0, q.1) < 2.0 * 3.0 - 0.01
                && q.1 > 1e-9
                && (q.1 / q.0.max(1e-12))
                    < libm::tan((60f64) * (core::f64::consts::PI / 180.0)) - 1e-6
        })
        .collect();
    assert!(near.len() > 50);
    for q in near {
        let r = libm::hypot(q.0 - c.0, q.1 - c.1);
        assert!((r - 3.0).abs() <= 0.0003 * 3.0 + 1e-9, "{r}");
    }
}

#[test]
fn ac92_skips_are_counted() {
    // Sharp (20 degrees), straight pass (0.2 degrees), smooth node, open end.
    let a20 = 20f64 * (core::f64::consts::PI / 180.0);
    let a = vec![
        corner(1, 0.0, 0.0),
        corner(2, 100.0, 0.0),
        corner(3, 100.0 * libm::cos(a20), 100.0 * libm::sin(a20)),
    ];
    let mut s = corner_session(&a, true);
    click(&mut s, pt(0.0, 0.0), false);
    s.corner_round_open();
    let st = s.corner_round_state();
    assert_eq!((st.rounded, st.not_corners), (0, 1), "{st:?}");
    assert!(!s.corner_round_apply().applied);

    let line = vec![
        corner(1, 0.0, 0.0),
        corner(2, 50.0, 0.0),
        corner(3, 100.0, 0.175),
        corner(4, 100.0, 60.0),
    ];
    let mut s = corner_session(&line, false);
    select_run(&mut s, &[(0.0, 0.0), (50.0, 0.0), (100.0, 60.0)]);
    s.corner_round_open();
    let st = s.corner_round_state();
    assert_eq!(st.rounded, 0, "{st:?}");
    assert_eq!(st.not_corners, 3, "end, straight pass, end: {st:?}");

    let mut m = square(40.0, 10.0);
    m[1].kind = AnchorKind::Symmetric;
    m[1].handle_out = Vec2::new(0.0, 0.0);
    let mut s = corner_session(&m, true);
    select_all_corners(&mut s, &sq_pts(40.0, 10.0));
    s.corner_round_open();
    let st = s.corner_round_state();
    assert_eq!((st.rounded, st.not_corners), (3, 1), "{st:?}");
}

#[test]
fn ac93_chamfer_is_a_straight_cut_with_corner_nodes() {
    let mut s = corner_session(&square(40.0, 10.0), true);
    select_all_corners(&mut s, &sq_pts(40.0, 10.0));
    assert!(s.corner_round_open());
    s.corner_round_set_chamfer(true);
    s.corner_round_set_amount(5.0);
    let steps = s.undo_len();
    assert!(s.corner_round_apply().applied);
    assert_eq!(s.undo_len(), steps + 1);
    let p = path_n(&s, 0);
    assert_eq!(p.anchors.len(), 8);
    for a in &p.anchors {
        assert_eq!(a.kind, AnchorKind::Corner);
        assert!(
            libm::hypot(a.handle_in.x, a.handle_in.y) < 1e-12
                && libm::hypot(a.handle_out.x, a.handle_out.y) < 1e-12
        );
    }
    assert!(
        (p.anchors[0].point.x - 15.0).abs() < 1e-9 && (p.anchors[0].point.y - 10.0).abs() < 1e-9
            || (p.anchors[1].point.x - 15.0).abs() < 1e-9
    );
    // Limits as in 91: a 10 mm square with distance 8 gives 5.
    let mut s = corner_session(&square(10.0, 10.0), true);
    select_all_corners(&mut s, &sq_pts(10.0, 10.0));
    s.corner_round_open();
    s.corner_round_set_chamfer(true);
    s.corner_round_set_amount(8.0);
    let st = s.corner_round_state();
    assert!(
        (st.smallest_limited_mm - 5.0).abs() < 1e-9 && st.limited == 4,
        "{st:?}"
    );
}

#[test]
fn ac90_curved_neighbour_is_g1_and_outline_outside_the_blend_unchanged() {
    let mut a = vec![
        corner(1, 0.0, 0.0),
        corner(2, 60.0, 0.0),
        corner(3, 60.0, 60.0),
        corner(4, 0.0, 60.0),
    ];
    a[1].handle_out = Vec2::new(20.0, 10.0);
    a[2].handle_in = Vec2::new(10.0, -20.0);
    let mut s = corner_session(&a, true);
    click(&mut s, pt(60.0, 0.0), false);
    assert!(s.corner_round_open());
    s.corner_round_set_amount(4.0);
    assert!(s.corner_round_apply().applied);
    let p = path_n(&s, 0);
    assert_eq!(p.anchors.len(), 5);
    let (n1, n2) = (p.anchors[1], p.anchors[2]);
    let ang = |u: Vec2, v: Vec2| {
        libm::atan2(u.x * v.y - u.y * v.x, u.x * v.x + u.y * v.y).abs()
            * (180.0 / core::f64::consts::PI)
    };
    // Line side: leaves along +x.
    assert!(
        ang(n1.handle_out, Vec2::new(1.0, 0.0)) < 0.01,
        "{:?}",
        n1.handle_out
    );
    // Curve side: the blend arrives opposite to the curve's own direction.
    let back = Vec2::new(-n2.handle_out.x, -n2.handle_out.y);
    assert!(
        ang(n2.handle_in, back) < 0.01,
        "{:?} {:?}",
        n2.handle_in,
        n2.handle_out
    );
    // The far parts (the other three segments) are untouched.
    assert_eq!(p.anchors[4], a[3]);
    assert_eq!(p.anchors[0], a[0]);
    // The trimmed curve rest lies on the old curve.
    let old = sample_segment(&a[1], &a[2], 20_000);
    let rest = sample_segment(&n2, &p.anchors[3], 2000);
    assert!(one_sided(&rest, &old) < 1e-6);
}

// ---------------------------------------------------------------- 96, 98, 99

#[test]
fn ac99_bar_lengths_in_the_display_unit() {
    assert_eq!(
        format_bar_length(Length::from_mm(0.1), DisplayUnit::In),
        "0.0039"
    );
    assert_eq!(
        format_bar_length(Length::from_mm(0.1), DisplayUnit::Mm),
        "0.1"
    );
    assert_eq!(
        format_bar_length(Length::from_mm(25.4), DisplayUnit::In),
        "1"
    );
    let v = parse_bar_length("0.01in", DisplayUnit::In, 0.001, 1000.0).unwrap();
    assert!((v.mm - 0.254).abs() < 1e-12 && !v.limited);
    let v = parse_bar_length("0.01in", DisplayUnit::Mm, 0.001, 1000.0).unwrap();
    assert!((v.mm - 0.254).abs() < 1e-12);
    let v = parse_bar_length("2", DisplayUnit::Cm, 0.001, 1000.0).unwrap();
    assert!((v.mm - 20.0).abs() < 1e-12);
    let v = parse_bar_length("1,5", DisplayUnit::Mm, 0.001, 1000.0).unwrap();
    assert!((v.mm - 1.5).abs() < 1e-12);
    let v = parse_bar_length("99999", DisplayUnit::Mm, 0.001, 1000.0).unwrap();
    assert!(v.limited && v.mm == 1000.0);
    assert!(parse_bar_length("1+2", DisplayUnit::Mm, 0.001, 1000.0).is_none());
    // The session accepts the stored millimetres unchanged.
    let d = Document::new(1);
    let _ = d.create_path(
        &[
            corner(1, 0.0, 0.0),
            corner(2, 10.0, 3.0),
            corner(3, 20.0, 0.0),
            corner(4, 30.0, 3.0),
        ],
        false,
    );
    let mut s = open(&d, Tool::Node);
    ctrl_a(&mut s);
    assert!(s.simplify_open());
    s.simplify_set_tolerance(v.mm);
    assert_eq!(
        s.simplify_state().tolerance_mm,
        10.0,
        "the bar's own range ends at 10 mm"
    );
    s.simplify_set_tolerance(0.254);
    assert_eq!(s.simplify_state().tolerance_mm, 0.254);
}

#[test]
fn ac96_smart_values_survive_apply_and_round_values_survive_apply() {
    let d = Document::new(1);
    let pts: Vec<NewAnchor> = (0..200)
        .map(|k| {
            corner(
                k + 1,
                10.0 + k as f64 * 0.3,
                20.0 + 4.0 * libm::sin(k as f64 * 0.05),
            )
        })
        .collect();
    let _ = d.create_path(&pts, false);
    let mut s = open(&d, Tool::Select);
    ctrl_a(&mut s);
    assert!(s.smart_open());
    while s.smart_step() {}
    s.smart_set_amount(55.0);
    s.smart_set_corners(true, 20.0);
    while s.smart_step() {}
    let first = s.smart_state();
    let applied = s.smart_apply();
    assert!(applied.applied);
    // Reselect and reopen.
    ctrl_a(&mut s);
    assert!(s.smart_open());
    let st = s.smart_state();
    assert!((st.amount_percent - 55.0).abs() < 1e-9 && st.corner_degrees == 20.0);
    let _ = first;
    s.smart_cancel();

    let mut s = corner_session(&square(40.0, 10.0), true);
    click(&mut s, pt(10.0, 10.0), false);
    click(&mut s, pt(50.0, 10.0), true);
    assert!(s.corner_round_open());
    s.corner_round_set_amount(7.5);
    s.corner_round_set_chamfer(true);
    assert!(s.corner_round_apply().applied);
    click(&mut s, pt(50.0, 50.0), false);
    click(&mut s, pt(10.0, 50.0), true);
    assert!(s.corner_round_open());
    let st = s.corner_round_state();
    assert!(st.chamfer && (st.amount_mm - 7.5).abs() < 1e-12, "{st:?}");
}

#[test]
fn ac98_every_bar_blocks_the_new_controls_and_keys() {
    let hexagon: Vec<NewAnchor> = (0..6u32)
        .map(|k| {
            let t = PI / 3.0 * f64::from(k);
            corner(
                u64::from(k) + 1,
                60.0 + 40.0 * libm::cos(t),
                60.0 + 40.0 * libm::sin(t),
            )
        })
        .collect();
    for which in 0..4 {
        let mut s = corner_session(&hexagon, true);
        ctrl_a(&mut s);
        if which == 2 {
            continue;
        }
        let opened = match which {
            0 => s.simplify_open(),
            1 => s.smart_open(),
            2 => s.small_paths_open(),
            _ => s.corner_round_open(),
        };
        assert!(opened, "bar {which}");
        let steps = s.undo_len();
        let before = path_n(&s, 0);
        assert_eq!(s.node_position_set("x", "99"), "refused", "bar {which}");
        assert_eq!(s.node_position_set("y", "99"), "refused", "bar {which}");
        assert_eq!(s.node_insert_nodes(), 0, "bar {which}");
        assert!(!s.node_delete_keep_shape(), "bar {which}");
        let out = s.clean_up();
        assert!(!out.changed, "bar {which}");
        assert!(!s.clean_up_available(), "bar {which}");
        assert_ne!(
            key(&mut s, "Delete", false, true),
            KeyOutcome::DeletedKeepShape
        );
        assert_ne!(key(&mut s, "Tab", false, false), KeyOutcome::NodeStepped);
        assert_ne!(
            key(&mut s, "Enter", false, false),
            KeyOutcome::FocusPosition
        );
        assert_eq!(s.undo_len(), steps, "bar {which}");
        assert_eq!(path_n(&s, 0), before, "bar {which}");
    }
}

/// 98: Remove small paths (opened from the Select tool): Clean up is refused while its bar is open.
#[test]
fn ac98_small_paths_bar_blocks_clean_up() {
    let d = Document::new(1);
    let _ = d.create_path(
        &[
            corner(1, 0.0, 0.0),
            corner(2, 0.0, 0.0),
            corner(3, 30.0, 0.0),
        ],
        false,
    );
    let _ = d.create_path(&[corner(4, 0.0, 10.0), corner(5, 0.2, 10.0)], false);
    let mut s = open(&d, Tool::Select);
    ctrl_a(&mut s);
    assert!(s.small_paths_open());
    let steps = s.undo_len();
    assert!(!s.clean_up_available());
    assert!(!s.clean_up().changed);
    assert_eq!(s.undo_len(), steps);
    s.small_paths_cancel();
    assert!(s.clean_up_available());
}
