//! Budgets of slices 2 to 4 and 6 to 8 of `specs/0159-cutting-plotter` (criteria 30, 44, 55, 75,
//! 83, 91),
//! `specs/0161-cnc-output` criterion 70 (the tool library, CN25),
//! `specs/0160-embroidery` (criteria 33, 45, 54 and 68, `adrs.md` EM12, EM17, EM27) and `specs/0161-cnc-output`
//! (criteria 32, 47, 60 and 94, `adrs.md` CN13, CN21, CN39), in thread CPU time: the Operations view of a family page, its
//! first frame, a frame without an edit, and an edit of one item or of an operation's numbers,
//! each timed through `Session::frame_draw_list` with the Toolpath view off (`0159` `adrs.md`
//! OV7). Asserted in release builds (`--release`), printed in debug.
#![allow(
    clippy::unwrap_used,
    clippy::many_single_char_names,
    clippy::cast_lossless,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    missing_docs
)]

mod cpu_time;

use std::time::Duration;

use curvyo_cutter_core::{
    BROTHER_SCANNCUT_SDX, CRICUT_MAKER_3, CRICUT_MAKER_CUTCUTGO, CutterSettings, Hundredths,
    ItemOutline, JobItem, JobOperation, OpKind, PathOptions, SILHOUETTE_CAMEO_4, build_job,
    plotter_job, plotter_machine,
};
use curvyo_document_core::{
    AnchorId, Document, NewAnchor, NewOperation, NodeId, Page, Point, pack, unpack,
};
use curvyo_editor_wasm::{Session, Tool};
use serde_json::{Value, json};

const TIMED: bool = !cfg!(debug_assertions);
const FRAME: Duration = Duration::from_millis(16);

fn check(name: &str, took: Duration, budget: Duration) {
    eprintln!("{name}: {took:?} (thread CPU, budget {budget:?})");
    if TIMED {
        assert!(took <= budget, "{name}: {took:?} > {budget:?}");
    }
}

/// A document with one output page of `process` (from Add page) and that page.
fn family_document(process: &str) -> (Document, Page) {
    let mut s = Session::new(1);
    s.add_page_of_kind(process, None).unwrap();
    let d = unpack(2, &s.pack("budget").unwrap()).unwrap();
    let page = d
        .manufacturings()
        .into_iter()
        .find(|m| m.process == process)
        .and_then(|m| m.page)
        .unwrap();
    (d, page)
}

fn path(d: &Document, points: &[Point], closed: bool, first: u64) -> NodeId {
    let anchors: Vec<NewAnchor> = points
        .iter()
        .zip(first..)
        .map(|(&p, k)| NewAnchor::corner(AnchorId::new(1, k), p))
        .collect();
    d.create_path(&anchors, closed)
}

fn gon(c: Point, r: f64, n: usize) -> Vec<Point> {
    (0..n)
        .map(|k| {
            let a = k as f64 * std::f64::consts::TAU / n as f64;
            Point::new(c.x + r * libm::cos(a), c.y + r * libm::sin(a))
        })
        .collect()
}

fn operation(d: &Document, page: &Page, kind: &str, index: usize, items: &[NodeId]) -> NodeId {
    let members: Vec<Vec<NodeId>> = items.iter().map(|&id| vec![id]).collect();
    d.add_operation(
        page.kind.manufacturing().unwrap(),
        &NewOperation {
            kind,
            name: &format!("{kind} {}", index + 1),
            settings: None,
        },
        index,
        &members,
    )
    .unwrap()
}

fn session_of(d: &Document, page: &Page) -> Session {
    let mut s = Session::open(3, &pack(d, "budget").unwrap()).unwrap();
    s.resize_viewport(1600.0, 1000.0);
    s.set_tool(Tool::Select);
    assert!(s.activate_page(&page.id));
    s
}

/// A Select move drag of one pointer step from `at`, then its frame.
fn move_step(s: &mut Session, at: Point) -> Duration {
    s.pointer_hover(at, false, false);
    s.pointer_down(at, false);
    let _ = s.frame_draw_list();
    let to = Point::new(at.x + 1.0, at.y + 0.5);
    let ((), took) = cpu_time::cpu_time_of(|| {
        s.pointer_hover(to, false, false);
        let _ = s.frame_draw_list();
    });
    s.pointer_up(to, false, false);
    took
}

/// A whole move drag of the item under `at` one step on, its frame drawn, then the Operations
/// tab's first read after it (the view reads only what it shows: lengths, passes and the time).
fn first_read_after_a_move(s: &mut Session, at: Point, name: &str) -> Duration {
    s.pointer_hover(at, false, false);
    s.pointer_down(at, false);
    let to = Point::new(at.x + 2.0, at.y + 1.0);
    s.pointer_hover(to, false, false);
    s.pointer_up(to, false, false);
    let _ = s.frame_draw_list();
    operations_tab(s, name).0
}

/// The Operations tab's view of the active family page, read twice: the first read after a
/// change and a read with nothing changed (`0159` `adrs.md` OV6: both read the effect cache).
fn operations_tab(s: &Session, name: &str) -> (Duration, Duration) {
    let (view, first) = cpu_time::cpu_time_of(|| s.operations_view());
    assert!(view.is_some());
    let (_, again) = cpu_time::cpu_time_of(|| s.operations_view());
    eprintln!("{name}: the Operations tab's view {first:?}, again {again:?} (thread CPU)");
    (first, again)
}

/// The Toolpath view of the active page pressed and its first frame drawn, then a frame without
/// an edit timed (lead decision 2026-11-30: the view's lists are held per job).
fn toolpath_still_frame(s: &mut Session, name: &str) {
    let page = s.active_page().id;
    assert!(s.toggle_toolpath_view(&page));
    let (_, first) = cpu_time::cpu_time_of(|| s.frame_draw_list());
    eprintln!("{name}: the Toolpath view's first frame {first:?} (thread CPU, not budgeted)");
    let ((), still) = cpu_time::cpu_time_of(|| {
        let _ = s.frame_draw_list();
    });
    check(
        &format!("{name}: a Toolpath view frame without an edit"),
        still,
        FRAME,
    );
}

#[test]
fn p30_a_thousand_cut_items_first_frame_still_frame_and_one_edit() {
    let (d, page) = family_document("curvyo.cutter");
    let o = page.origin;
    // 40 x 25 items over the page (the page's leaves are the items on it).
    let (w, h) = (page.size.width.as_mm(), page.size.height.as_mm());
    let (dx, dy) = ((w - 10.0) / 40.0, (h - 10.0) / 25.0);
    let r = dx.min(dy) * 0.4;
    let centre = |i: usize| {
        Point::new(
            o.x + 5.0 + dx * ((i % 40) as f64 + 0.5),
            o.y + 5.0 + dy * ((i / 40) as f64 + 0.5),
        )
    };
    let items: Vec<NodeId> = (0..1_000)
        .map(|i| path(&d, &gon(centre(i), r, 20), true, i as u64 * 20 + 10))
        .collect();
    operation(&d, &page, "cut", 0, &items);
    let mut s = session_of(&d, &page);
    let (list, first) = cpu_time::cpu_time_of(|| s.frame_draw_list());
    assert!(list.triangles.len() > 1_000, "every item drawn");
    check(
        "0159 30 a: first Operations view frame",
        first,
        Duration::from_millis(100),
    );
    let ((), still) = cpu_time::cpu_time_of(|| {
        let _ = s.frame_draw_list();
    });
    check("0159 30 b: a frame without an edit", still, FRAME);
    assert_eq!(
        s.plotter_regenerations_for_tests(),
        1_000,
        "every item built once"
    );
    let c = centre(0);
    if std::env::var_os("CURVYO_BASELINE").is_some() {
        s.toggle_operations_view(&page.id);
        let _ = s.frame_draw_list();
        let base = move_step(&mut s, Point::new(c.x + r, c.y));
        eprintln!("baseline move step without the Operations view: {base:?}");
        s.toggle_operations_view(&page.id);
        let _ = s.frame_draw_list();
    }
    let drag = move_step(&mut s, Point::new(c.x + r, c.y));
    check("0159 30 c: one move-drag step", drag, FRAME);
    let read = first_read_after_a_move(&mut s, Point::new(c.x + r + 1.0, c.y + 0.5), "0159 30 c");
    check(
        "0159 30 c: the Operations tab's first read after a move",
        read,
        FRAME,
    );
    let _ = s.frame_draw_list();
    let _ = s.plotter_regenerations_for_tests();
    let c = centre(500);
    let at = Point::new(c.x + r, c.y);
    s.pointer_hover(at, false, false);
    s.pointer_down(at, false);
    s.pointer_up(at, false, false);
    let _ = s.frame_draw_list();
    s.press_plotter_kind("draw", false).unwrap();
    let ((), assign) = cpu_time::cpu_time_of(|| {
        let _ = s.frame_draw_list();
    });
    assert_eq!(
        s.plotter_regenerations_for_tests(),
        1,
        "the assigned item only"
    );
    check("0159 30 c: one assign", assign, FRAME);
    // One pointer step of a node drag of one item's node: the item rebuilt in its live slot.
    let c = centre(250);
    let node = Point::new(c.x + r, c.y);
    s.pointer_hover(node, false, false);
    s.pointer_down(node, false);
    s.pointer_up(node, false, false);
    s.set_tool(Tool::Node);
    let _ = s.frame_draw_list();
    s.pointer_hover(node, false, false);
    s.pointer_down(node, false);
    let _ = s.frame_draw_list();
    let _ = s.plotter_regenerations_for_tests();
    let ((), step) = cpu_time::cpu_time_of(|| {
        s.pointer_hover(Point::new(node.x + 0.5, node.y + 0.3), false, false);
        let _ = s.frame_draw_list();
    });
    assert_eq!(
        s.plotter_regenerations_for_tests(),
        1,
        "the dragged item only"
    );
    check("0159 30 c: one node-drag step", step, FRAME);
    s.pointer_up(Point::new(node.x + 0.5, node.y + 0.3), false, false);
    s.set_tool(Tool::Select);
    toolpath_still_frame(&mut s, "0159 30 b");
}

fn stitch_settings(kind: &str) -> Value {
    match kind {
        "tatami" => json!({"angle_deg": 0, "row_spacing_mm": 0.25, "thread_colour": "#C8102E"}),
        // `0160` criterion 54: Lines 50, Spacing 1 mm.
        "ripple" => {
            json!({"lines": 50, "spacing_mm": 1.0, "direction": "inward", "stitch_length_mm": 2.5, "thread_colour": "#1E50A0"})
        }
        _ => json!({"thread_colour": "#1E50A0"}),
    }
}

fn embroidery_session(
    kind: &str,
    items: impl Fn(&Document, Point) -> Vec<NodeId>,
) -> (Session, NodeId, Vec<NodeId>) {
    let (d, page) = family_document("curvyo.embroidery");
    let items = items(&d, page.origin);
    let op = operation(&d, &page, kind, 0, &items);
    let Value::Object(value) = stitch_settings(kind) else {
        unreachable!()
    };
    d.write_operation_settings(
        curvyo_document_core::SettingsStep::EditSettings,
        &[curvyo_document_core::SettingsWrite {
            operation: op,
            value: Some(value),
        }],
    )
    .unwrap();
    let s = session_of(&d, &page);
    (s, op, items)
}

fn square(d: &Document, at: Point, side: f64, first: u64) -> NodeId {
    let pts = [
        at,
        Point::new(at.x + side, at.y),
        Point::new(at.x + side, at.y + side),
        Point::new(at.x, at.y + side),
    ];
    path(d, &pts, true, first)
}

#[test]
fn e33_a_a_frame_with_twenty_thousand_held_stitches() {
    let (mut s, _, _) = embroidery_session("tatami", |d, o| {
        (0..20)
            .map(|i| {
                let at = Point::new(
                    o.x + 5.0 + (i % 4) as f64 * 35.0,
                    o.y + 5.0 + (i / 4) as f64 * 35.0,
                );
                square(d, at, 30.0, i as u64 * 10 + 10)
            })
            .collect()
    });
    let first = s.frame_draw_list();
    assert_eq!(
        s.stitch_regenerations_for_tests(),
        20,
        "every square on the page"
    );
    // Each stitch is two quads (its casing and its thread), 12 vertices.
    let stitches = first.triangles.len() / 12;
    assert!(stitches >= 20_000, "{stitches} stitches");
    let ((), still) = cpu_time::cpu_time_of(|| {
        let _ = s.frame_draw_list();
    });
    check("0160 33 a: a frame without an edit", still, FRAME);
    let (_, again) = operations_tab(&s, "0160 33 a");
    check("0160 33 a: the Operations tab's view again", again, FRAME);
    toolpath_still_frame(&mut s, "0160 33 a");
    // A play frame: the held stitches cut at the head.
    let _ = s.set_embroidery_play(10_000);
    let ((), play) = cpu_time::cpu_time_of(|| {
        let _ = s.frame_draw_list();
    });
    check(
        "0160 33 a: a Toolpath view frame at a new play position",
        play,
        FRAME,
    );
}

/// A running line 1 m long in 40 strokes of 25 mm.
fn metre_line(d: &Document, o: Point) -> NodeId {
    let pts: Vec<Point> = (0..=40)
        .map(|k| {
            Point::new(
                o.x + 10.0 + if k % 2 == 0 { 0.0 } else { 25.0 },
                o.y + 5.0 + f64::from(k) * 0.01,
            )
        })
        .collect();
    path(d, &pts, false, 10)
}

#[test]
fn e33_b_one_running_line_of_a_metre_rebuilt_after_a_move() {
    let (mut s, _, items) = embroidery_session("running", |d, o| vec![metre_line(d, o)]);
    let _ = s.frame_draw_list();
    let _ = s.stitch_regenerations_for_tests();
    let at = first_anchor(&s, items[0]);
    let took = release_rebuild(&mut s, at);
    assert_eq!(s.stitch_regenerations_for_tests(), 1);
    check("0160 33 b: a 1 m running line rebuilt", took, FRAME);
}

#[test]
fn e33_b_one_tatami_of_100_mm_rebuilt_after_a_move() {
    let (mut s, _, items) = embroidery_session("tatami", |d, o| {
        vec![square(d, Point::new(o.x + 20.0, o.y + 20.0), 100.0, 10)]
    });
    let _ = s.frame_draw_list();
    let _ = s.stitch_regenerations_for_tests();
    let at = first_anchor(&s, items[0]);
    let took = release_rebuild(&mut s, at);
    assert_eq!(s.stitch_regenerations_for_tests(), 1);
    check(
        "0160 33 b: a 100 x 100 mm tatami rebuilt",
        took,
        Duration::from_millis(25),
    );
}

#[test]
fn e45_a_bean_and_a_zigzag_on_a_metre_line_rebuilt_after_a_move() {
    for kind in ["bean", "zigzag"] {
        let (mut s, _, items) = embroidery_session(kind, |d, o| vec![metre_line(d, o)]);
        let _ = s.frame_draw_list();
        let _ = s.stitch_regenerations_for_tests();
        let at = first_anchor(&s, items[0]);
        let took = release_rebuild(&mut s, at);
        assert_eq!(s.stitch_regenerations_for_tests(), 1);
        check(&format!("0160 45: a 1 m {kind} line rebuilt"), took, FRAME);
        let ((), still) = cpu_time::cpu_time_of(|| {
            let _ = s.frame_draw_list();
        });
        check(
            &format!("0160 45: a {kind} frame without an edit"),
            still,
            FRAME,
        );
    }
}

/// What a budget case draws: an item on the page at its origin.
type ItemOf = fn(&Document, Point) -> NodeId;

/// `0160` criterion 54 (`adrs.md` EM17): an E-stitch on a 1 m line and a Ripple of a 100 x 100 mm
/// square with Lines 50 and Spacing 1 mm, each rebuilt after a move, and a frame without an edit.
#[test]
fn e54_an_e_stitch_on_a_metre_line_and_a_ripple_of_100_mm_rebuilt_after_a_move() {
    let cases: [(&str, ItemOf, Duration); 2] = [
        ("e_stitch", metre_line, FRAME),
        (
            "ripple",
            |d, o| square(d, Point::new(o.x + 20.0, o.y + 20.0), 100.0, 10),
            Duration::from_millis(25),
        ),
    ];
    for (kind, item, budget) in cases {
        let (mut s, _, items) = embroidery_session(kind, |d, o| vec![item(d, o)]);
        let _ = s.frame_draw_list();
        let _ = s.stitch_regenerations_for_tests();
        let at = first_anchor(&s, items[0]);
        let took = release_rebuild(&mut s, at);
        assert_eq!(s.stitch_regenerations_for_tests(), 1);
        check(&format!("0160 54: the {kind} item rebuilt"), took, budget);
        let ((), still) = cpu_time::cpu_time_of(|| {
            let _ = s.frame_draw_list();
        });
        check(
            &format!("0160 54: a {kind} frame without an edit"),
            still,
            FRAME,
        );
    }
}

/// A Manual path of 10,000 nodes: 100 rows of 100 nodes 1 mm apart, the rows 2 mm apart.
fn ten_thousand_nodes(d: &Document, o: Point) -> NodeId {
    let pts: Vec<Point> = (0..10_000)
        .map(|k| {
            let (row, col) = (k / 100, k % 100);
            let x = if row % 2 == 0 { col } else { 99 - col };
            Point::new(o.x + 10.0 + f64::from(x), o.y + 10.0 + 2.0 * f64::from(row))
        })
        .collect();
    path(d, &pts, false, 10)
}

#[test]
fn e45_a_manual_stitch_of_ten_thousand_nodes_rebuilt_after_a_move() {
    let (mut s, _, items) = embroidery_session("manual", |d, o| vec![ten_thousand_nodes(d, o)]);
    let first = s.frame_draw_list();
    assert!(
        first.triangles.len() > 10_000 * 6,
        "every needle point drawn"
    );
    let _ = s.stitch_regenerations_for_tests();
    // The release commits 10,000 anchors to the document; the budget is the stitches' rebuild
    // and draw in the frame after it (EM17: one pass without flattening).
    let at = first_anchor(&s, items[0]);
    s.pointer_hover(at, false, false);
    s.pointer_down(at, false);
    let to = Point::new(at.x + 2.0, at.y + 1.0);
    s.pointer_hover(to, false, false);
    let _ = s.frame_draw_list();
    let _ = s.stitch_regenerations_for_tests();
    let ((), release) = cpu_time::cpu_time_of(|| s.pointer_up(to, false, false));
    eprintln!("0160 45: the release of a 10,000-node move: {release:?} (not budgeted)");
    let ((), took) = cpu_time::cpu_time_of(|| {
        let _ = s.frame_draw_list();
    });
    assert_eq!(s.stitch_regenerations_for_tests(), 1);
    check("0160 45: a Manual of 10,000 nodes rebuilt", took, FRAME);
    let ((), still) = cpu_time::cpu_time_of(|| {
        let _ = s.frame_draw_list();
    });
    check("0160 45: a Manual frame without an edit", still, FRAME);
}

#[test]
fn e33_c_a_number_change_on_twenty_tatamis_within_500_ms() {
    let (mut s, op, _) = embroidery_session("tatami", |d, o| {
        (0..20)
            .map(|i| {
                let at = Point::new(o.x + 5.0 + i as f64 * 2.0, o.y + 5.0 + i as f64 * 2.0);
                square(d, at, 100.0, i as u64 * 10 + 10)
            })
            .collect()
    });
    let _ = s.frame_draw_list();
    let _ = s.stitch_regenerations_for_tests();
    let ((), took) = cpu_time::cpu_time_of(|| {
        assert_eq!(s.edit_embroidery_setting(op, "angle_deg", "45"), Ok(true));
        let _ = s.frame_draw_list();
    });
    assert_eq!(s.stitch_regenerations_for_tests(), 20);
    check(
        "0160 33 c: a number change on 20 tatamis",
        took,
        Duration::from_millis(500),
    );
}

/// A move drag of the item under `at` released one step on; the release and its frame timed.
fn release_rebuild(s: &mut Session, at: Point) -> Duration {
    s.pointer_hover(at, false, false);
    s.pointer_down(at, false);
    let to = Point::new(at.x + 2.0, at.y + 1.0);
    s.pointer_hover(to, false, false);
    let _ = s.frame_draw_list();
    let _ = s.stitch_regenerations_for_tests();
    let ((), took) = cpu_time::cpu_time_of(|| {
        s.pointer_up(to, false, false);
        let _ = s.frame_draw_list();
    });
    took
}

/// The first anchor's point of the path `id`, where a press hits it.
fn first_anchor(s: &Session, id: NodeId) -> Point {
    let d = unpack(9, &s.pack("budget").unwrap()).unwrap();
    let Some(curvyo_document_core::ObjectSnapshot::Path(p)) = d.object(id) else {
        panic!("a path")
    };
    p.anchors[0].point
}

#[test]
fn c32_a_thousand_profile_items_first_frame_still_frame_one_edit_and_a_diameter_change() {
    let (d, page) = family_document("curvyo.cnc");
    let o = page.origin;
    let (w, h) = (page.size.width.as_mm(), page.size.height.as_mm());
    let (dx, dy) = ((w - 20.0) / 40.0, (h - 20.0) / 25.0);
    let r = dx.min(dy) * 0.3;
    let centre = |i: usize| {
        Point::new(
            o.x + 10.0 + dx * ((i % 40) as f64 + 0.5),
            o.y + 10.0 + dy * ((i / 40) as f64 + 0.5),
        )
    };
    let items: Vec<NodeId> = (0..1_000)
        .map(|i| path(&d, &gon(centre(i), r, 20), true, i as u64 * 20 + 10))
        .collect();
    let op = operation(&d, &page, "profile", 0, &items);
    let mut s = session_of(&d, &page);
    let (_, first) = cpu_time::cpu_time_of(|| s.frame_draw_list());
    assert_eq!(
        s.cnc_regenerations_for_tests(),
        1_000,
        "every item cut once"
    );
    check(
        "0161 32 a: first Operations view frame",
        first,
        Duration::from_millis(100),
    );
    let ((), still) = cpu_time::cpu_time_of(|| {
        let _ = s.frame_draw_list();
    });
    check("0161 32 b: a frame without an edit", still, FRAME);
    let (_, again) = operations_tab(&s, "0161 32 b");
    check("0161 32 b: the Operations tab's view again", again, FRAME);
    let c = centre(0);
    let drag = move_step(&mut s, Point::new(c.x + r, c.y));
    check("0161 32 c: one move-drag step", drag, FRAME);
    let read = first_read_after_a_move(&mut s, Point::new(c.x + r + 1.0, c.y + 0.5), "0161 32 c");
    check(
        "0161 32 c: the Operations tab's first read after a move",
        read,
        Duration::from_millis(50),
    );
    // Since `0161` slice 5 the built-ins are read-only: the operation runs an own tool.
    let own = s.add_cnc_tool("flat", [32; 16]).unwrap();
    assert_eq!(s.edit_cnc_setting(op, "tool", &own), Ok(true));
    let _ = s.frame_draw_list();
    let _ = s.cnc_regenerations_for_tests();
    assert_eq!(s.edit_cnc_tool(&own, "diameter_mm", "2"), Ok(true));
    let ((), diameter) = cpu_time::cpu_time_of(|| {
        let _ = s.frame_draw_list();
    });
    assert_eq!(s.cnc_regenerations_for_tests(), 1_000);
    check(
        "0161 32 d: a tool diameter change",
        diameter,
        Duration::from_millis(100),
    );
    // A Side change of an operation that holds one item alone.
    let c = centre(500);
    let at = Point::new(c.x + r, c.y);
    s.pointer_hover(at, false, false);
    s.pointer_down(at, false);
    s.pointer_up(at, false, false);
    let alone = s.press_cnc_profile("inside", true).unwrap();
    let _ = s.frame_draw_list();
    let _ = s.cnc_regenerations_for_tests();
    assert_eq!(s.edit_cnc_setting(alone, "side", "outside"), Ok(true));
    let ((), side) = cpu_time::cpu_time_of(|| {
        let _ = s.frame_draw_list();
    });
    assert_eq!(s.cnc_regenerations_for_tests(), 1);
    check("0161 32 c: a Side change of one item", side, FRAME);
    toolpath_still_frame(&mut s, "0161 32 b");
}

/// `0161` criterion 115 in the session: the page of 1,000 Profile items of 20 nodes (as
/// criterion 32 a) with its Toolpath view and Material on.
#[test]
fn c115_b_the_map_of_a_thousand_profile_items_in_the_session() {
    let (d, page) = family_document("curvyo.cnc");
    let o = page.origin;
    let (w, h) = (page.size.width.as_mm(), page.size.height.as_mm());
    let (dx, dy) = ((w - 20.0) / 40.0, (h - 20.0) / 25.0);
    let r = dx.min(dy) * 0.3;
    let items: Vec<NodeId> = (0..1_000)
        .map(|i| {
            let c = Point::new(
                o.x + 10.0 + dx * ((i % 40) as f64 + 0.5),
                o.y + 10.0 + dy * ((i / 40) as f64 + 0.5),
            );
            path(&d, &gon(c, r, 20), true, i as u64 * 20 + 10)
        })
        .collect();
    operation(&d, &page, "profile", 0, &items);
    let mut s = session_of(&d, &page);
    let page = s.active_page().id;
    assert!(s.toggle_toolpath_view(&page));
    let _ = s.frame_draw_list();
    material_frames(&mut s);
}

/// A rectangle over the whole active page drawn with the Rectangle tool and converted to the
/// page's stock (`specs/5mrn-cnc-stock-on-canvas` criterion 2).
fn whole_page_stock(s: &mut Session) {
    let page = s.active_page();
    let (o, w, h) = (
        page.origin,
        page.size.width.as_mm(),
        page.size.height.as_mm(),
    );
    s.set_tool(Tool::Rectangle);
    s.pointer_down(Point::new(o.x, o.y), false);
    s.pointer_up(Point::new(o.x + w, o.y + h), false, false);
    s.set_tool(Tool::Select);
    assert_eq!(s.selected_object_count(), 1);
    assert!(s.toggle_stock());
}

/// `0161` criterion 131 (a), `specs/5mrn-cnc-stock-on-canvas` ST6: a Thickness edit re-checks the
/// job of 1,000 Profile items.
#[test]
fn c131_a_a_stock_field_change_rechecks_a_thousand_profile_items() {
    let (mut s, _, _) = c70_page();
    whole_page_stock(&mut s);
    let _ = s.cnc_view_json();
    let ((), took) = cpu_time::cpu_time_of(|| {
        assert_eq!(s.edit_stock_thickness("8"), Ok(true));
        let _ = s.cnc_view_json();
    });
    check(
        "0161 131 (a): a stock field change on 1,000 Profile items",
        took,
        Duration::from_millis(50),
    );
}

/// `0161` criterion 131 (b): criterion 115's map of 1,000 Profile items built from a stock over
/// the whole work area.
#[test]
fn c131_b_the_map_with_stock_of_a_thousand_profile_items() {
    let (d, page) = family_document("curvyo.cnc");
    let o = page.origin;
    let (w, h) = (page.size.width.as_mm(), page.size.height.as_mm());
    let (dx, dy) = ((w - 20.0) / 40.0, (h - 20.0) / 25.0);
    let r = dx.min(dy) * 0.3;
    let items: Vec<NodeId> = (0..1_000)
        .map(|i| {
            let c = Point::new(
                o.x + 10.0 + dx * ((i % 40) as f64 + 0.5),
                o.y + 10.0 + dy * ((i / 40) as f64 + 0.5),
            );
            path(&d, &gon(c, r, 20), true, i as u64 * 20 + 10)
        })
        .collect();
    operation(&d, &page, "profile", 0, &items);
    let mut s = session_of(&d, &page);
    whole_page_stock(&mut s);
    let page = s.active_page().id;
    assert!(s.toggle_toolpath_view(&page));
    let _ = s.frame_draw_list();
    material_frames(&mut s);
}

/// `0161` criterion 115 in the session: the map built in ticks (each about 8 ms), the map drawn
/// with the Toolpath view (a still frame within 16 ms) and a Play frame.
fn material_frames(s: &mut Session) {
    assert!(s.toggle_cnc_material());
    let (mut worst, mut total, mut ticks) = (Duration::ZERO, Duration::ZERO, 0);
    while s.job_pending() {
        let (_, spent) = cpu_time::cpu_time_of(|| s.advance_job());
        worst = worst.max(spent);
        total += spent;
        ticks += 1;
        assert!(ticks < 10_000);
    }
    eprintln!("0161 115: the map of 1,000 Profile items in {ticks} ticks, {total:?} (thread CPU)");
    check(
        "0161 115: one tick of the map's build",
        worst,
        Duration::from_millis(8),
    );
    let (_, first) = cpu_time::cpu_time_of(|| s.frame_draw_list());
    eprintln!("0161 115: the first frame with the map {first:?} (thread CPU, not budgeted)");
    let ((), still) = cpu_time::cpu_time_of(|| {
        let _ = s.frame_draw_list();
    });
    check("0161 115: a frame with the map", still, FRAME);
    s.set_play_position(0.5);
    let _ = s.frame_draw_list();
    s.set_play_position(0.501);
    let ((), frame) = cpu_time::cpu_time_of(|| {
        let _ = s.frame_draw_list();
    });
    check("0161 115: a Play frame with the map", frame, FRAME);
    three_d_frames(s);
}

/// `0161` criterion 123 (`adrs.md` CN47) on criterion 115's map, run against the 3D preview
/// panel (`specs/aavx-cnc-3d-preview-panel` criterion 11): opening it chooses the levels and hands
/// over the atlas, an orbit or zoom frame, a Play frame's tile rebuild; a closed panel builds no
/// frame.
fn three_d_frames(s: &mut Session) {
    assert!(
        s.cnc_panel_frame(true).is_none(),
        "a closed panel costs nothing"
    );
    assert!(s.toggle_cnc_panel());
    s.set_cnc_panel_size(640.0, 400.0);
    let (frame, enter) = cpu_time::cpu_time_of(|| s.cnc_panel_frame(false).unwrap());
    assert!(frame.reset && !frame.uploads.is_empty());
    check(
        "aavx 11: opening the panel (levels and atlas)",
        enter,
        Duration::from_millis(300),
    );
    let ((), orbit) = cpu_time::cpu_time_of(|| {
        s.cnc_panel_drag(30.0, 10.0, false);
        let _ = s.cnc_panel_frame(false).unwrap();
    });
    check("aavx 11: an orbit frame", orbit, FRAME);
    let ((), zoom) = cpu_time::cpu_time_of(|| {
        s.cnc_panel_wheel(1.0, 320.0, 200.0);
        let _ = s.cnc_panel_frame(false).unwrap();
    });
    check("aavx 11: a zoom frame", zoom, FRAME);
    s.set_cnc_panel_position(0.5);
    let _ = s.cnc_panel_frame(false);
    s.set_cnc_panel_position(0.502);
    let (played, frame) = cpu_time::cpu_time_of(|| s.cnc_panel_frame(false).unwrap());
    assert!(!played.reset);
    check("aavx 11: a Play frame in the panel", frame, FRAME);
    s.close_cnc_panel();
    assert!(s.cnc_panel_frame(true).is_none());
}

/// `0159` criterion 44 (`adrs.md` PL20): 1,000 Perforate items of 20 nodes and about 100 mm (about
/// 33 dashes each), and the job of 1,000 Cut items with Blade offset 0.25 mm and Overcut 1 mm.
#[test]
fn p44_a_thousand_perforate_items_and_a_thousand_knife_paths() {
    let (d, page) = family_document("curvyo.cutter");
    let o = page.origin;
    let (w, h) = (page.size.width.as_mm(), page.size.height.as_mm());
    let (dx, dy) = ((w - 40.0) / 40.0, (h - 40.0) / 25.0);
    // A 20-gon of radius 16 mm is about 100 mm long; the items overlap, as the budget allows.
    let r = 16.0;
    let centre = |i: usize| {
        Point::new(
            o.x + 20.0 + dx * ((i % 40) as f64 + 0.5),
            o.y + 20.0 + dy * ((i / 40) as f64 + 0.5),
        )
    };
    let items: Vec<NodeId> = (0..1_000)
        .map(|i| path(&d, &gon(centre(i), r, 20), true, i as u64 * 20 + 10))
        .collect();
    operation(&d, &page, "perforate", 0, &items);
    let mut s = session_of(&d, &page);
    let (list, first) = cpu_time::cpu_time_of(|| s.frame_draw_list());
    assert!(list.triangles.len() > 33_000, "every dash drawn");
    check(
        "0159 44 a: first Operations view frame",
        first,
        Duration::from_millis(100),
    );
    let ((), still) = cpu_time::cpu_time_of(|| {
        let _ = s.frame_draw_list();
    });
    check("0159 44 b: a frame without an edit", still, FRAME);
    let c = centre(0);
    let drag = move_step(&mut s, Point::new(c.x + r, c.y));
    check("0159 44 c: one move-drag step", drag, FRAME);

    let mut options = PathOptions::default();
    options.knife.blade_offset = Hundredths::new(25);
    options.knife.overcut = Hundredths::new(100);
    let corner = |p: Point| {
        (
            p,
            curvyo_document_core::Vec2::ZERO,
            curvyo_document_core::Vec2::ZERO,
        )
    };
    let cut = JobOperation {
        name: "Cut 1".to_owned(),
        kind: OpKind::Cut,
        settings: CutterSettings::defaults(&CRICUT_MAKER_3.profile().values),
        options,
        items: (0..1_000)
            .map(|i| JobItem {
                outlines: vec![ItemOutline {
                    anchors: gon(centre(i), 4.0, 20).into_iter().map(corner).collect(),
                    closed: true,
                }],
                stacking: i as u32,
                design: i as u32,
            })
            .collect(),
        material: None,
    };
    let (job, took) = cpu_time::cpu_time_of(|| build_job(std::slice::from_ref(&cut)));
    assert_eq!(job.operations[0].paths.len(), 1_000);
    check(
        "0159 44 d: the job of 1,000 knife paths",
        took,
        Duration::from_millis(150),
    );
}

/// `0159` criterion 75 (`adrs.md` PL26): the GPGL file of 1,000 Cut items with Blade offset
/// 0.25 mm and Overcut 1 mm on a Cameo 4 page, built and written.
#[test]
fn p75_the_gpgl_file_of_a_thousand_knife_paths() {
    let values = SILHOUETTE_CAMEO_4.profile().values;
    let page = values.page_size();
    let mut options = PathOptions::default();
    options.knife.blade_offset = Hundredths::new(25);
    options.knife.overcut = Hundredths::new(100);
    let corner = |p: Point| {
        (
            p,
            curvyo_document_core::Vec2::ZERO,
            curvyo_document_core::Vec2::ZERO,
        )
    };
    let centre = |i: usize| Point::new(8.0 + 9.5 * (i % 30) as f64, 8.0 + 8.5 * (i / 30) as f64);
    let cut = JobOperation {
        name: "Cut 1".to_owned(),
        kind: OpKind::Cut,
        settings: CutterSettings::defaults(&values),
        options,
        items: (0..1_000)
            .map(|i| JobItem {
                outlines: vec![ItemOutline {
                    anchors: gon(centre(i), 4.0, 20).into_iter().map(corner).collect(),
                    closed: true,
                }],
                stacking: i as u32,
                design: i as u32,
            })
            .collect(),
        material: None,
    };
    let (text, took) = cpu_time::cpu_time_of(|| {
        let job = build_job(std::slice::from_ref(&cut));
        machine_formats_core::plotter::write_gpgl(
            &plotter_job(&job, &values, page, "page"),
            &plotter_machine(&values),
        )
    });
    assert!(text.matches('M').count() > 1_000, "every path written");
    check(
        "0159 75: the GPGL file of 1,000 knife paths",
        took,
        Duration::from_millis(150),
    );
}

/// `0159` criterion 83 (`adrs.md` PL27): the DXF of 1,000 Cut items of 20 nodes each on a
/// `ScanNCut` page, built and written.
#[test]
fn p83_the_dxf_of_a_thousand_cut_items() {
    let values = BROTHER_SCANNCUT_SDX.profile().values;
    let page = values.page_size();
    let corner = |p: Point| {
        (
            p,
            curvyo_document_core::Vec2::ZERO,
            curvyo_document_core::Vec2::ZERO,
        )
    };
    let centre = |i: usize| Point::new(8.0 + 9.5 * (i % 30) as f64, 8.0 + 8.5 * (i / 30) as f64);
    let cut = JobOperation {
        name: "Cut 1".to_owned(),
        kind: OpKind::Cut,
        settings: CutterSettings::defaults(&values),
        options: PathOptions::default().for_output(true),
        items: (0..1_000)
            .map(|i| JobItem {
                outlines: vec![ItemOutline {
                    anchors: gon(centre(i), 4.0, 20).into_iter().map(corner).collect(),
                    closed: true,
                }],
                stacking: i as u32,
                design: i as u32,
            })
            .collect(),
        material: None,
    };
    let (text, took) = cpu_time::cpu_time_of(|| {
        let job = build_job(std::slice::from_ref(&cut));
        machine_formats_core::plotter::write_dxf(&plotter_job(&job, &values, page, "page"))
    });
    assert_eq!(
        text.matches("POLYLINE").count(),
        1_000,
        "every path written"
    );
    check(
        "0159 83: the DXF of 1,000 Cut items",
        took,
        Duration::from_millis(100),
    );
}

/// `0159` criterion 91 (`adrs.md` PL28): the `CutcutGo` file of 1,000 Cut items of 20 nodes each,
/// built and written; and the virtual GRBL runs each `CutcutGo` golden in less thread CPU time
/// than its machine time (`0161` criterion 18).
#[test]
fn p91_the_cutcutgo_file_of_a_thousand_cut_items_and_the_goldens_on_the_virtual_grbl() {
    use curvyo_connector_core::virtual_grbl::{GrblSettings, VirtualGrbl};
    let values = CRICUT_MAKER_CUTCUTGO.profile().values;
    let corner = |p: Point| {
        (
            p,
            curvyo_document_core::Vec2::ZERO,
            curvyo_document_core::Vec2::ZERO,
        )
    };
    let centre = |i: usize| Point::new(8.0 + 9.5 * (i % 30) as f64, 8.0 + 8.5 * (i / 30) as f64);
    let cut = JobOperation {
        name: "Cut 1".to_owned(),
        kind: OpKind::Cut,
        settings: CutterSettings::defaults(&values),
        options: PathOptions::default(),
        items: (0..1_000)
            .map(|i| JobItem {
                outlines: vec![ItemOutline {
                    anchors: gon(centre(i), 4.0, 20).into_iter().map(corner).collect(),
                    closed: true,
                }],
                stacking: i as u32,
                design: i as u32,
            })
            .collect(),
        material: None,
    };
    let (text, took) = cpu_time::cpu_time_of(|| {
        let job = build_job(std::slice::from_ref(&cut));
        machine_formats_core::plotter::write_cutcutgo(
            &plotter_job(&job, &values, values.page_size(), "Budget"),
            &plotter_machine(&values),
        )
    });
    assert!(
        text.matches("G1 Z-10").count() >= 1_000,
        "every path written"
    );
    check(
        "0159 91: the CutcutGo file of 1,000 Cut items",
        took,
        Duration::from_millis(100),
    );
    for golden in [
        include_str!("../../curvyo-cutter-core/tests/fixtures/cutter_cutcutgo_cut_draw.nc"),
        include_str!("../../curvyo-cutter-core/tests/fixtures/cutter_cutcutgo_perforate.nc"),
    ] {
        let mut settings = GrblSettings::default();
        settings.set(130, "340").unwrap();
        settings.set(132, "10").unwrap();
        let mut g = VirtualGrbl::new(settings);
        g.take_output();
        let ((), took) = cpu_time::cpu_time_of(|| {
            for line in golden.lines() {
                g.receive(format!("{line}\n").as_bytes());
                for _ in 0..1_000_000 {
                    let out = g.advance(0.05);
                    if out.windows(2).any(|w| w == b"ok") && !g.moving() {
                        break;
                    }
                }
            }
        });
        let machine = Duration::from_secs_f64(g.busy_time().get());
        assert!(g.faults.is_empty(), "{:?}", g.faults);
        check(
            "0159 91: a CutcutGo golden on the virtual GRBL",
            took,
            machine,
        );
    }
}

/// `0159` criterion 55 (`adrs.md` PL20): 1,000 Deboss items as criterion 44 (a) to (c), and a
/// Tools switch in the Machines tab followed by the page, its Select bar and frame.
#[test]
fn p55_a_thousand_deboss_items_and_a_tools_switch() {
    let (d, page) = family_document("curvyo.cutter");
    let o = page.origin;
    let (w, h) = (page.size.width.as_mm(), page.size.height.as_mm());
    let (dx, dy) = ((w - 40.0) / 40.0, (h - 40.0) / 25.0);
    let r = 16.0;
    let centre = |i: usize| {
        Point::new(
            o.x + 20.0 + dx * ((i % 40) as f64 + 0.5),
            o.y + 20.0 + dy * ((i / 40) as f64 + 0.5),
        )
    };
    let items: Vec<NodeId> = (0..1_000)
        .map(|i| path(&d, &gon(centre(i), r, 20), true, i as u64 * 20 + 10))
        .collect();
    operation(&d, &page, "deboss", 0, &items);
    let mut s = session_of(&d, &page);
    let copy = s.duplicate_machine(CRICUT_MAKER_3.id, [5; 16], 1).unwrap();
    assert!(s.pick_plotter_profile(&copy));
    let (list, first) = cpu_time::cpu_time_of(|| s.frame_draw_list());
    assert!(list.triangles.len() > 20_000, "every item drawn");
    check(
        "0159 55 a: first Operations view frame of 1,000 Deboss items",
        first,
        Duration::from_millis(100),
    );
    let ((), still) = cpu_time::cpu_time_of(|| {
        let _ = s.frame_draw_list();
    });
    check("0159 55 b: a frame without an edit", still, FRAME);
    let c = centre(0);
    let drag = move_step(&mut s, Point::new(c.x + r, c.y));
    check("0159 55 c: one move-drag step", drag, FRAME);
    let _ = s.frame_draw_list();
    let _ = s.plotter_regenerations_for_tests();
    // The commands (library write, Update pages, the panel's view) are timed and printed; the
    // budget is the redraw of the Select bar's kinds and the Operations view (criterion 55).
    let _ = operations_tab(&s, "0159 55 before the switch");
    let ((), switch) = cpu_time::cpu_time_of(|| {
        assert!(s.set_machine_value(&copy, "foil_tool", "off", 2).is_ok());
    });
    let ((), update) = cpu_time::cpu_time_of(|| assert!(s.follow_machine()));
    eprintln!(
        "0159 55: the switch {switch:?} and Update pages {update:?} (thread CPU, not budgeted)"
    );
    let ((), redraw) = cpu_time::cpu_time_of(|| {
        let _ = s.frame_draw_list();
    });
    assert_eq!(
        s.plotter_regenerations_for_tests(),
        0,
        "a profile edit regenerates nothing"
    );
    check("0159 55: the frame after a Tools switch", redraw, FRAME);
    let (tab, _) = operations_tab(&s, "0159 55 after the switch");
    check(
        "0159 55: the Operations tab's view after a Tools switch",
        tab,
        FRAME,
    );
    let kinds = s.operations_view().unwrap().select_bar_kinds.unwrap();
    assert_eq!(kinds.len(), 7, "Foil left the bar");
}

fn square_path(d: &Document, at: Point, side: f64, first: u64) -> NodeId {
    let p = [
        at,
        Point::new(at.x + side, at.y),
        Point::new(at.x + side, at.y + side),
        Point::new(at.x, at.y + side),
    ];
    path(d, &p, true, first)
}

/// `0161` criterion 47 (a), (d), (e): one 100 x 100 mm Pocket with the 3.175 mm tool at 40 %
/// (about 40 rings) built and drawn, a move of it, and a Step-over change on 20 such Pockets.
#[test]
fn c47_a_d_e_pockets_of_100_mm() {
    let (d, page) = family_document("curvyo.cnc");
    let o = page.origin;
    let item = square_path(&d, Point::new(o.x + 20.0, o.y + 20.0), 100.0, 10);
    let _ = operation(&d, &page, "pocket", 0, &[item]);
    let mut s = session_of(&d, &page);
    let (_, first) = cpu_time::cpu_time_of(|| s.frame_draw_list());
    assert_eq!(s.cnc_regenerations_for_tests(), 1);
    check(
        "0161 47 a: one 100 mm Pocket built and drawn",
        first,
        Duration::from_millis(25),
    );
    let drag = move_step(&mut s, Point::new(o.x + 70.0, o.y + 20.0));
    check(
        "0161 47 d: one move-drag step of a Pocket item",
        drag,
        Duration::from_millis(25),
    );
    let (d, page) = family_document("curvyo.cnc");
    let o = page.origin;
    let items: Vec<NodeId> = (0..20)
        .map(|i| {
            let at = Point::new(
                o.x + 10.0 + 40.0 * (i % 5) as f64,
                o.y + 10.0 + 50.0 * (i / 5) as f64,
            );
            square_path(&d, at, 100.0, i as u64 * 10 + 10)
        })
        .collect();
    let op = operation(&d, &page, "pocket", 0, &items);
    let mut s = session_of(&d, &page);
    let _ = s.frame_draw_list();
    let _ = s.cnc_regenerations_for_tests();
    assert_eq!(s.edit_cnc_setting(op, "step_over_pct", "30"), Ok(true));
    let ((), change) = cpu_time::cpu_time_of(|| {
        let _ = s.frame_draw_list();
    });
    assert_eq!(s.cnc_regenerations_for_tests(), 20);
    check(
        "0161 47 e: a Step-over change on 20 Pockets",
        change,
        Duration::from_millis(500),
    );
}

/// `0161` criterion 47 (b) to (d): 1,000 Drill items, their first frame, a frame without an edit
/// and one move-drag step.
#[test]
fn c47_b_c_d_a_thousand_drill_items() {
    let (d, page) = family_document("curvyo.cnc");
    let o = page.origin;
    let (w, h) = (page.size.width.as_mm(), page.size.height.as_mm());
    let (dx, dy) = ((w - 20.0) / 40.0, (h - 20.0) / 25.0);
    let r = dx.min(dy) * 0.3;
    let centre = |i: usize| {
        Point::new(
            o.x + 10.0 + dx * ((i % 40) as f64 + 0.5),
            o.y + 10.0 + dy * ((i / 40) as f64 + 0.5),
        )
    };
    let items: Vec<NodeId> = (0..1_000)
        .map(|i| path(&d, &gon(centre(i), r, 20), true, i as u64 * 20 + 10))
        .collect();
    let _ = operation(&d, &page, "drill", 0, &items);
    let mut s = session_of(&d, &page);
    let (_, first) = cpu_time::cpu_time_of(|| s.frame_draw_list());
    assert_eq!(s.cnc_regenerations_for_tests(), 1_000);
    check(
        "0161 47 b: first frame of 1,000 Drill items",
        first,
        Duration::from_millis(100),
    );
    let ((), still) = cpu_time::cpu_time_of(|| {
        let _ = s.frame_draw_list();
    });
    check("0161 47 c: a frame without an edit", still, FRAME);
    let c = centre(0);
    let drag = move_step(&mut s, Point::new(c.x + r, c.y));
    check("0161 47 d: one move-drag step of a Drill item", drag, FRAME);
}

/// A letter-like closed outline of `n` nodes about 25 mm high at `o` (a wavy ring).
fn letter(o: Point, n: usize) -> Vec<Point> {
    (0..n)
        .map(|k| {
            let a = k as f64 * std::f64::consts::TAU / n as f64;
            let r = 9.5 + 1.2 * libm::sin(5.0 * a) + 0.5 * libm::cos(13.0 * a);
            Point::new(
                o.x + 12.5 + r * libm::cos(a),
                o.y + 12.5 + 1.3 * r * libm::sin(a),
            )
        })
        .collect()
}

fn cnc_tool_list(d: &Document, page: &Page) {
    let m = page.kind.manufacturing().unwrap();
    let tools = json!([
        {"id": "default", "kind": "flat", "diameter_mm": 3.175, "flutes": 2, "feed_mm_min": 800.0,
         "plunge_mm_min": 300.0, "rpm": 12000, "step_down_mm": 1.0},
        {"id": "v", "kind": "v_bit", "diameter_mm": 12.7, "angle_deg": 90, "tip_mm": 0.0,
         "feed_mm_min": 800.0, "plunge_mm_min": 300.0, "rpm": 12000, "step_down_mm": 1.0}
    ]);
    d.set_process_register(m, "tools", Some(&tools), "Tools")
        .unwrap();
}

/// `0161` criterion 60 (a): the job of 1,000 Profile items of 20 nodes with Count 4 (as `0139`
/// criterion 25).
#[test]
fn c60_a_the_job_of_a_thousand_profile_items_with_four_tabs() {
    let items: Vec<Vec<curvyo_cnc_core::ItemOutline>> = (0..1_000)
        .map(|i| {
            let c = Point::new(10.0 + 9.0 * (i % 40) as f64, 10.0 + 9.0 * (i / 40) as f64);
            vec![curvyo_cnc_core::ItemOutline {
                anchors: gon(c, 3.5, 20)
                    .into_iter()
                    .map(|p| {
                        (
                            p,
                            curvyo_document_core::Vec2::ZERO,
                            curvyo_document_core::Vec2::ZERO,
                        )
                    })
                    .collect(),
                closed: true,
            }]
        })
        .collect();
    let tool = curvyo_cnc_core::Tool::default_with_id("default");
    let mut settings =
        curvyo_cnc_core::OperationSettings::new(curvyo_cnc_core::OpKind::Profile, &tool, 60.0);
    settings.tab_count = curvyo_cnc_core::TabCount::new(4).unwrap();
    settings.depth = curvyo_cnc_core::Depth::new(3.0).unwrap();
    let op = curvyo_cnc_core::JobOperation {
        settings,
        tool,
        items,
        own_tabs: Vec::new(),
    };
    let (job, spent) = cpu_time::cpu_time_of(|| {
        curvyo_cnc_core::build_job(
            std::slice::from_ref(&op),
            curvyo_document_core::Length::from_mm(300.0),
            curvyo_document_core::Length::from_mm(5.0),
        )
    });
    assert_eq!(job.reports[0].loops, 1_000);
    // Criterion 94 (a): the job is built with its arcs fitted (`adrs.md` CN39).
    assert!(job.moves.iter().any(|m| m.arc.is_some()));
    check(
        "0161 60 a: the job of 1,000 Profile items with Count 4",
        spent,
        Duration::from_millis(150),
    );
    // `0161` criterion 105 (a): the frame text of that job, the hull the slower shape.
    let header = curvyo_cnc_core::FrameHeader {
        page: "Thousand",
        safe: curvyo_document_core::Length::from_mm(5.0),
        max_rate: [curvyo_cnc_core::FeedMmMin::new(3_000.0).unwrap(); 3],
    };
    for (shape, name) in [
        (curvyo_cnc_core::FrameShape::Rectangle, "rectangle"),
        (curvyo_cnc_core::FrameShape::RubberBand, "hull"),
    ] {
        let (text, spent) =
            cpu_time::cpu_time_of(|| curvyo_cnc_core::write_frame(&job, shape, &header));
        assert!(text.is_some_and(|t| t.contains("G0 Z5")));
        check(
            &format!("0161 105 a: the frame text ({name}) of 1,000 Profile items"),
            spent,
            Duration::from_millis(20),
        );
    }
}

/// `0161` criterion 94 (b): arc fitting of one closed path of 10,000 nodes (a wavy ring of about
/// 50 mm radius).
#[test]
fn c94_b_arc_fitting_of_a_ten_thousand_node_path() {
    use curvyo_cnc_core::{FeedMmMin, Move, MoveKind, WorkPoint};
    let n = 10_000;
    let at = |k: usize| {
        let a = std::f64::consts::TAU * k as f64 / n as f64;
        let r = 50.0 + 5.0 * libm::sin(7.0 * a);
        WorkPoint::mm(60.0 + r * libm::cos(a), 60.0 + r * libm::sin(a), -1.0)
    };
    let cut = |k: usize, kind: MoveKind| Move {
        kind,
        to: at(k),
        feed: FeedMmMin::new(800.0),
        operation: 0,
        pass: 1,
        arc: None,
    };
    let mut moves = vec![cut(0, MoveKind::Plunge)];
    moves.extend((1..=n).map(|k| cut(k, MoveKind::Cut)));
    let (fitted, spent) = cpu_time::cpu_time_of(|| curvyo_cnc_core::fit_arcs(&moves, |_| true));
    assert!(fitted.iter().any(|m| m.arc.is_some()));
    check(
        "0161 94 b: arc fitting of one 10,000-node path",
        spent,
        Duration::from_millis(30),
    );
}

/// `0161` criterion 94 (c): a dialect pick on a page of 1,000 Profile items rewrites the file
/// text from the held job (`adrs.md` CN39: every dialect writes arcs, the job stays).
#[test]
fn c94_c_a_dialect_pick_rewrites_the_text_of_a_thousand_items() {
    let items: Vec<Vec<curvyo_cnc_core::ItemOutline>> = (0..1_000)
        .map(|i| {
            let c = Point::new(10.0 + 9.0 * (i % 40) as f64, 10.0 + 9.0 * (i / 40) as f64);
            vec![curvyo_cnc_core::ItemOutline {
                anchors: gon(c, 3.5, 20)
                    .into_iter()
                    .map(|p| {
                        (
                            p,
                            curvyo_document_core::Vec2::ZERO,
                            curvyo_document_core::Vec2::ZERO,
                        )
                    })
                    .collect(),
                closed: true,
            }]
        })
        .collect();
    let tool = curvyo_cnc_core::Tool::default_with_id("default");
    let settings =
        curvyo_cnc_core::OperationSettings::new(curvyo_cnc_core::OpKind::Profile, &tool, 60.0);
    let op = curvyo_cnc_core::JobOperation {
        settings,
        tool: tool.clone(),
        items,
        own_tabs: Vec::new(),
    };
    let safe = curvyo_document_core::Length::from_mm(5.0);
    let job = curvyo_cnc_core::build_job(
        std::slice::from_ref(&op),
        curvyo_document_core::Length::from_mm(300.0),
        safe,
    );
    let change =
        curvyo_cnc_core::ToolChange::default_for(safe, curvyo_document_core::Length::from_mm(60.0));
    let header = curvyo_cnc_core::GcodeHeader {
        page: "Budget",
        tool: &tool,
        safe,
        change: &change,
        program: &curvyo_library_core::ProgramLines::default(),
    };
    let (text, spent) = cpu_time::cpu_time_of(|| {
        curvyo_cnc_core::write_gcode(
            &job,
            &header,
            curvyo_cnc_core::OutputFormat::LinuxCnc,
            tool.rpm,
        )
    });
    assert!(text.contains("G64 P0.01"));
    check(
        "0161 94 c: a dialect pick rewrites the text of 1,000 items",
        spent,
        Duration::from_millis(100),
    );
}

/// `0161` criterion 60 (b) to (c), CN21's probe: one V-carve letter of 200 nodes built and drawn,
/// a frame without an edit, and the job of a 20-letter text.
#[test]
fn c60_b_c_a_v_carve_letter_and_the_job_of_twenty_letters() {
    let (d, page) = family_document("curvyo.cnc");
    cnc_tool_list(&d, &page);
    let o = page.origin;
    let item = path(
        &d,
        &letter(Point::new(o.x + 20.0, o.y + 20.0), 200),
        true,
        10,
    );
    let op = operation(&d, &page, "vcarve", 0, &[item]);
    let options = json!({"max_depth_mm": 10.0, "tool": "v"});
    d.write_operation_options(op, options.as_object().unwrap())
        .unwrap();
    let s = session_of(&d, &page);
    let (_, first) = cpu_time::cpu_time_of(|| s.frame_draw_list());
    assert_eq!(s.cnc_regenerations_for_tests(), 1);
    check(
        "0161 60 b: one V-carve letter of 200 nodes built and drawn",
        first,
        Duration::from_millis(25),
    );
    let ((), still) = cpu_time::cpu_time_of(|| {
        let _ = s.frame_draw_list();
    });
    check("0161 60 c: a frame without an edit", still, FRAME);
    let letters: Vec<Vec<curvyo_cnc_core::ItemOutline>> = (0..20)
        .map(|i| {
            let at = Point::new(10.0 + 30.0 * (i % 10) as f64, 10.0 + 40.0 * (i / 10) as f64);
            vec![curvyo_cnc_core::ItemOutline {
                anchors: letter(at, 200)
                    .into_iter()
                    .map(|p| {
                        (
                            p,
                            curvyo_document_core::Vec2::ZERO,
                            curvyo_document_core::Vec2::ZERO,
                        )
                    })
                    .collect(),
                closed: true,
            }]
        })
        .collect();
    let tool = curvyo_cnc_core::Tool::new_of(curvyo_cnc_core::ToolKind::VBit, "v");
    let mut settings =
        curvyo_cnc_core::OperationSettings::new(curvyo_cnc_core::OpKind::VCarve, &tool, 60.0);
    settings.depth = curvyo_cnc_core::Depth::new(10.0).unwrap();
    let job_op = curvyo_cnc_core::JobOperation {
        settings,
        tool,
        items: letters,
        own_tabs: Vec::new(),
    };
    let (job, spent) = cpu_time::cpu_time_of(|| {
        curvyo_cnc_core::build_job(
            std::slice::from_ref(&job_op),
            curvyo_document_core::Length::from_mm(300.0),
            curvyo_document_core::Length::from_mm(5.0),
        )
    });
    assert!(job.reports[0].loops >= 20);
    check(
        "0161 60 b: the job of a 20-letter V-carve text",
        spent,
        Duration::from_millis(300),
    );
}

/// `0161` criterion 60 (d): a tab handle drag on a CNC page redraws within 16 ms per pointer
/// move, the selected square's handle held among 400 other Profile items of 20 nodes.
#[test]
fn c60_d_a_tab_handle_drag_on_a_cnc_page() {
    let (d, page) = family_document("curvyo.cnc");
    let o = page.origin;
    let mut items: Vec<NodeId> = (0..400)
        .map(|i| {
            let c = Point::new(
                o.x + 10.0 + 9.0 * (i % 20) as f64,
                o.y + 10.0 + 9.0 * (i / 20) as f64,
            );
            path(&d, &gon(c, 3.5, 20), true, 1 + 20 * i as u64)
        })
        .collect();
    let (x, y) = (o.x + 20.0, o.y + 200.0);
    let corners = [
        Point::new(x, y),
        Point::new(x + 80.0, y),
        Point::new(x + 80.0, y + 80.0),
        Point::new(x, y + 80.0),
    ];
    let square = path(&d, &corners, true, 9_000);
    items.push(square);
    let op = operation(&d, &page, "profile", 0, &items);
    let options = json!({"tab_count": 4});
    d.write_operation_options(op, options.as_object().unwrap())
        .unwrap();
    let mut s = session_of(&d, &page);
    let _ = s.frame_draw_list();
    s.pointer_down(Point::new(x + 10.0, y), false);
    s.pointer_up(Point::new(x + 10.0, y), false, false);
    assert_eq!(s.selected_object_count(), 1);
    let _ = s.frame_draw_list();
    // The first side's tab is centred at 40 mm of the 320 mm outline.
    s.pointer_down(Point::new(x + 40.0, y), false);
    s.pointer_hover(Point::new(x + 45.0, y), false, false);
    let _ = s.frame_draw_list();
    let ((), took) = cpu_time::cpu_time_of(|| {
        s.pointer_hover(Point::new(x + 50.0, y), false, false);
        let _ = s.frame_draw_list();
    });
    s.pointer_up(Point::new(x + 50.0, y), false, false);
    assert_eq!(
        s.history_target_name(curvyo_document_core::Direction::Undo)
            .as_deref(),
        Some("Move tab"),
        "the press held the handle"
    );
    check("0161 60 d: one tab handle drag step", took, FRAME);
}

fn click(s: &mut Session, at: Point, shift: bool) {
    s.pointer_hover(at, shift, false);
    s.pointer_down(at, shift);
    s.pointer_up(at, shift, false);
}

/// A Satin column with all three underlays of the items under `at` (Shift-clicked in turn,
/// combined when more than one), its frame drawn.
fn satin_column_of(s: &mut Session, at: &[Point]) {
    for (i, &p) in at.iter().enumerate() {
        click(s, p, i > 0);
    }
    if at.len() > 1 {
        let _ = s.apply_combine();
    }
    let column = s.press_embroidery_kind("satin_column", false).unwrap();
    for key in ["centre_walk", "contour", "zigzag_underlay"] {
        assert_eq!(s.edit_embroidery_setting(column, key, "true"), Ok(true));
    }
    click(s, Point::new(-500.0, -500.0), false);
    let _ = s.frame_draw_list();
    assert!(s.stitch_regenerations_for_tests() >= 1, "it sews");
}

/// A circle of radius `r` about `c`: four symmetric anchors, as Curvyo draws one.
fn circle(d: &Document, c: Point, r: f64, first: u64) -> NodeId {
    let k = r * 0.552_284_749_830_793_6;
    let anchors: Vec<NewAnchor> = [
        (r, 0.0, 0.0, k),
        (0.0, r, -k, 0.0),
        (-r, 0.0, 0.0, -k),
        (0.0, -r, k, 0.0),
    ]
    .iter()
    .zip(first..)
    .map(|(&(x, y, hx, hy), n)| NewAnchor {
        id: AnchorId::new(1, n),
        point: Point::new(c.x + x, c.y + y),
        handle_in: curvyo_document_core::Vec2::new(-hx, -hy),
        handle_out: curvyo_document_core::Vec2::new(hx, hy),
        kind: curvyo_document_core::AnchorKind::Symmetric,
    })
    .collect();
    d.create_path(&anchors, true)
}

/// `0160` criterion 68 (`adrs.md` EM27): one Satin column item rebuilt after a move within
/// 16 ms on 1 m rails with all three underlays (two concentric circles combined) and on a 1 m
/// path with 200 width points; a frame without an edit as criterion 33 (a).
#[test]
fn e68_a_satin_column_on_a_metre_of_rails_rebuilt_after_a_move() {
    let r = 1000.0 / std::f64::consts::TAU;
    for case in [
        "1 m rails of two circles",
        "a 1 m path with 200 width points",
    ] {
        let (d, page) = family_document("curvyo.embroidery");
        let o = page.origin;
        let c = Point::new(o.x + 50.0, o.y + 50.0);
        let at: Vec<Point> = if case.starts_with("1 m rails") {
            let _ = circle(&d, c, r, 10);
            let _ = circle(&d, c, r + 3.0, 20);
            vec![Point::new(c.x + r, c.y), Point::new(c.x + r + 3.0, c.y)]
        } else {
            let line = metre_line(&d, o);
            for k in 0..200_u64 {
                let position = k as f64 / 199.0;
                let multiplier = 0.5 + (k % 7) as f64 / 7.0;
                d.set_width_point(line, AnchorId::new(7, k + 1), position, multiplier)
                    .unwrap();
            }
            let Some(curvyo_document_core::ObjectSnapshot::Path(p)) = d.object(line) else {
                panic!("a path")
            };
            vec![p.anchors[0].point]
        };
        let mut s = session_of(&d, &page);
        satin_column_of(&mut s, &at);
        let took = release_rebuild(&mut s, at[0]);
        assert_eq!(s.stitch_regenerations_for_tests(), 1, "{case}");
        check(
            &format!("0160 68: a Satin column on {case} rebuilt"),
            took,
            FRAME,
        );
        let ((), still) = cpu_time::cpu_time_of(|| {
            let _ = s.frame_draw_list();
        });
        check(
            &format!("0160 68: a Satin column frame without an edit ({case})"),
            still,
            FRAME,
        );
    }
}

/// An embroidery page with one operation of `kind` and `settings` on the items `items` draws.
fn fill_session(
    kind: &str,
    settings: Value,
    items: impl Fn(&Document, Point) -> Vec<NodeId>,
) -> (Session, Vec<NodeId>) {
    let (d, page) = family_document("curvyo.embroidery");
    let items = items(&d, page.origin);
    let op = operation(&d, &page, kind, 0, &items);
    let Value::Object(value) = settings else {
        unreachable!()
    };
    d.write_operation_settings(
        curvyo_document_core::SettingsStep::EditSettings,
        &[curvyo_document_core::SettingsWrite {
            operation: op,
            value: Some(value),
        }],
    )
    .unwrap();
    (session_of(&d, &page), items)
}

#[test]
fn e80_a_contour_and_a_tatami_with_underlay_of_100_mm_rebuilt_after_a_move() {
    let contour = json!({"row_spacing_mm": 0.25, "thread_colour": "#1E50A0"});
    let underlay = json!({"underlay": true, "thread_colour": "#C8102E"});
    for (name, kind, settings, budget, round) in [
        (
            "a 100 x 100 mm Contour at 0.25 mm",
            "contour",
            contour.clone(),
            25,
            false,
        ),
        (
            "a 100 mm circle Contour at 0.25 mm (probe)",
            "contour",
            contour,
            25,
            true,
        ),
        (
            "a 100 x 100 mm Tatami with underlay",
            "tatami",
            underlay,
            30,
            false,
        ),
    ] {
        let (mut s, items) = fill_session(kind, settings, |d, o| {
            if round {
                vec![path(
                    d,
                    &gon(Point::new(o.x + 70.0, o.y + 70.0), 50.0, 256),
                    true,
                    10,
                )]
            } else {
                vec![square(d, Point::new(o.x + 20.0, o.y + 20.0), 100.0, 10)]
            }
        });
        let _ = s.frame_draw_list();
        let _ = s.stitch_regenerations_for_tests();
        let at = first_anchor(&s, items[0]);
        let took = release_rebuild(&mut s, at);
        assert_eq!(s.stitch_regenerations_for_tests(), 1, "{name}");
        if round {
            eprintln!("0160 80: {name} rebuilt: {took:?} (thread CPU, probe)");
        } else {
            check(
                &format!("0160 80: {name} rebuilt"),
                took,
                Duration::from_millis(budget),
            );
        }
        let ((), still) = cpu_time::cpu_time_of(|| {
            let _ = s.frame_draw_list();
        });
        check(
            &format!("0160 80: a frame without an edit ({name})"),
            still,
            FRAME,
        );
    }
}

#[test]
fn e93_guided_meander_circular_and_gradient_of_100_mm_rebuilt_after_a_move() {
    for (name, kind, settings, budget) in [
        (
            "a 100 x 100 mm Guided Copy at 0.25 mm",
            "guided",
            json!({"thread_colour": "#1E50A0"}),
            25,
        ),
        (
            "a 100 x 100 mm Meander at 100 %",
            "meander",
            json!({"thread_colour": "#1E50A0"}),
            50,
        ),
        (
            "a 100 x 100 mm Circular at 0.25 mm",
            "circular",
            json!({"thread_colour": "#1E50A0"}),
            25,
        ),
        (
            "a 100 x 100 mm Gradient at 0.25 mm",
            "gradient",
            json!({"thread_colour": "#1E50A0"}),
            25,
        ),
    ] {
        let (mut s, items) = fill_session(kind, settings, |d, o| {
            let area = square(d, Point::new(o.x + 20.0, o.y + 20.0), 100.0, 10);
            if kind == "guided" {
                // An arc-like guide of 8 strokes across the square.
                let pts: Vec<Point> = (0..=8)
                    .map(|k| {
                        let t = f64::from(k) / 8.0;
                        Point::new(
                            o.x + 20.0 + 100.0 * t,
                            o.y + 60.0 - 30.0 * libm::sin(t * std::f64::consts::PI),
                        )
                    })
                    .collect();
                vec![area, path(d, &pts, false, 100)]
            } else {
                vec![area]
            }
        });
        let _ = s.frame_draw_list();
        let _ = s.stitch_regenerations_for_tests();
        let at = first_anchor(&s, items[0]);
        let took = release_rebuild(&mut s, at);
        check(
            &format!("0160 93: {name} rebuilt"),
            took,
            Duration::from_millis(budget),
        );
        let ((), still) = cpu_time::cpu_time_of(|| {
            let _ = s.frame_draw_list();
        });
        check(
            &format!("0160 93: a frame without an edit ({name})"),
            still,
            FRAME,
        );
    }
}

/// `0160` criterion 93 (architect finding 4): a Circular centre drag regenerates its item on
/// every pointer move; each move and its frame within 16 ms up to 50 x 50 mm, 25 ms at 100 mm.
#[test]
fn e93_a_circular_centre_drag_redraws_per_move() {
    for (side, budget) in [(50.0, 16), (100.0, 25)] {
        let settings = json!({"row_spacing_mm": 0.25, "thread_colour": "#1E50A0"});
        let (mut s, items) = fill_session("circular", settings, |d, o| {
            vec![square(d, Point::new(o.x + 20.0, o.y + 20.0), side, 10)]
        });
        // Select the square by a click on its first corner.
        let corner = first_anchor(&s, items[0]);
        s.pointer_down(corner, false);
        s.pointer_up(corner, false, false);
        let centre = Point::new(corner.x + side / 2.0, corner.y + side / 2.0);
        let _ = s.frame_draw_list();
        s.pointer_hover(centre, false, false);
        s.pointer_down(centre, false);
        s.pointer_hover(Point::new(centre.x + 1.0, centre.y), false, false);
        let _ = s.frame_draw_list();
        let _ = s.stitch_regenerations_for_tests();
        let mut worst = Duration::ZERO;
        for k in 2..6 {
            let to = Point::new(centre.x + f64::from(k), centre.y + 0.5 * f64::from(k));
            let ((), took) = cpu_time::cpu_time_of(|| {
                s.pointer_hover(to, false, false);
                let _ = s.frame_draw_list();
            });
            worst = worst.max(took);
        }
        assert_eq!(s.stitch_regenerations_for_tests(), 4, "one per move");
        check(
            &format!("0160 93: a {side} mm Circular centre drag, per move"),
            worst,
            Duration::from_millis(budget),
        );
        s.pointer_up(Point::new(centre.x + 5.0, centre.y + 2.5), false, false);
        let _ = s.frame_draw_list();
        // Criterion 33 (a) with the item selected: its handle shows, nothing regenerates.
        let ((), still) = cpu_time::cpu_time_of(|| {
            let _ = s.frame_draw_list();
        });
        check(
            &format!("0160 93: a frame without an edit, the {side} mm Circular's handle shown"),
            still,
            FRAME,
        );
    }
}

/// `0160` criterion 104 (a): the Fabrics tab with 200 own fabrics, as `0028` criterion 30.
#[test]
fn e104_a_the_fabrics_tab_with_200_fabrics() {
    let mut s = Session::new(104);
    let files: Vec<(String, String)> = (0..200_u32)
        .map(|n| {
            let id = format!("{n:08x}-0000-4000-8000-000000000000");
            let fabric = curvyo_embroidery_core::Fabric {
                id: id.clone(),
                modified: 1,
                name: format!("Fabric {n}"),
                values: curvyo_embroidery_core::KNIT.values,
            };
            (
                format!("{id}.json"),
                curvyo_embroidery_core::write_fabric_record(&fabric),
            )
        })
        .collect();
    s.load_materials(&files, None);
    let (text, took) = cpu_time::cpu_time_of(|| s.fabrics_view_json());
    assert_eq!(
        serde_json::from_str::<Value>(&text).unwrap()["rows"]
            .as_array()
            .unwrap()
            .len(),
        206
    );
    check(
        "0160 104 (a): the Fabrics tab with 200 fabrics",
        took,
        Duration::from_millis(50),
    );
}

/// `0160` criterion 104 (b), `adrs.md` EM27: a fabric pick on a page with 20 Tatami items of
/// 100 x 100 mm regenerates them, all at once (EM12 (c)).
#[test]
fn e104_b_a_fabric_pick_regenerates_twenty_100_mm_tatamis() {
    let (d, page) = family_document("curvyo.embroidery");
    let o = page.origin;
    let items: Vec<NodeId> = (0..20_u64)
        .map(|n| {
            square(
                &d,
                Point::new(o.x + 20.0, o.y + 20.0 + n as f64),
                100.0,
                10 + n * 10,
            )
        })
        .collect();
    let _ = operation(&d, &page, "tatami", 0, &items);
    let mut s = session_of(&d, &page);
    let _ = s.frame_draw_list();
    let _ = s.stitch_regenerations_for_tests();
    let ((), took) = cpu_time::cpu_time_of(|| {
        assert!(s.use_fabric("knit"));
        let _ = s.frame_draw_list();
    });
    assert_eq!(s.stitch_regenerations_for_tests(), 20);
    check(
        "0160 104 (b): a fabric pick regenerating 20 Tatamis of 100 x 100 mm",
        took,
        Duration::from_millis(500),
    );
}

/// `0159` criterion 66 (a), `adrs.md` PL25: the plotter Materials tab with 200 cutter materials.
#[test]
fn p66_a_the_materials_tab_with_200_cutter_materials() {
    let mut s = Session::new(166);
    s.add_page_of_kind("curvyo.cutter", None).unwrap();
    assert!(s.pick_plotter_profile(curvyo_cutter_core::GENERIC_HPGL_CUTTER.id));
    let files: Vec<(String, String)> = (0..200_u32)
        .map(|n| {
            let id = format!("{n:08x}-0000-4000-8000-000000000000");
            let material = curvyo_cutter_core::CutterMaterial {
                id: id.clone(),
                modified: 1,
                name: format!("Material {n}"),
                machine: curvyo_cutter_core::MachineTie {
                    id: curvyo_cutter_core::GENERIC_HPGL_CUTTER.id.to_owned(),
                    name: "Generic HPGL cutter".to_owned(),
                },
                thickness: None,
                design_space_setting: String::new(),
                sets: Vec::new(),
                tests: Vec::new(),
            };
            (
                format!("{id}.json"),
                curvyo_cutter_core::write_material_record(&material),
            )
        })
        .collect();
    s.load_materials(&files, None);
    let (text, took) = cpu_time::cpu_time_of(|| s.cutter_materials_view_json());
    assert_eq!(
        serde_json::from_str::<Value>(&text).unwrap()["rows"]
            .as_array()
            .unwrap()
            .len(),
        200
    );
    check(
        "0159 66 (a): the Materials tab with 200 cutter materials",
        took,
        Duration::from_millis(50),
    );
}

/// `0159` criterion 66 (b): a test cut of 10 cells placed, and a field edit rebuilding it.
#[test]
fn p66_b_a_test_cut_of_ten_cells_and_a_field_edit() {
    let (d, page) = family_document("curvyo.cutter");
    let mut s = session_of(&d, &page);
    assert!(s.pick_plotter_profile(curvyo_cutter_core::GENERIC_HPGL_CUTTER.id));
    let op = s.test_grid_press(None).unwrap();
    assert_eq!(s.edit_test_cut(op, "cells", "9"), Ok(true));
    let ((), placed) = cpu_time::cpu_time_of(|| {
        assert_eq!(s.edit_test_cut(op, "cells", "10"), Ok(true));
        let _ = s.frame_draw_list();
    });
    check(
        "0159 66 (b): a test cut of 10 cells made",
        placed,
        Duration::from_millis(30),
    );
    let ((), edited) = cpu_time::cpu_time_of(|| {
        assert_eq!(s.edit_test_cut(op, "pressure_to", "70"), Ok(true));
        let _ = s.frame_draw_list();
    });
    check(
        "0159 66 (b): a field edit rebuilding it",
        edited,
        Duration::from_millis(30),
    );
}

/// `0159` criterion 66 (c), `adrs.md` PL25: a set edit that 1,000 linked Cut operations follow
/// updates the job's numbers without assembling it again (the held job is restamped): the
/// Operations tab's first read after the edit costs at most a frame over a read with nothing
/// changed. The step itself and the frame are printed (finding for the lead: on a page of 1,000
/// operations a still frame and an unchanged Operations view already exceed 16 ms).
#[test]
fn p66_c_a_set_edit_that_a_thousand_linked_cuts_follow() {
    let (d, page) = family_document("curvyo.cutter");
    let o = page.origin;
    let ops: Vec<NodeId> = (0..1_000)
        .map(|i| {
            let c = Point::new(
                o.x + 5.0 + (i % 40) as f64 * 7.0,
                o.y + 5.0 + (i / 40) as f64 * 7.0,
            );
            let item = path(&d, &gon(c, 2.0, 8), true, i as u64 * 10 + 10);
            operation(&d, &page, "cut", i, &[item])
        })
        .collect();
    let mut s = session_of(&d, &page);
    assert!(s.pick_plotter_profile(curvyo_cutter_core::GENERIC_HPGL_CUTTER.id));
    let id = s.add_cutter_material("Vinyl", "", [9; 16]).unwrap();
    assert!(s.add_cutter_set(&id, "drag_knife"));
    assert!(s.use_cutter_material(&ops, &id));
    let _ = s.frame_draw_list();
    let _ = s.operations_view();
    let (_, unchanged) = cpu_time::cpu_time_of(|| s.operations_view());
    let ((), edit) = cpu_time::cpu_time_of(|| {
        assert_eq!(
            s.edit_cutter_material(&id, "drag_knife.pressure", "55"),
            Ok(true)
        );
    });
    let ((), frame) = cpu_time::cpu_time_of(|| {
        let _ = s.frame_draw_list();
    });
    let (_, first) = cpu_time::cpu_time_of(|| s.operations_view());
    eprintln!(
        "0159 66 (c): the set edit's step {edit:?}, its frame {frame:?}, the Operations view \
         {first:?} (unchanged {unchanged:?})"
    );
    let view: Value = serde_json::from_str(&s.plotter_view_json()).unwrap();
    assert_eq!(view["operations"][999]["numbers"]["pressure"], 55);
    check(
        "0159 66 (c): the job's numbers after a set edit that 1,000 linked Cuts follow",
        first.saturating_sub(unchanged),
        FRAME,
    );
}

/// A CNC page of 1,000 Profile items in one operation on own tool "Upcut" with an MDF row.
fn c70_page() -> (Session, NodeId, String) {
    let (d, page) = family_document("curvyo.cnc");
    let o = page.origin;
    let items: Vec<NodeId> = (0..1_000)
        .map(|i| {
            let c = Point::new(
                o.x + 10.0 + (i % 40) as f64 * 7.0,
                o.y + 10.0 + (i / 40) as f64 * 7.0,
            );
            path(&d, &gon(c, 2.0, 12), true, i as u64 * 20 + 10)
        })
        .collect();
    let op = operation(&d, &page, "profile", 0, &items);
    let mut s = session_of(&d, &page);
    let id = s.add_cnc_tool("flat", [70; 16]).unwrap();
    let row = s.add_cnc_tool_feed(&id).unwrap();
    assert_eq!(s.edit_cnc_tool_feed(&id, row, "material", "MDF"), Ok(true));
    assert_eq!(
        s.edit_cnc_tool_feed(&id, row, "feed_mm_min", "1200"),
        Ok(true)
    );
    assert_eq!(s.edit_cnc_setting(op, "tool", &id), Ok(true));
    let _ = s.frame_draw_list();
    let _ = s.cnc_view_json();
    (s, op, id)
}

/// `0161` criterion 70 (a): the Tools tab with 200 own tools.
#[test]
fn c70_a_the_tools_tab_with_200_tools() {
    let mut s = Session::new(170);
    s.add_page_of_kind("curvyo.cnc", None).unwrap();
    let files: Vec<Value> = (0..200_u32)
        .map(|n| {
            let id = format!("{n:08x}-0000-4000-8000-000000000000");
            let mut tool = curvyo_cnc_core::Tool::new_of(curvyo_cnc_core::ToolKind::Flat, &id);
            tool.named = Some(format!("Tool {n}"));
            let text = curvyo_cnc_core::write_tool_record(&curvyo_cnc_core::LibraryTool {
                modified: 1,
                tool,
            });
            json!({"name": format!("{id}.json"), "text": text})
        })
        .collect();
    s.load_cnc_tools_json(&Value::Array(files).to_string());
    let (text, took) = cpu_time::cpu_time_of(|| s.cnc_view_json());
    let view: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(view["tools"].as_array().unwrap().len(), 204);
    check(
        "0161 70 (a): the Tools tab with 200 tools",
        took,
        Duration::from_millis(50),
    );
}

/// `0161` criterion 70 (b): a Material pick on a page with 1,000 Profile items rewrites the
/// job's feeds; the look does not change (no item is rebuilt).
#[test]
fn c70_b_a_material_pick_on_a_thousand_profile_items() {
    let (mut s, _, _) = c70_page();
    let _ = s.cnc_regenerations_for_tests();
    let ((), took) = cpu_time::cpu_time_of(|| {
        assert!(s.set_cnc_material("MDF"));
        let _ = s.cnc_view_json();
    });
    assert_eq!(
        s.cnc_regenerations_for_tests(),
        0,
        "the look does not change"
    );
    let view: Value = serde_json::from_str(&s.cnc_view_json()).unwrap();
    assert_eq!(view["operations"][0]["numbers"]["feed_mm_min"], 1200.0);
    check(
        "0161 70 (b): a Material pick on 1,000 Profile items",
        took,
        Duration::from_millis(50),
    );
}

/// `0161` criterion 70 (c): a tool edit (its diameter) that 1,000 linked items follow.
#[test]
fn c70_c_a_tool_edit_that_a_thousand_linked_items_follow() {
    let (mut s, _, id) = c70_page();
    let _ = s.cnc_regenerations_for_tests();
    let ((), took) = cpu_time::cpu_time_of(|| {
        assert_eq!(s.edit_cnc_tool(&id, "diameter_mm", "2"), Ok(true));
        let _ = s.frame_draw_list();
    });
    assert_eq!(s.cnc_regenerations_for_tests(), 1_000);
    check(
        "0161 70 (c): a tool edit that 1,000 linked items follow",
        took,
        Duration::from_millis(100),
    );
}

/// `0161` criterion 83 (a): the job of 1,000 Profile items of 20 nodes over five tools, grouped.
#[test]
fn c83_a_the_job_of_a_thousand_profile_items_over_five_tools_grouped() {
    let ops: Vec<curvyo_cnc_core::JobOperation> = (0..10)
        .map(|k| {
            let items = (0..100)
                .map(|j| {
                    let i = k * 100 + j;
                    let c = Point::new(10.0 + 9.0 * (i % 40) as f64, 10.0 + 9.0 * (i / 40) as f64);
                    vec![curvyo_cnc_core::ItemOutline {
                        anchors: gon(c, 3.5, 20)
                            .into_iter()
                            .map(|p| {
                                (
                                    p,
                                    curvyo_document_core::Vec2::ZERO,
                                    curvyo_document_core::Vec2::ZERO,
                                )
                            })
                            .collect(),
                        closed: true,
                    }]
                })
                .collect();
            let tool = curvyo_cnc_core::Tool::default_with_id(&format!("t{}", k % 5));
            let mut settings = curvyo_cnc_core::OperationSettings::new(
                curvyo_cnc_core::OpKind::Profile,
                &tool,
                60.0,
            );
            settings.depth = curvyo_cnc_core::Depth::new(3.0).unwrap();
            curvyo_cnc_core::JobOperation {
                settings,
                tool,
                items,
                own_tabs: Vec::new(),
            }
        })
        .collect();
    let (job, spent) = cpu_time::cpu_time_of(|| {
        let ids: Vec<&str> = ops.iter().map(|op| op.tool.id.as_str()).collect();
        let order = curvyo_cnc_core::run_order(&ids, true, &[]);
        let ran: Vec<curvyo_cnc_core::JobOperation> =
            order.iter().map(|&i| ops[i].clone()).collect();
        curvyo_cnc_core::build_job(
            &ran,
            curvyo_document_core::Length::from_mm(300.0),
            curvyo_document_core::Length::from_mm(5.0),
        )
    });
    assert_eq!(job.changes(), 4);
    check(
        "0161 83 (a): the job of 1,000 Profile items over five tools, grouped",
        spent,
        Duration::from_millis(150),
    );
}

/// `0161` criterion 83 (b): a Group by tool switch and a Tool order drag on a page of 1,000
/// Profile items over five tools rebuild the job and redraw the run rings.
#[test]
fn c83_b_a_group_switch_and_a_tool_order_drag_on_a_thousand_items() {
    let (d, page) = family_document("curvyo.cnc");
    let o = page.origin;
    let ops: Vec<NodeId> = (0..10)
        .map(|k| {
            let items: Vec<NodeId> = (0..100)
                .map(|j| {
                    let i = k * 100 + j;
                    let c = Point::new(
                        o.x + 10.0 + (i % 40) as f64 * 7.0,
                        o.y + 10.0 + (i / 40) as f64 * 7.0,
                    );
                    path(&d, &gon(c, 2.0, 20), true, i as u64 * 30 + 10)
                })
                .collect();
            operation(&d, &page, "profile", k, &items)
        })
        .collect();
    let mut s = session_of(&d, &page);
    let tools: Vec<String> = (0..5_u8)
        .map(|k| s.add_cnc_tool("flat", [80 + k; 16]).unwrap())
        .collect();
    for (k, &op) in ops.iter().enumerate() {
        assert_eq!(s.edit_cnc_setting(op, "tool", &tools[k % 5]), Ok(true));
    }
    let _ = s.frame_draw_list();
    let _ = s.cnc_view_json();
    // The step, the job rebuilt in its new order with its numbers and time (the Operations
    // tab's view), and the frame, as criterion 32 (b) measures with the Toolpath view off.
    let ((), group) = cpu_time::cpu_time_of(|| {
        assert!(s.set_cnc_group_by_tool(true));
        let _ = s.cnc_view_json();
        let _ = s.frame_draw_list();
    });
    check(
        "0161 83 (b): a Group by tool switch on 1,000 items over five tools",
        group,
        Duration::from_millis(100),
    );
    let ((), drag) = cpu_time::cpu_time_of(|| {
        assert!(s.move_cnc_tool(&tools[4], 0));
        let _ = s.cnc_view_json();
        let _ = s.frame_draw_list();
    });
    check(
        "0161 83 (b): a Tool order drag on 1,000 items over five tools",
        drag,
        Duration::from_millis(100),
    );
    let (_, still) = cpu_time::cpu_time_of(|| s.frame_draw_list());
    check("0161 83 (c): a frame without an edit", still, FRAME);
    // The Toolpath view holds its lists per job (lead decision 2026-11-30): a frame without an
    // edit copies them, a Group by tool switch rebuilds them once.
    toolpath_still_frame(&mut s, "0161 83 (c)");
    let ((), group) = cpu_time::cpu_time_of(|| {
        assert!(s.set_cnc_group_by_tool(false));
        let _ = s.cnc_view_json();
        let _ = s.frame_draw_list();
    });
    check(
        "0161 83 (b): a Group by tool switch with the Toolpath view on",
        group,
        Duration::from_millis(100),
    );
    // Play: the first frame at a position draws the pale look once, a scrub copies.
    let _ = s.set_cnc_play(60.0);
    let _ = s.frame_draw_list();
    // The readout of the new position is the play bar's, not the frame's.
    let _ = s.set_cnc_play(120.0);
    let ((), scrub) = cpu_time::cpu_time_of(|| {
        let _ = s.frame_draw_list();
    });
    check(
        "0161 83 (c): a Toolpath view frame at a new play position",
        scrub,
        FRAME,
    );
}

/// The map job of `job` (one tool, `tool`) over a 300 x 300 mm work area, arcs as GRBL's chords
/// at `$12` (`0161` criterion 112).
fn c115_map_job(
    job: &curvyo_cnc_core::CncJob,
    tool: &curvyo_cnc_core::Tool,
) -> std::sync::Arc<curvyo_cnc_core::height_map::MapJob> {
    c115_map_job_over(
        job,
        tool,
        curvyo_cnc_core::height_map::Grid::for_area(300.0, 300.0),
    )
}

/// [`c115_map_job`] over `grid`.
fn c115_map_job_over(
    job: &curvyo_cnc_core::CncJob,
    tool: &curvyo_cnc_core::Tool,
    grid: curvyo_cnc_core::height_map::Grid,
) -> std::sync::Arc<curvyo_cnc_core::height_map::MapJob> {
    use curvyo_cnc_core::WorkPoint;
    use curvyo_cnc_core::height_map::{MapJob, MapTool, segments_of};
    let segments = segments_of(job, &[0, 0], |from, m| {
        let Some(arc) = m.arc else {
            return vec![m.to];
        };
        let offset = [arc.centre.x() - from.x(), arc.centre.y() - from.y()];
        curvyo_connector_core::virtual_grbl::arc_segments(
            [from.x(), from.y(), from.z()],
            [m.to.x(), m.to.y(), m.to.z()],
            offset,
            libm::hypot(offset[0], offset[1]),
            arc.clockwise,
            0.002,
        )
        .into_iter()
        .map(|p| WorkPoint::mm(p[0], p[1], p[2]))
        .collect()
    });
    std::sync::Arc::new(MapJob::new(grid, vec![MapTool::of(tool)], segments))
}

/// The jobs of criterion 115: criterion 68's golden and 1,000 Profile items of 20 nodes, with
/// their tool.
fn c115_jobs() -> (
    Vec<curvyo_cnc_core::JobOperation>,
    curvyo_cnc_core::JobOperation,
    curvyo_cnc_core::Tool,
) {
    let items: Vec<Vec<curvyo_cnc_core::ItemOutline>> = (0..1_000)
        .map(|i| {
            let c = Point::new(10.0 + 9.0 * (i % 40) as f64, 10.0 + 9.0 * (i / 40) as f64);
            vec![curvyo_cnc_core::ItemOutline {
                anchors: gon(c, 3.5, 20)
                    .into_iter()
                    .map(|p| {
                        (
                            p,
                            curvyo_document_core::Vec2::ZERO,
                            curvyo_document_core::Vec2::ZERO,
                        )
                    })
                    .collect(),
                closed: true,
            }]
        })
        .collect();
    let tool = curvyo_cnc_core::Tool::default_with_id("default");
    let mut settings =
        curvyo_cnc_core::OperationSettings::new(curvyo_cnc_core::OpKind::Profile, &tool, 60.0);
    settings.depth = curvyo_cnc_core::Depth::new(3.0).unwrap();
    let mut small = settings.clone();
    let big = curvyo_cnc_core::JobOperation {
        settings,
        tool: tool.clone(),
        items,
        own_tabs: Vec::new(),
    };
    small.depth = curvyo_cnc_core::Depth::new(2.0).unwrap();
    let rect = |x: f64, y: f64, w: f64, h: f64| curvyo_cnc_core::ItemOutline {
        anchors: [(x, y), (x + w, y), (x + w, y + h), (x, y + h)]
            .iter()
            .map(|&(x, y)| {
                (
                    Point::new(x, y),
                    curvyo_document_core::Vec2::ZERO,
                    curvyo_document_core::Vec2::ZERO,
                )
            })
            .collect(),
        closed: true,
    };
    let mut drill = small.clone();
    drill.kind = curvyo_cnc_core::OpKind::Drill;
    drill.depth = curvyo_cnc_core::Depth::new(3.0).unwrap();
    let golden = [
        curvyo_cnc_core::JobOperation {
            settings: small,
            tool: tool.clone(),
            items: vec![vec![rect(20.0, 20.0, 50.0, 30.0)]],
            own_tabs: Vec::new(),
        },
        curvyo_cnc_core::JobOperation {
            settings: drill,
            tool: tool.clone(),
            items: vec![vec![rect(100.0, 30.0, 2.0, 2.0)]],
            own_tabs: Vec::new(),
        },
    ];
    (Vec::from(golden), big, tool)
}

/// `0161` criterion 115: the height map of the job of 1,000 Profile items of 20 nodes (and of
/// criterion 68's golden) built whole, a Play frame of 1/600 of the job, a scrub to any time.
#[test]
fn c115_the_height_map_built_played_and_scrubbed() {
    use curvyo_cnc_core::height_map::MapBuild;
    let (golden, big, tool) = c115_jobs();
    let page = curvyo_document_core::Length::from_mm(300.0);
    let safe = curvyo_document_core::Length::from_mm(5.0);
    for (name, ops, budget) in [
        ("criterion 68's golden", &golden[..], 300),
        ("1,000 Profile items", std::slice::from_ref(&big), 1_500),
    ] {
        let cnc = curvyo_cnc_core::build_job(ops, page, safe);
        let job = c115_map_job(&cnc, &tool);
        let (b, spent) = cpu_time::cpu_time_of(|| {
            let mut b = MapBuild::new(std::sync::Arc::clone(&job));
            b.step(usize::MAX);
            b
        });
        assert!(b.warnings().is_empty(), "{name}: {:?}", &b.warnings()[..1]);
        check(
            &format!("0161 115: the height map of {name}"),
            spent,
            Duration::from_millis(budget),
        );
        c115_play_and_scrub(name, &job, &b);
    }
}

/// `specs/aavx-cnc-3d-preview-panel` criteria 13, 14, 16 (`adrs.md` PV4, PV7): the jobs of
/// criterion 115 on a 100 x 100 mm and a 300 x 300 mm face at the cell the rule chooses, built
/// whole within 300 ms (the golden) and 1,500 ms (1,000 Profile items), a Play frame and a scrub
/// reported; and the rate the visit cap was calibrated from (1,000 Profile items at 0.05 mm).
#[test]
fn aavx_c16_the_finer_map_builds_within_its_budget() {
    use curvyo_cnc_core::height_map::{Grid, MapBuild, choose_cell, swept_mm2};
    let (golden, big, tool) = c115_jobs();
    let page = curvyo_document_core::Length::from_mm(300.0);
    let safe = curvyo_document_core::Length::from_mm(5.0);
    let build = |job: &std::sync::Arc<curvyo_cnc_core::height_map::MapJob>| {
        cpu_time::cpu_time_of(|| {
            let mut b = MapBuild::new(std::sync::Arc::clone(job));
            b.step(usize::MAX);
            b
        })
    };
    for (name, ops, budget) in [
        ("criterion 68's golden", &golden[..], 300),
        ("1,000 Profile items", std::slice::from_ref(&big), 1_500),
    ] {
        let cnc = curvyo_cnc_core::build_job(ops, page, safe);
        let probe = c115_map_job(&cnc, &tool);
        for side in [100.0, 300.0] {
            let swept = swept_mm2(probe.segments(), probe.tools(), ((0.0, 0.0), (side, side)));
            let cell = choose_cell((side, side), swept);
            let grid = Grid::over((0.0, 0.0), (side, side), cell);
            let cells = grid.cols() * grid.rows();
            let job = c115_map_job_over(&cnc, &tool, grid);
            let (b, spent) = build(&job);
            eprintln!(
                "aavx 16: {name} on {side} x {side} mm: cell {cell} mm, {cells} cells, {:.1} million visits",
                swept / (cell * cell) / 1e6
            );
            check(
                &format!("aavx 16: the map of {name} on {side} x {side} mm"),
                spent,
                Duration::from_millis(budget),
            );
            c115_play_and_scrub(&format!("{name} on {side} mm"), &job, &b);
        }
    }
    // The calibration of `VISIT_CAP`: 1,000 Profile items at 0.05 mm over 200 x 150 mm.
    let cnc = curvyo_cnc_core::build_job(std::slice::from_ref(&big), page, safe);
    let grid = Grid::over((0.0, 0.0), (200.0, 150.0), 0.05);
    let job = c115_map_job_over(&cnc, &tool, grid);
    let visits = swept_mm2(job.segments(), job.tools(), ((0.0, 0.0), (200.0, 150.0))) / 0.0025;
    let (_, spent) = build(&job);
    eprintln!(
        "aavx 16: calibration: {:.1} million visits in {spent:?}: {:.1} million per second",
        visits / 1e6,
        visits / 1e6 / spent.as_secs_f64()
    );
}

/// A Play frame of 1/600 of `job` and a scrub to any time, each within its budget.
fn c115_play_and_scrub(
    name: &str,
    job: &curvyo_cnc_core::height_map::MapJob,
    b: &curvyo_cnc_core::height_map::MapBuild,
) {
    use curvyo_cnc_core::height_map::MapPlay;
    {
        let n = job.segments().len();
        let mut play = MapPlay::new(job.grid());
        let at = |k: usize| job.at(job.segments()[k.min(n - 1)].move_index, 0.5);
        play.go_to(b, at(n / 3));
        let mut worst = Duration::ZERO;
        for frame in 1..=20 {
            let ((), spent) = cpu_time::cpu_time_of(|| play.go_to(b, at(n / 3 + frame * n / 600)));
            worst = worst.max(spent);
        }
        check(
            &format!("0161 115: a Play frame of {name}"),
            worst,
            Duration::from_millis(8),
        );
        let mut worst = Duration::ZERO;
        for k in [9, 2, 7, 4, 1, 8, 3] {
            let ((), spent) = cpu_time::cpu_time_of(|| play.go_to(b, at(k * n / 10)));
            worst = worst.max(spent);
        }
        check(
            &format!("0161 115: a scrub of {name}"),
            worst,
            Duration::from_millis(50),
        );
    }
}

/// An embroidery page with one operation of `kind` on the item `item` makes, its settings
/// `settings` plus, when `motif` is set, a motif path of that page's `motif_key` (`Value::Null`
/// for none) holding the id of a 4 x 2 mm "V" or a 10 mm square ring.
fn pattern_session(
    kind: &str,
    item: ItemOf,
    settings: Value,
    motif_key: Option<&str>,
) -> (Session, NodeId) {
    let (d, page) = family_document("curvyo.embroidery");
    let o = page.origin;
    let it = item(&d, o);
    let op = operation(&d, &page, kind, 0, &[it]);
    let Value::Object(mut value) = settings else {
        unreachable!()
    };
    if let Some(key) = motif_key {
        let motif = if kind == "pattern_stitch" {
            path(
                &d,
                &[
                    Point::new(o.x + 140.0, o.y + 5.0),
                    Point::new(o.x + 142.0, o.y + 3.0),
                    Point::new(o.x + 144.0, o.y + 5.0),
                ],
                false,
                9_000,
            )
        } else {
            square(&d, Point::new(o.x + 135.0, o.y + 5.0), 10.0, 9_000)
        };
        let id = serde_json::to_value(motif).unwrap();
        match key {
            "fill_pattern" => {
                value.insert(key.into(), json!({ "motif": id, "spacing_x_mm": 12.0, "spacing_y_mm": 12.0, "mode": "add" }));
            }
            _ => {
                value.insert(key.into(), id);
            }
        }
    }
    d.write_operation_settings(
        curvyo_document_core::SettingsStep::EditSettings,
        &[curvyo_document_core::SettingsWrite {
            operation: op,
            value: Some(value),
        }],
    )
    .unwrap();
    (session_of(&d, &page), it)
}

/// `0160` criterion 157 (`adrs.md` EM53): a Pattern stitch on a 1 m line within a frame, a
/// 100 x 100 mm Tatami with a fill pattern, a Cross stitch at Cell 2 mm within 25 ms and a Tartan
/// of six stripes within 50 ms, each rebuilt after a move, and a frame without an edit.
#[test]
fn e157_the_pattern_kinds_rebuilt_after_a_move() {
    let hundred: ItemOf = |d, o| square(d, Point::new(o.x + 20.0, o.y + 20.0), 100.0, 10);
    let six = json!([
        {"colour": "#C62828", "width_mm": 6.0}, {"colour": "#1A1A1A", "width_mm": 3.0},
        {"colour": "#F2C400", "width_mm": 1.5}, {"colour": "#1F4E9C", "width_mm": 4.0},
        {"colour": "#2E7D32", "width_mm": 2.0}, {"colour": "#FFFFFF", "width_mm": 1.0}
    ]);
    let cases: [(&str, ItemOf, Value, Option<&str>, Duration); 4] = [
        (
            "pattern_stitch",
            metre_line,
            json!({"repeat_length_mm": 4.0, "thread_colour": "#1E50A0"}),
            Some("motif"),
            FRAME,
        ),
        (
            "tatami",
            hundred,
            json!({"row_spacing_mm": 0.25, "thread_colour": "#C8102E"}),
            Some("fill_pattern"),
            Duration::from_millis(25),
        ),
        (
            "cross_stitch",
            hundred,
            json!({"cell_mm": 2.0, "thread_colour": "#C8102E"}),
            None,
            Duration::from_millis(25),
        ),
        (
            "tartan",
            hundred,
            json!({"sett": six, "thread_colour": "#C8102E"}),
            None,
            Duration::from_millis(50),
        ),
    ];
    for (kind, item, settings, motif, budget) in cases {
        let (mut s, it) = pattern_session(kind, item, settings, motif);
        let _ = s.frame_draw_list();
        let _ = s.stitch_regenerations_for_tests();
        let at = first_anchor(&s, it);
        // A Cross stitch does not shift with its area (its grid stays at the page origin), so its
        // live frame of the move rebuilds it and the release reuses that: both are timed.
        s.pointer_hover(at, false, false);
        s.pointer_down(at, false);
        let to = Point::new(at.x + 2.0, at.y + 1.0);
        let ((), took) = cpu_time::cpu_time_of(|| {
            s.pointer_hover(to, false, false);
            let _ = s.frame_draw_list();
            s.pointer_up(to, false, false);
            let _ = s.frame_draw_list();
        });
        assert!(s.stitch_regenerations_for_tests() >= 1, "{kind}");
        check(&format!("0160 157: the {kind} item rebuilt"), took, budget);
        let ((), still) = cpu_time::cpu_time_of(|| {
            let _ = s.frame_draw_list();
        });
        check(
            &format!("0160 157: a {kind} frame without an edit"),
            still,
            FRAME,
        );
    }
}
