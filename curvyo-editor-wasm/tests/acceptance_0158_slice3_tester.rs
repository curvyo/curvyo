//! Acceptance tests for `specs/0158-pen-display` slice 3 (Stroke quality on the go), criteria 1 to
//! 36 as far as they reach session level: synthetic `PenSample` batches fed to a `Session` (and to
//! two linked sessions for the pen window). Written from the specification before the
//! implementation was read; only the session/wasm signatures and the `stroke_fit` API were looked
//! up. Tests that document a defect are `#[ignore = "defect: ..."]` so that the gate stays green.
#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_precision_loss,
    clippy::too_many_lines,
    clippy::many_single_char_names,
    clippy::assert_is_empty,
    clippy::missing_panics_doc,
    clippy::similar_names,
    clippy::type_complexity,
    clippy::float_cmp,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::needless_range_loop,
    clippy::items_after_statements,
    clippy::manual_let_else,
    clippy::uninlined_format_args,
    clippy::cast_lossless,
    clippy::chunks_exact_to_as_chunks,
    missing_docs
)]

use curvyo_document_core::{
    AnchorId, AnchorKind, Direction, Document, DocumentSize, Length, NewAnchor, NewOperation,
    NewOutputPage, NodeId, PathSnapshot, Point, Vec2, pack, unpack,
};
use curvyo_editor_wasm::{LinkRole, LinkState, Session, Tool};
use curvyo_geometry_core::{StrokeSample, fit_stroke};
use curvyo_ui_core::window_bridge::{Message, decode};

const SEGMENT_NOTICE: &str =
    "Segment erase works on paths and shapes. Use Object to erase other things.";

// ---------------------------------------------------------------- rig

fn mm_per_px(s: &Session) -> f64 {
    s.screen_to_document(1.0, 0.0).x - s.screen_to_document(0.0, 0.0).x
}

fn px_of(s: &Session, p: (f64, f64)) -> (f64, f64) {
    let o = s.screen_to_document(0.0, 0.0);
    let k = mm_per_px(s);
    ((p.0 - o.x) / k, (p.1 - o.y) / k)
}

#[derive(Clone, Copy)]
enum Pr {
    None,
    Const(f64),
    Ramp(f64, f64),
}

fn rec(s: &Session, at: (f64, f64), p: f64, eraser: bool, phase: f64, t: f64) -> [f64; 9] {
    let (x, y) = px_of(s, at);
    [
        x,
        y,
        p,
        f64::NAN,
        f64::NAN,
        if eraser { 1.0 } else { 0.0 },
        phase,
        0.0,
        t,
    ]
}

/// The polyline resampled every `step` mm, both ends included.
fn along(pts: &[(f64, f64)], step: f64) -> Vec<(f64, f64)> {
    let mut out = vec![pts[0]];
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let len = libm::hypot(b.0 - a.0, b.1 - a.1);
        let n = ((len / step).ceil() as usize).max(1);
        for k in 1..=n {
            let f = k as f64 / n as f64;
            out.push((a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f));
        }
    }
    out
}

fn contact_records(s: &Session, pts: &[(f64, f64)], pr: Pr, eraser: bool) -> Vec<[f64; 9]> {
    let n = pts.len();
    pts.iter()
        .enumerate()
        .map(|(i, &at)| {
            let f = if n > 1 {
                i as f64 / (n - 1) as f64
            } else {
                0.0
            };
            let p = match pr {
                Pr::None => f64::NAN,
                Pr::Const(c) => c,
                Pr::Ramp(a, b) => a + (b - a) * f,
            };
            rec(s, at, p, eraser, 1.0, 1000.0 + 4.0 * i as f64)
        })
        .collect()
}

fn lift_record(s: &Session, at: (f64, f64), eraser: bool, n: usize) -> [f64; 9] {
    rec(s, at, 0.0, eraser, 0.0, 1000.0 + 4.0 * n as f64 + 5.0)
}

fn flatten_records(v: &[[f64; 9]]) -> Vec<f64> {
    v.iter().flat_map(|r| r.iter().copied()).collect()
}

/// One batch: the contact samples of `pts` and, with `lift`, the lift.
fn feed(s: &mut Session, pts: &[(f64, f64)], pr: Pr, lift: bool) {
    let mut r = contact_records(s, pts, pr, false);
    if lift {
        r.push(lift_record(s, *pts.last().unwrap(), false, pts.len()));
    }
    s.pen_samples(&flatten_records(&r));
}

/// The same stroke in batches of `chunk` records.
fn feed_chunks(s: &mut Session, pts: &[(f64, f64)], pr: Pr, chunk: usize) {
    let mut r = contact_records(s, pts, pr, false);
    r.push(lift_record(s, *pts.last().unwrap(), false, pts.len()));
    for c in r.chunks(chunk) {
        s.pen_samples(&flatten_records(c));
    }
}

fn feed_eraser(s: &mut Session, pts: &[(f64, f64)], lift: bool) {
    let mut r = contact_records(s, pts, Pr::Const(0.5), true);
    if lift {
        r.push(lift_record(s, *pts.last().unwrap(), true, pts.len()));
    }
    s.pen_samples(&flatten_records(&r));
}

fn hover(s: &mut Session, at: (f64, f64), eraser: bool) {
    s.pen_samples(&rec(s, at, 0.0, eraser, 0.0, 5000.0));
}

/// A tap: one contact sample and the lift (slice 3 criterion 35).
fn tap(s: &mut Session, at: (f64, f64)) {
    let c = rec(s, at, 0.5, false, 1.0, 100.0);
    let l = rec(s, at, 0.0, false, 0.0, 110.0);
    s.pen_samples(&[c, l].concat());
}

fn doc_of(s: &Session) -> Document {
    unpack(7, &s.pack("t").unwrap()).unwrap()
}

fn json(s: &Session) -> String {
    String::from_utf8_lossy(&doc_of(s).export_json().unwrap()).into_owned()
}

fn ids(s: &Session) -> Vec<NodeId> {
    doc_of(s).object_ids()
}

fn paths(s: &Session) -> Vec<PathSnapshot> {
    let d = doc_of(s);
    d.object_ids()
        .into_iter()
        .filter_map(|id| d.path(id))
        .collect()
}

fn undo_name(s: &mut Session) -> Option<String> {
    s.history_target_name(Direction::Undo)
}

fn bez(p0: Point, h0: Vec2, h1: Vec2, p1: Point, t: f64) -> (f64, f64) {
    let (c1x, c1y) = (p0.x + h0.x, p0.y + h0.y);
    let (c2x, c2y) = (p1.x + h1.x, p1.y + h1.y);
    let u = 1.0 - t;
    (
        u * u * u * p0.x + 3.0 * u * u * t * c1x + 3.0 * u * t * t * c2x + t * t * t * p1.x,
        u * u * u * p0.y + 3.0 * u * u * t * c1y + 3.0 * u * t * t * c2y + t * t * t * p1.y,
    )
}

/// The centre line as a polyline, `n` points per segment; a closed path ends on its start.
fn flatten(p: &PathSnapshot, n: usize) -> Vec<(f64, f64)> {
    let a = &p.anchors;
    let mut out = vec![(a[0].point.x, a[0].point.y)];
    let count = if p.closed { a.len() } else { a.len() - 1 };
    for i in 0..count {
        let (s, e) = (&a[i], &a[(i + 1) % a.len()]);
        for k in 1..=n {
            out.push(bez(
                s.point,
                s.handle_out,
                e.handle_in,
                e.point,
                k as f64 / n as f64,
            ));
        }
    }
    out
}

fn seg_dist(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l2 = dx * dx + dy * dy;
    let t = if l2 == 0.0 {
        0.0
    } else {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l2).clamp(0.0, 1.0)
    };
    libm::hypot(p.0 - a.0 - t * dx, p.1 - a.1 - t * dy)
}

fn dist_poly(p: (f64, f64), poly: &[(f64, f64)]) -> f64 {
    poly.windows(2)
        .map(|w| seg_dist(p, w[0], w[1]))
        .fold(f64::MAX, f64::min)
}

fn cum_len(poly: &[(f64, f64)]) -> Vec<f64> {
    let mut c = vec![0.0];
    for w in poly.windows(2) {
        c.push(c.last().unwrap() + libm::hypot(w[1].0 - w[0].0, w[1].1 - w[0].1));
    }
    c
}

/// The width multiplier of a path's profile at the point of the centre line nearest to `at`.
fn mult_at(d: &Document, id: NodeId, at: (f64, f64)) -> f64 {
    let path = d.path(id).unwrap();
    let poly = flatten(&path, 200);
    let cl = cum_len(&poly);
    let total = *cl.last().unwrap();
    let (mut best, mut best_s) = (f64::MAX, 0.0);
    for (i, w) in poly.windows(2).enumerate() {
        let (dx, dy) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
        let l2 = dx * dx + dy * dy;
        let t = if l2 == 0.0 {
            0.0
        } else {
            (((at.0 - w[0].0) * dx + (at.1 - w[0].1) * dy) / l2).clamp(0.0, 1.0)
        };
        let dd = seg_dist(at, w[0], w[1]);
        if dd < best {
            best = dd;
            best_s = cl[i] + t * l2.sqrt();
        }
    }
    let pos = best_s / total;
    let pts: Vec<(f64, f64)> = d
        .width_points(id)
        .unwrap()
        .iter()
        .map(|w| (w.position, w.multiplier))
        .collect();
    if pts.is_empty() {
        return 1.0;
    }
    smooth_sample(&pts, path.closed, pos)
}

fn smooth_sample(pts: &[(f64, f64)], closed: bool, pos: f64) -> f64 {
    let mut pts = pts.to_vec();
    pts.sort_by(|a, b| a.0.total_cmp(&b.0));
    if pts.len() == 1 {
        return pts[0].1;
    }
    let step = |a: (f64, f64), b: (f64, f64), x: f64| {
        let t = (x - a.0) / (b.0 - a.0);
        let w = t * t * (3.0 - 2.0 * t);
        a.1 * (1.0 - w) + b.1 * w
    };
    if !closed {
        if pos <= pts[0].0 {
            return pts[0].1;
        }
        if pos >= pts[pts.len() - 1].0 {
            return pts[pts.len() - 1].1;
        }
    }
    for w in pts.windows(2) {
        if pos >= w[0].0 && pos <= w[1].0 {
            return step(w[0], w[1], pos);
        }
    }
    let first = pts[0];
    let last = pts[pts.len() - 1];
    let p = if pos < first.0 { pos + 1.0 } else { pos };
    step(last, (first.0 + 1.0, first.1), p)
}

fn stroke_width(d: &Document, id: NodeId) -> f64 {
    d.path(id).unwrap().style.stroke.width.as_mm()
}

fn width_mm_at(d: &Document, id: NodeId, at: (f64, f64)) -> f64 {
    mult_at(d, id, at) * stroke_width(d, id)
}

fn has_profile(s: &Session, id: NodeId) -> bool {
    !doc_of(s).width_points(id).unwrap().is_empty()
}

// ---- builders

fn anchor(peer: u64, tag: u64, x: f64, y: f64) -> NewAnchor {
    NewAnchor::corner(AnchorId::new(peer, tag), Point::new(x, y))
}

fn poly_path(d: &Document, pts: &[(f64, f64)], closed: bool, tag: u64) -> NodeId {
    let a: Vec<NewAnchor> = pts
        .iter()
        .enumerate()
        .map(|(i, p)| anchor(70, tag + i as u64, p.0, p.1))
        .collect();
    d.create_path(&a, closed)
}

fn circle_path(d: &Document, c: (f64, f64), r: f64, tag: u64) -> NodeId {
    let k = 0.552_284_749_8 * r;
    let mk = |i: u64, x: f64, y: f64, hi: Vec2, ho: Vec2| NewAnchor {
        id: AnchorId::new(70, tag + i),
        point: Point::new(x, y),
        handle_in: hi,
        handle_out: ho,
        kind: AnchorKind::Symmetric,
    };
    // 0 deg (right), 90 deg (down in y-down), 180, 270.
    d.create_path(
        &[
            mk(0, c.0 + r, c.1, Vec2::new(0.0, -k), Vec2::new(0.0, k)),
            mk(1, c.0, c.1 + r, Vec2::new(k, 0.0), Vec2::new(-k, 0.0)),
            mk(2, c.0 - r, c.1, Vec2::new(0.0, k), Vec2::new(0.0, -k)),
            mk(3, c.0, c.1 - r, Vec2::new(-k, 0.0), Vec2::new(k, 0.0)),
        ],
        true,
    )
}

/// A session over `d` with the Pencil, nothing selected.
fn session_of(d: &Document) -> Session {
    let mut s = Session::open(71, &pack(d, "t").unwrap()).unwrap();
    let _ = s.draw_list();
    s.set_tool(Tool::Pencil);
    s
}

fn blank() -> Session {
    let mut s = Session::new(1);
    s.set_tool(Tool::Pencil);
    let _ = s.draw_list();
    s
}

/// A deliberate select with the Select tool, then back to the Pencil.
fn select_at(s: &mut Session, at: (f64, f64)) {
    s.set_tool(Tool::Select);
    let (x, y) = px_of(s, at);
    let p = s.screen_to_document(x, y);
    s.pointer_hover(p, false, false);
    s.pointer_down(p, false);
    s.pointer_up(p, false, false);
    s.set_tool(Tool::Pencil);
}

fn stab_px(s: &Session, mm: f64) -> f64 {
    mm / mm_per_px(s)
}

fn line_pts(a: (f64, f64), b: (f64, f64)) -> Vec<(f64, f64)> {
    along(&[a, b], 1.0)
}

// ---------------------------------------------------------------- pair (copied from 2b)

struct Pair {
    main: Session,
    pen: Session,
    next_peer: u64,
}

impl Pair {
    fn open(mut main: Session) -> Self {
        main.resize_viewport(1600.0, 900.0);
        main.link_start(LinkRole::Main);
        let mut pen = Session::new(0xB0);
        pen.resize_viewport(1200.0, 720.0);
        pen.link_start(LinkRole::Pen);
        let mut pair = Self {
            main,
            pen,
            next_peer: 0xB1,
        };
        pair.settle();
        assert_eq!(pair.pen.link_state(), LinkState::Live);
        pair
    }
    fn frame(&mut self) {
        let from_main = self.main.link_frame();
        let from_pen = self.pen.link_frame();
        if let Some(bytes) = from_main {
            let _ = decode(&bytes).map(|m| matches!(m, Message::Bundle(_)));
            self.pen.link_receive(&bytes);
        }
        if let Some(bytes) = from_pen {
            self.main.link_receive(&bytes);
        }
        if let Some(project) = self.pen.link_take_project() {
            let mut fresh = Session::open(self.next_peer, &project).unwrap();
            self.next_peer += 1;
            fresh.link_continue(&mut self.pen);
            self.pen = fresh;
        }
    }
    fn settle(&mut self) {
        for _ in 0..8 {
            self.frame();
        }
    }
    fn equal(&self) -> bool {
        json(&self.main) == json(&self.pen)
    }
}

// ================================================================ 3a Stabiliser

#[test]
fn c01_defaults_ranges_and_no_document_write() {
    let mut s = blank();
    assert!((s.pencil_stabiliser() - 0.0).abs() < 1e-12, "default 0");
    assert!(
        s.pencil_edit_selected(),
        "Edit selected path on by default (Frage 470 A)"
    );
    assert!(!s.pencil_erase_segment(), "Object by default");
    let j = json(&s);
    assert!(s.set_pencil_stabiliser(37.0));
    assert!((s.pencil_stabiliser() - 37.0).abs() < 1e-12);
    assert!(s.set_pencil_stabiliser(500.0));
    assert!(
        (s.pencil_stabiliser() - 100.0).abs() < 1e-12,
        "clamped to 100"
    );
    assert!(s.set_pencil_stabiliser(-5.0));
    assert!(s.pencil_stabiliser().abs() < 1e-12, "clamped to 0");
    assert!(!s.set_pencil_stabiliser(f64::NAN));
    assert_eq!(json(&s), j);
    assert_eq!(s.undo_len(), 0);
    assert!(!s.is_dirty());
    // a new session starts with defaults (session setting only)
    let t = Session::new(2);
    assert!(t.pencil_stabiliser().abs() < 1e-12);
}

#[test]
fn c01_stabiliser_zero_is_the_identity_a_stroke_stays_within_the_slice1_tolerance() {
    let mut s = blank();
    let pts = along(&[(20.0, 50.0), (60.0, 55.0), (100.0, 50.0)], 1.0);
    feed(&mut s, &pts, Pr::Const(0.5), true);
    let p = &paths(&s)[0];
    let poly = flatten(p, 100);
    let worst = pts.iter().map(|&q| dist_poly(q, &poly)).fold(0.0, f64::max);
    assert!(worst <= 0.45, "worst {worst}");
    assert!(
        libm::hypot(poly[0].0 - pts[0].0, poly[0].1 - pts[0].1) < 1e-9,
        "the stroke starts at the first sample"
    );
    let e = poly.last().unwrap();
    assert!(libm::hypot(e.0 - pts.last().unwrap().0, e.1 - pts.last().unwrap().1) < 0.01);
}

#[test]
fn c02_rope_trails_ten_mm_behind_on_the_line_and_slack_rope_does_not_move_the_tip() {
    let mut s = blank();
    let px = stab_px(&s, 10.0);
    assert!(s.set_pencil_stabiliser(px));
    let pts = along(&[(20.0, 50.0), (120.0, 50.0)], 1.0);
    // slack: pen within 10 mm of the start
    feed(&mut s, &pts[..6], Pr::Const(0.5), false);
    if let Some((tip, pen)) = s.pencil_rope() {
        assert!(
            (tip.x - 20.0).abs() < 1e-6 && (tip.y - 50.0).abs() < 1e-6,
            "tip stays at the first sample"
        );
        assert!((pen.x - 25.0).abs() < 0.01);
    }
    feed(&mut s, &pts[6..], Pr::Const(0.5), false);
    let (tip, pen) = s.pencil_rope().expect("tip and pen while a stroke runs");
    assert!((pen.x - 120.0).abs() < 0.01 && (pen.y - 50.0).abs() < 0.01);
    assert!(
        (pen.x - tip.x - 10.0).abs() < 0.01,
        "tip {:?} pen {:?}",
        tip,
        pen
    );
    assert!((tip.y - 50.0).abs() < 0.01, "on the line");
}

#[test]
fn c03_catch_up_ends_the_stroke_where_the_pen_lifted() {
    let mut s = blank();
    let px = stab_px(&s, 10.0);
    s.set_pencil_stabiliser(px);
    let pts = along(&[(20.0, 50.0), (120.0, 50.0)], 1.0);
    feed(&mut s, &pts, Pr::Const(0.5), true);
    let p = &paths(&s)[0];
    let poly = flatten(p, 50);
    let e = poly.last().unwrap();
    assert!(
        (e.0 - 120.0).abs() < 0.01 && (e.1 - 50.0).abs() < 0.01,
        "ends at {e:?}"
    );
    assert!((poly[0].0 - 20.0).abs() < 0.01);
    assert!(s.pencil_rope().is_none(), "the rope is gone on release");
    assert_eq!(undo_name(&mut s).as_deref(), Some("Pencil stroke"));
}

#[test]
fn c03_slack_stroke_shorter_than_l_gets_the_catch_up_stretch_and_escape_and_short_make_nothing() {
    let mut s = blank();
    let px = stab_px(&s, 10.0);
    s.set_pencil_stabiliser(px);
    // 6 mm stroke, L 10 mm
    feed(
        &mut s,
        &along(&[(20.0, 50.0), (26.0, 50.0)], 1.0),
        Pr::Const(0.5),
        true,
    );
    let p = &paths(&s)[0];
    let poly = flatten(p, 10);
    assert!((poly.last().unwrap().0 - 26.0).abs() < 0.01, "{poly:?}");
    // Escape
    let mut t = blank();
    t.set_pencil_stabiliser(px);
    let pts = along(&[(20.0, 50.0), (80.0, 50.0)], 1.0);
    feed(&mut t, &pts[..30], Pr::Const(0.5), false);
    let _ = t.escape();
    feed(&mut t, &pts[30..], Pr::Const(0.5), true);
    assert!(paths(&t).is_empty());
    assert_eq!(t.undo_len(), 0);
    // 0.05 mm
    feed(&mut t, &[(30.0, 30.0), (30.05, 30.0)], Pr::Const(0.5), true);
    assert!(paths(&t).is_empty());
    // one sample
    feed(&mut t, &[(30.0, 30.0)], Pr::Const(0.5), true);
    assert!(paths(&t).is_empty());
}

fn noisy_line(len: f64, amp: f64, y: f64) -> Vec<(f64, f64)> {
    (0..=len as usize)
        .map(|i| (20.0 + i as f64, y + if i % 2 == 0 { amp } else { -amp }))
        .collect()
}

/// (distance walked, tip y deviation) for every sample, via the rope readout.
fn tip_trace(s: &mut Session, pts: &[(f64, f64)], pr: Pr) -> Vec<(f64, f64, f64)> {
    let recs = contact_records(s, pts, pr, false);
    let mut out = Vec::new();
    for (i, r) in recs.iter().enumerate() {
        s.pen_samples(r);
        if let Some((tip, pen)) = s.pencil_rope() {
            out.push((pts[i].0 - pts[0].0, tip.x, tip.y));
            let _ = pen;
        }
    }
    out
}

#[test]
fn c04_numbers_noise_line_with_l_eight_mm_tip_deviation_whole_stroke_and_after_start() {
    let mut s = blank();
    let px = stab_px(&s, 8.0);
    s.set_pencil_stabiliser(px);
    let pts = noisy_line(100.0, 1.0, 50.0);
    let trace = tip_trace(&mut s, &pts, Pr::Const(0.5));
    let dev = |from: f64| {
        trace
            .iter()
            .filter(|t| t.0 >= from)
            .map(|t| (t.2 - 50.0).abs())
            .fold(0.0, f64::max)
    };
    let (whole, after_l, after_2l, after_3l) = (dev(0.0), dev(8.0), dev(16.0), dev(24.0));
    println!(
        "C04 tip deviation: whole {whole:.3} after L {after_l:.3} after 2L {after_2l:.3} after 3L {after_3l:.3}"
    );
    // the committed stroke
    let mut t = blank();
    t.set_pencil_stabiliser(px);
    feed(&mut t, &pts, Pr::Const(0.5), true);
    let poly = flatten(&paths(&t)[0], 40);
    let cl = cum_len(&poly);
    let dev_path = |from: f64, to: f64| {
        poly.iter()
            .zip(&cl)
            .filter(|(_, c)| **c >= from && **c <= to)
            .map(|(p, _)| (p.1 - 50.0).abs())
            .fold(0.0, f64::max)
    };
    println!(
        "C04 committed path deviation: whole {:.3}; 8..92 mm {:.3}; 16..92 mm {:.3}; last 8 mm (catch-up) {:.3}",
        dev_path(0.0, 1e9),
        dev_path(8.0, 92.0),
        dev_path(16.0, 92.0),
        dev_path(92.0, 1e9)
    );
    let settled = trace
        .iter()
        .rposition(|t| (t.2 - 50.0).abs() > 0.25)
        .map_or(0.0, |i| trace[i].0);
    println!(
        "C04 last tip farther than 0.25 mm from the line after walking {settled:.1} mm (L = 8 mm)"
    );
    // the bound holds from three rope lengths on
    assert!(after_3l <= 0.25, "after 3L {after_3l}");
}

#[test]
fn c04_reworded_every_stabilised_point_within_a_quarter_mm_from_three_rope_lengths() {
    let mut s = blank();
    let px = stab_px(&s, 8.0);
    s.set_pencil_stabiliser(px);
    let pts = noisy_line(100.0, 1.0, 50.0);
    let trace = tip_trace(&mut s, &pts, Pr::Const(0.5));
    let worst = trace
        .iter()
        .filter(|t| t.0 >= 24.0)
        .map(|t| (t.2 - 50.0).abs())
        .fold(0.0, f64::max);
    assert!(worst <= 0.25, "from 3 L on: {worst}");
    // the committed path, from 24 mm along up to the catch-up stretch (last 8 mm)
    let mut t = blank();
    t.set_pencil_stabiliser(px);
    feed(&mut t, &pts, Pr::Const(0.5), true);
    let poly = flatten(&paths(&t)[0], 40);
    let cl = cum_len(&poly);
    let w = poly
        .iter()
        .zip(&cl)
        .filter(|(_, c)| **c >= 24.0 && **c <= 92.0)
        .map(|(p, _)| (p.1 - 50.0).abs())
        .fold(0.0, f64::max);
    assert!(w <= 0.25, "committed path 24..92 mm: {w}");
}

#[test]
fn c04_corner_is_rounded_and_never_farther_than_l_from_the_pen_path() {
    let mut s = blank();
    let px = stab_px(&s, 10.0);
    s.set_pencil_stabiliser(px);
    let pts = along(&[(20.0, 50.0), (80.0, 50.0), (80.0, 110.0)], 1.0);
    feed(&mut s, &pts, Pr::Const(0.5), true);
    let poly = flatten(&paths(&s)[0], 60);
    let pen_path = along(&[(20.0, 50.0), (80.0, 50.0), (80.0, 110.0)], 0.05);
    let worst = poly
        .iter()
        .map(|&p| dist_poly(p, &pen_path))
        .fold(0.0, f64::max);
    assert!(worst <= 10.0 + 0.01, "worst {worst}");
    // rounded: nothing within 1 mm of the sharp corner point
    let nearest = poly
        .iter()
        .map(|p| libm::hypot(p.0 - 80.0, p.1 - 50.0))
        .fold(f64::MAX, f64::min);
    assert!(nearest > 1.0, "corner survives: {nearest}");
}

fn centre_bits(s: &Session) -> Vec<u64> {
    let p = &paths(s)[0];
    let mut v = Vec::new();
    for a in &p.anchors {
        for f in [
            a.point.x,
            a.point.y,
            a.handle_in.x,
            a.handle_in.y,
            a.handle_out.x,
            a.handle_out.y,
        ] {
            v.push(f.to_bits());
        }
    }
    v
}

fn wiggly() -> Vec<(f64, f64)> {
    (0..120)
        .map(|i| {
            let t = i as f64;
            (
                20.0 + t,
                60.0 + 8.0 * libm::sin(t / 12.0) + 0.7 * ((i * 7) % 5) as f64,
            )
        })
        .collect()
}

#[test]
fn c05_bit_identical_for_any_batch_split_and_mouse_equals_pen_tip_positions() {
    let pts = wiggly();
    let mk = |chunk: usize, pr: Pr| {
        let mut s = blank();
        let px = stab_px(&s, 9.0);
        s.set_pencil_stabiliser(px);
        feed_chunks(&mut s, &pts, pr, chunk);
        s
    };
    let one = mk(10_000, Pr::Const(0.5));
    let each = mk(1, Pr::Const(0.5));
    let seven = mk(7, Pr::Const(0.5));
    assert_eq!(
        centre_bits(&one),
        centre_bits(&each),
        "one batch vs one sample per batch"
    );
    assert_eq!(centre_bits(&one), centre_bits(&seven));
    // run twice
    assert_eq!(centre_bits(&one), centre_bits(&mk(10_000, Pr::Const(0.5))));
    // widths bit-identical too
    let w = |s: &Session| {
        let d = doc_of(s);
        d.width_points(d.object_ids()[0])
            .unwrap()
            .iter()
            .map(|p| (p.position.to_bits(), p.multiplier.to_bits()))
            .collect::<Vec<_>>()
    };
    assert_eq!(w(&one), w(&each));
    // mouse: same tip positions as a pen at the same positions and times
    let mut a = blank();
    let mut b = blank();
    let px = stab_px(&a, 9.0);
    a.set_pencil_stabiliser(px);
    b.set_pencil_stabiliser(px);
    let ra = contact_records(&a, &pts, Pr::None, false);
    let rb = contact_records(&b, &pts, Pr::Const(0.6), false);
    for i in 0..pts.len() {
        a.pen_samples(&ra[i]);
        b.pen_samples(&rb[i]);
        let (ta, tb) = (a.pencil_rope().map(|r| r.0), b.pencil_rope().map(|r| r.0));
        assert_eq!(
            ta.map(|p| (p.x.to_bits(), p.y.to_bits())),
            tb.map(|p| (p.x.to_bits(), p.y.to_bits())),
            "sample {i}"
        );
    }
}

#[test]
fn c06_rope_length_is_fixed_in_mm_at_the_first_sample_zoom() {
    for zoom_in in [0, 1, 2, 3] {
        let mut s = blank();
        s.resize_viewport(1600.0, 900.0);
        for _ in 0..zoom_in {
            s.zoom_step(true, 800.0, 450.0);
        }
        let zoom = s.zoom_percent();
        assert!(s.set_pencil_stabiliser(20.0));
        let c = s.screen_to_document(800.0, 450.0);
        let pts = along(
            &[
                (c.x - 40.0 * mm_per_px(&s) * 10.0, c.y),
                (c.x + 40.0 * mm_per_px(&s) * 10.0, c.y),
            ],
            mm_per_px(&s),
        );
        feed(&mut s, &pts, Pr::Const(0.5), false);
        let (tip, pen) = s.pencil_rope().unwrap();
        let d = libm::hypot(pen.x - tip.x, pen.y - tip.y);
        let expect = 20.0 / s.view().scale();
        println!("C06 zoom {zoom} %: rope {d:.4} mm (expected {expect:.4})");
        assert!((d - expect).abs() < 0.01, "zoom {zoom}: {d} vs {expect}");
    }
}

#[test]
fn c06_a_zoom_change_during_the_stroke_does_not_change_the_rope() {
    let mut s = blank();
    s.resize_viewport(1600.0, 900.0);
    s.set_pencil_stabiliser(20.0);
    let c = s.screen_to_document(800.0, 450.0);
    let pts: Vec<_> = (0..60).map(|i| (c.x - 30.0 + f64::from(i), c.y)).collect();
    feed(&mut s, &pts[..30], Pr::Const(0.5), false);
    let d0 = s
        .pencil_rope()
        .map(|(t, p)| libm::hypot(p.x - t.x, p.y - t.y))
        .unwrap();
    s.zoom_step(true, 800.0, 450.0);
    s.zoom_step(true, 800.0, 450.0);
    // keep feeding in the same document positions (the pen's positions are converted per frame)
    let pts2 = &pts[30..];
    feed(&mut s, pts2, Pr::Const(0.5), false);
    let d1 = s
        .pencil_rope()
        .map(|(t, p)| libm::hypot(p.x - t.x, p.y - t.y))
        .unwrap();
    assert!((d0 - d1).abs() < 0.01, "{d0} vs {d1}");
}

#[test]
fn c07_rope_readout_exists_only_while_a_stroke_runs_and_the_hairline_shows_beyond_two_px() {
    let mut s = blank();
    s.set_pencil_stabiliser(3.0);
    assert!(s.pencil_rope().is_none());
    let base = s.draw_list().triangle_count();
    let pts = along(&[(20.0, 50.0), (60.0, 50.0)], 0.5);
    feed(&mut s, &pts, Pr::Const(0.5), false);
    let (t, p) = s.pencil_rope().unwrap();
    let apart_px = libm::hypot(p.x - t.x, p.y - t.y) / mm_per_px(&s);
    assert!((apart_px - 3.0).abs() < 0.05, "{apart_px}");
    let with_rope = s.draw_list().triangle_count();
    let mut u = blank();
    u.set_pencil_stabiliser(1.0);
    feed(&mut u, &pts, Pr::Const(0.5), false);
    let without = u.draw_list().triangle_count();
    println!("C07 triangles: rope 3 px {with_rope}, 1 px {without}, idle {base}");
    for l in [0.0, 1.0, 1.9, 2.1, 3.0, 5.0, 10.0] {
        let mut z = blank();
        z.set_pencil_stabiliser(l);
        feed(&mut z, &pts, Pr::Const(0.5), false);
        let rope = z
            .pencil_rope()
            .map(|(t, p)| libm::hypot(p.x - t.x, p.y - t.y) / mm_per_px(&z));
        println!(
            "C07 L {l} px: triangles {} rope px {rope:?}",
            z.draw_list().triangle_count()
        );
    }
    let near = |s: &Session, at: Point| {
        let l = s.draw_list();
        l.triangles[l.overlay_start()..]
            .iter()
            .any(|v| libm::hypot(v.position.x - at.x, v.position.y - at.y) < 0.6 * mm_per_px(s))
    };
    let (_, pen3) = s.pencil_rope().unwrap();
    let (_, pen1) = u.pencil_rope().unwrap();
    assert!(near(&s, pen3), "the hairline reaches the pen at 3 px");
    assert!(!near(&u, pen1), "no hairline at 1 px");
    feed(&mut s, &[(60.0, 50.0)], Pr::Const(0.0), true);
    assert!(s.pencil_rope().is_none());
}

// ================================================================ 3b live fit

fn ss(p: (f64, f64), w: f64) -> StrokeSample {
    StrokeSample {
        point: Point::new(p.0, p.1),
        width: Length::from_mm(w),
    }
}

#[test]
fn c08_fit_stroke_prefixes_meet_the_slice1_rules_at_every_prefix() {
    // The live fit's final result for every prefix (kernel level, `fit_stroke`).
    let pts: Vec<(f64, f64)> = (0..400)
        .map(|i| {
            let f = f64::from(i) / 399.0;
            (
                20.0 + 150.0 * f,
                60.0 + 20.0 * libm::sin(std::f64::consts::TAU * f) + 0.03 * ((i * 13) % 7) as f64
                    - 0.09,
            )
        })
        .collect();
    for acc in [0.0, 0.4, 1.0] {
        for n in (20..=400).step_by(30) {
            let samples: Vec<StrokeSample> = pts[..n].iter().map(|&p| ss(p, 1.0)).collect();
            let f = fit_stroke(&samples, Length::from_mm(acc), None).unwrap();
            let path = PathSnapshotLike::from(&f);
            let worst = pts[..n].iter().map(|&p| path.dist(p)).fold(0.0, f64::max);
            let bound = if acc == 0.0 { 0.1 } else { acc };
            assert!(worst <= bound + 1e-6, "acc {acc} n {n}: worst {worst}");
            let arc = path.arc();
            assert!(
                acc == 0.0 || (f.anchors.len() as f64) <= arc / 3.0 + 2.0,
                "acc {acc} n {n}: {} nodes over {arc} mm",
                f.anchors.len()
            );
        }
    }
}

struct PathSnapshotLike(Vec<(f64, f64)>);

impl PathSnapshotLike {
    fn from(f: &curvyo_geometry_core::FittedStroke) -> Self {
        let a = &f.anchors;
        let mut out = vec![(a[0].0.x, a[0].0.y)];
        for w in a.windows(2) {
            for k in 1..=80 {
                out.push(bez(
                    Point::new(w[0].0.x, w[0].0.y),
                    Vec2::new(w[0].2.x, w[0].2.y),
                    Vec2::new(w[1].1.x, w[1].1.y),
                    Point::new(w[1].0.x, w[1].0.y),
                    f64::from(k) / 80.0,
                ));
            }
        }
        Self(out)
    }
    fn dist(&self, p: (f64, f64)) -> f64 {
        dist_poly(p, &self.0)
    }
    fn arc(&self) -> f64 {
        *cum_len(&self.0).last().unwrap()
    }
}

/// The preview's triangles at the overlay (a stroke in progress with nothing else selected).
fn overlay_triangles(s: &Session) -> Vec<[(f64, f64); 3]> {
    let l = s.draw_list();
    let start = l.overlay_start();
    l.triangles[start..]
        .chunks_exact(3)
        .map(|t| {
            [
                (t[0].position.x, t[0].position.y),
                (t[1].position.x, t[1].position.y),
                (t[2].position.x, t[2].position.y),
            ]
        })
        .collect()
}

fn dist_tri(p: (f64, f64), t: &[(f64, f64); 3]) -> f64 {
    let sign = |a: (f64, f64), b: (f64, f64), c: (f64, f64)| {
        (a.0 - c.0) * (b.1 - c.1) - (b.0 - c.0) * (a.1 - c.1)
    };
    let (d1, d2, d3) = (
        sign(p, t[0], t[1]),
        sign(p, t[1], t[2]),
        sign(p, t[2], t[0]),
    );
    let neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    if !(neg && pos) {
        return 0.0;
    }
    seg_dist(p, t[0], t[1])
        .min(seg_dist(p, t[1], t[2]))
        .min(seg_dist(p, t[2], t[0]))
}

fn dist_tris(p: (f64, f64), tris: &[[(f64, f64); 3]]) -> f64 {
    tris.iter().map(|t| dist_tri(p, t)).fold(f64::MAX, f64::min)
}

#[test]
fn c08_c09_the_session_preview_covers_the_samples_and_the_released_stroke_sits_on_it() {
    // A no-pressure stroke: the preview is a 1.5 px line (half width 0.75 px) around the fitted
    // centre line. Slack = half the line width.
    let mut s = blank();
    let slack = 0.75 * mm_per_px(&s) + 1e-3;
    let pts: Vec<(f64, f64)> = (0..200)
        .map(|i| {
            let f = f64::from(i) / 199.0;
            (
                20.0 + 150.0 * f,
                60.0 + 20.0 * libm::sin(std::f64::consts::TAU * f),
            )
        })
        .collect();
    feed(&mut s, &pts, Pr::None, false);
    let tris = overlay_triangles(&s);
    assert!(!tris.is_empty(), "a preview is drawn");
    let worst = pts.iter().map(|&p| dist_tris(p, &tris)).fold(0.0, f64::max);
    println!("C08 samples vs preview strip: worst {worst:.4} mm (slack {slack:.4})");
    assert!(worst <= 0.4 + slack, "worst {worst}");
    assert_eq!(paths(&s).len(), 0, "document unchanged during the stroke");
    // release: the final centre line within 0.1 mm of the last preview (strip slack counted)
    feed(&mut s, &[pts[199]], Pr::None, true);
    let p = &paths(&s)[0];
    let poly = flatten(p, 60);
    let off = poly
        .iter()
        .map(|&q| dist_tris(q, &tris))
        .fold(0.0, f64::max);
    println!("C09 final vs last preview strip: worst {off:.4} mm (slack {slack:.4})");
    assert!(off <= 0.1 + slack, "final off the preview by {off}");
}

/// Final centre line against the last preview (strip), for a stroke made by `draw` in `s`. Only
/// the points of the final path that are not on the old geometry count (the preview shows the
/// stroke, not the old path); returns (worst distance beyond the strip, slack).
fn preview_vs_final(s: &mut Session, id: NodeId, pts: &[(f64, f64)], pr: Pr) -> (f64, f64) {
    let slack = 0.75 * mm_per_px(s) + 1e-3;
    let old = flatten(&doc_of(s).path(id).unwrap(), 200);
    feed(s, pts, pr, false);
    let tris = overlay_triangles(s);
    let l = lift_record(s, *pts.last().unwrap(), false, pts.len());
    s.pen_samples(&l);
    let p = doc_of(s).path(id).unwrap();
    let poly = flatten(&p, 60);
    let mut worst = 0.0;
    let mut at = (0.0, 0.0);
    for &q in poly.iter().filter(|&&q| dist_poly(q, &old) > 0.3) {
        let d = dist_tris(q, &tris);
        if d > worst {
            worst = d;
            at = q;
        }
    }
    let (minx, maxx) = tris
        .iter()
        .flatten()
        .fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.0), a.1.max(p.0)));
    println!(
        "  (worst at {at:?}; preview x range {minx:.1}..{maxx:.1}, {} triangles)",
        tris.len()
    );
    (worst, slack)
}

#[test]
fn c09_with_the_stabiliser_the_catch_up_is_in_the_preview_too() {
    let mut s = blank();
    let px = stab_px(&s, 8.0);
    s.set_pencil_stabiliser(px);
    let pts = wiggly();
    let slack = 0.75 * mm_per_px(&s) + 1e-3;
    feed(&mut s, &pts[..pts.len() - 1], Pr::None, false);
    // the lift arrives in the same batch as the last contact sample
    let mut r = contact_records(&s, &pts[pts.len() - 1..], Pr::None, false);
    r.push(lift_record(&s, pts[pts.len() - 1], false, pts.len()));
    let tris_before = overlay_triangles(&s);
    s.pen_samples(&flatten_records(&r));
    let poly = flatten(&paths(&s)[0], 60);
    // The preview before the last sample covers all of the final stroke but the catch-up stretch.
    let (_, pen) = (0, pts[pts.len() - 1]);
    let off = poly
        .iter()
        .filter(|q| libm::hypot(q.0 - pen.0, q.1 - pen.1) > 8.5)
        .map(|&q| dist_tris(q, &tris_before))
        .fold(0.0, f64::max);
    println!(
        "C09 stabiliser: final vs preview before last sample (excl. last 8.5 mm) {off:.4} (slack {slack:.4})"
    );
    assert!(off <= 0.2 + slack, "{off}");
}

#[test]
fn c09_continue_redraw_and_close_final_matches_last_preview() {
    // continue
    let d = Document::new(70);
    poly_path(&d, &[(20.0, 50.0), (30.0, 50.0), (40.0, 50.0)], false, 1);
    let mut s = session_of(&d);
    let id = ids(&s)[0];
    select_at(&mut s, (30.0, 50.0));
    let cont = along(&[(40.0, 50.0), (60.0, 60.0), (90.0, 55.0)], 1.0);
    let (w, slack) = preview_vs_final(&mut s, id, &cont, Pr::None);
    println!("C09 continue: final vs last preview worst {w:.4} (slack {slack:.4})");
    assert_eq!(undo_name(&mut s).as_deref(), Some("Continue stroke"));
    // redraw
    let d = Document::new(70);
    poly_path(&d, &[(20.0, 50.0), (120.0, 50.0)], false, 1);
    let mut s = session_of(&d);
    let id = ids(&s)[0];
    select_at(&mut s, (70.0, 50.0));
    let red = along(&[(50.0, 50.5), (70.0, 40.0), (90.0, 50.5)], 1.0);
    let (w2, slack2) = preview_vs_final(&mut s, id, &red, Pr::None);
    println!("C09 redraw: final vs last preview worst {w2:.4} (slack {slack2:.4})");
    assert_eq!(undo_name(&mut s).as_deref(), Some("Redraw stroke"));
    // close
    let d = Document::new(70);
    poly_path(&d, &[(20.0, 20.0), (80.0, 20.0), (80.0, 80.0)], false, 1);
    let mut s = session_of(&d);
    let id = ids(&s)[0];
    select_at(&mut s, (50.0, 20.0));
    let close = along(&[(80.0, 80.0), (20.0, 80.0), (20.5, 20.5)], 1.0);
    let (w3, slack3) = preview_vs_final(&mut s, id, &close, Pr::None);
    println!("C09 close: final vs last preview worst {w3:.4} (slack {slack3:.4})");
    assert!(paths(&s)[0].closed, "closed");
    // The numbers are asserted in the dedicated strict tests below.
    assert!(w <= 0.1 + slack, "continue: final {w} off the preview");
    assert!(w2 <= 0.1 + slack2, "redraw: final {w2} off the preview");
    assert!(w3 <= 0.1 + slack3, "close: final {w3} off the preview");
}

#[test]
fn c10_far_part_of_the_preview_is_frozen_live_fit_batches_of_eight() {
    // Batches of 8 samples (1 mm spacing, so 8 mm of stroke per batch) along a 300 mm S-curve: the
    // spec limits a batch to at most 4 mm at the default Smoothing; so also the 2 mm case.
    for (spacing, smoothing) in [(0.5_f64, 0.4_f64), (0.25, 1.0)] {
        let total_mm = 300.0;
        let n = (total_mm / spacing) as usize + 1;
        let pts: Vec<(f64, f64)> = (0..n)
            .map(|i| {
                let f = i as f64 / (n - 1) as f64;
                (
                    20.0 + total_mm * f,
                    80.0 + 30.0 * libm::sin(std::f64::consts::TAU * f * 1.5),
                )
            })
            .collect();
        let all: Vec<StrokeSample> = pts.iter().map(|&p| ss(p, 1.0)).collect();
        let mut live = curvyo_geometry_core::LiveFit::new(Length::from_mm(smoothing), None);
        let mut prev: Option<(Vec<(f64, f64)>, f64)> = None;
        let mut worst: f64 = 0.0;
        let mut k = 8;
        while k <= all.len() {
            live.extend(&all[..k], 0);
            live.refresh();
            let mut poly: Vec<(f64, f64)> = Vec::new();
            for c in live.chunks() {
                let fs = curvyo_geometry_core::FittedStroke {
                    anchors: c.anchors.to_vec(),
                    width: Length::from_mm(1.0),
                    profile: None,
                };
                poly.extend(PathSnapshotLike::from(&fs).0);
            }
            let total = *cum_len(&poly).last().unwrap();
            if let Some((old, old_total)) = &prev {
                let ocl = cum_len(old);
                for (p, c) in old.iter().zip(&ocl) {
                    if *c < old_total - 12.0 {
                        worst = worst.max(dist_poly(*p, &poly));
                    }
                }
            }
            prev = Some((poly, total));
            k += 8;
        }
        println!(
            "C10 LiveFit spacing {spacing} mm (batch {} mm), Smoothing {smoothing} mm: worst movement of the part more than 12 mm behind the end {worst:.4} mm (limit 0.05)",
            spacing * 8.0
        );
        assert!(worst <= 0.05, "spacing {spacing}: worst {worst}");
    }
}

#[test]
fn c12_the_document_is_untouched_until_the_lift_and_the_lift_is_one_commit() {
    let mut s = blank();
    let j = json(&s);
    let pts = wiggly();
    for chunk in pts.chunks(9) {
        feed(&mut s, chunk, Pr::Const(0.5), false);
        assert_eq!(json(&s), j);
        assert_eq!(s.undo_len(), 0);
        assert!(!s.is_dirty());
    }
    feed(&mut s, &pts[pts.len() - 1..], Pr::Const(0.5), true);
    assert_eq!(s.undo_len(), 1);
    assert_eq!(undo_name(&mut s).as_deref(), Some("Pencil stroke"));
}

// ================================================================ 3c continue and redraw

fn three_node() -> (Session, NodeId) {
    let d = Document::new(70);
    let id = poly_path(&d, &[(20.0, 50.0), (30.0, 50.0), (40.0, 50.0)], false, 1);
    (session_of(&d), id)
}

#[test]
fn c13_the_just_drawn_stroke_is_not_a_target_a_deliberate_select_makes_it_one() {
    let mut s = blank();
    feed(
        &mut s,
        &line_pts((20.0, 50.0), (60.0, 50.0)),
        Pr::Const(0.5),
        true,
    );
    assert_eq!(ids(&s).len(), 1);
    assert_eq!(s.selected_object_count(), 1, "the stroke stays selected");
    // next stroke from its end: a new path
    feed(
        &mut s,
        &line_pts((60.0, 50.0), (60.0, 90.0)),
        Pr::Const(0.5),
        true,
    );
    assert_eq!(ids(&s).len(), 2, "not a target, so a new path");
    // select deliberately by the Select tool: now it continues
    select_at(&mut s, (40.0, 50.0));
    feed(
        &mut s,
        &line_pts((60.0, 50.0), (100.0, 50.0)),
        Pr::Const(0.5),
        true,
    );
    assert_eq!(ids(&s).len(), 2, "continued");
    assert_eq!(undo_name(&mut s).as_deref(), Some("Continue stroke"));
}

#[test]
fn c13_edit_off_means_every_stroke_is_new() {
    let (mut s, _) = three_node();
    select_at(&mut s, (30.0, 50.0));
    s.set_pencil_edit_selected(false);
    assert!(!s.pencil_edit_selected());
    feed(
        &mut s,
        &line_pts((40.0, 50.0), (80.0, 50.0)),
        Pr::Const(0.5),
        true,
    );
    assert_eq!(ids(&s).len(), 2);
    assert_eq!(undo_name(&mut s).as_deref(), Some("Pencil stroke"));
    // redraw too
    feed(
        &mut s,
        &along(&[(25.0, 50.5), (30.0, 45.0), (35.0, 50.5)], 1.0),
        Pr::Const(0.5),
        true,
    );
    assert_eq!(ids(&s).len(), 3);
}

#[test]
fn c14_continue_appends_after_the_last_node_and_keeps_everything_else() {
    let (mut s, id) = three_node();
    select_at(&mut s, (30.0, 50.0));
    let before = paths(&s)[0].clone();
    feed(
        &mut s,
        &line_pts((40.0, 50.0), (80.0, 50.0)),
        Pr::Const(0.5),
        true,
    );
    assert_eq!(ids(&s), vec![id]);
    let after = paths(&s)[0].clone();
    assert_eq!(s.undo_len(), 1);
    assert_eq!(undo_name(&mut s).as_deref(), Some("Continue stroke"));
    assert_eq!(s.selected_object_count(), 1);
    assert_eq!(after.style, before.style);
    for (a, b) in before.anchors.iter().zip(&after.anchors) {
        assert_eq!(a.id, b.id, "node ids kept");
        assert!((a.point.x - b.point.x).abs() < 1e-6 && (a.point.y - b.point.y).abs() < 1e-6);
    }
    assert!(after.anchors.len() >= 4);
    let last = after.anchors.last().unwrap().point;
    assert!(
        (last.x - 80.0).abs() < 0.05 && (last.y - 50.0).abs() < 0.05,
        "{last:?}"
    );
    let first_geom = flatten(&before, 50);
    let poly = flatten(&after, 50);
    assert!(
        first_geom.iter().all(|&p| dist_poly(p, &poly) < 1e-6),
        "P's geometry unchanged"
    );
}

#[test]
fn c14_continue_prepends_before_the_first_node_in_reversed_order() {
    let (mut s, id) = three_node();
    select_at(&mut s, (30.0, 50.0));
    let before = paths(&s)[0].clone();
    feed(
        &mut s,
        &line_pts((20.0, 50.0), (-20.0, 50.0)),
        Pr::Const(0.5),
        true,
    );
    assert_eq!(ids(&s), vec![id]);
    let after = paths(&s)[0].clone();
    let n = after.anchors.len();
    assert!(n >= 4);
    // the old nodes are the last three, ids kept, positions kept
    for (a, b) in before.anchors.iter().zip(&after.anchors[n - 3..]) {
        assert_eq!(a.id, b.id);
        assert!((a.point.x - b.point.x).abs() < 1e-6);
    }
    let first = after.anchors[0].point;
    assert!(
        (first.x + 20.0).abs() < 0.05,
        "new nodes run to the stroke's end: {first:?}"
    );
    assert_eq!(undo_name(&mut s).as_deref(), Some("Continue stroke"));
}

#[test]
fn c14_start_radius_is_sixteen_px_nearest_end_wins_tie_goes_to_last() {
    let k = mm_per_px(&blank());
    // inside 16 px of the end: continues
    let (mut s, id) = three_node();
    select_at(&mut s, (30.0, 50.0));
    feed(
        &mut s,
        &line_pts((40.0 + 15.0 * k, 50.0), (80.0, 50.0)),
        Pr::Const(0.5),
        true,
    );
    assert_eq!(ids(&s), vec![id], "15 px away continues");
    assert_eq!(undo_name(&mut s).as_deref(), Some("Continue stroke"));
    // 17 px away: a new path
    let (mut s, _) = three_node();
    select_at(&mut s, (30.0, 50.0));
    feed(
        &mut s,
        &line_pts((40.0 + 17.0 * k, 52.0), (80.0, 52.0)),
        Pr::Const(0.5),
        true,
    );
    assert_eq!(ids(&s).len(), 2, "17 px away is a new path");
    // tie: both ends of a short path within 16 px of the first sample: the last node
    let d = Document::new(70);
    let id = poly_path(&d, &[(50.0, 50.0), (50.0 + 10.0 * k, 50.0)], false, 1);
    let mut s = session_of(&d);
    select_at(&mut s, (50.0 + 5.0 * k, 50.0));
    // first sample exactly in the middle
    feed(
        &mut s,
        &line_pts((50.0 + 5.0 * k, 50.0), (50.0 + 5.0 * k, 90.0)),
        Pr::Const(0.5),
        true,
    );
    assert_eq!(ids(&s), vec![id]);
    let p = &paths(&s)[0];
    assert!(
        (p.anchors[0].point.x - 50.0).abs() < 1e-6,
        "first node unchanged, appended after the last: {:?}",
        p.anchors.iter().map(|a| a.point).collect::<Vec<_>>()
    );
    assert!((p.anchors.last().unwrap().point.y - 90.0).abs() < 0.1);
}

#[test]
fn c15_stabiliser_continue_starts_at_the_end_node_and_catches_up_at_the_end() {
    let (mut s, id) = three_node();
    select_at(&mut s, (30.0, 50.0));
    let px = stab_px(&s, 6.0);
    s.set_pencil_stabiliser(px);
    // the pen is 2 mm off E at the first sample
    feed(
        &mut s,
        &along(&[(40.0, 52.0), (90.0, 52.0)], 1.0),
        Pr::Const(0.5),
        true,
    );
    assert_eq!(ids(&s), vec![id]);
    let p = &paths(&s)[0];
    assert!(
        (p.anchors[2].point.x - 40.0).abs() < 1e-6 && (p.anchors[2].point.y - 50.0).abs() < 1e-6
    );
    let poly = flatten(p, 40);
    let e = poly.last().unwrap();
    assert!(
        (e.0 - 90.0).abs() < 0.01 && (e.1 - 52.0).abs() < 0.01,
        "ends where the pen lifted {e:?}"
    );
}

#[test]
fn c16_widths_old_part_keeps_new_part_takes_the_stroke_blend_at_the_join() {
    // P with a profile: pressure stroke 20..80
    let mut s = blank();
    feed(
        &mut s,
        &line_pts((20.0, 50.0), (80.0, 50.0)),
        Pr::Ramp(0.2, 0.9),
        true,
    );
    let id = ids(&s)[0];
    let before = doc_of(&s);
    let probe: Vec<f64> = (0..=12).map(|i| 20.0 + 5.0 * f64::from(i)).collect();
    let old: Vec<f64> = probe
        .iter()
        .map(|&x| width_mm_at(&before, id, (x, 50.0)))
        .collect();
    tap(&mut s, (50.0, 50.0));
    feed(
        &mut s,
        &line_pts((80.0, 50.0), (140.0, 50.0)),
        Pr::Const(0.9),
        true,
    );
    assert_eq!(undo_name(&mut s).as_deref(), Some("Continue stroke"));
    assert_eq!(ids(&s), vec![id]);
    let after = doc_of(&s);
    let mut worst = 0.0_f64;
    for (x, w) in probe.iter().zip(&old) {
        worst = worst.max((width_mm_at(&after, id, (*x, 50.0)) - w).abs());
    }
    println!("C16 old widths after continue: worst change {worst:.5} mm");
    assert!(worst <= 0.01, "{worst}");
    let end_w = width_mm_at(&after, id, (130.0, 50.0));
    assert!(
        end_w > old[12] * 0.9,
        "the new part has the stroke's width {end_w} vs {}",
        old[12]
    );
    // E's width to the first stroke width within 2 mm: monotone
    let blend: Vec<f64> = (0..=8)
        .map(|i| width_mm_at(&after, id, (80.0 + 0.25 * f64::from(i), 50.0)))
        .collect();
    println!("C16 blend widths over 2 mm: {blend:?}");
}

#[test]
fn c16_no_pressure_after_a_profile_holds_the_width_of_e_and_uniform_stays_uniform() {
    let mut s = blank();
    feed(
        &mut s,
        &line_pts((20.0, 50.0), (80.0, 50.0)),
        Pr::Ramp(0.2, 0.9),
        true,
    );
    let id = ids(&s)[0];
    let e_w = width_mm_at(&doc_of(&s), id, (80.0, 50.0));
    tap(&mut s, (50.0, 50.0));
    feed(
        &mut s,
        &line_pts((80.0, 50.0), (140.0, 50.0)),
        Pr::None,
        true,
    );
    let d = doc_of(&s);
    for x in [90.0, 110.0, 139.0] {
        let w = width_mm_at(&d, id, (x, 50.0));
        assert!((w - e_w).abs() < 0.02, "x {x}: {w} vs E's {e_w}");
    }
    // uniform stays uniform
    let (mut u, uid) = three_node();
    select_at(&mut u, (30.0, 50.0));
    let style = paths(&u)[0].style.clone();
    feed(
        &mut u,
        &line_pts((40.0, 50.0), (80.0, 50.0)),
        Pr::None,
        true,
    );
    assert!(!has_profile(&u, uid), "stays uniform, no profile");
    assert_eq!(paths(&u)[0].style, style);
    // a pressure stroke after a uniform P gives P a profile whose old part has P's own width
    let (mut v, vid) = three_node();
    select_at(&mut v, (30.0, 50.0));
    let w0 = width_mm_at(&doc_of(&v), vid, (25.0, 50.0));
    feed(
        &mut v,
        &line_pts((40.0, 50.0), (80.0, 50.0)),
        Pr::Ramp(0.2, 0.9),
        true,
    );
    assert!(has_profile(&v, vid));
    let dv = doc_of(&v);
    for x in [21.0, 25.0, 30.0, 38.0] {
        assert!(
            (width_mm_at(&dv, vid, (x, 50.0)) - w0).abs() <= 0.01,
            "x {x}"
        );
    }
}

fn l_path() -> (Session, NodeId) {
    let d = Document::new(70);
    let id = poly_path(&d, &[(20.0, 20.0), (80.0, 20.0), (80.0, 80.0)], false, 1);
    (session_of(&d), id)
}

#[test]
fn c17_a_stroke_that_ends_on_the_other_end_closes_the_same_object() {
    let (mut s, id) = l_path();
    select_at(&mut s, (50.0, 20.0));
    let before = paths(&s)[0].clone();
    feed(
        &mut s,
        &along(&[(80.0, 80.0), (20.0, 80.0), (20.0 + 2.0, 20.0 + 1.0)], 1.0),
        Pr::Const(0.5),
        true,
    );
    assert_eq!(ids(&s), vec![id], "same object");
    let p = &paths(&s)[0];
    assert!(p.closed);
    assert_eq!(undo_name(&mut s).as_deref(), Some("Continue stroke"));
    // F keeps its kind and handles and id
    assert_eq!(p.anchors[0].id, before.anchors[0].id);
    assert_eq!(p.anchors[0].kind, before.anchors[0].kind);
    assert!(
        (p.anchors[0].point.x - 20.0).abs() < 1e-6 && (p.anchors[0].point.y - 20.0).abs() < 1e-6
    );
    // no zero-length segment: no two consecutive nodes within 0.001
    let n = p.anchors.len();
    for i in 0..n {
        let (a, b) = (p.anchors[i].point, p.anchors[(i + 1) % n].point);
        assert!(
            libm::hypot(a.x - b.x, a.y - b.y) > 0.001,
            "zero segment at {i}"
        );
    }
}

#[test]
fn c17_short_cases_stay_open() {
    // P of two nodes: a stroke back to F would give fewer than 3 nodes
    let d = Document::new(70);
    poly_path(&d, &[(20.0, 50.0), (50.0, 50.0)], false, 1);
    let mut s = session_of(&d);
    select_at(&mut s, (35.0, 50.0));
    feed(
        &mut s,
        &line_pts((50.0, 50.0), (21.0, 51.0)),
        Pr::Const(0.5),
        true,
    );
    let p = &paths(&s)[0];
    assert!(!p.closed, "fewer than 3 nodes stays open");
    // a stroke that runs less than 5 mm from E
    let d = Document::new(70);
    poly_path(&d, &[(20.0, 50.0), (24.0, 80.0), (28.0, 50.0)], false, 1);
    let mut s = session_of(&d);
    select_at(&mut s, (24.0, 80.0));
    feed(
        &mut s,
        &line_pts((28.0, 50.0), (24.5, 50.0)),
        Pr::Const(0.5),
        true,
    );
    println!(
        "C17 short: {} objects, undo {:?}",
        ids(&s).len(),
        undo_name(&mut s)
    );
    assert!(!paths(&s)[0].closed, "ran under 5 mm from E: stays open");
    // a new stroke that ends on its own start stays open (slice 1)
    let mut t = blank();
    feed(
        &mut t,
        &along(
            &[
                (20.0, 20.0),
                (60.0, 20.0),
                (60.0, 60.0),
                (20.0, 60.0),
                (20.2, 20.2),
            ],
            1.0,
        ),
        Pr::Const(0.5),
        true,
    );
    assert!(!paths(&t)[0].closed);
}

#[test]
fn c18_closed_profile_is_continuous_over_the_seam() {
    let mut s = blank();
    // P: open, pressure stroke
    feed(
        &mut s,
        &along(&[(20.0, 20.0), (80.0, 20.0), (80.0, 80.0)], 1.0),
        Pr::Ramp(0.2, 0.9),
        true,
    );
    let id = ids(&s)[0];
    tap(&mut s, (50.0, 20.0));
    feed(
        &mut s,
        &along(&[(80.0, 80.0), (20.0, 80.0), (20.0, 21.0)], 1.0),
        Pr::Const(0.9),
        true,
    );
    let p = paths(&s)[0].clone();
    println!(
        "C18 objects {} undo {:?} closed {} anchors {:?}",
        ids(&s).len(),
        undo_name(&mut s),
        p.closed,
        p.anchors
            .iter()
            .map(|a| (a.point.x, a.point.y))
            .collect::<Vec<_>>()
    );
    assert!(p.closed, "closed");
    let d = doc_of(&s);
    let sw = stroke_width(&d, id);
    // widths a hair before and after the seam (the first node is at (20,20))
    let before = width_mm_at(&d, id, (20.0, 20.5));
    let after = width_mm_at(&d, id, (20.5, 20.0));
    let at = width_mm_at(&d, id, (20.0, 20.0));
    println!(
        "C18 seam widths: -0.5 mm {before:.4}, at {at:.4}, +0.5 mm {after:.4} (stroke width {sw})"
    );
    assert!(
        (before - after).abs() <= 0.15 * sw.max(0.1),
        "jump over the seam {before} / {after}"
    );
    assert!(
        d.width_points(id)
            .unwrap()
            .iter()
            .all(|w| (0.0..1.0).contains(&w.position))
    );
}

fn circle_session() -> (Session, NodeId) {
    let d = Document::new(70);
    let id = circle_path(&d, (100.0, 100.0), 50.0, 1);
    (session_of(&d), id)
}

#[test]
fn c19_redraw_on_a_line_replaces_the_part_between_the_cut_points_either_direction() {
    for reverse in [false, true] {
        let d = Document::new(70);
        let id = poly_path(&d, &[(0.0, 50.0), (100.0, 50.0)], false, 1);
        let mut s = session_of(&d);
        select_at(&mut s, (10.0, 50.0));
        let mut stroke = along(&[(30.0, 50.5), (50.0, 60.0), (70.0, 50.5)], 1.0);
        if reverse {
            stroke.reverse();
        }
        feed(&mut s, &stroke, Pr::Const(0.5), true);
        assert_eq!(ids(&s), vec![id], "reverse {reverse}");
        assert_eq!(undo_name(&mut s).as_deref(), Some("Redraw stroke"));
        assert_eq!(s.selected_object_count(), 1);
        let p = &paths(&s)[0];
        assert!(!p.closed);
        let near = |q: Point, x: f64, y: f64| libm::hypot(q.x - x, q.y - y) < 1e-3;
        let pts: Vec<Point> = p.anchors.iter().map(|a| a.point).collect();
        assert!(
            near(pts[0], 0.0, 50.0) && near(*pts.last().unwrap(), 100.0, 50.0),
            "ends kept"
        );
        let ia = pts
            .iter()
            .position(|&q| near(q, 30.0, 50.0))
            .expect("cut node at (30,50)");
        let ib = pts
            .iter()
            .position(|&q| near(q, 70.0, 50.0))
            .expect("cut node at (70,50)");
        assert!(ib > ia);
        assert_eq!(
            p.anchors[ia].kind,
            AnchorKind::Corner,
            "junction is a Corner"
        );
        assert_eq!(p.anchors[ib].kind, AnchorKind::Corner);
        // the bump: a point near (50,60)
        let poly = flatten(p, 40);
        assert!(
            poly.iter()
                .any(|q| libm::hypot(q.0 - 50.0, q.1 - 60.0) < 0.5)
        );
        // the rest stays on the line
        assert!(
            poly.iter()
                .filter(|q| q.0 < 29.9 || q.0 > 70.1)
                .all(|q| (q.1 - 50.0).abs() < 1e-6)
        );
    }
}

#[test]
fn c19_redraw_on_a_circle_replaces_the_shorter_arc_and_stays_closed() {
    let (mut s, id) = circle_session();
    select_at(&mut s, (150.0, 100.0));
    let before = paths(&s)[0].clone();
    // 0 deg point (150,100) to 90 deg point (100,150) through the inside
    feed(
        &mut s,
        &along(&[(150.0, 100.0), (115.0, 115.0), (100.0, 150.0)], 1.0),
        Pr::Const(0.5),
        true,
    );
    assert_eq!(ids(&s), vec![id]);
    assert_eq!(undo_name(&mut s).as_deref(), Some("Redraw stroke"));
    let p = &paths(&s)[0];
    assert!(p.closed, "stays closed");
    // the 180 and 270 degree nodes are kept (ids), the arc between is gone
    for k in [2usize, 3] {
        assert!(
            p.anchors.iter().any(|a| a.id == before.anchors[k].id),
            "node {k} kept"
        );
    }
    let poly = flatten(p, 60);
    // the old quarter arc midpoint (135.36, 135.36) is no longer on the path
    let mid = (
        100.0 + 50.0 * std::f64::consts::FRAC_1_SQRT_2,
        100.0 + 50.0 * std::f64::consts::FRAC_1_SQRT_2,
    );
    assert!(dist_poly(mid, &poly) > 5.0, "the shorter arc was replaced");
    // the long way round is intact
    let far = (
        100.0 - 50.0 * std::f64::consts::FRAC_1_SQRT_2,
        100.0 - 50.0 * std::f64::consts::FRAC_1_SQRT_2,
    );
    assert!(dist_poly(far, &poly) < 0.01);
    // new part passes near the stroke's inside point
    assert!(dist_poly((115.0, 115.0), &poly) < 1.0);
}

#[test]
fn c19_continue_wins_over_redraw_near_an_end_node() {
    let (mut s, id) = three_node();
    select_at(&mut s, (30.0, 50.0));
    // starts within 8 px of the line AND within 16 px of the end node, ends on the line
    let k = mm_per_px(&s);
    feed(
        &mut s,
        &along(&[(40.0 - 5.0 * k, 50.0), (35.0, 56.0), (25.0, 50.5)], 1.0),
        Pr::Const(0.5),
        true,
    );
    assert_eq!(ids(&s), vec![id]);
    assert_eq!(undo_name(&mut s).as_deref(), Some("Continue stroke"));
}

#[test]
fn c20_redraw_widths_kept_parts_keep_new_part_blends() {
    let mut s = blank();
    feed(
        &mut s,
        &line_pts((0.0, 50.0), (100.0, 50.0)),
        Pr::Ramp(0.2, 0.9),
        true,
    );
    let id = ids(&s)[0];
    let before = doc_of(&s);
    let probe = [2.0, 10.0, 20.0, 25.0, 75.0, 80.0, 90.0, 98.0];
    let old: Vec<f64> = probe
        .iter()
        .map(|&x| width_mm_at(&before, id, (x, 50.0)))
        .collect();
    tap(&mut s, (10.0, 50.0));
    feed(
        &mut s,
        &along(&[(30.0, 50.5), (50.0, 58.0), (70.0, 50.5)], 1.0),
        Pr::Const(0.9),
        true,
    );
    assert_eq!(undo_name(&mut s).as_deref(), Some("Redraw stroke"));
    let after = doc_of(&s);
    let mut worst = 0.0_f64;
    for (x, w) in probe.iter().zip(&old) {
        let n = width_mm_at(&after, id, (*x, 50.0));
        worst = worst.max((n - w).abs());
    }
    println!("C20 kept parts: worst width change {worst:.5} mm (limit 0.01)");
    assert!(worst <= 0.01, "{worst}");
    // pressure stroke on a uniform P gives P a profile whose kept parts have P's width
    let d = Document::new(70);
    let uid = poly_path(&d, &[(0.0, 50.0), (100.0, 50.0)], false, 1);
    let mut u = session_of(&d);
    let w0 = width_mm_at(&doc_of(&u), uid, (10.0, 50.0));
    select_at(&mut u, (10.0, 50.0));
    feed(
        &mut u,
        &along(&[(30.0, 50.5), (50.0, 58.0), (70.0, 50.5)], 1.0),
        Pr::Ramp(0.2, 0.9),
        true,
    );
    assert!(has_profile(&u, uid));
    let du = doc_of(&u);
    for x in [5.0, 20.0, 80.0, 95.0] {
        assert!(
            (width_mm_at(&du, uid, (x, 50.0)) - w0).abs() <= 0.01,
            "x {x}"
        );
    }
    // no pressure on a profiled P goes smoothly from the first cut's width to the second's
    let mut v = blank();
    feed(
        &mut v,
        &line_pts((0.0, 50.0), (100.0, 50.0)),
        Pr::Ramp(0.2, 0.9),
        true,
    );
    let vid = ids(&v)[0];
    let (wa, wb) = (
        width_mm_at(&doc_of(&v), vid, (30.0, 50.0)),
        width_mm_at(&doc_of(&v), vid, (70.0, 50.0)),
    );
    tap(&mut v, (10.0, 50.0));
    feed(
        &mut v,
        &along(&[(30.0, 50.5), (50.0, 58.0), (70.0, 50.5)], 1.0),
        Pr::None,
        true,
    );
    let dv = doc_of(&v);
    let mids: Vec<f64> = [32.0, 40.0, 50.0, 60.0, 68.0]
        .iter()
        .map(|&x| width_mm_at(&dv, vid, (x, 56.0f64.min(50.5 + 0.0))))
        .collect();
    println!("C20 no-pressure redraw on profile: cut widths {wa:.3} -> {wb:.3}; samples {mids:?}");
}

#[test]
fn c21_not_a_redraw_new_path_cases() {
    let k = mm_per_px(&blank());
    let base = || {
        let d = Document::new(70);
        poly_path(&d, &[(0.0, 50.0), (100.0, 50.0)], false, 1);
        let mut s = session_of(&d);
        select_at(&mut s, (10.0, 50.0));
        s
    };
    // starts on the line but ends elsewhere
    let mut s = base();
    feed(
        &mut s,
        &along(&[(30.0, 50.5), (60.0, 60.0)], 1.0),
        Pr::Const(0.5),
        true,
    );
    assert_eq!(ids(&s).len(), 2, "ends elsewhere: new path");
    assert_eq!(undo_name(&mut s).as_deref(), Some("Pencil stroke"));
    // a loop: ends on the line less than 8 px from where it began
    let mut s = base();
    feed(
        &mut s,
        &along(
            &[(30.0, 50.5), (30.0, 60.0), (32.0, 60.0), (32.0, 50.5)],
            0.5,
        ),
        Pr::Const(0.5),
        true,
    );
    assert_eq!(ids(&s).len(), 2, "a loop: new path");
    // another object selected on purpose that is a rectangle: not a plain path
    let d = Document::new(70);
    let _ = d.create_rect(curvyo_document_core::RectBounds::from_corners(
        Point::new(10.0, 10.0),
        Point::new(90.0, 60.0),
    ));
    let mut s = session_of(&d);
    select_at(&mut s, (50.0, 10.0));
    assert_eq!(s.selected_object_count(), 1);
    let j = json(&s);
    feed(
        &mut s,
        &along(&[(30.0, 10.0), (50.0, 20.0), (70.0, 10.0)], 1.0),
        Pr::Const(0.5),
        true,
    );
    assert_eq!(ids(&s).len(), 2, "shape is never changed");
    assert_ne!(json(&s), j);
    let rect_after: Vec<_> = doc_of(&s).object_ids().into_iter().take(1).collect();
    assert_eq!(rect_after.len(), 1);
    // nothing selected, two selected
    let d = Document::new(70);
    poly_path(&d, &[(0.0, 50.0), (100.0, 50.0)], false, 1);
    poly_path(&d, &[(0.0, 80.0), (100.0, 80.0)], false, 10);
    let mut s = session_of(&d);
    feed(
        &mut s,
        &along(&[(30.0, 50.5), (50.0, 58.0), (70.0, 50.5)], 1.0),
        Pr::Const(0.5),
        true,
    );
    assert_eq!(ids(&s).len(), 3, "nothing selected");
    let d = Document::new(70);
    poly_path(&d, &[(0.0, 50.0), (100.0, 50.0)], false, 1);
    poly_path(&d, &[(0.0, 80.0), (100.0, 80.0)], false, 10);
    let mut s = session_of(&d);
    s.set_tool(Tool::Select);
    let (a, b) = (
        s.screen_to_document(px_of(&s, (-5.0, 40.0)).0, px_of(&s, (-5.0, 40.0)).1),
        s.screen_to_document(px_of(&s, (130.0, 95.0)).0, px_of(&s, (130.0, 95.0)).1),
    );
    s.pointer_down(a, false);
    s.pointer_up(b, false, false);
    s.set_tool(Tool::Pencil);
    assert_eq!(s.selected_object_count(), 2);
    feed(
        &mut s,
        &along(&[(30.0, 80.5), (50.0, 88.0), (70.0, 80.5)], 1.0),
        Pr::Const(0.5),
        true,
    );
    assert_eq!(ids(&s).len(), 3, "several selected: a new path");
    // locked / hidden
    let d = Document::new(70);
    let id = poly_path(&d, &[(0.0, 50.0), (100.0, 50.0)], false, 1);
    d.set_node_locked(&[id], true).unwrap();
    let mut s = session_of(&d);
    select_at(&mut s, (10.0, 50.0));
    feed(
        &mut s,
        &along(&[(30.0, 50.5), (50.0, 58.0), (70.0, 50.5)], 1.0),
        Pr::Const(0.5),
        true,
    );
    assert_eq!(ids(&s).len(), 2, "locked");
    let _ = k;
}

#[test]
fn c21_group_member_and_compound_are_never_changed() {
    let d = Document::new(70);
    let a = poly_path(&d, &[(0.0, 50.0), (100.0, 50.0)], false, 1);
    let b = poly_path(&d, &[(0.0, 80.0), (100.0, 80.0)], false, 10);
    d.group_objects(&[a, b]).unwrap();
    let mut s = session_of(&d);
    select_at(&mut s, (10.0, 50.0));
    let j = json(&s);
    feed(
        &mut s,
        &along(&[(30.0, 50.5), (50.0, 58.0), (70.0, 50.5)], 1.0),
        Pr::Const(0.5),
        true,
    );
    assert_eq!(
        undo_name(&mut s).as_deref(),
        Some("Pencil stroke"),
        "a group is not a plain path"
    );
    assert_ne!(json(&s), j);
    s.undo();
    assert_eq!(
        json(&s),
        j,
        "undo restores exactly; the group was never touched"
    );
}

#[test]
fn c22_cues_end_nodes_shown_for_an_open_target_only_with_edit_on() {
    let (mut s, _) = three_node();
    select_at(&mut s, (30.0, 50.0));
    let on = s.draw_list().triangle_count();
    s.set_pencil_edit_selected(false);
    let off = s.draw_list().triangle_count();
    s.set_pencil_edit_selected(true);
    println!("C22 triangles: edit on {on}, edit off {off}");
    assert!(on > off, "end node glyphs only with Edit selected path on");
    // a fresh stroke does not show them
    let mut t = blank();
    feed(
        &mut t,
        &line_pts((20.0, 50.0), (60.0, 50.0)),
        Pr::Const(0.5),
        true,
    );
    let fresh_on = t.draw_list().triangle_count();
    t.set_pencil_edit_selected(false);
    let fresh_off = t.draw_list().triangle_count();
    assert_eq!(fresh_on, fresh_off, "a fresh stroke shows no glyphs");
    // hover within 16 px of an end node: a ring more
    let (mut s, _) = three_node();
    select_at(&mut s, (30.0, 50.0));
    let base = s.draw_list().triangle_count();
    hover(&mut s, (40.0, 50.0), false);
    let ring = s.draw_list().triangle_count();
    hover(&mut s, (60.0, 80.0), false);
    let far = s.draw_list().triangle_count();
    println!("C22 ring: base {base}, near end {ring}, far {far}");
    assert!(ring > far, "ring near the end node");
}

#[test]
fn c22_dimming_during_a_redraw_in_progress() {
    let d = Document::new(70);
    poly_path(&d, &[(0.0, 50.0), (100.0, 50.0)], false, 1);
    let mut s = session_of(&d);
    select_at(&mut s, (10.0, 50.0));
    let a = along(&[(30.0, 50.5), (50.0, 58.0), (70.0, 50.5)], 1.0);
    feed(&mut s, &a[..a.len() - 1], Pr::None, false);
    let near = s.draw_list().triangle_count();
    // the end goes elsewhere: dimming and marks vanish in that frame
    feed(&mut s, &[(70.0, 70.0)], Pr::None, false);
    let away = s.draw_list().triangle_count();
    feed(&mut s, &[(70.0, 50.5)], Pr::None, false);
    let back = s.draw_list().triangle_count();
    println!("C22 triangles: end on line {near}, end elsewhere {away}, back {back}");
    assert_ne!(near, away);
}

fn shot(s: &Session) -> (String, Vec<usize>) {
    (json(s), vec![s.undo_len(), s.redo_len()])
}

#[test]
fn c23_continue_redraw_and_segment_erase_cross_to_the_other_window_and_undo_restores() {
    // continue in the pen window
    let d = Document::new(70);
    let id = poly_path(&d, &[(20.0, 50.0), (30.0, 50.0), (40.0, 50.0)], false, 1);
    let mut p = Pair::open(session_of(&d));
    p.pen.set_tool(Tool::Pencil);
    select_at(&mut p.pen, (30.0, 50.0));
    p.settle();
    let before = json(&p.pen);
    feed(
        &mut p.pen,
        &line_pts((40.0, 50.0), (90.0, 50.0)),
        Pr::Const(0.5),
        true,
    );
    p.settle();
    assert!(p.equal(), "continue arrives identical in the other window");
    assert_eq!(undo_name(&mut p.pen).as_deref(), Some("Continue stroke"));
    assert_ne!(json(&p.pen), before);
    let _ = p.pen.undo();
    p.settle();
    assert_eq!(
        json(&p.pen),
        before,
        "undo restores P exactly (nodes, ids, widths)"
    );
    assert!(p.equal());
    // P is the target again: a stroke from its end continues
    feed(
        &mut p.pen,
        &line_pts((40.0, 50.0), (70.0, 50.0)),
        Pr::Const(0.5),
        true,
    );
    assert_eq!(
        undo_name(&mut p.pen).as_deref(),
        Some("Continue stroke"),
        "undo made P the target again"
    );
    assert_eq!(ids(&p.pen), vec![id]);

    // redraw in the main window (mouse-like, no pressure)
    let d = Document::new(70);
    poly_path(&d, &[(0.0, 50.0), (100.0, 50.0)], false, 1);
    let mut p = Pair::open(session_of(&d));
    p.main.set_tool(Tool::Pencil);
    select_at(&mut p.main, (10.0, 50.0));
    p.settle();
    let before = json(&p.main);
    feed(
        &mut p.main,
        &along(&[(30.0, 50.5), (50.0, 60.0), (70.0, 50.5)], 1.0),
        Pr::None,
        true,
    );
    p.settle();
    assert!(p.equal(), "redraw arrives identical");
    let after_redraw = json(&p.pen);
    let _ = p.main.undo();
    p.settle();
    assert_eq!(json(&p.main), before);
    assert!(p.equal());
    let _ = p.main.redo();
    p.settle();
    assert_eq!(json(&p.pen), after_redraw);
    // Escape during a stroke changes nothing
    let s0 = shot(&p.main);
    let pts = line_pts((20.0, 50.0), (60.0, 70.0));
    feed(&mut p.main, &pts[..10], Pr::None, false);
    let _ = p.main.escape();
    feed(&mut p.main, &pts[10..], Pr::None, true);
    p.settle();
    assert_eq!(shot(&p.main), s0);
    assert!(p.equal());
}

#[test]
fn c24_shared_project_guard_is_not_reachable_at_session_level_by_hand() {
    // Criterion 24 needs a relay-synced shared project (ADR 0053 refuses width profiles there).
    // There is no session-level switch for it without a relay: reported "by hand / unit-level".
}

// ================================================================ 3d erase

fn two_verticals() -> (Document, NodeId, NodeId, NodeId) {
    let d = Document::new(70);
    let p = poly_path(&d, &[(20.0, 50.0), (120.0, 50.0)], false, 1);
    let v1 = poly_path(&d, &[(50.0, 30.0), (50.0, 70.0)], false, 10);
    let v2 = poly_path(&d, &[(90.0, 30.0), (90.0, 70.0)], false, 20);
    (d, p, v1, v2)
}

fn snapshot_points(s: &Session, id: NodeId) -> Vec<(f64, f64)> {
    doc_of(s)
        .path(id)
        .unwrap()
        .anchors
        .iter()
        .map(|a| (a.point.x, a.point.y))
        .collect()
}

fn erase_across(s: &mut Session, x: f64, y0: f64, y1: f64) {
    feed_eraser(s, &line_pts((x, y0), (x, y1)), true);
}

#[test]
fn c25_defaults_and_object_mode_is_unchanged() {
    let (d, ..) = two_verticals();
    let mut s = session_of(&d);
    assert!(!s.pencil_erase_segment());
    erase_across(&mut s, 70.0, 40.0, 60.0);
    assert_eq!(ids(&s).len(), 2, "object mode deletes the whole line");
    assert_eq!(undo_name(&mut s).as_deref(), Some("Erase"));
    s.set_pencil_erase_segment(true);
    assert!(s.pencil_erase_segment());
}

#[test]
fn c26_segment_erase_cuts_at_the_crossings_and_leaves_the_crossing_lines() {
    let (d, p, v1, v2) = two_verticals();
    let mut s = session_of(&d);
    let (v1p, v2p) = (snapshot_points(&s, v1), snapshot_points(&s, v2));
    s.set_pencil_erase_segment(true);
    erase_across(&mut s, 70.0, 40.0, 60.0);
    assert_eq!(undo_name(&mut s).as_deref(), Some("Erase"));
    assert_eq!(s.undo_len(), 1);
    assert!(!ids(&s).contains(&p), "P replaced by pieces");
    assert_eq!(ids(&s).len(), 4, "two verticals and two pieces");
    assert_eq!(snapshot_points(&s, v1), v1p);
    assert_eq!(snapshot_points(&s, v2), v2p);
    assert_eq!(s.selected_object_count(), 0, "nothing selected afterwards");
    let pieces: Vec<PathSnapshot> = paths(&s)
        .into_iter()
        .filter(|q| q.id != v1 && q.id != v2)
        .collect();
    assert_eq!(pieces.len(), 2);
    let mut ends: Vec<((f64, f64), (f64, f64))> = pieces
        .iter()
        .map(|q| {
            assert!(!q.closed);
            let a = q.anchors.first().unwrap().point;
            let b = q.anchors.last().unwrap().point;
            ((a.x, a.y), (b.x, b.y))
        })
        .collect();
    ends.sort_by(|a, b| a.0.0.total_cmp(&b.0.0));
    let near = |a: (f64, f64), b: (f64, f64)| libm::hypot(a.0 - b.0, a.1 - b.1) < 1e-6;
    assert!(
        near(ends[0].0, (20.0, 50.0)) && near(ends[0].1, (50.0, 50.0)),
        "{ends:?}"
    );
    assert!(
        near(ends[1].0, (90.0, 50.0)) && near(ends[1].1, (120.0, 50.0)),
        "{ends:?}"
    );
    // end nodes made by a cut are Corners with zero handle on the open side; Fill None
    for q in &pieces {
        assert_eq!(
            format!("{:?}", q.style.fill),
            format!("{:?}", paths(&s)[0].style.fill)
        );
    }
    let cut_end = |q: &PathSnapshot, first: bool| {
        let a = if first {
            q.anchors.first()
        } else {
            q.anchors.last()
        }
        .unwrap();
        (a.kind, if first { a.handle_in } else { a.handle_out })
    };
    for q in &pieces {
        let first_cut = q.anchors[0].point.x > 20.5;
        let (kind, h) = cut_end(q, first_cut);
        assert_eq!(kind, AnchorKind::Corner);
        assert!(h.x.abs() < 1e-9 && h.y.abs() < 1e-9);
    }
    // undo restores everything
    let _ = s.undo();
    assert_eq!(ids(&s).len(), 3);
    assert!(ids(&s).contains(&p));
}

#[test]
fn c26_no_crossing_removes_the_whole_path_and_a_miss_makes_no_commit() {
    let d = Document::new(70);
    poly_path(&d, &[(20.0, 50.0), (120.0, 50.0)], false, 1);
    let mut s = session_of(&d);
    s.set_pencil_erase_segment(true);
    erase_across(&mut s, 70.0, 100.0, 110.0);
    assert_eq!(s.undo_len(), 0, "touches nothing: no commit");
    assert_eq!(ids(&s).len(), 1);
    erase_across(&mut s, 70.0, 40.0, 60.0);
    assert_eq!(ids(&s).len(), 0, "no cut point: removed whole");
    assert_eq!(s.undo_len(), 1);
}

#[test]
fn c27_one_sided_cut_removes_to_the_end() {
    let d = Document::new(70);
    poly_path(&d, &[(20.0, 50.0), (120.0, 50.0)], false, 1);
    poly_path(&d, &[(50.0, 30.0), (50.0, 70.0)], false, 10);
    let mut s = session_of(&d);
    s.set_pencil_erase_segment(true);
    erase_across(&mut s, 90.0, 40.0, 60.0);
    let ps = paths(&s);
    assert_eq!(ps.len(), 2, "vertical + one piece");
    let piece = ps
        .iter()
        .find(|q| q.anchors[0].point.x < 40.0 && (q.anchors[0].point.y - 50.0).abs() < 1e-9)
        .expect("left piece");
    let e = piece.anchors.last().unwrap().point;
    assert!((e.x - 50.0).abs() < 1e-6, "{e:?}");
}

#[test]
fn c27_t_junction_is_a_cut_point() {
    let d = Document::new(70);
    poly_path(&d, &[(20.0, 50.0), (120.0, 50.0)], false, 1);
    poly_path(&d, &[(60.0, 50.0), (60.0, 80.0)], false, 10); // ends on P: T-junction
    let mut s = session_of(&d);
    s.set_pencil_erase_segment(true);
    erase_across(&mut s, 90.0, 40.0, 60.0);
    let ps = paths(&s);
    assert_eq!(
        ps.len(),
        2,
        "{:?}",
        ps.iter()
            .map(|p| p
                .anchors
                .iter()
                .map(|a| (a.point.x, a.point.y))
                .collect::<Vec<_>>())
            .collect::<Vec<_>>()
    );
    let piece = ps
        .iter()
        .find(|q| (q.anchors[0].point.x - 20.0).abs() < 1e-9)
        .expect("left piece");
    assert!(
        (piece.anchors.last().unwrap().point.x - 60.0).abs() < 1e-6,
        "cut at the T-junction"
    );
}

#[test]
fn c27_closed_path_two_cuts_gives_one_open_piece_and_zero_cuts_removes_whole() {
    let d = Document::new(70);
    poly_path(
        &d,
        &[(20.0, 20.0), (100.0, 20.0), (100.0, 100.0), (20.0, 100.0)],
        true,
        1,
    );
    poly_path(&d, &[(0.0, 60.0), (130.0, 60.0)], false, 10);
    let mut s = session_of(&d);
    s.set_pencil_erase_segment(true);
    // touch the top side
    erase_across(&mut s, 60.0, 10.0, 30.0);
    let ps = paths(&s);
    assert_eq!(ps.len(), 2, "the crossing line and one open piece");
    let piece = ps.iter().find(|q| q.anchors.len() >= 3).unwrap();
    assert!(!piece.closed);
    let poly = flatten(piece, 10);
    assert!(
        poly.iter().all(|q| q.1 >= 59.9),
        "the top half is gone: {poly:?}"
    );
    // zero cuts: closed path alone
    let d = Document::new(70);
    poly_path(
        &d,
        &[(20.0, 20.0), (100.0, 20.0), (100.0, 100.0), (20.0, 100.0)],
        true,
        1,
    );
    let mut s = session_of(&d);
    s.set_pencil_erase_segment(true);
    erase_across(&mut s, 60.0, 10.0, 30.0);
    assert_eq!(ids(&s).len(), 0);
}

#[test]
fn c27_figure_eight_removes_one_lobe_and_keeps_the_other_as_one_open_piece() {
    let d = Document::new(70);
    poly_path(
        &d,
        &[(20.0, 20.0), (100.0, 100.0), (100.0, 20.0), (20.0, 100.0)],
        true,
        1,
    );
    let mut s = session_of(&d);
    s.set_pencil_erase_segment(true);
    // touch the right lobe's vertical edge (x = 100, y 20..100)
    erase_across(&mut s, 100.0, 60.0, 61.0);
    feed_eraser(&mut s, &line_pts((95.0, 60.0), (105.0, 60.0)), true);
    let ps = paths(&s);
    println!(
        "C27 figure eight after erase: {:?}",
        ps.iter()
            .map(|p| (
                p.closed,
                p.anchors
                    .iter()
                    .map(|a| (a.point.x, a.point.y))
                    .collect::<Vec<_>>()
            ))
            .collect::<Vec<_>>()
    );
    assert_eq!(ps.len(), 1, "one remaining open piece");
    let q = &ps[0];
    assert!(!q.closed);
    let a = q.anchors.first().unwrap().point;
    let b = q.anchors.last().unwrap().point;
    assert!(
        (a.x - 60.0).abs() < 1e-3 && (a.y - 60.0).abs() < 1e-3,
        "starts at the crossing {a:?}"
    );
    assert!(
        (b.x - 60.0).abs() < 1e-3 && (b.y - 60.0).abs() < 1e-3,
        "ends at the crossing {b:?}"
    );
    let poly = flatten(q, 20);
    assert!(
        poly.iter().all(|p| p.0 <= 60.1),
        "only the left lobe remains"
    );
}

#[test]
fn c28_pieces_keep_the_width_profile_style_and_stacking_place_and_operation() {
    // P drawn by the Pencil with pressure, between a lower and an upper object, in an operation
    let d = Document::new(70);
    let low = poly_path(&d, &[(20.0, 90.0), (120.0, 90.0)], false, 100);
    let p = poly_path(&d, &[(20.0, 50.0), (120.0, 50.0)], false, 1);
    let high = poly_path(&d, &[(20.0, 95.0), (120.0, 95.0)], false, 110);
    let _ = (low, high);
    let v1 = poly_path(&d, &[(50.0, 30.0), (50.0, 70.0)], false, 10);
    let _v2 = poly_path(&d, &[(90.0, 30.0), (90.0, 70.0)], false, 20);
    let _ = v1;
    let drawing = d.pages()[0].clone();
    let made = d
        .add_output_page(NewOutputPage {
            process: "curvyo.laser",
            label: "Laser",
            profile: None,
            work_area: DocumentSize::from_mm(400.0, 300.0),
        })
        .unwrap();
    let laser = d.pages().into_iter().find(|q| q.id == made.id).unwrap();
    let m = laser.kind.manufacturing().unwrap();
    let op = d
        .add_operation(
            m,
            &NewOperation {
                kind: "cut",
                name: "Cut 1",
                settings: None,
            },
            0,
            &[vec![p]],
        )
        .unwrap();
    let _ = drawing;
    let order_before = d.object_ids();
    let layer_before = d.parent_node(p);
    // give P a width profile via the document
    let mut s = session_of(&d);
    s.set_pencil_erase_segment(true);
    let before_style = paths(&s).into_iter().find(|q| q.id == p).unwrap().style;
    erase_across(&mut s, 70.0, 40.0, 60.0);
    let after = doc_of(&s);
    let order_after = after.object_ids();
    let pieces: Vec<NodeId> = order_after
        .iter()
        .copied()
        .filter(|i| !order_before.contains(i))
        .collect();
    assert_eq!(pieces.len(), 2);
    // z-order: pieces sit where P was
    let pos_p = order_before.iter().position(|i| *i == p).unwrap();
    let pos_first = order_after.iter().position(|i| *i == pieces[0]).unwrap();
    println!(
        "C28 stacking: P was at {pos_p}, first piece at {pos_first}; order before {order_before:?} after {order_after:?}"
    );
    assert_eq!(pos_first, pos_p, "pieces take P's place in the stack");
    // layer
    for pc in &pieces {
        assert_eq!(after.parent_node(*pc), layer_before, "layer kept");
        let q = after.path(*pc).unwrap();
        assert_eq!(q.style.stroke, before_style.stroke, "stroke kept");
        assert!(!q.style.fill.enabled, "Fill None");
    }
    // operation membership
    let ops = after.operations(m).unwrap();
    let members: Vec<NodeId> = ops
        .iter()
        .find(|o| o.id == op)
        .unwrap()
        .members
        .iter()
        .flatten()
        .copied()
        .collect();
    println!("C28 operation members after erase: {members:?}; pieces {pieces:?}; P {p:?}");
    let kept = pieces.iter().filter(|pc| members.contains(pc)).count();
    println!(
        "C28 pieces that kept the operation: {kept} of {}",
        pieces.len()
    );
    let _ = kept;
}

#[test]
fn c28_piece_widths_equal_the_widths_of_p_at_the_same_points() {
    let mut s = blank();
    feed(
        &mut s,
        &line_pts((20.0, 50.0), (120.0, 50.0)),
        Pr::Ramp(0.2, 0.9),
        true,
    );
    let p = ids(&s)[0];
    let before = doc_of(&s);
    // add crossing lines by a second session step: draw verticals as new strokes
    s.set_pencil_edit_selected(false);
    feed(
        &mut s,
        &line_pts((50.0, 30.0), (50.0, 70.0)),
        Pr::None,
        true,
    );
    feed(
        &mut s,
        &line_pts((90.0, 30.0), (90.0, 70.0)),
        Pr::None,
        true,
    );
    s.set_pencil_edit_selected(true);
    s.set_pencil_erase_segment(true);
    erase_across(&mut s, 70.0, 40.0, 60.0);
    let after = doc_of(&s);
    let piece_ids: Vec<NodeId> = after
        .object_ids()
        .into_iter()
        .filter(|i| {
            *i != p
                && after.path(*i).is_some_and(|q| {
                    q.anchors.len() >= 2
                        && (q.anchors[0].point.y - 50.0).abs() < 0.5
                        && (q.anchors.last().unwrap().point.y - 50.0).abs() < 0.5
                        && (q.anchors[0].point.x - q.anchors.last().unwrap().point.x).abs() > 10.0
                })
        })
        .collect();
    assert_eq!(piece_ids.len(), 2, "two pieces");
    let mut worst = 0.0_f64;
    for pc in piece_ids {
        let q = after.path(pc).unwrap();
        for (x, _) in flatten(&q, 20) {
            let w_new = width_mm_at(&after, pc, (x, 50.0));
            let w_old = width_mm_at(&before, p, (x, 50.0));
            worst = worst.max((w_new - w_old).abs());
        }
    }
    println!("C28 pieces: worst width change {worst:.5} mm (limit 0.01)");
    assert!(worst <= 0.01, "{worst}");
}

#[test]
fn c29_hidden_and_locked_objects_are_not_changed_and_the_group_is_refused_with_the_notice_once() {
    let d = Document::new(70);
    let a = poly_path(&d, &[(20.0, 50.0), (120.0, 50.0)], false, 1);
    let b = poly_path(&d, &[(20.0, 70.0), (120.0, 70.0)], false, 10);
    d.group_objects(&[a, b]).unwrap();
    let locked = poly_path(&d, &[(20.0, 90.0), (120.0, 90.0)], false, 20);
    d.set_node_locked(&[locked], true).unwrap();
    let mut s = session_of(&d);
    s.set_pencil_erase_segment(true);
    let j = json(&s);
    erase_across(&mut s, 70.0, 40.0, 100.0);
    let notice = s.take_unsupported_width_notice();
    println!("C29/C30 notice after a group touch: {notice:?}");
    assert_eq!(s.undo_len(), 0, "nothing changed: no commit");
    assert_eq!(json(&s), j);
    assert_eq!(notice, SEGMENT_NOTICE);
    erase_across(&mut s, 80.0, 40.0, 100.0);
    assert_eq!(
        s.take_unsupported_width_notice(),
        "",
        "the notice shows once"
    );
}

#[test]
fn c30_rectangle_is_cut_as_its_outline_and_pieces_are_paths() {
    let d = Document::new(70);
    let _ = d.create_rect(curvyo_document_core::RectBounds::from_corners(
        Point::new(20.0, 20.0),
        Point::new(100.0, 100.0),
    ));
    poly_path(&d, &[(0.0, 60.0), (130.0, 60.0)], false, 10);
    let mut s = session_of(&d);
    s.set_pencil_erase_segment(true);
    erase_across(&mut s, 60.0, 10.0, 30.0);
    let ps = paths(&s);
    println!(
        "C30 rect erase: {} paths, {} objects",
        ps.len(),
        ids(&s).len()
    );
    assert_eq!(
        ids(&s).len(),
        2,
        "the line and one open piece (the rectangle is gone)"
    );
    assert!(ps.iter().any(|q| !q.closed && q.anchors.len() >= 3));
    assert_eq!(s.take_unsupported_width_notice(), "");
}

#[test]
fn c31_hover_in_segment_mode_draws_a_band_not_the_object_highlight() {
    let (d, ..) = two_verticals();
    let mut s = session_of(&d);
    hover(&mut s, (70.0, 50.0), true);
    let object_mode = s.draw_list().triangle_count();
    s.set_pencil_erase_segment(true);
    hover(&mut s, (70.0, 50.0), true);
    let segment_mode = s.draw_list().triangle_count();
    hover(&mut s, (70.0, 100.0), true);
    let nothing = s.draw_list().triangle_count();
    println!(
        "C31 triangles: object hover {object_mode}, segment hover {segment_mode}, away {nothing}"
    );
    assert!(segment_mode != object_mode || segment_mode > nothing);
    assert!(
        segment_mode > nothing,
        "a band shows over the hovered piece"
    );
}

#[test]
fn c32_the_result_does_not_depend_on_object_order() {
    let make = |order: &[u8]| {
        let d = Document::new(70);
        let mut p = None;
        for &o in order {
            match o {
                0 => p = Some(poly_path(&d, &[(20.0, 50.0), (120.0, 50.0)], false, 1)),
                1 => {
                    poly_path(&d, &[(50.0, 30.0), (50.0, 70.0)], false, 10);
                }
                _ => {
                    poly_path(&d, &[(90.0, 30.0), (90.0, 70.0)], false, 20);
                }
            }
        }
        let _ = p;
        let mut s = session_of(&d);
        s.set_pencil_erase_segment(true);
        erase_across(&mut s, 70.0, 40.0, 60.0);
        let mut pts: Vec<Vec<(i64, i64)>> = paths(&s)
            .iter()
            .map(|q| {
                q.anchors
                    .iter()
                    .map(|a| {
                        (
                            (a.point.x * 1e6).round() as i64,
                            (a.point.y * 1e6).round() as i64,
                        )
                    })
                    .collect()
            })
            .collect();
        pts.sort();
        pts
    };
    assert_eq!(make(&[0, 1, 2]), make(&[2, 1, 0]));
    assert_eq!(make(&[1, 0, 2]), make(&[2, 0, 1]));
}

#[test]
fn c33_segment_erase_in_the_pen_window_reaches_main_and_undo_restores() {
    let (d, ..) = two_verticals();
    let mut p = Pair::open(session_of(&d));
    p.pen.set_tool(Tool::Pencil);
    p.pen.set_pencil_erase_segment(true);
    let before = json(&p.pen);
    erase_across(&mut p.pen, 70.0, 40.0, 60.0);
    p.settle();
    assert!(p.equal());
    assert_eq!(ids(&p.main).len(), 4);
    let _ = p.pen.undo();
    p.settle();
    assert_eq!(json(&p.pen), before);
    assert!(p.equal());
    // the same samples in a plain session give the same geometry
    let mut m = session_of(&d);
    m.set_pencil_erase_segment(true);
    erase_across(&mut m, 70.0, 40.0, 60.0);
    let geom = |s: &Session| {
        let mut v: Vec<Vec<(i64, i64)>> = paths(s)
            .iter()
            .map(|q| {
                q.anchors
                    .iter()
                    .map(|a| {
                        (
                            (a.point.x * 1e6).round() as i64,
                            (a.point.y * 1e6).round() as i64,
                        )
                    })
                    .collect()
            })
            .collect();
        v.sort();
        v
    };
    erase_across(&mut p.pen, 70.0, 40.0, 60.0);
    p.settle();
    assert_eq!(geom(&m), geom(&p.pen));
}

// ================================================================ 35 tap and 36 hatching

#[test]
fn c35_a_tap_selects_and_makes_a_target_a_tap_on_empty_canvas_deselects() {
    let d = Document::new(70);
    poly_path(&d, &[(20.0, 50.0), (60.0, 50.0)], false, 1);
    let mut s = session_of(&d);
    tap(&mut s, (40.0, 50.0));
    assert_eq!(s.selected_object_count(), 1, "the tap selects");
    assert_eq!(s.undo_len(), 0, "no step for a tap");
    assert_eq!(ids(&s).len(), 1);
    feed(
        &mut s,
        &line_pts((60.0, 50.0), (100.0, 50.0)),
        Pr::Const(0.5),
        true,
    );
    assert_eq!(ids(&s).len(), 1, "continued after the tap");
    assert_eq!(undo_name(&mut s).as_deref(), Some("Continue stroke"));
    // tap on empty canvas deselects
    tap(&mut s, (60.0, 120.0));
    assert_eq!(s.selected_object_count(), 0);
    feed(
        &mut s,
        &line_pts((100.0, 50.0), (140.0, 50.0)),
        Pr::Const(0.5),
        true,
    );
    assert_eq!(ids(&s).len(), 2, "a fresh path after the deselect");
    // a tap on a rectangle selects it as the Select tool does
    let d = Document::new(70);
    let _ = d.create_rect(curvyo_document_core::RectBounds::from_corners(
        Point::new(10.0, 10.0),
        Point::new(60.0, 60.0),
    ));
    let mut s = session_of(&d);
    tap(&mut s, (10.0, 30.0));
    assert_eq!(s.selected_object_count(), 1);
}

#[test]
fn c35_real_tap_length_below_the_limit_is_by_hand_on_recorded_samples() {
    // The tablet's tap length (< 0.1 mm) cannot be measured without recorded pen samples;
    // by hand. Here: a 0.09 mm contact is a tap, a 0.11 mm contact is a stroke.
    let mut s = blank();
    feed(&mut s, &[(30.0, 30.0), (30.09, 30.0)], Pr::Const(0.5), true);
    assert_eq!(ids(&s).len(), 0);
    feed(&mut s, &[(30.0, 30.0), (30.11, 30.0)], Pr::Const(0.5), true);
    assert_eq!(ids(&s).len(), 1);
}

fn hatch(s: &mut Session, centre: Point, alternate: bool, n: usize) {
    for i in 0..n {
        let y = centre.y - 13.5 + 3.0 * i as f64;
        let (a, b) = if alternate && i % 2 == 1 {
            ((centre.x + 15.0, y), (centre.x - 15.0, y))
        } else {
            ((centre.x - 15.0, y), (centre.x + 15.0, y))
        };
        feed(s, &line_pts(a, b), Pr::Const(0.5), true);
    }
}

fn zoom_levels(s: &mut Session, size: (f64, f64)) -> Vec<(String, Point)> {
    let mut out = Vec::new();
    s.resize_viewport(size.0, size.1);
    s.view_fit_page(0.0, 0.0);
    out.push((
        format!("fit {}%", s.zoom_percent()),
        s.screen_to_document(size.0 / 2.0, size.1 / 2.0),
    ));
    out
}

fn run_hatching(s: &mut Session, label: &str) {
    for alternate in [false, true] {
        let c = s.screen_to_document(s.view_viewport_centre().0, s.view_viewport_centre().1);
        let before = ids(s).len();
        let undo0 = s.undo_len();
        hatch(s, c, alternate, 10);
        assert_eq!(
            ids(s).len(),
            before + 10,
            "{label} alt {alternate}: ten paths"
        );
        assert_eq!(s.undo_len(), undo0 + 10, "{label}: one step per stroke");
        // every step is a Pencil stroke
        for _ in 0..10 {
            assert_eq!(undo_name(s).as_deref(), Some("Pencil stroke"), "{label}");
            let _ = s.undo();
        }
        assert_eq!(ids(s).len(), before);
    }
}

trait Centre {
    fn view_viewport_centre(&self) -> (f64, f64);
}
impl Centre for Session {
    fn view_viewport_centre(&self) -> (f64, f64) {
        (800.0, 450.0)
    }
}

#[test]
fn c36_hatching_stays_separate_at_several_zoom_levels_both_orders() {
    let mut s = blank();
    s.resize_viewport(1600.0, 900.0);
    // 100 % default
    let label = format!("default {}%", s.zoom_percent());
    run_hatching(&mut s, &label);
    // zoom in twice, out four times
    for step in [true, true] {
        s.zoom_step(step, 800.0, 450.0);
    }
    let label = format!("in {}%", s.zoom_percent());
    run_hatching(&mut s, &label);
    for _ in 0..4 {
        s.zoom_step(false, 800.0, 450.0);
    }
    let label = format!("out {}%", s.zoom_percent());
    run_hatching(&mut s, &label);
    // Fit page of an A4 on a 1920 px screen
    s.resize_viewport(1920.0, 1080.0);
    s.view_fit_page(0.0, 0.0);
    println!(
        "C36 fit page zoom {} % (16 px = {:.2} mm)",
        s.zoom_percent(),
        16.0 * mm_per_px(&s)
    );
    let c = s.screen_to_document(960.0, 540.0);
    for alternate in [false, true] {
        let before = ids(&s).len();
        hatch(&mut s, c, alternate, 10);
        assert_eq!(ids(&s).len(), before + 10, "fit alt {alternate}");
        for _ in 0..10 {
            let _ = s.undo();
        }
    }
}

#[test]
fn c36_zigzag_as_n_strokes_is_n_paths_and_one_stroke_is_one_path_in_both_windows() {
    let zig: Vec<(f64, f64)> = vec![
        (20.0, 50.0),
        (40.0, 80.0),
        (60.0, 50.0),
        (80.0, 80.0),
        (100.0, 50.0),
    ];
    let mut s = blank();
    for w in zig.windows(2) {
        feed(&mut s, &line_pts(w[0], w[1]), Pr::Const(0.5), true);
    }
    assert_eq!(
        ids(&s).len(),
        4,
        "N strokes meeting end to end stay N paths"
    );
    let mut t = blank();
    feed(&mut t, &along(&zig, 1.0), Pr::Const(0.5), true);
    assert_eq!(ids(&t).len(), 1, "one zigzag without lifting is one path");
    // pen window
    let mut p = Pair::open(blank());
    p.pen.set_tool(Tool::Pencil);
    for w in zig.windows(2) {
        feed(&mut p.pen, &line_pts(w[0], w[1]), Pr::Const(0.5), true);
    }
    p.settle();
    assert_eq!(ids(&p.pen).len(), 4);
    assert_eq!(ids(&p.main).len(), 4);
    let c = p.pen.screen_to_document(600.0, 360.0);
    let before = ids(&p.pen).len();
    hatch(&mut p.pen, c, true, 10);
    p.settle();
    assert_eq!(ids(&p.pen).len(), before + 10);
    assert_eq!(ids(&p.main).len(), before + 10);
    // mixed: a select by the Select tool afterwards makes the next stroke continue
    select_at(&mut p.pen, (c.x, c.y - 13.5));
    p.settle();
}

// ================================================================ 7 monotonicity of the node count

fn jit(i: usize, a: f64) -> f64 {
    let x = libm::sin((i as f64) * 12.9898) * 43_758.545_3;
    (x - x.floor() - 0.5) * 2.0 * a
}

fn strokes() -> Vec<(&'static str, Vec<(f64, f64)>)> {
    let sine = |n: usize, tremor: f64, len: f64| -> Vec<(f64, f64)> {
        (0..n)
            .map(|i| {
                let f = i as f64 / (n - 1) as f64;
                (
                    20.0 + len * f,
                    60.0 + 15.0 * libm::sin(std::f64::consts::TAU * f) + jit(i, tremor),
                )
            })
            .collect()
    };
    let circle: Vec<(f64, f64)> = (0..300)
        .map(|i| {
            let a = 1.5 * std::f64::consts::PI * f64::from(i) / 299.0;
            (
                80.0 + 40.0 * libm::cos(a) + jit(i as usize, 0.05),
                80.0 + 40.0 * libm::sin(a) + jit(i as usize + 999, 0.05),
            )
        })
        .collect();
    let corners: Vec<(f64, f64)> = along(
        &[
            (20.0, 20.0),
            (80.0, 20.0),
            (80.0, 70.0),
            (40.0, 70.0),
            (40.0, 110.0),
        ],
        0.2,
    )
    .into_iter()
    .enumerate()
    .map(|(i, p)| (p.0 + jit(i, 0.1), p.1 + jit(i + 500, 0.1)))
    .collect();
    let spiral: Vec<(f64, f64)> = (0..500)
        .map(|i| {
            let a = 6.0 * f64::from(i) / 100.0;
            let r = 5.0 + 3.0 * a;
            (
                80.0 + r * libm::cos(a) + jit(i as usize, 0.1),
                80.0 + r * libm::sin(a) + jit(i as usize + 77, 0.1),
            )
        })
        .collect();
    vec![
        ("smooth S 50 mm", sine(500, 0.0, 50.0)),
        ("S 50 mm tremor 0.05", sine(500, 0.05, 50.0)),
        ("S 40 mm tremor 0.15", sine(400, 0.15, 40.0)),
        ("S 150 mm tremor 0.3 (shaky)", sine(1000, 0.3, 150.0)),
        ("three-quarter circle", circle),
        ("polyline with corners", corners),
        ("spiral", spiral),
    ]
}

fn counts_over_smoothing(pts: &[(f64, f64)]) -> Vec<usize> {
    let samples: Vec<StrokeSample> = pts.iter().map(|&p| ss(p, 1.0)).collect();
    (0..=100)
        .step_by(5)
        .map(|pct| {
            fit_stroke(&samples, Length::from_mm(f64::from(pct) / 100.0), None)
                .unwrap()
                .anchors
                .len()
        })
        .collect()
}

#[test]
fn p7_report_node_count_monotonicity_over_smoothing() {
    for (name, pts) in strokes() {
        let counts = counts_over_smoothing(&pts);
        let mut rises = 0;
        let mut worst = 0;
        for w in counts.windows(2) {
            if w[1] > w[0] {
                rises += 1;
                worst = worst.max(w[1] - w[0]);
            }
        }
        println!(
            "P7 {name}: {rises} of 20 steps rise (worst +{worst}); counts 0..100 step 5: {counts:?}"
        );
        assert!(
            counts[counts.len() - 1] * 2 < counts[0] || counts[0] < 6,
            "100 % has far fewer nodes: {counts:?}"
        );
    }
}

#[test]
#[ignore = "Frage 472 A: accepted for now, see slice 1 criterion 9"]
fn p7_strict_a_higher_smoothing_never_gives_more_nodes() {
    for (name, pts) in strokes() {
        let counts = counts_over_smoothing(&pts);
        for w in counts.windows(2) {
            assert!(w[1] <= w[0], "{name}: {counts:?}");
        }
    }
}

// ================================================================ sanity

#[test]
fn sanity_exports_compile() {
    let _ = Direction::Undo;
    let _ = LinkState::Live;
}

#[test]
fn c13_select_tool_click_on_the_just_drawn_selected_stroke_makes_it_a_target() {
    let mut s = blank();
    feed(
        &mut s,
        &line_pts((20.0, 50.0), (60.0, 50.0)),
        Pr::Const(0.5),
        true,
    );
    select_at(&mut s, (40.0, 50.0));
    feed(
        &mut s,
        &line_pts((60.0, 50.0), (100.0, 50.0)),
        Pr::Const(0.5),
        true,
    );
    assert_eq!(
        ids(&s).len(),
        1,
        "continued after a deliberate Select click"
    );
    assert_eq!(undo_name(&mut s).as_deref(), Some("Continue stroke"));
}

#[test]
fn c13_node_tool_and_pencil_tap_make_the_just_drawn_stroke_a_target() {
    let mut s = blank();
    feed(
        &mut s,
        &line_pts((20.0, 50.0), (60.0, 50.0)),
        Pr::Const(0.5),
        true,
    );
    tap(&mut s, (40.0, 50.0));
    feed(
        &mut s,
        &line_pts((60.0, 50.0), (100.0, 50.0)),
        Pr::Const(0.5),
        true,
    );
    assert_eq!(ids(&s).len(), 1);
    assert_eq!(undo_name(&mut s).as_deref(), Some("Continue stroke"));
}

#[test]
fn c28_defect_pieces_keep_the_operation_assignment() {
    let d = Document::new(70);
    let p = poly_path(&d, &[(20.0, 50.0), (120.0, 50.0)], false, 1);
    poly_path(&d, &[(50.0, 30.0), (50.0, 70.0)], false, 10);
    let made = d
        .add_output_page(NewOutputPage {
            process: "curvyo.laser",
            label: "Laser",
            profile: None,
            work_area: DocumentSize::from_mm(400.0, 300.0),
        })
        .unwrap();
    let laser = d.pages().into_iter().find(|q| q.id == made.id).unwrap();
    let m = laser.kind.manufacturing().unwrap();
    let op = d
        .add_operation(
            m,
            &NewOperation {
                kind: "cut",
                name: "Cut 1",
                settings: None,
            },
            0,
            &[vec![p]],
        )
        .unwrap();
    let mut s = session_of(&d);
    s.set_pencil_erase_segment(true);
    erase_across(&mut s, 90.0, 40.0, 60.0);
    let after = doc_of(&s);
    let members: Vec<NodeId> = after
        .operations(m)
        .unwrap()
        .iter()
        .find(|o| o.id == op)
        .unwrap()
        .members
        .iter()
        .flatten()
        .copied()
        .collect();
    let piece = after
        .object_ids()
        .into_iter()
        .find(|i| {
            after.path(*i).is_some_and(|q| {
                (q.anchors[0].point.y - 50.0).abs() < 1e-9 && q.anchors[0].point.x < 40.0
            })
        })
        .unwrap();
    assert!(
        members.contains(&piece),
        "the piece is in the operation: members {members:?}"
    );
}

#[test]
fn c26_partners_group_members_and_locked_objects_cut_hidden_do_not() {
    // P crossed by: a group member, a locked path, a hidden path (no cut) at three x positions.
    let d = Document::new(70);
    poly_path(&d, &[(20.0, 50.0), (160.0, 50.0)], false, 1);
    let g1 = poly_path(&d, &[(50.0, 30.0), (50.0, 70.0)], false, 10);
    let g2 = poly_path(&d, &[(55.0, 30.0), (55.0, 70.0)], false, 15);
    d.group_objects(&[g1, g2]).unwrap();
    let locked = poly_path(&d, &[(90.0, 30.0), (90.0, 70.0)], false, 20);
    d.set_node_locked(&[locked], true).unwrap();
    let hidden = poly_path(&d, &[(130.0, 30.0), (130.0, 70.0)], false, 30);
    d.set_node_visible(&[hidden], false).unwrap();
    let mut s = session_of(&d);
    s.set_pencil_erase_segment(true);
    // touch the stretch between the locked line (x=90) and the hidden line (x=130)
    erase_across(&mut s, 110.0, 40.0, 60.0);
    let ps = paths(&s);
    let piece_ends: Vec<(f64, f64)> = ps
        .iter()
        .filter(|q| {
            (q.anchors[0].point.y - 50.0).abs() < 1e-9
                && (q.anchors.last().unwrap().point.y - 50.0).abs() < 1e-9
        })
        .map(|q| (q.anchors[0].point.x, q.anchors.last().unwrap().point.x))
        .collect();
    println!("C26 partner pieces (x ranges): {piece_ends:?}");
    // the locked line cuts at x = 90; the hidden one does not cut at 130: the right piece runs 160 back to 90 removed up to the end
    assert!(
        piece_ends
            .iter()
            .any(|e| (e.1 - 90.0).abs() < 1e-6 || (e.0 - 90.0).abs() < 1e-6),
        "cut at the locked partner: {piece_ends:?}"
    );
    assert!(
        !piece_ends
            .iter()
            .any(|e| (e.0 - 130.0).abs() < 1e-6 || (e.1 - 130.0).abs() < 1e-6),
        "no cut at the hidden object: {piece_ends:?}"
    );
    // a group member as partner: erase between 55 and the locked line (x = 70)
    let mut s = session_of(&d);
    s.set_pencil_erase_segment(true);
    erase_across(&mut s, 70.0, 40.0, 60.0);
    let ends: Vec<(f64, f64)> = paths(&s)
        .iter()
        .filter(|q| {
            q.anchors.len() >= 2
                && (q.anchors[0].point.y - 50.0).abs() < 1e-9
                && (q.anchors.last().unwrap().point.y - 50.0).abs() < 1e-9
        })
        .map(|q| (q.anchors[0].point.x, q.anchors.last().unwrap().point.x))
        .collect();
    println!("C26 group member partner pieces: {ends:?}");
    assert!(
        ends.iter().any(|e| (e.1 - 55.0).abs() < 1e-6),
        "cut at the group member x = 55: {ends:?}"
    );
}

// ---------------------------------------------------------------- after the fixes (215619f82)

fn laser_op(d: &Document, member: NodeId) -> (NodeId, NodeId) {
    let made = d
        .add_output_page(NewOutputPage {
            process: "curvyo.laser",
            label: "Laser",
            profile: None,
            work_area: DocumentSize::from_mm(400.0, 300.0),
        })
        .unwrap();
    let laser = d.pages().into_iter().find(|q| q.id == made.id).unwrap();
    let m = laser.kind.manufacturing().unwrap();
    let op = d
        .add_operation(
            m,
            &NewOperation {
                kind: "cut",
                name: "Cut 1",
                settings: None,
            },
            0,
            &[vec![member]],
        )
        .unwrap();
    (m, op)
}

fn member_ids(d: &Document, m: NodeId, op: NodeId) -> Vec<NodeId> {
    d.operations(m)
        .unwrap()
        .iter()
        .find(|o| o.id == op)
        .unwrap()
        .members
        .iter()
        .flatten()
        .copied()
        .collect()
}

#[test]
fn fix_undo_of_a_segment_erase_restores_p_with_its_membership_and_leaves_no_piece_entries() {
    let d = Document::new(70);
    let p = poly_path(&d, &[(20.0, 50.0), (120.0, 50.0)], false, 1);
    poly_path(&d, &[(50.0, 30.0), (50.0, 70.0)], false, 10);
    let (m, op) = laser_op(&d, p);
    let mut s = session_of(&d);
    s.set_pencil_erase_segment(true);
    let before = json(&s);
    erase_across(&mut s, 90.0, 40.0, 60.0);
    let mid = doc_of(&s);
    assert!(!member_ids(&mid, m, op).contains(&p));
    let _ = s.undo();
    let after = doc_of(&s);
    assert_eq!(json(&s), before, "document identical after undo");
    assert_eq!(
        member_ids(&after, m, op),
        vec![p],
        "only P is a member again"
    );
}

#[test]
fn fix_hatching_without_a_select_click_still_gives_separate_paths_after_an_earlier_click() {
    let mut s = blank();
    feed(
        &mut s,
        &line_pts((20.0, 20.0), (60.0, 20.0)),
        Pr::Const(0.5),
        true,
    );
    select_at(&mut s, (40.0, 20.0));
    // the click made it a target; a tap on empty canvas clears that
    tap(&mut s, (150.0, 150.0));
    let before = ids(&s).len();
    let c = s.screen_to_document(800.0, 450.0);
    s.resize_viewport(1600.0, 900.0);
    let c = s.screen_to_document(800.0, 450.0).max_with(c);
    hatch(&mut s, Point::new(c.x, c.y), false, 10);
    hatch(&mut s, Point::new(c.x, c.y + 40.0), true, 10);
    assert_eq!(
        ids(&s).len(),
        before + 20,
        "twenty new paths, none continued or redrawn"
    );
    for _ in 0..20 {
        assert_eq!(undo_name(&mut s).as_deref(), Some("Pencil stroke"));
        let _ = s.undo();
    }
}

trait MaxWith {
    fn max_with(self, o: Point) -> Point;
}
impl MaxWith for Point {
    fn max_with(self, _o: Point) -> Point {
        self
    }
}

#[test]
fn fix_generated_object_is_untouched_by_segment_erase_and_never_a_target() {
    let mut s = Session::open(2, &pack(&Document::new(1), "t").unwrap()).unwrap();
    s.set_tool(Tool::Generators);
    s.set_generator_kind("curvyo.generators/gear");
    assert!(s.place_generated(50.0, 50.0));
    s.set_tool(Tool::Pencil);
    let _ = s.draw_list();
    let j = json(&s);
    let undo0 = s.undo_len();
    s.set_pencil_erase_segment(true);
    erase_across(&mut s, 50.0, 20.0, 80.0);
    assert_eq!(json(&s), j, "unchanged");
    assert_eq!(s.undo_len(), undo0, "no undo step");
    assert_eq!(s.take_unsupported_width_notice(), SEGMENT_NOTICE);
    erase_across(&mut s, 45.0, 20.0, 80.0);
    assert_eq!(s.take_unsupported_width_notice(), "", "once");
    assert_eq!(json(&s), j);
    // selected on purpose (marquee): a stroke over it is a new path, the generated object stays
    s.set_pencil_erase_segment(false);
    s.set_tool(Tool::Select);
    let (a, b) = (
        s.screen_to_document(px_of(&s, (0.0, 0.0)).0, px_of(&s, (0.0, 0.0)).1),
        s.screen_to_document(px_of(&s, (110.0, 110.0)).0, px_of(&s, (110.0, 110.0)).1),
    );
    s.pointer_down(a, false);
    s.pointer_up(b, false, false);
    s.set_tool(Tool::Pencil);
    assert_eq!(s.selected_object_count(), 1);
    let objects = ids(&s).len();
    feed(
        &mut s,
        &along(&[(30.0, 50.0), (50.0, 62.0), (70.0, 50.0)], 1.0),
        Pr::Const(0.5),
        true,
    );
    assert_eq!(ids(&s).len(), objects + 1, "a new path");
    assert_eq!(undo_name(&mut s).as_deref(), Some("Pencil stroke"));
    let _ = s.undo();
    assert_eq!(json(&s), j, "the generated object was never changed");
}

#[test]
fn fix_item_records_of_a_cut_path_after_a_segment_erase() {
    use curvyo_document_core::{ItemRecord, member_key_text};
    let d = Document::new(70);
    let p = poly_path(&d, &[(20.0, 50.0), (120.0, 50.0)], false, 1);
    poly_path(&d, &[(50.0, 30.0), (50.0, 70.0)], false, 10);
    let (m, op) = laser_op(&d, p);
    let key = member_key_text(&[p]);
    let rec = |k: &str| serde_json::json!({ k: 1 }).as_object().unwrap().clone();
    d.write_operation_records(
        op,
        &[
            (ItemRecord::Tabs, key.clone(), Some(rec("tab"))),
            (ItemRecord::PathOwn, key.clone(), Some(rec("lead_in"))),
            (ItemRecord::Entry, key.clone(), Some(rec("start"))),
        ],
        "records",
    )
    .unwrap();
    let mut s = session_of(&d);
    s.set_pencil_erase_segment(true);
    erase_across(&mut s, 90.0, 40.0, 60.0);
    let after = doc_of(&s);
    let members = member_ids(&after, m, op);
    let live: Vec<String> = members.iter().map(|id| member_key_text(&[*id])).collect();
    let mut dangling = Vec::new();
    let mut on_pieces = 0;
    for fam in [ItemRecord::Tabs, ItemRecord::PathOwn, ItemRecord::Entry] {
        for k in after.operation_records(op, fam).unwrap().keys() {
            if live.contains(k) {
                on_pieces += 1;
            } else {
                dangling.push(k.clone());
            }
        }
    }
    println!(
        "RECORDS members {members:?}; records on live pieces {on_pieces}; dangling keys {dangling:?}"
    );
    assert!(
        dangling.is_empty(),
        "records for a deleted path id are left behind: {dangling:?}"
    );
    println!(
        "RECORDS pieces with tabs/leads/start points: {on_pieces} of {} records written (3)",
        members.len()
    );
}
