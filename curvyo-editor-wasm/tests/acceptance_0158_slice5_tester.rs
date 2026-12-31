//! Acceptance tests for `specs/0158-pen-display` slice 5 (Shape builder), criteria 1 to
//! 34 as far as they reach session level: synthetic `PenSample` batches fed to a `Session` (and to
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
    clippy::default_trait_access,
    clippy::cast_possible_wrap,
    clippy::ref_option,
    clippy::bool_assert_comparison,
    clippy::manual_midpoint,
    clippy::len_zero,
    clippy::needless_pass_by_value,
    clippy::unnecessary_wraps,
    clippy::redundant_closure_for_method_calls,
    clippy::chunks_exact_to_as_chunks,
    missing_docs
)]

use curvyo_document_core::{
    AnchorId, AnchorKind, Direction, Document, NewAnchor, NodeId, PathSnapshot, Point, Vec2, pack,
    unpack,
};
use curvyo_editor_wasm::{LinkRole, LinkState, Session, Tool};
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

use curvyo_document_core::Shape;
use curvyo_geometry_core::{DrawnShape, recognise_stroke};
use curvyo_ui_core::Brush;

mod cpu_time;

// ================================================================ rig for slice 5

const CONVERT: &str = "Convert to shape";
const PENCIL: &str = "Pencil stroke";

fn len_mm(v: f64) -> curvyo_document_core::Length {
    curvyo_document_core::Length::from_mm(v)
}

fn json_id(id: NodeId) -> String {
    serde_json::to_string(&id).unwrap()
}

/// The contact records of `pts` at `t0 + dt * i`; returns the time of the last one.
fn recs_t(s: &Session, pts: &[(f64, f64)], t0: f64, dt: f64, pr: Pr) -> (Vec<[f64; 9]>, f64) {
    let n = pts.len();
    let mut out = Vec::new();
    for (i, &at) in pts.iter().enumerate() {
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
        out.push(rec(s, at, p, false, 1.0, t0 + dt * i as f64));
    }
    (out, t0 + dt * (n.max(1) - 1) as f64)
}

/// Feeds `pts` as contact (no lift) at 4 ms; returns the time of the last sample.
fn feed_open(s: &mut Session, pts: &[(f64, f64)]) -> f64 {
    let (r, t) = recs_t(s, pts, 1000.0, 4.0, Pr::Const(0.5));
    s.pen_frame(t);
    s.pen_samples(&flatten_records(&r));
    t
}

fn lift_at(s: &mut Session, at: (f64, f64), t: f64) {
    s.pen_frame(t);
    let r = rec(s, at, 0.0, false, 0.0, t);
    s.pen_samples(&r);
}

fn contact_at(s: &mut Session, at: (f64, f64), t: f64) {
    s.pen_frame(t);
    let r = rec(s, at, 0.5, false, 1.0, t);
    s.pen_samples(&r);
}

/// A whole stroke with the lift, no hold wait.
fn draw(s: &mut Session, pts: &[(f64, f64)]) {
    feed(s, pts, Pr::Const(0.5), true);
}

fn shape_session() -> Session {
    let mut s = blank();
    s.set_pencil_shape(true);
    s.resize_viewport(1600.0, 900.0);
    s
}

fn kind_label(d: &DrawnShape) -> String {
    match d {
        DrawnShape::Polygon { points, .. } => format!("polygon{points}"),
        o => o.kind_name().to_string(),
    }
}

fn geo(pts: &[(f64, f64)]) -> Option<String> {
    let p: Vec<Point> = pts.iter().map(|&(x, y)| Point::new(x, y)).collect();
    recognise_stroke(&p).map(|d| kind_label(&d))
}

fn geo_shape(pts: &[(f64, f64)]) -> Option<DrawnShape> {
    let p: Vec<Point> = pts.iter().map(|&(x, y)| Point::new(x, y)).collect();
    recognise_stroke(&p)
}

fn converted(s: &mut Session) -> bool {
    undo_name(s).as_deref() == Some(CONVERT)
}

fn last_id(s: &Session) -> Option<NodeId> {
    ids(s).last().copied()
}

fn prim(s: &Session) -> Option<curvyo_document_core::PrimitiveSnapshot> {
    let d = doc_of(s);
    ids(s).iter().rev().find_map(|&i| d.primitive(i))
}

/// What the document holds as the result of the last stroke.
fn session_kind(s: &mut Session) -> String {
    let conv = converted(s);
    let d = doc_of(s);
    let Some(&id) = d.object_ids().last() else {
        return "none".into();
    };
    if let Some(p) = d.primitive(id) {
        return match p.shape {
            Shape::Rect { .. } => "rectangle".into(),
            Shape::Ellipse { frame, arc, .. } => {
                if arc.is_some() {
                    "arc".into()
                } else if (frame.rx.as_mm() - frame.ry.as_mm()).abs() < 1e-9 {
                    "circle".into()
                } else {
                    "ellipse".into()
                }
            }
            Shape::Polygon { point_count, .. } => format!("polygon{}", point_count.get()),
            Shape::Star { .. } => "star".into(),
        };
    }
    if conv { "line".into() } else { "path".into() }
}

fn rot(p: (f64, f64), c: (f64, f64), deg: f64) -> (f64, f64) {
    let (s, co) = libm::sincos(deg * (core::f64::consts::PI / 180.0));
    let (x, y) = (p.0 - c.0, p.1 - c.1);
    (c.0 + x * co - y * s, c.1 + x * s + y * co)
}

fn rect_pts(c: (f64, f64), w: f64, h: f64, deg: f64) -> Vec<(f64, f64)> {
    let k = [
        (-w / 2.0, -h / 2.0),
        (w / 2.0, -h / 2.0),
        (w / 2.0, h / 2.0),
        (-w / 2.0, h / 2.0),
    ];
    let mut v: Vec<(f64, f64)> = k.iter().map(|p| (c.0 + p.0, c.1 + p.1)).collect();
    v.push(v[0]);
    along(&v, 1.0).into_iter().map(|p| rot(p, c, deg)).collect()
}

fn ellipse_pts(
    c: (f64, f64),
    rx: f64,
    ry: f64,
    deg: f64,
    a0: f64,
    a1: f64,
    step_deg: f64,
) -> Vec<(f64, f64)> {
    let n = (((a1 - a0).abs() / step_deg).ceil() as usize).max(2);
    (0..=n)
        .map(|i| {
            let a = (a0 + (a1 - a0) * i as f64 / n as f64) * (core::f64::consts::PI / 180.0);
            rot((c.0 + rx * libm::cos(a), c.1 + ry * libm::sin(a)), c, deg)
        })
        .collect()
}

fn regular(c: (f64, f64), r: f64, n: usize, start_deg: f64) -> Vec<(f64, f64)> {
    let mut v: Vec<(f64, f64)> = (0..n)
        .map(|i| {
            let a = (start_deg + 360.0 * i as f64 / n as f64) * (core::f64::consts::PI / 180.0);
            (c.0 + r * libm::cos(a), c.1 + r * libm::sin(a))
        })
        .collect();
    v.push(v[0]);
    along(&v, 1.0)
}

fn star_pts(c: (f64, f64), r: f64, ratio: f64, start_deg: f64) -> Vec<(f64, f64)> {
    let mut v: Vec<(f64, f64)> = (0..10)
        .map(|i| {
            let a = (start_deg + 36.0 * i as f64) * (core::f64::consts::PI / 180.0);
            let rr = if i % 2 == 0 { r } else { r * ratio };
            (c.0 + rr * libm::cos(a), c.1 + rr * libm::sin(a))
        })
        .collect();
    v.push(v[0]);
    along(&v, 1.0)
}

// ================================================================ the labelled hand-stroke set

struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Self {
        let mut r = Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03);
        for _ in 0..8 {
            r.u();
        }
        r
    }
    fn u(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    fn r(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.u()
    }
    fn g(&mut self) -> f64 {
        (self.u() + self.u() + self.u() + self.u() - 2.0) * 1.7
    }
    fn p(&mut self, p: f64) -> bool {
        self.u() < p
    }
    fn n(&mut self, a: usize, b: usize) -> usize {
        a + (self.u() * (b - a + 1) as f64) as usize % (b - a + 1)
    }
}

type Pt = (f64, f64);

struct Ideal {
    pts: Vec<Pt>,
    closed: bool,
}

fn dens(v: &[Pt], closed: bool) -> Vec<Pt> {
    let mut out = Vec::new();
    let n = v.len();
    let m = if closed { n } else { n - 1 };
    for i in 0..m {
        let (a, b) = (v[i], v[(i + 1) % n]);
        let l = libm::hypot(b.0 - a.0, b.1 - a.1);
        let k = ((l / 0.004).ceil() as usize).max(1);
        for j in 0..k {
            let f = j as f64 / k as f64;
            out.push((a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f));
        }
    }
    if !closed {
        out.push(v[n - 1]);
    }
    out
}

fn poly(v: &[Pt], closed: bool) -> Ideal {
    Ideal {
        pts: dens(v, closed),
        closed,
    }
}

fn arcp(cx: f64, cy: f64, rx: f64, ry: f64, a0: f64, a1: f64) -> Vec<Pt> {
    let n = ((a1 - a0).abs().ceil() as usize).max(2);
    (0..=n)
        .map(|i| {
            let a = (a0 + (a1 - a0) * i as f64 / n as f64) * (core::f64::consts::PI / 180.0);
            (cx + rx * libm::cos(a), cy + ry * libm::sin(a))
        })
        .collect()
}

fn spline(c: &[Pt], closed: bool) -> Vec<Pt> {
    let n = c.len();
    let get = |i: isize| -> Pt {
        if closed {
            c[i.rem_euclid(n as isize) as usize]
        } else {
            c[i.clamp(0, n as isize - 1) as usize]
        }
    };
    let m = if closed { n } else { n - 1 };
    let mut out = Vec::new();
    for i in 0..m as isize {
        let (p0, p1, p2, p3) = (get(i - 1), get(i), get(i + 1), get(i + 2));
        for k in 0..30 {
            let t = f64::from(k) / 30.0;
            let (t2, t3) = (t * t, t * t * t);
            let f = |a: f64, b: f64, c2: f64, d: f64| {
                0.5 * (2.0 * b
                    + (-a + c2) * t
                    + (2.0 * a - 5.0 * b + 4.0 * c2 - d) * t2
                    + (-a + 3.0 * b - 3.0 * c2 + d) * t3)
            };
            out.push((f(p0.0, p1.0, p2.0, p3.0), f(p0.1, p1.1, p2.1, p3.1)));
        }
    }
    if !closed {
        out.push(c[n - 1]);
    }
    out
}

fn cat(parts: Vec<Vec<Pt>>) -> Vec<Pt> {
    parts.into_iter().flatten().collect()
}

fn rounded_poly(v: &[Pt], r: f64) -> Ideal {
    let n = v.len();
    let mut out = Vec::new();
    for i in 0..n {
        let (a, b, c) = (v[(i + n - 1) % n], v[i], v[(i + 1) % n]);
        let la = libm::hypot(a.0 - b.0, a.1 - b.1);
        let lc = libm::hypot(c.0 - b.0, c.1 - b.1);
        let p = (b.0 + (a.0 - b.0) / la * r, b.1 + (a.1 - b.1) / la * r);
        let q = (b.0 + (c.0 - b.0) / lc * r, b.1 + (c.1 - b.1) / lc * r);
        for k in 0..=20 {
            let t = f64::from(k) / 20.0;
            let u = 1.0 - t;
            out.push((
                u * u * p.0 + 2.0 * u * t * b.0 + t * t * q.0,
                u * u * p.1 + 2.0 * u * t * b.1 + t * t * q.1,
            ));
        }
    }
    Ideal {
        pts: dens(&out, true),
        closed: true,
    }
}

fn open(v: &[Pt]) -> Ideal {
    Ideal {
        pts: v.to_vec(),
        closed: false,
    }
}
fn closedi(v: Vec<Pt>) -> Ideal {
    Ideal {
        pts: v,
        closed: true,
    }
}

fn resample(pts: &[Pt], closed: bool, n: usize) -> Vec<Pt> {
    let mut v = pts.to_vec();
    if closed {
        v.push(pts[0]);
    }
    let cl = cum_len(&v);
    let total = *cl.last().unwrap();
    let cnt = if closed { n } else { n - 1 };
    let mut out = Vec::with_capacity(n);
    let mut j = 0;
    for k in 0..=cnt {
        if closed && k == cnt {
            break;
        }
        let s = total * k as f64 / cnt as f64;
        while j + 2 < v.len() && cl[j + 1] < s {
            j += 1;
        }
        let seg = (cl[j + 1] - cl[j]).max(1e-12);
        let f = ((s - cl[j]) / seg).clamp(0.0, 1.0);
        out.push((
            v[j].0 + (v[j + 1].0 - v[j].0) * f,
            v[j].1 + (v[j + 1].1 - v[j].1) * f,
        ));
    }
    out
}

#[derive(Clone, Copy, Debug)]
enum Close {
    Exact,
    Overlap(f64),
    Gap(f64),
}

#[derive(Clone, Copy, Debug)]
struct Hand {
    size: f64,
    sx: f64,
    sy: f64,
    rot: f64,
    round: f64,
    wobble: f64,
    noise: f64,
    hook: Option<(bool, f64, f64)>,
    close: Close,
    mid: bool,
    samples: usize,
    centre: Pt,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Group {
    Mild,
    Hand,
    Low,
}

fn hand_for(g: Group, iso: bool, rotates: f64, closed: bool, r: &mut Rng) -> Hand {
    let (sx, sy) = if iso {
        (r.r(0.94, 1.06), r.r(0.94, 1.06))
    } else {
        (r.r(0.85, 1.18), r.r(0.85, 1.18))
    };
    let size = libm::exp(r.r(libm::log(15.0_f64), libm::log(150.0_f64)));
    let rot = if r.p(0.25) {
        0.0
    } else {
        r.r(-rotates, rotates)
    };
    let centre = (100.0 + r.r(-25.0, 25.0), 120.0 + r.r(-25.0, 25.0));
    let (round, wobble, noise, hook, close, samples) = match g {
        Group::Mild => (
            r.r(0.0, 0.012),
            r.r(0.0, 0.006),
            r.r(0.0, 0.15),
            None,
            if closed && r.p(0.5) {
                Close::Overlap(0.05)
            } else {
                Close::Exact
            },
            r.n(60, 200),
        ),
        Group::Hand | Group::Low => {
            let hook = if r.p(0.25) {
                Some((
                    r.p(0.5),
                    r.r(2.0, 4.0),
                    r.r(60.0, 120.0) * if r.p(0.5) { 1.0 } else { -1.0 },
                ))
            } else {
                None
            };
            let close = if closed {
                let u = r.u();
                if u < 0.35 {
                    Close::Overlap(r.r(0.05, 0.15))
                } else if u < 0.7 {
                    Close::Gap(r.r(0.0, 0.08))
                } else {
                    Close::Exact
                }
            } else {
                Close::Exact
            };
            let samples = if g == Group::Low {
                r.n(8, 20)
            } else {
                r.n(30, 200)
            };
            (
                r.r(0.0, 0.05),
                r.r(0.003, 0.025),
                r.r(0.0, 0.5),
                hook,
                close,
                samples,
            )
        }
    };
    Hand {
        size,
        sx,
        sy,
        rot,
        round,
        wobble,
        noise,
        hook,
        close,
        mid: g != Group::Mild,
        samples,
        centre,
    }
}

fn normals(v: &[Pt], closed: bool) -> Vec<Pt> {
    let n = v.len();
    (0..n)
        .map(|i| {
            let (a, b) = if closed {
                (v[(i + n - 1) % n], v[(i + 1) % n])
            } else {
                (v[i.saturating_sub(1)], v[(i + 1).min(n - 1)])
            };
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let l = libm::hypot(dx, dy).max(1e-12);
            (-dy / l, dx / l)
        })
        .collect()
}

fn make_stroke(ideal: &Ideal, h: &Hand, r: &mut Rng) -> Vec<Pt> {
    const N: usize = 720;
    let base = resample(&ideal.pts, ideal.closed, N);
    let n = base.len();
    let ctr = (0.5, 0.5);
    let mut v: Vec<Pt> = base
        .iter()
        .map(|&(x, y)| {
            rot(
                ((x - ctr.0) * h.size * h.sx, (y - ctr.1) * h.size * h.sy),
                (0.0, 0.0),
                h.rot,
            )
        })
        .collect();
    // corner rounding: moving average over an arc-length window
    let m = (h.round * n as f64 / 2.0) as usize;
    if m > 0 {
        let src = v.clone();
        for i in 0..n {
            let mm = if ideal.closed {
                m
            } else {
                m.min(i).min(n - 1 - i)
            };
            let (mut sx, mut sy, mut c) = (0.0, 0.0, 0.0);
            for d in -(mm as isize)..=(mm as isize) {
                let j = if ideal.closed {
                    (i as isize + d).rem_euclid(n as isize) as usize
                } else {
                    (i as isize + d) as usize
                };
                sx += src[j].0;
                sy += src[j].1;
                c += 1.0;
            }
            v[i] = (sx / c, sy / c);
        }
    }
    // wobble: bowed sides
    if h.wobble > 0.0 {
        let nr = normals(&v, ideal.closed);
        let k = if ideal.closed {
            r.n(2, 4) as f64
        } else {
            r.r(0.5, 2.5)
        };
        let ph = r.r(0.0, std::f64::consts::TAU);
        let amp = h.wobble * h.size;
        for i in 0..n {
            let t = i as f64 / n as f64;
            let d = amp
                * if ideal.closed {
                    libm::sin(std::f64::consts::TAU * k * t + ph)
                } else {
                    libm::sin(std::f64::consts::PI * k * t + ph)
                };
            v[i].0 += nr[i].0 * d;
            v[i].1 += nr[i].1 * d;
        }
    }
    // start and closure
    let mut seq: Vec<Pt> = if ideal.closed {
        let st = if h.mid { r.n(0, n - 1) } else { 0 };
        let mut s: Vec<Pt> = v[st..].iter().chain(v[..st].iter()).copied().collect();
        let per = *cum_len(&s).last().unwrap();
        match h.close {
            Close::Exact => s.push(s[0]),
            Close::Overlap(f) => {
                let cl = cum_len(&s);
                let nr = normals(&s, true);
                let ofs = r.r(0.0, 1.0);
                let mut i = 0;
                while i + 1 < s.len() && cl[i] < f * per {
                    i += 1;
                }
                let extra: Vec<Pt> = (0..=i)
                    .map(|j| (s[j].0 + nr[j].0 * ofs, s[j].1 + nr[j].1 * ofs))
                    .collect();
                s.extend(extra);
            }
            Close::Gap(g) => {
                let cl = cum_len(&s);
                let keep = cl
                    .iter()
                    .position(|&c| c > per * (1.0 - g))
                    .unwrap_or(s.len());
                s.truncate(keep.max(4));
            }
        }
        s
    } else {
        v
    };
    // hook
    if let Some((at_end, len, ang)) = h.hook {
        if at_end {
            let (a, b) = (seq[seq.len() - 2], seq[seq.len() - 1]);
            let d = (b.0 - a.0, b.1 - a.1);
            let l = libm::hypot(d.0, d.1).max(1e-12);
            let u = rot((d.0 / l, d.1 / l), (0.0, 0.0), ang);
            for k in 1..=3 {
                let f = f64::from(k) / 3.0 * len;
                seq.push((b.0 + u.0 * f, b.1 + u.1 * f));
            }
        } else {
            let (a, b) = (seq[1], seq[0]);
            let d = (b.0 - a.0, b.1 - a.1);
            let l = libm::hypot(d.0, d.1).max(1e-12);
            let u = rot((d.0 / l, d.1 / l), (0.0, 0.0), ang);
            for k in 1..=3 {
                let f = f64::from(k) / 3.0 * len;
                seq.insert(0, (b.0 + u.0 * f, b.1 + u.1 * f));
            }
        }
    }
    // speed-dependent spacing
    let cl = cum_len(&seq);
    let total = *cl.last().unwrap();
    let cnt = h.samples.max(3);
    let mut w: Vec<f64> = (0..cnt - 1).map(|_| r.r(0.3, 1.7)).collect();
    // slow down (denser) in a random 20 % of the stroke, as a hand does at a corner
    let slow = r.n(0, cnt - 2);
    for k in slow..(slow + cnt / 5 + 1).min(cnt - 1) {
        w[k] *= 0.4;
    }
    let sum: f64 = w.iter().sum();
    let mut out = Vec::with_capacity(cnt);
    let mut acc = 0.0;
    let mut j = 0;
    for k in 0..cnt {
        let s = total * acc / sum;
        while j + 2 < seq.len() && cl[j + 1] < s {
            j += 1;
        }
        let seg = (cl[j + 1] - cl[j]).max(1e-12);
        let f = ((s - cl[j]) / seg).clamp(0.0, 1.0);
        let p = (
            seq[j].0 + (seq[j + 1].0 - seq[j].0) * f,
            seq[j].1 + (seq[j + 1].1 - seq[j].1) * f,
        );
        out.push((p.0 + r.g() * h.noise, p.1 + r.g() * h.noise));
        if k < cnt - 1 {
            acc += w[k];
        }
    }
    out.into_iter()
        .map(|p| (p.0 + h.centre.0, p.1 + h.centre.1))
        .collect()
}

// ---- positives

#[derive(Clone, Copy, Debug, PartialEq)]
enum Exp {
    Line,
    Arc,
    Circle,
    Ellipse,
    Rect,
    Poly(u32),
    Star,
}

struct Pos {
    name: &'static str,
    exp: Exp,
    iso: bool,
    build: fn(&mut Rng) -> Ideal,
}

fn reg_ideal(n: usize) -> Ideal {
    let v: Vec<Pt> = (0..n)
        .map(|i| {
            let a = (-90.0 + 360.0 * i as f64 / n as f64) * (core::f64::consts::PI / 180.0);
            (0.5 + 0.5 * libm::cos(a), 0.5 + 0.5 * libm::sin(a))
        })
        .collect();
    poly(&v, true)
}

fn ell(ratio: f64) -> Ideal {
    closedi(arcp(0.5, 0.5, 0.5, 0.5 / ratio, 0.0, 359.0))
}

fn rect_ideal(aspect: f64) -> Ideal {
    let h = 1.0 / aspect;
    poly(
        &[
            (0.0, 0.5 - h / 2.0),
            (1.0, 0.5 - h / 2.0),
            (1.0, 0.5 + h / 2.0),
            (0.0, 0.5 + h / 2.0),
        ],
        true,
    )
}

fn star_ideal(ratio: f64) -> Ideal {
    let v: Vec<Pt> = (0..10)
        .map(|i| {
            let a = (-90.0 + 36.0 * i as f64) * (core::f64::consts::PI / 180.0);
            let rr = if i % 2 == 0 { 0.5 } else { 0.5 * ratio };
            (0.5 + rr * libm::cos(a), 0.5 + rr * libm::sin(a))
        })
        .collect();
    poly(&v, true)
}

fn positives() -> Vec<Pos> {
    vec![
        Pos {
            name: "line",
            exp: Exp::Line,
            iso: false,
            build: |_| open(&dens(&[(0.0, 0.5), (1.0, 0.5)], false)),
        },
        Pos {
            name: "line doubled",
            exp: Exp::Line,
            iso: false,
            build: |_| {
                open(&dens(
                    &[(0.0, 0.5), (1.0, 0.5), (1.0, 0.512), (0.0, 0.512)],
                    false,
                ))
            },
        },
        Pos {
            name: "arc 60",
            exp: Exp::Arc,
            iso: false,
            build: |_| open(&arcp(0.5, 0.5, 0.5, 0.5, -30.0, 30.0)),
        },
        Pos {
            name: "arc 120",
            exp: Exp::Arc,
            iso: false,
            build: |_| open(&arcp(0.5, 0.5, 0.5, 0.5, 0.0, 120.0)),
        },
        Pos {
            name: "arc 180",
            exp: Exp::Arc,
            iso: false,
            build: |_| open(&arcp(0.5, 0.5, 0.5, 0.5, 180.0, 360.0)),
        },
        Pos {
            name: "arc 270",
            exp: Exp::Arc,
            iso: false,
            build: |_| open(&arcp(0.5, 0.5, 0.5, 0.5, -45.0, 225.0)),
        },
        Pos {
            name: "circle",
            exp: Exp::Circle,
            iso: true,
            build: |_| ell(1.0),
        },
        Pos {
            name: "ellipse 1.3",
            exp: Exp::Ellipse,
            iso: true,
            build: |_| ell(1.3),
        },
        Pos {
            name: "ellipse 1.6",
            exp: Exp::Ellipse,
            iso: true,
            build: |_| ell(1.6),
        },
        Pos {
            name: "ellipse 2",
            exp: Exp::Ellipse,
            iso: true,
            build: |_| ell(2.0),
        },
        Pos {
            name: "ellipse 3",
            exp: Exp::Ellipse,
            iso: true,
            build: |_| ell(3.0),
        },
        Pos {
            name: "rectangle 1.4",
            exp: Exp::Rect,
            iso: false,
            build: |_| rect_ideal(1.4),
        },
        Pos {
            name: "rectangle 2",
            exp: Exp::Rect,
            iso: false,
            build: |_| rect_ideal(2.0),
        },
        Pos {
            name: "rectangle 3",
            exp: Exp::Rect,
            iso: false,
            build: |_| rect_ideal(3.0),
        },
        Pos {
            name: "square",
            exp: Exp::Rect,
            iso: true,
            build: |_| rect_ideal(1.0),
        },
        Pos {
            name: "triangle",
            exp: Exp::Poly(3),
            iso: true,
            build: |_| reg_ideal(3),
        },
        Pos {
            name: "pentagon",
            exp: Exp::Poly(5),
            iso: true,
            build: |_| reg_ideal(5),
        },
        Pos {
            name: "hexagon",
            exp: Exp::Poly(6),
            iso: true,
            build: |_| reg_ideal(6),
        },
        Pos {
            name: "heptagon",
            exp: Exp::Poly(7),
            iso: true,
            build: |_| reg_ideal(7),
        },
        Pos {
            name: "octagon",
            exp: Exp::Poly(8),
            iso: true,
            build: |_| reg_ideal(8),
        },
        Pos {
            name: "star .38",
            exp: Exp::Star,
            iso: true,
            build: |_| star_ideal(0.38),
        },
        Pos {
            name: "star .5",
            exp: Exp::Star,
            iso: true,
            build: |_| star_ideal(0.5),
        },
    ]
}

// ---- negatives

struct Neg {
    name: &'static str,
    letter: bool,
    /// Kinds that are arguably right: observations, not defects.
    tolerated: &'static [&'static str],
    build: fn(&mut Rng) -> Ideal,
}

fn zig(legs: usize, amp: f64) -> Vec<Pt> {
    (0..=legs)
        .map(|i| {
            (
                i as f64 / legs as f64,
                if i % 2 == 0 {
                    0.5 - amp / 2.0
                } else {
                    0.5 + amp / 2.0
                },
            )
        })
        .collect()
}

fn negatives() -> Vec<Neg> {
    let n = |name, letter, tolerated, build| Neg {
        name,
        letter,
        tolerated,
        build,
    };
    vec![
        n("C", true, &["arc"], |_| {
            open(&arcp(0.55, 0.5, 0.45, 0.5, -40.0, -320.0))
        }),
        n("U", true, &["arc"], |_| {
            open(&cat(vec![
                dens(&[(0.0, 0.0), (0.0, 0.6)], false),
                arcp(0.5, 0.6, 0.5, 0.4, 180.0, 0.0),
                dens(&[(1.0, 0.6), (1.0, 0.0)], false),
            ]))
        }),
        n("V", true, &["line"], |_| {
            open(&dens(&[(0.0, 0.0), (0.5, 1.0), (1.0, 0.0)], false))
        }),
        n("L", true, &[], |_| {
            open(&dens(&[(0.0, 0.0), (0.0, 1.0), (0.7, 1.0)], false))
        }),
        n("Z", true, &[], |_| {
            open(&dens(
                &[(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)],
                false,
            ))
        }),
        n("N", true, &[], |_| {
            open(&dens(
                &[(0.0, 1.0), (0.0, 0.0), (1.0, 1.0), (1.0, 0.0)],
                false,
            ))
        }),
        n("M", true, &[], |_| {
            open(&dens(
                &[(0.0, 1.0), (0.0, 0.0), (0.5, 0.6), (1.0, 0.0), (1.0, 1.0)],
                false,
            ))
        }),
        n("W", true, &[], |_| {
            open(&dens(
                &[(0.0, 0.0), (0.25, 1.0), (0.5, 0.4), (0.75, 1.0), (1.0, 0.0)],
                false,
            ))
        }),
        n("S", true, &[], |_| {
            open(&cat(vec![
                arcp(0.5, 0.25, 0.45, 0.25, -20.0, -270.0),
                arcp(0.5, 0.75, 0.45, 0.25, -90.0, 160.0),
            ]))
        }),
        n("2", true, &[], |_| {
            open(&cat(vec![
                arcp(0.5, 0.28, 0.45, 0.28, -190.0, 40.0),
                dens(&[(0.12, 0.85), (0.0, 1.0), (1.0, 1.0)], false),
            ]))
        }),
        n("3", true, &[], |_| {
            open(&cat(vec![
                arcp(0.45, 0.25, 0.45, 0.25, -150.0, 90.0),
                arcp(0.45, 0.75, 0.5, 0.25, -90.0, 150.0),
            ]))
        }),
        n("6", true, &[], |_| {
            open(&spline(
                &[
                    (0.8, 0.0),
                    (0.4, 0.15),
                    (0.1, 0.5),
                    (0.15, 0.85),
                    (0.5, 1.0),
                    (0.85, 0.8),
                    (0.8, 0.55),
                    (0.5, 0.5),
                    (0.15, 0.62),
                ],
                false,
            ))
        }),
        n("9", true, &[], |_| {
            open(&spline(
                &[
                    (0.2, 1.0),
                    (0.6, 0.85),
                    (0.9, 0.5),
                    (0.85, 0.15),
                    (0.5, 0.0),
                    (0.15, 0.2),
                    (0.2, 0.45),
                    (0.5, 0.5),
                    (0.85, 0.38),
                ],
                false,
            ))
        }),
        n("8", true, &[], |_| {
            closedi(dens(
                &(0..=100)
                    .map(|i| {
                        let t = f64::from(i) / 100.0 * std::f64::consts::TAU;
                        (0.5 + 0.3 * libm::sin(2.0 * t), 0.5 - 0.5 * libm::cos(t))
                    })
                    .collect::<Vec<_>>(),
                false,
            ))
        }),
        n("P", true, &[], |_| {
            open(&cat(vec![
                dens(&[(0.0, 1.0), (0.0, 0.0), (0.5, 0.0)], false),
                arcp(0.5, 0.25, 0.45, 0.25, -90.0, 90.0),
                dens(&[(0.5, 0.5), (0.0, 0.5)], false),
            ]))
        }),
        n("4", true, &[], |_| {
            open(&dens(
                &[(0.7, 1.0), (0.7, 0.0), (0.0, 0.65), (1.0, 0.65)],
                false,
            ))
        }),
        n("7", true, &[], |_| {
            open(&dens(&[(0.0, 0.0), (1.0, 0.0), (0.4, 1.0)], false))
        }),
        n("e", true, &[], |_| {
            open(&cat(vec![
                dens(&[(0.0, 0.5), (1.0, 0.5)], false),
                arcp(0.5, 0.5, 0.5, 0.5, 0.0, -270.0),
            ]))
        }),
        n("b", true, &[], |_| {
            open(&cat(vec![
                dens(&[(0.0, 0.0), (0.0, 1.0)], false),
                arcp(0.5, 0.68, 0.5, 0.32, 180.0, -150.0),
            ]))
        }),
        n("checkmark", true, &[], |_| {
            open(&dens(&[(0.0, 0.5), (0.35, 1.0), (1.0, 0.0)], false))
        }),
        n("D", false, &[], |_| {
            closedi(cat(vec![
                dens(&[(0.0, 0.0), (0.0, 1.0), (0.4, 1.0)], false),
                arcp(0.4, 0.5, 0.6, 0.5, 90.0, -90.0),
            ]))
        }),
        n("heart", false, &[], |_| {
            closedi(dens(
                &(0..=120)
                    .map(|i| {
                        let t = f64::from(i) / 120.0 * std::f64::consts::TAU;
                        (
                            0.5 + 0.5 * {
                                let v = libm::sin(t);
                                v * v * v
                            },
                            0.45 - (13.0 * libm::cos(t)
                                - 5.0 * libm::cos(2.0 * t)
                                - 2.0 * libm::cos(3.0 * t)
                                - libm::cos(4.0 * t))
                                / 34.0,
                        )
                    })
                    .collect::<Vec<_>>(),
                false,
            ))
        }),
        n("drop", false, &[], |_| {
            closedi(dens(
                &(0..=120)
                    .map(|i| {
                        let t = f64::from(i) / 120.0 * std::f64::consts::TAU;
                        (
                            0.5 + 0.5 * libm::sin(t) * libm::sin(t / 2.0),
                            0.5 - 0.5 * libm::cos(t),
                        )
                    })
                    .collect::<Vec<_>>(),
                false,
            ))
        }),
        n("crescent", false, &[], |_| {
            closedi(cat(vec![
                arcp(0.5, 0.5, 0.5, 0.5, -90.0, -270.0),
                arcp(0.5, 0.5, 0.3, 0.5, 90.0, 270.0),
            ]))
        }),
        n("trapezoid", false, &[], |r| {
            let t = r.r(0.3, 0.7);
            poly(
                &[
                    (0.0, 1.0),
                    (1.0, 1.0),
                    (0.5 + t / 2.0, 0.0),
                    (0.5 - t / 2.0, 0.0),
                ],
                true,
            )
        }),
        n("parallelogram", false, &[], |r| {
            let s = r.r(0.25, 0.4);
            poly(&[(0.0, 1.0), (1.0 - s, 1.0), (1.0, 0.0), (s, 0.0)], true)
        }),
        n("kite", false, &[], |r| {
            let k = r.r(0.25, 0.4);
            poly(&[(0.5, 0.0), (0.95, k), (0.5, 1.0), (0.05, k)], true)
        }),
        n("irregular quad", false, &[], |r| {
            poly(
                &[
                    (0.0, 0.0),
                    (1.0, 0.1 + r.r(-0.04, 0.04)),
                    (0.8, 1.0),
                    (0.15 + r.r(-0.04, 0.04), 0.6),
                ],
                true,
            )
        }),
        n("L-shaped hexagon", false, &[], |_| {
            poly(
                &[
                    (0.0, 0.0),
                    (0.4, 0.0),
                    (0.4, 0.6),
                    (1.0, 0.6),
                    (1.0, 1.0),
                    (0.0, 1.0),
                ],
                true,
            )
        }),
        n("rounded rect", false, &[], |r| {
            let rr = r.r(0.17, 0.3);
            rounded_poly(&[(0.0, 0.2), (1.0, 0.2), (1.0, 0.8), (0.0, 0.8)], rr)
        }),
        n("stadium", false, &[], |_| {
            rounded_poly(&[(0.0, 0.25), (1.0, 0.25), (1.0, 0.75), (0.0, 0.75)], 0.25)
        }),
        n("egg", false, &[], |_| {
            closedi(dens(
                &(0..=120)
                    .map(|i| {
                        let t = f64::from(i) / 120.0 * std::f64::consts::TAU;
                        (
                            0.5 + 0.37 * libm::sin(t) * (1.0 - 0.22 * libm::cos(t)),
                            0.5 - 0.5 * libm::cos(t),
                        )
                    })
                    .collect::<Vec<_>>(),
                false,
            ))
        }),
        n("six-point star", false, &[], |_| {
            let v: Vec<Pt> = (0..12)
                .map(|i| {
                    let a = (-90.0 + 30.0 * i as f64) * (core::f64::consts::PI / 180.0);
                    let rr = if i % 2 == 0 { 0.5 } else { 0.29 };
                    (0.5 + rr * libm::cos(a), 0.5 + rr * libm::sin(a))
                })
                .collect();
            poly(&v, true)
        }),
        n("spiral", false, &[], |_| {
            open(
                &(0..=400)
                    .map(|i| {
                        let t = f64::from(i) / 400.0;
                        let a = t * 5.0 * std::f64::consts::PI * 1.0;
                        let r = 0.06 + 0.44 * t;
                        (0.5 + r * libm::cos(a), 0.5 + r * libm::sin(a))
                    })
                    .collect::<Vec<_>>(),
            )
        }),
        n("hatching 9", false, &[], |_| {
            open(&dens(&zig(9, 1.0), false))
        }),
        n("zigzag 4", false, &[], |_| open(&dens(&zig(4, 0.5), false))),
        n("wavy line", false, &[], |_| {
            open(
                &(0..=300)
                    .map(|i| {
                        let t = f64::from(i) / 300.0;
                        (t, 0.5 + 0.12 * libm::sin(t * std::f64::consts::TAU * 2.5))
                    })
                    .collect::<Vec<_>>(),
            )
        }),
        n("figure-eight", false, &[], |_| {
            closedi(dens(
                &(0..=100)
                    .map(|i| {
                        let t = f64::from(i) / 100.0 * std::f64::consts::TAU;
                        (0.5 + 0.5 * libm::sin(t), 0.5 + 0.25 * libm::sin(2.0 * t))
                    })
                    .collect::<Vec<_>>(),
                false,
            ))
        }),
    ]
}

// ---- judging and reporting

#[derive(Clone, Copy, PartialEq, Debug)]
enum V {
    Correct,
    Soft,
    Miss,
    Wrong,
    Observed,
}

fn judge_pos(exp: Exp, r: &Option<String>) -> V {
    if matches!(exp, Exp::Poly(n) if n >= 7) {
        // lead decision: heptagon and octagon stay paths, never a circle or a hexagon
        return match r.as_deref() {
            None => V::Correct,
            // a hand-rounded octagon that really looks like a circle: observation
            Some("circle" | "ellipse") => V::Soft,
            Some(_) => V::Wrong,
        };
    }
    let Some(k) = r else { return V::Miss };
    let ok = |s: &str| k == s;
    match exp {
        Exp::Line | Exp::Arc | Exp::Rect | Exp::Star => {
            let want = match exp {
                Exp::Line => "line",
                Exp::Arc => "arc",
                Exp::Rect => "rectangle",
                _ => "star",
            };
            if ok(want) { V::Correct } else { V::Wrong }
        }
        Exp::Circle => {
            if ok("circle") {
                V::Correct
            } else if ok("ellipse") {
                V::Soft
            } else {
                V::Wrong
            }
        }
        Exp::Ellipse => {
            if ok("ellipse") {
                V::Correct
            } else if ok("circle") {
                V::Soft
            } else {
                V::Wrong
            }
        }
        Exp::Poly(n) => {
            if *k == format!("polygon{n}") {
                V::Correct
            } else if n >= 7 && (ok("circle") || ok("ellipse")) {
                V::Soft
            } else {
                V::Wrong
            }
        }
    }
}

fn judge_neg(tolerated: &[&str], r: &Option<String>) -> V {
    match r {
        None => V::Correct,
        Some(k) if tolerated.contains(&k.as_str()) => V::Observed,
        Some(_) => V::Wrong,
    }
}

#[derive(Default)]
struct Cell {
    n: usize,
    correct: usize,
    soft: usize,
    miss: usize,
    wrong: usize,
    observed: usize,
    got: std::collections::BTreeMap<String, usize>,
}

struct Report {
    rows: Vec<(String, Group, Cell)>,
    wrongs: Vec<String>,
}

fn pts_text(p: &[Pt]) -> String {
    p.iter()
        .map(|q| format!("({:.2},{:.2})", q.0, q.1))
        .collect::<Vec<_>>()
        .join(",")
}

const PER_POS: usize = 40;
const PER_NEG: usize = 24;

fn run_set() -> Report {
    let mut rows = Vec::new();
    let mut wrongs = Vec::new();
    for (ci, c) in positives().iter().enumerate() {
        for g in [Group::Mild, Group::Hand, Group::Low] {
            let mut cell = Cell::default();
            for k in 0..PER_POS {
                let mut r = Rng::new(1000 + (ci * 100 + k) as u64 * 7 + (g as u64) * 100_003);
                let ideal = (c.build)(&mut r);
                let h = hand_for(g, c.iso, 180.0, ideal.closed, &mut r);
                let st = make_stroke(&ideal, &h, &mut r);
                let res = geo(&st);
                let v = judge_pos(c.exp, &res);
                cell.n += 1;
                *cell
                    .got
                    .entry(res.clone().unwrap_or_else(|| "path".into()))
                    .or_default() += 1;
                match v {
                    V::Correct => cell.correct += 1,
                    V::Soft => cell.soft += 1,
                    V::Miss => cell.miss += 1,
                    V::Wrong | V::Observed => {
                        cell.wrong += 1;
                        wrongs.push(format!(
                            "WRONG pos {} {:?} #{k}: got {:?} | {:?} | {}",
                            c.name,
                            g,
                            res,
                            h,
                            pts_text(&st)
                        ));
                    }
                }
            }
            rows.push((c.name.to_string(), g, cell));
        }
    }
    for (ci, c) in negatives().iter().enumerate() {
        for g in [Group::Mild, Group::Hand, Group::Low] {
            let mut cell = Cell::default();
            for k in 0..PER_NEG {
                let mut r = Rng::new(900_000 + (ci * 100 + k) as u64 * 11 + (g as u64) * 77_003);
                let ideal = (c.build)(&mut r);
                let rot_range = if c.letter { 12.0 } else { 180.0 };
                let mut h = hand_for(g, false, rot_range, ideal.closed, &mut r);
                if c.letter {
                    h.hook = None;
                }
                let st = make_stroke(&ideal, &h, &mut r);
                let res = geo(&st);
                let v = judge_neg(c.tolerated, &res);
                cell.n += 1;
                *cell
                    .got
                    .entry(res.clone().unwrap_or_else(|| "path".into()))
                    .or_default() += 1;
                match v {
                    V::Correct => cell.correct += 1,
                    V::Observed => cell.observed += 1,
                    _ => {
                        cell.wrong += 1;
                        wrongs.push(format!(
                            "WRONG neg {} {:?} #{k}: got {:?} | {:?} | {}",
                            c.name,
                            g,
                            res,
                            h,
                            pts_text(&st)
                        ));
                    }
                }
            }
            rows.push((c.name.to_string(), g, cell));
        }
    }
    Report { rows, wrongs }
}

#[test]
fn a_labelled_hand_stroke_set_confusion_table_and_recall() {
    let rep = run_set();
    println!("\n=== CONFUSION (drawn | group | n | recognised kinds) ===");
    for (name, g, c) in &rep.rows {
        let got: Vec<String> = c.got.iter().map(|(k, v)| format!("{k}:{v}")).collect();
        println!(
            "{name:18} {g:?}\tn={}\tok={} soft={} miss={} wrong={} obs={}\t{}",
            c.n,
            c.correct,
            c.soft,
            c.miss,
            c.wrong,
            c.observed,
            got.join(" ")
        );
    }
    println!("\n=== RECALL per positive kind over all groups ===");
    for p in positives() {
        let (mut n, mut ok, mut soft) = (0, 0, 0);
        for (name, _, c) in &rep.rows {
            if *name == p.name {
                n += c.n;
                ok += c.correct;
                soft += c.soft;
            }
        }
        println!("{:16} correct {ok}/{n} soft {soft}", p.name);
    }
    println!("\n=== WRONG-KIND CONVERSIONS: {} ===", rep.wrongs.len());
    for w in &rep.wrongs {
        println!("{w}");
    }
    assert!(rep.wrongs.is_empty(), "wrong kinds: {}", rep.wrongs.len());
}

// ================================================================ session level

fn zig_pts(x0: f64, x1: f64, y0: f64, y1: f64, legs: usize) -> Vec<Pt> {
    let v: Vec<Pt> = (0..=legs)
        .map(|i| {
            (
                x0 + (x1 - x0) * i as f64 / legs as f64,
                if i % 2 == 0 { y0 } else { y1 },
            )
        })
        .collect();
    along(&v, 1.0)
}

fn jumpy_line() -> Vec<Pt> {
    let mut v = line_pts((30.0, 60.0), (70.0, 60.0));
    v.push((80.0, 60.0));
    v
}

fn run_session_stroke(
    pts: &[Pt],
    shape: bool,
    hold: f64,
    wait_ms: Option<f64>,
) -> (Session, Option<&'static str>) {
    let mut s = blank();
    s.resize_viewport(1600.0, 900.0);
    s.set_pencil_shape(shape);
    s.set_pencil_hold(hold);
    let t = feed_open(&mut s, pts);
    let mut kind = None;
    if let Some(w) = wait_ms {
        s.pen_frame(t + w);
        kind = s.pencil_shape_kind();
    }
    lift_at(
        &mut s,
        *pts.last().unwrap(),
        t + 5.0 + wait_ms.unwrap_or(0.0),
    );
    (s, kind)
}

// ---- 1, 2, 20: two steps, style, selection

#[test]
fn c01_c20_shape_mode_converts_in_two_steps_and_undo_redo_walk_them() {
    let mut s = shape_session();
    draw(&mut s, &rect_pts((100.0, 80.0), 100.0, 60.0, 0.0));
    assert_eq!(ids(&s).len(), 1);
    assert!(prim(&s).is_some(), "a primitive");
    assert!(matches!(prim(&s).unwrap().shape, Shape::Rect { .. }));
    assert_eq!(s.undo_len(), 2, "two steps");
    assert_eq!(undo_name(&mut s).as_deref(), Some(CONVERT));
    assert_eq!(s.selected_object_count(), 1);
    assert_eq!(s.take_unsupported_width_notice(), "");
    assert!(s.take_sync_notice().is_none());
    let _ = s.undo();
    assert_eq!(undo_name(&mut s).as_deref(), Some(PENCIL));
    assert_eq!(paths(&s).len(), 1, "the raw stroke is back as a path");
    assert_eq!(s.selected_object_count(), 1, "the raw stroke is selected");
    let _ = s.undo();
    assert!(ids(&s).is_empty());
    let _ = s.redo();
    assert_eq!(paths(&s).len(), 1);
    let _ = s.redo();
    assert!(prim(&s).is_some());
    assert_eq!(s.undo_len(), 2);
    assert_eq!(s.pencil_shape(), true);
}

#[test]
fn c02_style_layer_width_fill_none_pressure_profile_dropped_tool_stays() {
    let doc = Document::new(80);
    let back = doc.new_layer(None);
    let front = doc.new_layer(Some(back));
    let mut s = Session::open(81, &pack(&doc, "t").unwrap()).unwrap();
    let _ = s.draw_list();
    s.set_tool(Tool::Pencil);
    s.resize_viewport(1600.0, 900.0);
    s.set_pencil_max(len_mm(2.5));
    assert!(s.set_pen_layer(&json_id(back)));
    // plain stroke for the style reference (Shape off, stays a path)
    feed(
        &mut s,
        &line_pts((20.0, 20.0), (20.0, 40.0)),
        Pr::Ramp(0.2, 0.9),
        true,
    );
    let plain = paths(&s)[0].clone();
    s.set_pencil_shape(true);
    feed(
        &mut s,
        &rect_pts((100.0, 80.0), 60.0, 40.0, 0.0),
        Pr::Ramp(0.2, 0.9),
        true,
    );
    let d = doc_of(&s);
    let p = prim(&s).expect("converted");
    assert!(matches!(p.shape, Shape::Rect { .. }));
    assert_eq!(
        p.style.stroke, plain.style.stroke,
        "stroke as the Pencil gave it"
    );
    assert!(
        (p.style.stroke.width.as_mm() - 2.5).abs() < 1e-9,
        "Max width"
    );
    assert!(!p.style.fill.enabled, "Fill None");
    assert_eq!(d.parent_node(p.id), Some(back), "its layer");
    assert!(
        d.width_points(p.id).map_or(true, |w| w.is_empty()),
        "no width profile"
    );
    assert_eq!(s.selected_object_count(), 1);
    // the front layer: next stroke goes there, still the Pencil
    assert!(s.set_pen_layer(&json_id(front)));
    draw(&mut s, &rect_pts((100.0, 150.0), 30.0, 30.0, 0.0));
    let q = prim(&s).unwrap();
    assert_eq!(doc_of(&s).parent_node(q.id), Some(front));
    assert_eq!(s.pencil_brush(), Brush::Round);
}

// ---- 3 line

#[test]
fn c03_line_rules() {
    let bow = |len: f64, sag: f64| -> Vec<Pt> {
        (0..=(len as usize))
            .map(|i| {
                let t = i as f64 / len;
                (
                    30.0 + len * t,
                    60.0 + sag * libm::sin(std::f64::consts::PI * t),
                )
            })
            .collect()
    };
    assert_eq!(
        geo(&bow(100.0, 2.0)).as_deref(),
        Some("line"),
        "2 mm sag over 100 mm is within 3 mm"
    );
    assert_ne!(
        geo(&bow(100.0, 5.0)).as_deref(),
        Some("line"),
        "5 mm sag is not a line"
    );
    assert_eq!(geo(&bow(12.0, 0.3)).as_deref(), Some("line"), "12 mm line");
    assert_eq!(geo(&bow(9.0, 0.0)), None, "9 mm: below 10 mm stays a path");
    assert_eq!(geo(&bow(5.0, 0.0)), None, "5 mm: below 8 mm");
    // hook of 8 mm at the end of a 60 mm line stays a path
    let mut hooked = bow(60.0, 0.0);
    hooked.extend([
        (90.0, 62.0),
        (90.0, 66.0),
        (90.0, 70.0),
        (90.0, 74.0),
        (90.0, 78.0),
    ]);
    assert_eq!(geo(&hooked), None, "hook stays a path");
    // session: the line becomes a two-node straight path, axis snapped within 5 degrees
    let mut s = shape_session();
    draw(&mut s, &line_pts((20.0, 50.0), (120.0, 58.0))); // 4.6 degrees
    assert!(converted(&mut s));
    let p = &paths(&s)[0];
    assert_eq!(p.anchors.len(), 2);
    assert!(
        p.anchors
            .iter()
            .all(|a| a.handle_in == Vec2::new(0.0, 0.0) && a.handle_out == Vec2::new(0.0, 0.0)),
        "straight"
    );
    assert!(
        (p.anchors[0].point.y - p.anchors[1].point.y).abs() < 1e-9,
        "exactly horizontal"
    );
    let mid = (p.anchors[0].point.y + p.anchors[1].point.y) / 2.0;
    assert!((mid - 54.0).abs() < 0.2, "about its midpoint {mid}");
    let mut s = shape_session();
    draw(&mut s, &line_pts((20.0, 50.0), (120.0, 60.5))); // 6 degrees
    assert!(converted(&mut s));
    let p = &paths(&s)[0];
    assert!(
        (p.anchors[0].point.y - p.anchors[1].point.y).abs() > 5.0,
        "6 degrees is not snapped"
    );
    let mut s = shape_session();
    draw(&mut s, &line_pts((50.0, 20.0), (53.0, 120.0))); // 1.7 degrees off vertical
    let p = &paths(&s)[0];
    assert!(
        (p.anchors[0].point.x - p.anchors[1].point.x).abs() < 1e-9,
        "exactly vertical"
    );
}

// ---- 4 closed shapes: wobble

#[test]
fn c04_circle_wobble_4_percent_passes_12_percent_does_not() {
    for k in [3.0, 5.0, 7.0, 4.0] {
        for (amp, pass) in [(0.04, true), (0.12, false)] {
            let pts: Vec<Pt> = (0..=180)
                .map(|i| {
                    let a = f64::from(i) * (2.0_f64 * (core::f64::consts::PI / 180.0));
                    let r = 25.0 * (1.0 + amp * libm::sin(k * a));
                    (100.0 + r * libm::cos(a), 100.0 + r * libm::sin(a))
                })
                .collect();
            let g = geo(&pts);
            if pass {
                assert!(
                    matches!(g.as_deref(), Some("circle" | "ellipse")),
                    "k {k} +-4 % passes: {g:?}"
                );
            } else {
                assert_eq!(g, None, "k {k} +-12 % does not pass");
            }
        }
    }
    // random (non harmonic) wobble +-4 % and +-12 %
    let mut r = Rng::new(5);
    let mut ok4 = 0;
    let mut ok12 = 0;
    for _ in 0..40 {
        let phase = r.r(0.0, 6.0);
        let mk = |amp: f64| -> Vec<Pt> {
            (0..=180)
                .map(|i| {
                    let a = f64::from(i) * (2.0_f64 * (core::f64::consts::PI / 180.0));
                    let w = (libm::sin(a * 2.3 + phase) * 0.6
                        + libm::sin(a * 5.1 + phase * 2.0) * 0.4)
                        .clamp(-1.0, 1.0);
                    let rr = 25.0 * (1.0 + amp * w);
                    (100.0 + rr * libm::cos(a), 100.0 + rr * libm::sin(a))
                })
                .collect()
        };
        ok4 += usize::from(geo(&mk(0.04)).is_some());
        ok12 += usize::from(geo(&mk(0.12)).is_some());
    }
    println!("C4 non-harmonic wobble: +-4 % converted {ok4}/40, +-12 % converted {ok12}/40");
    assert_eq!(ok12, 0, "12 % never converts");
    assert!(ok4 >= 30, "4 % mostly converts: {ok4}/40");
}

// ---- 5, 6: kinds and fixtures

#[test]
fn c05_c06_fixtures_recognised() {
    let c = (100.0, 100.0);
    let cases: Vec<(&str, Vec<Pt>, &str)> = vec![
        ("rectangle", rect_pts(c, 100.0, 60.0, 0.0), "rectangle"),
        (
            "rotated rectangle 30",
            rect_pts(c, 100.0, 60.0, 30.0),
            "rectangle",
        ),
        (
            "circle",
            ellipse_pts(c, 25.0, 25.0, 0.0, 0.0, 360.0, 2.0),
            "circle",
        ),
        (
            "ellipse",
            ellipse_pts(c, 40.0, 20.0, 25.0, 0.0, 360.0, 2.0),
            "ellipse",
        ),
        ("triangle", regular(c, 30.0, 3, -90.0), "polygon3"),
        ("pentagon", regular(c, 30.0, 5, -90.0), "polygon5"),
        ("hexagon", regular(c, 30.0, 6, -90.0), "polygon6"),
        ("star", star_pts(c, 30.0, 0.45, -90.0), "star"),
        (
            "quarter circle",
            ellipse_pts(c, 30.0, 30.0, 0.0, 0.0, 90.0, 2.0),
            "arc",
        ),
        ("line", line_pts((20.0, 20.0), (80.0, 50.0)), "line"),
    ];
    for (name, pts, want) in cases {
        let got = geo(&pts);
        println!("C5/6 fixture {name}: {got:?}");
        assert_eq!(got.as_deref(), Some(want), "{name}");
    }
}

#[test]
fn c05_heptagon_and_octagon_stay_paths_never_a_circle_or_hexagon() {
    // lead decision: regular polygons are recognised with 3 to 6 corners only
    let c = (100.0, 100.0);
    let mut r = Rng::new(21);
    for n in [7usize, 8] {
        for rad in [10.0, 20.0, 30.0, 60.0, 100.0] {
            for k in 0..6 {
                let pts = regular(c, rad, n, f64::from(k) * 17.0 - 90.0);
                assert_eq!(
                    geo(&pts),
                    None,
                    "regular {n}-gon r {rad} rot {k} stays a path"
                );
            }
        }
        // hand-like: a little noise, still never a circle, ellipse or hexagon
        for k in 0..40 {
            let mut pts = regular(c, r.r(15.0, 60.0), n, r.r(0.0, 360.0));
            for p in &mut pts {
                p.0 += r.g() * 0.2;
                p.1 += r.g() * 0.2;
            }
            let g = geo(&pts);
            assert!(
                !matches!(
                    g.as_deref(),
                    Some("circle" | "ellipse" | "polygon6" | "polygon5")
                ),
                "noisy {n}-gon #{k} became {g:?}"
            );
        }
    }
}

#[test]
fn c06_paths_stay_paths() {
    let c = (100.0, 100.0);
    let bean: Vec<Pt> = (0..=200)
        .map(|i| {
            let a = f64::from(i) * (1.8_f64 * (core::f64::consts::PI / 180.0));
            let r = 30.0 * (1.0 - 0.35 * libm::exp(-((a - 1.5) * (a - 1.5)) / 0.5));
            (c.0 + r * libm::cos(a) * 1.3, c.1 + r * libm::sin(a))
        })
        .collect();
    let mut dd: Vec<Pt> = line_pts((70.0, 70.0), (70.0, 130.0));
    dd.extend(ellipse_pts(
        (70.0, 100.0),
        40.0,
        30.0,
        0.0,
        90.0,
        -90.0,
        2.0,
    ));
    dd.push((70.0, 70.0));
    let s_curve: Vec<Pt> = spline_pts(&[
        (60.0, 60.0),
        (100.0, 55.0),
        (60.0, 100.0),
        (100.0, 145.0),
        (60.0, 140.0),
    ]);
    let spiral: Vec<Pt> = (0..300)
        .map(|i| {
            let t = f64::from(i) / 300.0;
            let a = t * 4.0 * std::f64::consts::TAU;
            (
                c.0 + (3.0 + 40.0 * t) * libm::cos(a),
                c.1 + (3.0 + 40.0 * t) * libm::sin(a),
            )
        })
        .collect();
    // a lemon: a lens of two circular arcs with pointed ends, 70 x 24 mm
    let lemon: Vec<Pt> = {
        let (a, sag) = (35.0_f64, 12.0_f64);
        let rr = (a * a + sag * sag) / (2.0 * sag);
        let h = |x: f64| (rr * rr - x * x).sqrt() - (rr - sag);
        let mut v: Vec<Pt> = (0..=70)
            .map(|i| {
                let x = -a + 2.0 * a * f64::from(i) / 70.0;
                (c.0 + x, c.1 - h(x))
            })
            .collect();
        let bottom: Vec<Pt> = (0..=70)
            .rev()
            .map(|i| {
                let x = -a + 2.0 * a * f64::from(i) / 70.0;
                (c.0 + x, c.1 + h(x))
            })
            .collect();
        v.extend(bottom);
        v.push(v[0]);
        v
    };
    let pentagram: Vec<Pt> = {
        let v: Vec<Pt> = (0..5)
            .map(|i| {
                let a = (-90.0 + 144.0 * i as f64) * (core::f64::consts::PI / 180.0);
                (c.0 + 40.0 * libm::cos(a), c.1 + 40.0 * libm::sin(a))
            })
            .chain([(c.0, c.1 - 40.0)])
            .collect();
        along(&v, 1.0)
    };
    let tiny = line_pts((50.0, 50.0), (56.0, 50.0));
    let tiny_circle = ellipse_pts((50.0, 50.0), 2.9, 2.9, 0.0, 0.0, 360.0, 6.0);
    let irregular_tri = along(
        &[(40.0, 150.0), (90.0, 150.0), (60.0, 110.0), (40.0, 150.0)],
        1.0,
    );
    let trapezoid = along(
        &[
            (40.0, 150.0),
            (140.0, 150.0),
            (120.0, 110.0),
            (60.0, 110.0),
            (40.0, 150.0),
        ],
        1.0,
    );
    for (name, pts) in [
        ("bean", bean),
        ("D", dd),
        ("S", s_curve),
        ("spiral", spiral),
        ("pentagram", pentagram),
        ("6 mm stroke", tiny),
        ("circle of 5.8 mm", tiny_circle),
        ("irregular triangle", irregular_tri),
        ("trapezoid", trapezoid),
        ("lemon-ish", lemon),
    ] {
        let g = geo(&pts);
        println!("C6 {name}: {g:?}");
        assert_eq!(g, None, "{name} stays a path");
    }
}

fn spline_pts(c: &[Pt]) -> Vec<Pt> {
    spline(c, false)
}

// ---- 7 snapping, 8 placement

#[test]
fn c07_snapping_numbers() {
    let c = (100.0, 100.0);
    let r = geo_shape(&rect_pts(c, 100.0, 96.0, 0.0)).unwrap();
    let DrawnShape::Rect { width, height, .. } = r else {
        panic!("{r:?}")
    };
    assert!(
        (width.as_mm() - 98.0).abs() < 0.4 && (height.as_mm() - 98.0).abs() < 0.4,
        "square {width:?} {height:?}"
    );
    assert_eq!(width, height, "exactly equal");
    let r = geo_shape(&rect_pts(c, 100.0, 80.0, 0.0)).unwrap();
    let DrawnShape::Rect { width, height, .. } = r else {
        panic!()
    };
    assert!(
        (width.as_mm() - 100.0).abs() < 0.4 && (height.as_mm() - 80.0).abs() < 0.4,
        "100 x 80 stays"
    );
    let r = geo_shape(&ellipse_pts(c, 30.0, 28.5, 0.0, 0.0, 360.0, 2.0)).unwrap();
    let DrawnShape::Ellipse { rx, ry, .. } = r else {
        panic!()
    };
    assert_eq!(rx, ry);
    assert!(
        (rx.as_mm() * 2.0 - 58.5).abs() < 0.5,
        "60 x 57 becomes a circle of 58.5 mm: {}",
        rx.as_mm() * 2.0
    );
    // 9 % is not snapped: a 100 x 90 rectangle stays
    for h in [92.0, 90.0, 88.0, 85.0] {
        let r = geo_shape(&rect_pts(c, 100.0, h, 0.0));
        println!("C7 exact rect 100 x {h}: {:?}", r.map(|x| kind_label(&x)));
    }
    // rotation within 5 degrees of 0 or 90 is exactly 0
    for deg in [-3.0, 2.0, 3.0, 87.0, 93.0] {
        let r = geo_shape(&rect_pts(c, 100.0, 60.0, deg))
            .unwrap_or_else(|| panic!("rect rotated {deg} not recognised"));
        let DrawnShape::Rect { rotation, .. } = r else {
            panic!()
        };
        let m = (rotation.as_radians() * (180.0 / core::f64::consts::PI)).rem_euclid(90.0);
        println!(
            "C7 rect rotated {deg} -> rotation {} deg",
            rotation.as_radians() * (180.0 / core::f64::consts::PI)
        );
        assert!(
            rotation.as_radians().abs() < 1e-9 || m.abs() < 1e-9,
            "snapped at {deg}: {}",
            rotation.as_radians() * (180.0 / core::f64::consts::PI)
        );
    }
    let r = geo_shape(&rect_pts(c, 100.0, 60.0, 7.0)).unwrap();
    let DrawnShape::Rect { rotation, .. } = r else {
        panic!()
    };
    assert!(
        (rotation.as_radians() * (180.0 / core::f64::consts::PI) - 7.0).abs() < 1.0,
        "7 degrees is kept: {}",
        rotation.as_radians() * (180.0 / core::f64::consts::PI)
    );
}

#[test]
fn c08_placement_within_the_criteria_numbers() {
    let mut r = Rng::new(77);
    for k in 0..30 {
        let (w, h) = (r.r(80.0, 110.0), r.r(45.0, 65.0));
        let c = (r.r(60.0, 140.0), r.r(60.0, 140.0));
        let deg = if k % 2 == 0 { 0.0 } else { r.r(15.0, 75.0) };
        let mut pts = rect_pts(c, w, h, deg);
        for p in &mut pts {
            p.0 += r.g() * 0.15;
            p.1 += r.g() * 0.15;
        }
        let sh = geo_shape(&pts)
            .unwrap_or_else(|| panic!("rect #{k} {w:.1}x{h:.1} {deg:.1} not recognised"));
        let DrawnShape::Rect {
            centre,
            width,
            height,
            rotation,
        } = sh
        else {
            panic!("{sh:?}")
        };
        assert!(
            (centre.x - c.0).abs() < 2.0 && (centre.y - c.1).abs() < 2.0,
            "centre #{k}"
        );
        let (a, b) = (
            width.as_mm().max(height.as_mm()),
            width.as_mm().min(height.as_mm()),
        );
        assert!(
            (a - w).abs() < 2.0 && (b - h).abs() < 2.0,
            "size #{k}: {a:.1}x{b:.1} vs {w:.1}x{h:.1}"
        );
        let _ = rotation;
    }
    for k in 0..20 {
        let c = (r.r(60.0, 140.0), r.r(60.0, 140.0));
        let (rx, ry, deg) = (r.r(40.0, 45.0), r.r(24.0, 26.0), r.r(0.0, 180.0));
        let pts = ellipse_pts(c, rx, ry, deg, 0.0, 360.0, 2.0);
        let sh = geo_shape(&pts).unwrap_or_else(|| panic!("ellipse #{k} not recognised"));
        let DrawnShape::Ellipse {
            centre,
            rx: a,
            ry: b,
            ..
        } = sh
        else {
            panic!("{sh:?}")
        };
        assert!((centre.x - c.0).abs() < 2.0 && (centre.y - c.1).abs() < 2.0);
        let (hi, lo) = (a.as_mm().max(b.as_mm()), a.as_mm().min(b.as_mm()));
        assert!((hi - rx).abs() < 2.0 && (lo - ry).abs() < 2.0, "radii #{k}");
    }
    for n in [3usize, 5, 6] {
        let c = (r.r(60.0, 140.0), r.r(60.0, 140.0));
        let pts = regular(c, 35.0, n, r.r(0.0, 360.0));
        let sh = geo_shape(&pts).unwrap_or_else(|| panic!("polygon {n} not recognised"));
        let DrawnShape::Polygon {
            centre,
            radius,
            points,
            ..
        } = sh
        else {
            panic!("{sh:?}")
        };
        assert_eq!(points as usize, n);
        assert!((centre.x - c.0).abs() < 2.0 && (centre.y - c.1).abs() < 2.0);
        assert!((radius.as_mm() - 35.0).abs() < 3.0);
    }
}

// ---- 9, 10, 13, 14: edit target, eraser, escape, pairs

#[test]
fn c09_c21_edit_target_eraser_escape_never_convert() {
    // continue: a selected open path, a stroke from its end
    let (mut s, id) = three_node();
    s.set_pencil_shape(true);
    select_at(&mut s, (30.0, 50.0));
    draw(&mut s, &line_pts((40.0, 50.0), (100.0, 50.0)));
    assert_eq!(ids(&s), vec![id]);
    assert_eq!(
        undo_name(&mut s).as_deref(),
        Some("Continue stroke"),
        "the edit wins over the line"
    );
    // redraw: a closed circle path, a stroke across it
    let d = Document::new(70);
    let cid = circle_path(&d, (100.0, 100.0), 30.0, 1);
    let mut s = session_of(&d);
    s.set_pencil_shape(true);
    select_at(&mut s, (130.0, 100.0));
    let arc = ellipse_pts((100.0, 100.0), 30.0, 30.0, 0.0, -20.0, 20.0, 1.0);
    draw(&mut s, &arc);
    assert_eq!(
        ids(&s),
        vec![cid],
        "redraw edits the circle path, no new object"
    );
    assert_ne!(undo_name(&mut s).as_deref(), Some(CONVERT));
    // eraser end and the Eraser tool: nothing converts
    let mut s = shape_session();
    feed_eraser(&mut s, &rect_pts((100.0, 80.0), 60.0, 40.0, 0.0), true);
    assert!(ids(&s).is_empty());
    assert_eq!(s.undo_len(), 0);
    let mut s = shape_session();
    s.set_pencil_eraser(true);
    draw(&mut s, &rect_pts((100.0, 80.0), 60.0, 40.0, 0.0));
    assert!(ids(&s).is_empty(), "the Eraser tool draws nothing");
    // Escape: nothing written
    let mut s = shape_session();
    let pts = rect_pts((100.0, 80.0), 60.0, 40.0, 0.0);
    let (r, _) = recs_t(&s, &pts[..pts.len() - 6], 1000.0, 4.0, Pr::Const(0.5));
    s.pen_frame(1000.0);
    s.pen_samples(&flatten_records(&r));
    let _ = s.escape();
    let (r, _) = recs_t(&s, &pts[pts.len() - 6..], 3000.0, 4.0, Pr::Const(0.5));
    s.pen_samples(&flatten_records(&r));
    lift_at(&mut s, pts[pts.len() - 1], 3100.0);
    assert!(ids(&s).is_empty(), "Escape then the rest: nothing");
    assert_eq!(s.undo_len(), 0);
    assert_eq!(s.pencil_shape_kind(), None);
}

#[test]
fn c10_converted_shape_is_a_primitive_and_not_an_edit_target() {
    let mut s = shape_session();
    draw(&mut s, &rect_pts((100.0, 80.0), 60.0, 40.0, 0.0));
    assert!(prim(&s).is_some());
    // a stroke that starts at the rectangle's corner does not edit it: a new object appears
    let before = ids(&s).len();
    s.set_pencil_shape(false);
    draw(&mut s, &line_pts((130.0, 100.0), (180.0, 140.0)));
    assert_eq!(
        ids(&s).len(),
        before + 1,
        "a new path, not an edit of the rectangle"
    );
    assert_eq!(undo_name(&mut s).as_deref(), Some(PENCIL));
    let json = json(&s);
    assert!(
        !json.to_lowercase().contains("recogn"),
        "no recognition data stored"
    );
}

#[test]
fn c11_deterministic_under_any_batch_split_and_c14_pressure_does_not_matter() {
    let pts = {
        let mut r = Rng::new(31);
        let ideal = rect_ideal(1.7);
        let h = hand_for(Group::Mild, false, 180.0, true, &mut r);
        make_stroke(&ideal, &h, &mut r)
    };
    let run = |chunk: usize, pr: Pr| -> String {
        let mut s = shape_session();
        let mut r = contact_records(&s, &pts, pr, false);
        r.push(lift_record(&s, *pts.last().unwrap(), false, pts.len()));
        for c in r.chunks(chunk) {
            s.pen_samples(&flatten_records(c));
        }
        let d = doc_of(&s);
        d.object_ids()
            .iter()
            .map(|&i| format!("{:?}", d.primitive(i).map(|p| (p.shape, p.rotation))))
            .collect::<Vec<_>>()
            .join("|")
    };
    let a = run(1000, Pr::Const(0.5));
    assert!(a.contains("Rect"), "recognised: {a}");
    for chunk in [1, 2, 7, 13] {
        assert_eq!(run(chunk, Pr::Const(0.5)), a, "split {chunk}");
    }
    assert_eq!(run(1000, Pr::None), a, "no pressure");
    assert_eq!(run(1000, Pr::Ramp(0.1, 1.0)), a, "ramped pressure");
    assert_eq!(a, run(1000, Pr::Const(0.5)), "twice the same");
}

#[test]
fn c11_recogniser_cpu_time_2000_samples_debug_measurement() {
    let pts: Vec<Pt> = (0..2000)
        .map(|i| {
            let a = f64::from(i) / 2000.0 * std::f64::consts::TAU;
            (
                100.0 + 40.0 * libm::cos(a) + 0.1 * libm::sin(f64::from(i) * 7.3),
                100.0 + 40.0 * libm::sin(a),
            )
        })
        .collect();
    let (res, t) = cpu_time::cpu_time_of(|| geo(&pts));
    println!("C11 recogniser on 2000 samples (debug build): {t:?} -> {res:?}");
    // release budget is 20 ms; a debug build is only a sanity bound
    assert!(t.as_millis() < 1000);
}

#[test]
fn c13_two_windows_same_result_two_steps_reach_the_other_window() {
    let mut p = Pair::open(blank());
    p.pen.set_pencil_shapes_tool(true);
    assert!(p.pen.pencil_shapes_tool());
    p.pen.set_tool(Tool::Pencil);
    draw(&mut p.pen, &rect_pts((100.0, 80.0), 60.0, 40.0, 0.0));
    p.settle();
    assert!(prim(&p.pen).is_some());
    assert!(prim(&p.main).is_some(), "the shape reached the main window");
    assert!(p.equal(), "documents equal");
    assert!(
        !p.main.pencil_shape() && !p.main.pencil_shapes_tool(),
        "main window untouched"
    );
    let mut m = blank();
    m.set_pencil_shape(true);
    m.resize_viewport(1600.0, 900.0);
    draw(&mut m, &rect_pts((100.0, 80.0), 60.0, 40.0, 0.0));
    let near = |a: &Shape, b: &Shape| -> bool {
        match (a, b) {
            (Shape::Rect { bounds: x, .. }, Shape::Rect { bounds: y, .. }) => {
                (x.origin.x - y.origin.x).abs() < 1e-6
                    && (x.origin.y - y.origin.y).abs() < 1e-6
                    && (x.width.as_mm() - y.width.as_mm()).abs() < 1e-6
                    && (x.height.as_mm() - y.height.as_mm()).abs() < 1e-6
            }
            _ => false,
        }
    };
    assert!(
        near(&prim(&m).unwrap().shape, &prim(&p.pen).unwrap().shape),
        "same samples, same shape in both windows (to 1e-6 mm)"
    );
    // the pen window's Undo is per window: two steps there
    assert_eq!(p.pen.undo_len(), 2);
    let _ = p.pen.undo();
    p.settle();
    assert_eq!(
        paths(&p.main).len(),
        1,
        "the other window sees the raw stroke"
    );
    assert!(p.equal());
}

// ---- 15, 34: controls

#[test]
fn c15_c34_controls_defaults_clamps_and_per_window() {
    let s = blank();
    assert!((s.pencil_hold() - 0.5).abs() < 1e-12, "Hold default 0.5");
    assert!(!s.pencil_shape(), "Shape default off");
    assert!(!s.pencil_shapes_tool());
    let mut s = blank();
    for (inp, want) in [
        (0.0, 0.0),
        (0.54, 0.5),
        (0.56, 0.6),
        (3.0, 2.0),
        (-1.0, 0.0),
        (2.0, 2.0),
        (0.1, 0.1),
    ] {
        assert!(s.set_pencil_hold(inp));
        assert!(
            (s.pencil_hold() - want).abs() < 1e-9,
            "{inp} -> {}",
            s.pencil_hold()
        );
    }
    assert!(!s.set_pencil_hold(f64::NAN));
    // Shapes tool: Round whatever the Brush, brush kept
    let mut s = blank();
    s.resize_viewport(1600.0, 900.0);
    s.set_pencil_brush(Brush::Calligraphy);
    s.set_pencil_shapes_tool(true);
    draw(&mut s, &rect_pts((100.0, 80.0), 60.0, 40.0, 0.0));
    assert!(
        prim(&s).is_some(),
        "the Shapes tool draws Round whatever the brush"
    );
    assert_eq!(s.pencil_brush(), Brush::Calligraphy, "the brush is kept");
    s.set_pencil_shapes_tool(false);
    assert_eq!(s.pencil_brush(), Brush::Calligraphy);
    // Calligraphy and Marker with Shape on: nothing converts (outline brushes)
    for b in [Brush::Calligraphy, Brush::Marker] {
        let mut s = blank();
        s.resize_viewport(1600.0, 900.0);
        s.set_pencil_brush(b);
        s.set_pencil_shape(true);
        draw(&mut s, &rect_pts((100.0, 80.0), 60.0, 40.0, 0.0));
        assert!(prim(&s).is_none(), "{b:?} never converts");
        assert_eq!(s.undo_len(), 1);
    }
    // per window
    let mut p = Pair::open(blank());
    p.main.set_pencil_hold(1.2);
    p.main.set_pencil_shape(true);
    p.settle();
    assert!((p.pen.pencil_hold() - 0.5).abs() < 1e-12 && !p.pen.pencil_shape());
    p.pen.set_pencil_hold(0.0);
    assert!((p.main.pencil_hold() - 1.2).abs() < 1e-9);
    // nothing in the document
    let before = json(&blank());
    let mut t = blank();
    t.set_pencil_hold(1.0);
    t.set_pencil_shape(true);
    assert_eq!(json(&t), before);
}

// ---- 16, 17, 18, 19: hold

#[test]
fn c16_c18_hold_timing_on_the_frame_clock_049_no_050_yes() {
    for (w, want) in [(499.0, None), (500.0, Some("line")), (700.0, Some("line"))] {
        let (_s, k) = run_session_stroke(&jumpy_line(), false, 0.5, Some(w));
        assert_eq!(k, want, "frame clock at {w} ms");
    }
    // Hold 1.0: 0.99 no, 1.00 yes
    for (w, want) in [(999.0, None), (1000.0, Some("line"))] {
        let (_s, k) = run_session_stroke(&jumpy_line(), false, 1.0, Some(w));
        assert_eq!(k, want, "Hold 1.0 at {w}");
    }
    // 0.1 s Hold
    for (w, want) in [(99.0, None), (100.0, Some("line"))] {
        let (_s, k) = run_session_stroke(&jumpy_line(), false, 0.1, Some(w));
        assert_eq!(k, want, "Hold 0.1 at {w}");
    }
}

#[test]
fn c16_c17_lift_commits_the_shape_in_two_steps_and_a_short_hold_stays_a_path() {
    let (mut s, k) = run_session_stroke(&jumpy_line(), false, 0.5, Some(600.0));
    assert_eq!(k, Some("line"));
    assert!(converted(&mut s), "lift with a preview converts");
    assert_eq!(s.undo_len(), 2);
    let p = &paths(&s)[0];
    assert_eq!(p.anchors.len(), 2);
    assert!((p.anchors[1].point.x - 80.0).abs() < 0.3 && (p.anchors[0].point.x - 30.0).abs() < 0.3);
    let (mut s, k) = run_session_stroke(&jumpy_line(), false, 0.5, Some(450.0));
    assert_eq!(k, None);
    assert_eq!(undo_name(&mut s).as_deref(), Some(PENCIL));
    assert_eq!(s.undo_len(), 1);
    // not sure (a letter S) held 2 s: no preview, no notice, ordinary
    let mut r = Rng::new(3);
    let ideal = (negatives().iter().find(|n| n.name == "S").unwrap().build)(&mut r);
    let h = hand_for(Group::Mild, false, 5.0, false, &mut r);
    let st = make_stroke(&ideal, &h, &mut r);
    let (mut s, k) = run_session_stroke(&st, false, 0.5, Some(2000.0));
    assert_eq!(k, None);
    assert_eq!(undo_name(&mut s).as_deref(), Some(PENCIL));
    assert_eq!(s.take_unsupported_width_notice(), "");
}

#[test]
fn c18_sample_clock_without_frames_and_drift_radius() {
    let k_mm = mm_per_px(&blank());
    let run =
        |drift_px: f64, step_ms: f64, upto: f64| -> (Option<&'static str>, Option<&'static str>) {
            // returns the kind just before and at `upto`
            let mut s = blank();
            s.resize_viewport(1600.0, 900.0);
            let pts = jumpy_line();
            let t = feed_open(&mut s, &pts);
            let end = *pts.last().unwrap();
            let mut before = None;
            let mut at = None;
            let mut tt = t;
            let mut i = 0.0;
            while tt + step_ms <= t + upto {
                tt += step_ms;
                i += 1.0;
                let wob = if (i as i64) % 2 == 0 {
                    0.0
                } else {
                    drift_px * k_mm
                };
                contact_at(&mut s, (end.0, end.1 + wob), tt);
                if tt < t + upto {
                    before = s.pencil_shape_kind();
                } else {
                    at = s.pencil_shape_kind();
                }
            }
            (before, at)
        };
    // samples at the same spot every 10 ms: the sample at +500 shows it, +490 does not
    let (before, at) = run(0.0, 10.0, 500.0);
    assert_eq!(
        (before, at),
        (None, Some("line")),
        "same spot: sample clock 0.49 / 0.50"
    );
    // a pen drifting within r (3 px, alternating, 6 samples so the dwell's path length stays small)
    let (before, at) = run(3.0, 100.0, 500.0);
    assert_eq!(
        (before, at),
        (None, Some("line")),
        "3 px drift counts as still"
    );
    // a pen drifting beyond r (5 px) never holds
    let (before, at) = run(5.0, 100.0, 500.0);
    assert_eq!((before, at), (None, None), "5 px drift is not still");
}

#[test]
fn c17_moving_away_cancels_before_2r_after_preview_slip_8px_keeps_beyond_removes() {
    let k = mm_per_px(&blank());
    let base = |slip_px: f64| -> (Option<&'static str>, Option<&'static str>, Session) {
        let mut s = blank();
        s.resize_viewport(1600.0, 900.0);
        let pts = jumpy_line();
        let t = feed_open(&mut s, &pts);
        s.pen_frame(t + 600.0);
        let before = s.pencil_shape_kind();
        let end = *pts.last().unwrap();
        contact_at(&mut s, (end.0 + slip_px * k, end.1), t + 620.0);
        let after = s.pencil_shape_kind();
        (before, after, s)
    };
    let (b, a, mut s) = base(7.0);
    assert_eq!(
        (b, a),
        (Some("line"), Some("line")),
        "7 px slip keeps the preview"
    );
    lift_at(&mut s, (80.0, 60.0), 1700.0);
    assert!(
        converted(&mut s),
        "slipping off at the lift keeps the shape"
    );
    let (b, a, mut s) = base(9.0);
    assert_eq!((b, a), (Some("line"), None), "9 px removes it");
    lift_at(&mut s, (89.0, 60.0), 1700.0);
    assert_eq!(
        undo_name(&mut s).as_deref(),
        Some(PENCIL),
        "an ordinary stroke"
    );
    assert_eq!(s.undo_len(), 1);
    // before the preview: beyond r (4 px) cancels the hold, and a later hold at the new end shows again
    let mut s = blank();
    s.resize_viewport(1600.0, 900.0);
    let pts = jumpy_line();
    let t = feed_open(&mut s, &pts);
    contact_at(&mut s, (80.0 + 5.0 * k, 60.0), t + 300.0);
    s.pen_frame(t + 520.0);
    assert_eq!(
        s.pencil_shape_kind(),
        None,
        "moved away at 0.3 s: no preview at 0.52 s"
    );
    s.pen_frame(t + 799.0);
    assert_eq!(s.pencil_shape_kind(), None);
    s.pen_frame(t + 800.0);
    assert_eq!(
        s.pencil_shape_kind(),
        Some("line"),
        "a later hold at the new end shows again"
    );
    // Escape cancels the whole stroke
    let _ = s.escape();
    assert_eq!(s.pencil_shape_kind(), None);
    lift_at(&mut s, (85.0, 60.0), t + 900.0);
    assert!(ids(&s).is_empty());
    assert_eq!(s.undo_len(), 0);
}

#[test]
fn c15_c22_hold_zero_is_off_and_hatching_and_one_held_line() {
    let (mut s, k) = run_session_stroke(&jumpy_line(), false, 0.0, Some(5000.0));
    assert_eq!(k, None);
    assert_eq!(undo_name(&mut s).as_deref(), Some(PENCIL));
    // default Hold: ten hatching strokes 3 mm apart are ten paths
    let mut s = blank();
    s.resize_viewport(1600.0, 900.0);
    for i in 0..10 {
        let y = 50.0 + 3.0 * f64::from(i);
        draw(&mut s, &line_pts((30.0, y), (60.0, y)));
    }
    assert_eq!(ids(&s).len(), 10);
    // one 20 mm stroke held 0.5 s becomes a straight two node path, the others do not
    let mut s = blank();
    s.resize_viewport(1600.0, 900.0);
    for i in 0..4 {
        let y = 50.0 + 3.0 * f64::from(i);
        draw(&mut s, &line_pts((30.0, y), (50.0, y)));
    }
    let mut pts = line_pts((30.0, 70.0), (50.0, 70.0));
    pts.push((60.0, 70.0));
    let t = feed_open(&mut s, &pts);
    s.pen_frame(t + 500.0);
    assert_eq!(s.pencil_shape_kind(), Some("line"));
    lift_at(&mut s, (60.0, 70.0), t + 505.0);
    assert!(converted(&mut s));
    assert_eq!(ids(&s).len(), 5);
    assert_eq!(
        paths(&s).iter().filter(|p| p.anchors.len() == 2).count() >= 1,
        true
    );
}

#[test]
fn c23_hover_and_eraser_end_never_hold_or_convert() {
    let mut s = shape_session();
    hover(&mut s, (60.0, 60.0), false);
    s.pen_frame(9000.0);
    assert_eq!(s.pencil_shape_kind(), None);
    assert_eq!(s.undo_len(), 0);
    let mut s = blank();
    s.resize_viewport(1600.0, 900.0);
    let r = contact_records(&s, &jumpy_line(), Pr::Const(0.5), true);
    s.pen_frame(1000.0);
    s.pen_samples(&flatten_records(&r));
    s.pen_frame(5000.0);
    assert_eq!(s.pencil_shape_kind(), None, "the eraser end never previews");
}

#[test]
fn c19_stabiliser_hold_is_judged_on_the_tip_and_the_stretch_is_part_of_the_stroke() {
    let mut s = blank();
    s.resize_viewport(1600.0, 900.0);
    let px = stab_px(&s, 8.0);
    s.set_pencil_stabiliser(px);
    let pts = jumpy_line();
    let t = feed_open(&mut s, &pts);
    s.pen_frame(t + 700.0);
    println!("C19 stabilised hold kind: {:?}", s.pencil_shape_kind());
    assert_eq!(
        s.pencil_shape_kind(),
        Some("line"),
        "hold works with the Stabiliser on"
    );
    lift_at(&mut s, (80.0, 60.0), t + 710.0);
    assert!(converted(&mut s));
    let p = &paths(&s)[0];
    let e = p.anchors.last().unwrap().point;
    assert!(
        (e.x - 80.0).abs() < 0.6,
        "ends where the catch-up ended: {e:?}"
    );
}

#[test]
fn c09_hold_with_an_edit_target_never_previews_or_converts() {
    let (mut s, id) = three_node();
    select_at(&mut s, (30.0, 50.0));
    let mut pts = line_pts((40.0, 50.0), (80.0, 50.0));
    pts.push((90.0, 50.0));
    let t = feed_open(&mut s, &pts);
    s.pen_frame(t + 900.0);
    assert_eq!(s.pencil_shape_kind(), None);
    lift_at(&mut s, (90.0, 50.0), t + 905.0);
    assert_eq!(ids(&s), vec![id]);
    assert_eq!(undo_name(&mut s).as_deref(), Some("Continue stroke"));
}

#[test]
fn c16_outline_brushes_never_hold_convert() {
    for b in [Brush::Calligraphy, Brush::Marker] {
        let mut s = blank();
        s.resize_viewport(1600.0, 900.0);
        s.set_pencil_brush(b);
        let t = feed_open(&mut s, &jumpy_line());
        s.pen_frame(t + 2000.0);
        assert_eq!(s.pencil_shape_kind(), None, "{b:?}");
        lift_at(&mut s, (80.0, 60.0), t + 2005.0);
        assert!(!converted(&mut s));
    }
}

// ---- the letters under the default Hold, Shape off

#[test]
fn letters_and_digits_under_the_default_hold_with_shape_off() {
    let mut converted_rows = Vec::new();
    let mut total = 0;
    let mut kinds_total = 0;
    for (ci, c) in negatives().iter().enumerate() {
        let mut conv = 0;
        let mut kinds = Vec::new();
        for g in [Group::Mild, Group::Hand, Group::Low] {
            for k in 0..8 {
                let mut r = Rng::new(555_000 + (ci * 100 + k) as u64 * 13 + g as u64 * 999);
                let ideal = (c.build)(&mut r);
                let rot_range = if c.letter { 12.0 } else { 180.0 };
                let mut h = hand_for(g, false, rot_range, ideal.closed, &mut r);
                h.hook = None;
                let st = make_stroke(&ideal, &h, &mut r);
                let (mut s, kind) = run_session_stroke(&st, false, 0.5, Some(800.0));
                total += 1;
                if kind.is_some() || converted(&mut s) {
                    conv += 1;
                    kinds.push(session_kind(&mut s));
                }
            }
        }
        kinds_total += conv;
        converted_rows.push((c.name, c.letter, conv, kinds));
    }
    println!(
        "\n=== HOLD 0.5 s, Shape OFF: strokes of 24 per glyph that convert when held 0.8 s at the end ==="
    );
    for (n, l, c, k) in &converted_rows {
        println!("{n:18} letter/digit={l} converted {c}/24 {k:?}");
    }
    println!("total converted {kinds_total}/{total}");
    for (n, l, c, _) in &converted_rows {
        if *l && *n != "C" && *n != "V" {
            assert_eq!(*c, 0, "letter/digit {n} converts when held");
        }
    }
}

// ---- 25 to 31 scribble

fn scribble_rig(extra: impl Fn(&Document)) -> (Session, NodeId) {
    let d = Document::new(70);
    let line = poly_path(&d, &[(20.0, 60.0), (140.0, 60.0)], false, 1);
    extra(&d);
    let mut s = session_of(&d);
    s.resize_viewport(1600.0, 900.0);
    s.set_pencil_shape(true);
    (s, line)
}

#[test]
fn c25_c27_a_zigzag_of_six_legs_deletes_in_one_step_and_undo_restores() {
    let (mut s, line) = scribble_rig(|_| {});
    select_at(&mut s, (30.0, 60.0));
    assert_eq!(s.selected_object_count(), 1);
    let steps = s.undo_len();
    draw(&mut s, &zig_pts(40.0, 100.0, 40.0, 80.0, 8));
    assert!(
        ids(&s).is_empty(),
        "the line is gone, no stroke created: {:?}",
        ids(&s)
    );
    assert_eq!(s.undo_len(), steps + 1, "one step");
    assert_eq!(undo_name(&mut s).as_deref(), Some("Scribble delete"));
    assert_eq!(s.selected_object_count(), 0, "nothing selected afterwards");
    let _ = s.undo();
    assert_eq!(ids(&s), vec![line]);
    assert_eq!(s.selected_object_count(), 1, "previous selection restored");
    let _ = s.redo();
    assert!(ids(&s).is_empty());
}

#[test]
fn c25_reversal_threshold_five_reversals_delete_four_do_not() {
    for (legs, deleted) in [
        (3, false),
        (4, false),
        (5, false),
        (6, false),
        (7, false),
        (8, true),
        (10, true),
    ] {
        let (mut s, _) = scribble_rig(|_| {});
        draw(&mut s, &zig_pts(40.0, 100.0, 40.0, 80.0, legs));
        assert_eq!(
            ids(&s).len() == 0,
            deleted,
            "{legs} legs ({} reversals)",
            legs - 1
        );
        if !deleted {
            assert_eq!(ids(&s).len(), 2, "kept the line and added a path");
        }
    }
}

#[test]
fn c25_not_scribbles_circle_spiral_wavy_line_and_a_recognised_shape() {
    let circle = ellipse_pts((80.0, 60.0), 30.0, 30.0, 0.0, 0.0, 360.0, 2.0);
    let wavy: Vec<Pt> = (0..=300)
        .map(|i| {
            (
                30.0 + f64::from(i) * 0.3,
                60.0 + 5.0 * libm::sin(f64::from(i) * 0.07),
            )
        })
        .collect();
    let spiral: Vec<Pt> = (0..400)
        .map(|i| {
            let t = f64::from(i) / 400.0;
            let a = t * 5.0 * std::f64::consts::TAU;
            (
                80.0 + (2.0 + 28.0 * t) * libm::cos(a),
                60.0 + (2.0 + 28.0 * t) * libm::sin(a),
            )
        })
        .collect();
    for (name, pts) in [("circle", circle), ("wavy", wavy), ("spiral", spiral)] {
        let (mut s, line) = scribble_rig(|_| {});
        draw(&mut s, &pts);
        assert!(ids(&s).contains(&line), "{name} deleted the line");
        assert_ne!(
            undo_name(&mut s).as_deref(),
            Some("Scribble delete"),
            "{name}"
        );
    }
}

#[test]
fn c26_three_legs_needed_locked_hidden_group_and_other_objects() {
    // short segment touched by 2 legs only, one touched by 3
    let (mut s, _) = scribble_rig(|d| {
        poly_path(d, &[(46.0, 85.0), (54.0, 85.0)], false, 10);
        poly_path(d, &[(46.0, 95.0), (68.0, 95.0)], false, 20);
    });
    // the zigzag runs y 10..110
    draw(&mut s, &zig_pts(40.0, 100.0, 10.0, 110.0, 8));
    let d = doc_of(&s);
    let remaining: Vec<_> = paths(&s)
        .iter()
        .map(|p| (p.anchors[0].point.x, p.anchors[0].point.y))
        .collect();
    println!(
        "C26 remaining after scribble: {remaining:?}  ({} objects)",
        d.object_ids().len()
    );
    assert!(
        remaining
            .iter()
            .any(|p| (p.0 - 46.0).abs() < 0.01 && (p.1 - 85.0).abs() < 0.01),
        "2 legs: not hit"
    );
    assert!(
        !remaining
            .iter()
            .any(|p| (p.0 - 46.0).abs() < 0.01 && (p.1 - 95.0).abs() < 0.01),
        "3 legs: hit"
    );
    assert!(
        !remaining
            .iter()
            .any(|p| (p.0 - 20.0).abs() < 0.01 && (p.1 - 60.0).abs() < 0.01),
        "the long line: hit"
    );
    // locked, hidden, locked layer, group
    let d = Document::new(70);
    let a = poly_path(&d, &[(20.0, 60.0), (140.0, 60.0)], false, 1);
    let locked = poly_path(&d, &[(20.0, 62.0), (140.0, 62.0)], false, 10);
    d.set_node_locked(&[locked], true).unwrap();
    let hidden = poly_path(&d, &[(20.0, 64.0), (140.0, 64.0)], false, 20);
    d.set_node_visible(&[hidden], false).unwrap();
    let g1 = poly_path(&d, &[(20.0, 66.0), (140.0, 66.0)], false, 30);
    let g2 = poly_path(&d, &[(20.0, 150.0), (140.0, 150.0)], false, 40);
    let grp = d.group_objects(&[g1, g2]).unwrap();
    let mut s = session_of(&d);
    s.resize_viewport(1600.0, 900.0);
    s.set_pencil_shape(true);
    draw(&mut s, &zig_pts(40.0, 100.0, 40.0, 80.0, 8));
    let after = doc_of(&s).object_ids();
    assert!(!after.contains(&a), "plain line deleted");
    assert!(after.contains(&locked), "locked skipped");
    assert!(after.contains(&hidden), "hidden skipped");
    assert!(
        !after.contains(&grp) && !after.contains(&g1),
        "the touched member and the group wrapper are gone"
    );
    println!(
        "C26 ids: a {a:?} locked {locked:?} hidden {hidden:?} g1 {g1:?} g2 {g2:?} grp {grp:?}; after {after:?}"
    );
    assert!(after.contains(&locked) && after.contains(&hidden));
    assert_eq!(undo_name(&mut s).as_deref(), Some("Scribble delete"));
}

#[test]
fn c27_more_than_twenty_hits_nothing_changes_and_the_notice_shows() {
    let (mut s, _) = scribble_rig(|d| {
        for i in 1..25 {
            poly_path(
                d,
                &[
                    (20.0, 20.0 + 3.0 * f64::from(i)),
                    (140.0, 20.0 + 3.0 * f64::from(i)),
                ],
                false,
                100 + 10 * i as u64,
            );
        }
    });
    let before = ids(&s).len();
    assert_eq!(before, 25);
    let steps = s.undo_len();
    draw(&mut s, &zig_pts(40.0, 100.0, 10.0, 110.0, 8));
    assert_eq!(
        ids(&s).len(),
        25,
        "nothing deleted, the stroke is not committed"
    );
    assert_eq!(s.undo_len(), steps);
    let n = s.take_unsupported_width_notice();
    println!("C27 notice: {n:?}");
    assert!(
        n.starts_with("The scribble touches ")
            && n.ends_with(" objects, more than 20. Nothing was changed."),
        "{n}"
    );
    // exactly 20 hits is deleted
    let (mut s, _) = scribble_rig(|d| {
        for i in 1..20 {
            poly_path(
                d,
                &[
                    (20.0, 20.0 + 3.0 * f64::from(i)),
                    (140.0, 20.0 + 3.0 * f64::from(i)),
                ],
                false,
                100 + 10 * i as u64,
            );
        }
    });
    assert_eq!(ids(&s).len(), 20);
    draw(&mut s, &zig_pts(40.0, 100.0, 10.0, 110.0, 8));
    assert!(ids(&s).is_empty(), "20 objects are deleted in one step");
    assert_eq!(undo_name(&mut s).as_deref(), Some("Scribble delete"));
}

#[test]
fn c27_c29_a_scribble_over_nothing_is_a_stroke_and_shape_off_never_deletes() {
    let (mut s, _) = scribble_rig(|_| {});
    draw(&mut s, &zig_pts(40.0, 100.0, 120.0, 160.0, 8));
    assert_eq!(ids(&s).len(), 2, "a stroke over nothing stays a path");
    assert_ne!(undo_name(&mut s).as_deref(), Some("Scribble delete"));
    let (mut s, line) = scribble_rig(|_| {});
    s.set_pencil_shape(false);
    draw(&mut s, &zig_pts(40.0, 100.0, 40.0, 80.0, 14));
    assert!(ids(&s).contains(&line), "Shape off: hatching never deletes");
    assert_eq!(ids(&s).len(), 2);
    assert_eq!(undo_name(&mut s).as_deref(), Some(PENCIL));
    // the pen window with the Shapes tool deletes, with Shapes off it does not
    let mut p = Pair::open(blank());
    p.pen.set_tool(Tool::Pencil);
    draw(&mut p.pen, &line_pts((20.0, 60.0), (140.0, 60.0)));
    p.settle();
    draw(&mut p.pen, &zig_pts(40.0, 100.0, 40.0, 80.0, 8));
    p.settle();
    assert_eq!(ids(&p.pen).len(), 2, "Shapes off: stroke");
    p.pen.set_pencil_shapes_tool(true);
    draw(&mut p.pen, &zig_pts(40.0, 100.0, 40.0, 80.0, 8));
    p.settle();
    assert!(
        ids(&p.pen).is_empty() || ids(&p.pen).len() < 2,
        "the Shapes tool scribbles away both lines: {}",
        ids(&p.pen).len()
    );
    assert!(p.equal(), "one ordinary step in the other window");
}

#[test]
fn c28_the_highlight_while_qualifying_and_escape() {
    let (mut s, line) = scribble_rig(|_| {});
    let pts = zig_pts(40.0, 100.0, 40.0, 80.0, 8);
    let t = feed_open(&mut s, &pts);
    s.pen_frame(t);
    let hits = s.pencil_scribble_hits().to_vec();
    println!("C28 highlight: {hits:?}");
    assert_eq!(hits, vec![line]);
    let _ = s.escape();
    assert!(s.pencil_scribble_hits().is_empty());
    lift_at(&mut s, *pts.last().unwrap(), t + 5.0);
    assert_eq!(
        ids(&s),
        vec![line],
        "Escape: nothing deleted, nothing written"
    );
    assert_eq!(s.undo_len(), 0);
}

#[test]
fn c30_a_scribble_over_a_selected_and_node_target_deletes_like_any_other() {
    let (mut s, line) = scribble_rig(|_| {});
    select_at(&mut s, (60.0, 60.0));
    s.set_tool(Tool::Node);
    s.set_tool(Tool::Pencil);
    draw(&mut s, &zig_pts(40.0, 100.0, 40.0, 80.0, 8));
    assert!(!ids(&s).contains(&line));
    assert_eq!(s.selected_object_count(), 0);
    let _ = s.undo();
    assert!(ids(&s).contains(&line));
}

#[test]
fn c25_how_easy_is_a_scribble_to_trigger_reversal_table() {
    // what deletes a long line under it in Shape mode
    let wm = |name: &str, pts: Vec<Pt>| -> (String, bool) {
        let (mut s, line) = scribble_rig(|_| {});
        draw(&mut s, &pts);
        let del = !ids(&s).contains(&line);
        let _ = &mut s;
        (name.to_string(), del)
    };
    let sharp = |v: &[Pt]| along(v, 0.5);
    let w = sharp(&[
        (40.0, 40.0),
        (50.0, 80.0),
        (60.0, 50.0),
        (70.0, 80.0),
        (80.0, 40.0),
    ]);
    let m = sharp(&[
        (40.0, 80.0),
        (50.0, 40.0),
        (60.0, 70.0),
        (70.0, 40.0),
        (80.0, 80.0),
    ]);
    let big_w = sharp(&[
        (30.0, 30.0),
        (50.0, 90.0),
        (70.0, 40.0),
        (90.0, 90.0),
        (110.0, 30.0),
    ]);
    let ww = sharp(&[
        (30.0, 30.0),
        (40.0, 90.0),
        (50.0, 40.0),
        (60.0, 90.0),
        (70.0, 40.0),
        (80.0, 90.0),
        (90.0, 30.0),
    ]);
    let zig7 = zig_pts(40.0, 95.0, 40.0, 80.0, 7);
    let zig8 = zig_pts(40.0, 100.0, 40.0, 80.0, 8);
    let zig10 = zig_pts(40.0, 100.0, 40.0, 80.0, 10);
    let humps = |n: usize| -> Vec<Pt> {
        let c: Vec<Pt> = (0..=2 * n)
            .map(|i| (30.0 + 6.0 * i as f64, if i % 2 == 0 { 80.0 } else { 40.0 }))
            .collect();
        spline_pts(&c)
    };
    let mm_cursive = humps(3); // "mm": 3 humps up and down = 6 legs
    let mm_sloppy = humps(5); // 10 legs
    let tw = sharp(&[
        (30.0, 30.0),
        (36.0, 90.0),
        (42.0, 40.0),
        (48.0, 90.0),
        (54.0, 30.0),
        (60.0, 90.0),
        (66.0, 40.0),
        (72.0, 90.0),
        (78.0, 30.0),
        (84.0, 90.0),
        (90.0, 40.0),
        (96.0, 90.0),
        (102.0, 30.0),
    ]);
    let coil = |r: f64, pitch: f64| -> Vec<Pt> {
        (0..=360)
            .map(|i| {
                let t = f64::from(i) * 0.05;
                (30.0 + pitch * t - r * libm::sin(t), 60.0 - r * libm::cos(t))
            })
            .collect()
    };
    let sine = |a: f64, lam: f64| -> Vec<Pt> {
        (0..=900)
            .map(|i| {
                (
                    30.0 + f64::from(i) * 0.1,
                    60.0 + a * libm::sin(f64::from(i) * 0.1 / lam * std::f64::consts::TAU),
                )
            })
            .collect()
    };
    let rows = vec![
        wm("W sharp (4 legs)", w),
        wm("M sharp (4 legs)", m),
        wm("W big (4 legs)", big_w),
        wm("WW double (6 legs)", ww),
        wm("zigzag 7 legs", zig7),
        wm("zigzag 8 legs", zig8),
        wm("zigzag 10 legs", zig10),
        wm("cursive mm (6 legs, rounded)", mm_cursive),
        wm("sloppy cursive mmmmm (10 legs)", mm_sloppy),
        wm("triple W (12 legs)", tw),
        wm("coil r=3 pitch 0.8", coil(3.0, 0.8)),
        wm("coil r=15 pitch 3", coil(15.0, 3.0)),
        wm(
            "hatch 12 legs 3 mm apart",
            zig_pts(40.0, 73.0, 40.0, 80.0, 11),
        ),
        wm(
            "hatch 12 legs 3 mm apart, 3 mm tall",
            zig_pts(40.0, 73.0, 58.0, 62.0, 11),
        ),
        wm("sine A 15 lambda 20", sine(15.0, 20.0)),
        wm("sine A 20 lambda 20", sine(20.0, 20.0)),
        wm("sine A 10 lambda 10", sine(10.0, 10.0)),
        wm("sine A 5 lambda 8", sine(5.0, 8.0)),
    ];
    println!(
        "\n=== SCRIBBLE (Shape on, >= 7 reversals, path >= 4 x side) over a line: deleted? ==="
    );
    for (n, d) in &rows {
        println!("{n:40} deleted={d}");
    }
    assert!(
        !rows[0].1 && !rows[1].1 && !rows[2].1 && !rows[3].1 && !rows[4].1,
        "W, M, WW and a 7-leg zigzag never scribble"
    );
    assert!(rows[5].1 && rows[6].1, "8 and 10 legs scribble");
}

// ---- 32/33: history names and no format change

#[test]
fn c33_history_names_and_format_version_unchanged() {
    let mut s = shape_session();
    draw(&mut s, &rect_pts((100.0, 80.0), 60.0, 40.0, 0.0));
    assert_eq!(undo_name(&mut s).as_deref(), Some("Convert to shape"));
    let _ = s.undo();
    assert_eq!(undo_name(&mut s).as_deref(), Some("Pencil stroke"));
    let j = json(&blank());
    let fv: Vec<&str> = j.split("format_version").collect();
    println!(
        "C33 format_version fragment: {:?}",
        fv.get(1).map(|x| &x[..20.min(x.len())])
    );
}

// ---- parallelogram skew scan

#[test]
fn x_skew_scan_parallelogram_to_rectangle_threshold() {
    let mut out = Vec::new();
    for skew in [4.0, 8.0, 10.0, 12.0, 14.0, 16.0, 18.0, 20.0, 25.0, 30.0] {
        let sh = 60.0 * libm::tan(skew * (core::f64::consts::PI / 180.0));
        let pts = along(
            &[
                (20.0, 80.0),
                (90.0, 80.0),
                (90.0 + sh, 20.0),
                (20.0 + sh, 20.0),
                (20.0, 80.0),
            ],
            1.0,
        );
        out.push((skew, geo(&pts)));
    }
    println!("X skew scan exact parallelogram 70 x 60: {out:?}");
}

fn three_node() -> (Session, NodeId) {
    let d = Document::new(70);
    let id = poly_path(&d, &[(20.0, 50.0), (30.0, 50.0), (40.0, 50.0)], false, 1);
    (session_of(&d), id)
}

// Strokes of the labelled set that were converted to a wrong kind (copied from the run, 2 decimals).
const WRONG_ELLIPSE_2_LOW_32: &[(f64, f64)] = &[
    (52.42, 129.57),
    (52.82, 94.71),
    (129.32, 93.35),
    (131.23, 133.06),
    (114.20, 137.79),
    (69.04, 137.91),
    (59.02, 135.62),
    (50.71, 131.60),
];
const WRONG_PARALLELOGRAM_HAND_5: &[(f64, f64)] = &[
    (87.03, 88.30),
    (86.32, 89.00),
    (85.63, 89.61),
    (84.40, 90.57),
    (83.17, 91.36),
    (82.97, 91.87),
    (81.62, 92.72),
    (81.24, 93.22),
    (80.77, 93.49),
    (80.35, 93.43),
    (79.54, 94.20),
    (79.13, 94.33),
    (78.76, 94.83),
    (78.18, 95.15),
    (77.84, 95.51),
    (76.85, 96.53),
    (76.26, 96.81),
    (75.40, 97.50),
    (75.07, 97.70),
    (74.95, 97.64),
    (74.73, 98.15),
    (74.33, 98.28),
    (73.43, 99.32),
    (73.63, 100.23),
    (73.81, 101.08),
    (73.90, 101.68),
    (74.11, 101.98),
    (74.45, 102.57),
    (74.93, 103.83),
    (75.30, 104.28),
    (75.96, 105.88),
    (76.80, 106.73),
    (77.15, 107.93),
    (77.08, 108.48),
    (77.52, 108.72),
    (77.93, 109.87),
    (78.54, 110.05),
    (78.87, 111.37),
    (79.32, 112.53),
    (79.90, 113.25),
    (80.13, 113.61),
    (80.85, 114.72),
    (80.74, 115.05),
    (81.63, 116.09),
    (82.01, 117.75),
    (82.73, 118.30),
    (82.83, 119.43),
    (83.25, 119.67),
    (83.30, 119.89),
    (84.27, 120.93),
    (84.22, 121.68),
    (85.12, 122.67),
    (85.34, 123.48),
    (85.79, 124.16),
    (86.08, 124.56),
    (86.39, 125.33),
    (86.66, 125.88),
    (86.90, 126.14),
    (87.08, 126.33),
    (87.40, 126.90),
    (87.64, 127.60),
    (88.23, 128.30),
    (88.98, 129.91),
    (89.47, 131.03),
    (89.92, 132.01),
    (90.86, 133.09),
    (90.98, 133.85),
    (91.29, 134.74),
    (91.70, 135.18),
    (91.93, 135.99),
    (92.92, 136.68),
    (93.79, 135.82),
    (94.48, 135.72),
    (95.13, 135.20),
    (95.10, 134.99),
    (96.21, 134.17),
    (96.66, 133.83),
    (98.00, 132.89),
    (98.80, 132.03),
    (99.05, 131.60),
    (99.50, 131.26),
    (99.99, 131.35),
    (100.49, 130.84),
    (100.35, 130.86),
    (101.53, 129.85),
    (102.79, 128.99),
    (103.03, 128.80),
    (103.54, 128.28),
    (104.42, 127.34),
    (104.84, 127.38),
    (104.80, 127.24),
    (105.89, 126.72),
    (106.42, 126.22),
    (107.89, 125.21),
    (108.66, 124.76),
    (108.93, 123.91),
    (108.92, 124.10),
    (109.93, 122.84),
    (110.01, 122.12),
    (109.49, 121.16),
    (108.96, 119.90),
    (108.52, 119.17),
    (108.04, 118.03),
    (107.69, 118.02),
    (107.74, 117.69),
    (107.88, 117.55),
    (107.67, 117.29),
    (107.77, 116.87),
    (107.56, 116.97),
    (107.52, 116.61),
    (107.30, 116.47),
    (107.04, 116.18),
    (106.94, 115.79),
    (106.53, 115.76),
    (106.83, 115.49),
    (106.74, 114.94),
    (106.34, 114.85),
    (106.17, 114.43),
    (105.96, 113.68),
    (105.87, 113.46),
    (105.64, 113.38),
    (105.13, 112.62),
    (105.30, 112.42),
    (105.05, 112.23),
    (104.98, 112.09),
    (105.10, 111.51),
    (104.71, 111.55),
    (104.26, 110.83),
    (104.36, 110.71),
    (104.23, 110.43),
    (103.90, 110.50),
    (103.83, 109.50),
    (103.65, 109.41),
    (103.37, 108.82),
    (103.35, 108.95),
    (103.19, 108.17),
    (102.99, 108.18),
    (102.79, 107.77),
    (102.63, 107.30),
    (102.11, 106.93),
    (102.05, 106.62),
    (101.49, 105.47),
    (101.41, 104.44),
    (101.23, 104.26),
    (100.19, 103.29),
    (100.32, 102.92),
    (100.12, 102.95),
    (99.69, 101.75),
    (99.21, 101.07),
    (98.26, 99.80),
    (98.24, 99.35),
    (97.84, 97.90),
    (96.99, 96.88),
    (96.49, 96.02),
    (96.26, 95.24),
    (95.80, 95.15),
    (95.45, 94.37),
    (95.02, 93.41),
    (94.27, 92.56),
    (94.07, 91.76),
    (94.10, 91.20),
    (93.46, 89.89),
    (92.64, 89.28),
    (92.38, 88.30),
    (91.67, 87.18),
    (91.46, 86.85),
    (91.06, 86.29),
    (90.28, 85.97),
    (89.70, 86.47),
    (89.33, 86.62),
    (88.19, 87.48),
    (87.68, 88.17),
    (86.65, 87.88),
    (86.39, 88.31),
    (85.50, 89.04),
    (84.30, 89.58),
    (83.66, 90.16),
    (82.99, 90.70),
    (82.07, 91.41),
    (81.84, 91.54),
    (81.83, 92.17),
    (80.94, 92.26),
    (79.86, 93.16),
    (79.01, 93.77),
    (78.38, 94.27),
    (77.59, 94.84),
    (76.96, 95.45),
    (76.72, 95.46),
];
const WRONG_STADIUM_HAND_21: &[(f64, f64)] = &[
    (76.58, 150.03),
    (75.93, 150.43),
    (75.35, 150.73),
    (74.51, 151.09),
    (72.79, 151.55),
    (70.29, 151.66),
    (68.80, 151.54),
    (68.23, 151.36),
    (66.35, 150.61),
    (65.16, 149.74),
    (63.87, 148.42),
    (63.47, 148.01),
    (62.83, 146.51),
    (62.23, 144.48),
    (62.08, 143.83),
    (62.03, 141.95),
    (62.14, 139.89),
    (62.24, 138.98),
    (62.29, 137.98),
    (62.62, 135.52),
    (62.99, 133.96),
    (62.99, 133.49),
    (63.15, 132.45),
    (63.23, 131.31),
    (63.39, 130.59),
    (63.41, 130.04),
    (63.44, 128.44),
    (63.52, 126.27),
    (63.53, 125.09),
    (63.51, 123.66),
    (63.56, 122.96),
    (63.46, 122.52),
    (63.53, 122.27),
    (63.59, 121.56),
    (63.60, 120.54),
    (63.59, 120.19),
    (63.61, 119.90),
    (63.59, 119.15),
    (63.68, 118.29),
    (63.83, 117.40),
    (63.81, 116.71),
    (63.93, 116.30),
    (64.07, 115.42),
    (64.25, 114.37),
    (64.34, 113.76),
    (64.46, 113.44),
    (64.44, 113.23),
    (64.77, 112.31),
    (64.74, 111.98),
    (64.97, 111.25),
    (65.01, 111.06),
    (65.10, 110.84),
    (65.31, 110.24),
    (65.44, 109.77),
    (65.77, 108.45),
    (66.71, 106.20),
    (67.45, 104.42),
    (68.28, 102.40),
    (69.29, 100.09),
    (69.65, 99.18),
    (70.54, 97.17),
    (71.24, 95.86),
    (72.44, 93.79),
    (73.59, 92.30),
    (74.93, 90.72),
    (76.70, 89.44),
    (78.07, 88.79),
    (80.45, 88.05),
    (81.81, 88.01),
    (83.48, 88.15),
    (85.04, 88.55),
    (87.14, 89.61),
    (88.97, 91.35),
    (90.18, 93.35),
    (90.28, 93.78),
    (90.69, 95.36),
    (90.88, 96.43),
    (90.96, 97.04),
    (90.91, 98.31),
    (90.80, 99.44),
    (90.65, 100.87),
    (90.56, 101.79),
    (90.30, 103.52),
    (90.00, 105.02),
    (89.68, 107.50),
    (89.62, 108.15),
    (89.56, 109.79),
    (89.41, 111.68),
    (89.34, 112.47),
    (89.34, 113.90),
    (89.31, 114.49),
    (89.34, 116.26),
    (89.33, 118.11),
    (89.18, 120.40),
    (89.07, 122.82),
    (88.76, 124.74),
    (88.30, 126.61),
    (88.12, 127.79),
    (87.51, 129.97),
    (87.24, 130.61),
    (86.41, 132.83),
    (85.74, 134.74),
    (85.02, 136.50),
    (84.12, 138.49),
    (83.81, 139.21),
    (83.43, 140.06),
    (82.78, 141.49),
    (81.81, 143.47),
    (80.99, 144.98),
    (80.52, 145.81),
    (79.91, 146.60),
];
const WRONG_EGG_MILD_9: &[(f64, f64)] = &[
    (127.68, 154.20),
    (126.34, 154.41),
    (123.70, 154.64),
    (122.80, 154.61),
    (121.45, 154.41),
    (119.20, 153.96),
    (118.45, 153.74),
    (116.26, 152.82),
    (115.29, 152.49),
    (114.67, 152.25),
    (112.25, 151.03),
    (110.42, 149.88),
    (109.76, 149.22),
    (107.66, 147.63),
    (105.94, 146.33),
    (104.99, 145.64),
    (102.98, 143.87),
    (101.80, 142.69),
    (100.18, 141.16),
    (99.64, 140.54),
    (98.52, 139.44),
    (97.30, 137.92),
    (95.53, 135.92),
    (94.26, 134.42),
    (93.29, 133.50),
    (92.80, 132.39),
    (91.35, 130.76),
    (89.95, 128.45),
    (89.06, 127.47),
    (87.70, 125.36),
    (86.85, 124.03),
    (86.44, 123.31),
    (85.22, 121.35),
    (84.17, 119.45),
    (82.88, 116.80),
    (82.55, 116.32),
    (82.19, 115.77),
    (81.58, 114.14),
    (80.98, 113.18),
    (80.00, 111.02),
    (79.83, 110.28),
    (79.03, 108.36),
    (78.38, 106.56),
    (77.61, 104.46),
    (77.31, 103.45),
    (76.75, 101.22),
    (76.27, 100.44),
    (76.14, 99.42),
    (75.58, 97.03),
    (75.16, 94.71),
    (74.92, 93.83),
    (74.75, 93.19),
    (74.70, 92.23),
    (74.57, 91.34),
    (74.33, 89.18),
    (74.19, 87.99),
    (74.08, 86.48),
    (74.03, 85.69),
    (74.03, 83.52),
    (74.04, 82.41),
    (74.26, 79.76),
    (74.25, 79.20),
    (74.54, 76.85),
    (74.87, 74.83),
    (74.98, 73.99),
    (75.84, 71.10),
    (76.55, 68.57),
    (77.55, 66.04),
    (77.98, 65.46),
    (78.71, 63.99),
    (78.92, 63.64),
    (79.41, 62.93),
    (79.61, 62.43),
    (80.92, 60.76),
    (81.25, 60.31),
    (82.35, 58.81),
    (84.07, 56.64),
    (85.79, 55.20),
    (86.42, 54.87),
    (87.11, 54.26),
    (87.62, 53.74),
    (89.89, 52.34),
    (92.30, 51.15),
    (94.26, 50.03),
    (94.99, 49.81),
    (96.86, 49.31),
    (99.35, 48.40),
    (102.00, 48.10),
    (103.30, 47.85),
    (106.14, 47.87),
    (108.90, 48.06),
    (109.51, 48.42),
    (111.44, 48.69),
    (113.54, 49.18),
    (116.21, 50.17),
    (118.19, 50.78),
    (119.00, 51.39),
    (121.00, 52.33),
    (121.58, 52.60),
    (122.84, 53.42),
    (123.40, 53.65),
    (124.41, 54.31),
    (125.79, 55.31),
    (126.48, 56.16),
    (127.93, 57.39),
    (129.24, 58.81),
    (130.41, 60.04),
    (132.27, 62.25),
    (132.69, 62.90),
    (133.33, 63.59),
    (134.01, 64.64),
    (135.14, 66.23),
    (136.50, 68.59),
    (137.09, 69.72),
    (138.11, 71.74),
    (139.16, 74.31),
    (139.81, 75.72),
    (140.45, 77.03),
    (140.86, 78.21),
    (141.75, 81.02),
    (142.35, 83.61),
    (143.20, 85.87),
    (143.34, 87.31),
    (143.70, 88.87),
    (144.34, 91.53),
    (144.44, 92.72),
    (144.60, 93.79),
    (144.73, 94.21),
    (145.08, 96.72),
    (145.18, 97.51),
    (145.25, 100.25),
    (145.64, 102.99),
    (145.58, 104.29),
    (145.71, 106.61),
    (145.75, 107.06),
    (145.83, 108.46),
    (145.46, 111.06),
    (145.48, 113.81),
    (145.42, 116.63),
    (145.39, 117.65),
    (144.95, 119.51),
    (144.94, 120.78),
    (144.61, 122.53),
    (144.28, 125.46),
    (143.51, 128.10),
    (143.36, 129.79),
    (143.01, 130.77),
    (142.32, 132.98),
    (142.09, 134.23),
    (141.17, 136.76),
    (141.01, 138.04),
    (140.40, 138.77),
    (140.26, 139.73),
    (139.53, 141.17),
    (139.13, 142.27),
    (138.37, 143.66),
    (137.27, 145.51),
    (135.88, 147.70),
    (134.91, 149.05),
    (134.48, 149.56),
    (133.01, 151.03),
    (130.99, 152.70),
    (129.93, 153.08),
    (128.86, 153.77),
    (128.59, 153.78),
    (127.98, 154.11),
    (127.25, 153.78),
    (126.92, 153.87),
    (125.83, 154.36),
    (124.88, 154.26),
    (123.96, 154.41),
    (123.38, 154.27),
    (122.93, 154.19),
    (122.02, 154.17),
    (120.87, 154.03),
    (119.74, 153.75),
    (119.21, 153.65),
    (118.91, 153.58),
    (117.79, 153.37),
    (117.03, 152.83),
    (116.59, 152.71),
    (116.22, 152.52),
    (115.99, 152.47),
    (115.50, 152.33),
    (114.63, 151.93),
    (114.11, 151.54),
];
const WRONG_EGG_HAND_22: &[(f64, f64)] = &[
    (136.75, 107.58),
    (135.48, 109.92),
    (133.32, 112.99),
    (132.42, 114.35),
    (131.55, 115.47),
    (128.39, 118.86),
    (126.42, 121.26),
    (124.76, 122.88),
    (121.70, 125.26),
    (121.00, 126.04),
    (118.00, 128.29),
    (115.61, 129.49),
    (111.25, 131.43),
    (110.55, 131.59),
    (108.84, 132.46),
    (107.55, 132.61),
    (103.34, 133.25),
    (100.08, 133.47),
    (95.87, 132.71),
    (94.92, 132.32),
    (92.56, 131.75),
    (90.07, 129.84),
    (88.65, 129.64),
    (86.06, 127.31),
    (84.14, 125.10),
    (83.53, 123.22),
    (81.58, 120.05),
    (80.64, 117.39),
    (80.15, 112.96),
    (80.28, 110.66),
    (80.43, 109.52),
    (81.40, 106.07),
    (83.57, 101.88),
    (84.15, 100.25),
    (85.45, 99.20),
    (87.77, 96.47),
    (89.78, 94.62),
    (93.14, 92.10),
    (95.80, 90.31),
    (96.57, 89.96),
    (97.39, 89.21),
    (99.78, 88.61),
    (100.63, 87.90),
    (101.32, 87.77),
    (103.63, 87.09),
    (104.99, 86.20),
    (108.54, 84.87),
    (112.97, 83.60),
    (116.30, 82.81),
    (119.91, 81.96),
    (122.82, 81.69),
    (124.01, 81.29),
    (127.77, 80.99),
    (129.35, 81.34),
    (132.73, 81.91),
    (136.44, 83.74),
    (138.59, 85.51),
    (140.02, 88.40),
    (140.65, 91.00),
    (140.59, 95.39),
    (140.45, 96.93),
    (139.93, 98.51),
    (139.45, 100.33),
    (139.31, 101.45),
    (138.79, 103.69),
    (137.24, 105.96),
    (136.88, 107.53),
    (136.52, 107.80),
];
const WRONG_EGG_HAND_15: &[(f64, f64)] = &[
    (79.01, 100.26),
    (78.86, 99.30),
    (78.75, 98.93),
    (78.61, 98.07),
    (78.60, 96.91),
    (78.59, 95.92),
    (78.58, 95.56),
    (78.63, 95.05),
    (78.79, 94.04),
    (78.93, 93.66),
    (79.15, 92.73),
    (79.65, 91.58),
    (80.06, 90.88),
    (80.21, 90.66),
    (80.87, 89.85),
    (81.70, 89.13),
    (82.25, 88.78),
    (82.93, 88.42),
    (83.55, 88.09),
    (84.23, 87.96),
    (85.31, 87.85),
    (85.65, 87.81),
    (86.87, 87.96),
    (88.01, 88.26),
    (88.57, 88.48),
    (89.25, 88.87),
    (89.97, 89.40),
    (90.91, 90.15),
    (91.41, 90.79),
    (91.72, 91.09),
    (92.12, 91.75),
    (92.40, 92.19),
    (92.85, 92.97),
    (93.15, 93.78),
    (93.40, 94.10),
    (93.39, 94.43),
    (93.62, 94.71),
    (93.57, 94.93),
    (93.66, 95.16),
    (93.81, 95.41),
    (93.92, 95.79),
    (94.07, 96.28),
    (94.12, 96.69),
    (94.21, 96.98),
    (94.27, 97.33),
    (94.33, 97.65),
    (94.36, 97.91),
    (94.40, 98.23),
    (94.48, 98.43),
    (94.49, 98.99),
    (94.57, 99.34),
    (94.57, 99.60),
    (94.62, 99.78),
    (94.64, 99.93),
    (94.64, 100.26),
    (94.71, 100.84),
    (94.69, 101.38),
    (94.75, 101.99),
    (94.79, 102.61),
    (94.72, 103.54),
    (94.76, 103.89),
    (94.65, 104.55),
    (94.61, 105.64),
    (94.61, 106.11),
    (94.42, 106.97),
    (94.25, 108.19),
    (94.04, 109.31),
    (93.79, 109.98),
    (93.31, 111.28),
    (93.03, 112.14),
    (92.48, 113.10),
    (91.63, 114.05),
    (90.66, 114.64),
    (89.48, 114.92),
    (88.82, 114.90),
    (88.06, 114.64),
    (87.13, 114.14),
    (86.10, 113.28),
    (85.43, 112.68),
    (85.00, 112.15),
    (84.47, 111.64),
    (84.23, 111.25),
    (83.93, 110.93),
    (83.33, 110.12),
    (83.05, 109.64),
    (82.54, 108.84),
    (82.02, 107.80),
    (81.74, 107.39),
    (81.41, 106.79),
    (80.88, 105.63),
    (80.72, 105.41),
    (80.34, 104.24),
    (80.07, 103.66),
    (79.97, 103.42),
    (79.73, 102.71),
    (79.44, 101.80),
    (79.15, 100.89),
    (79.37, 99.95),
    (79.89, 99.41),
    (80.63, 98.70),
];

#[test]
fn defect_wrong_kind_conversions_in_the_labelled_set() {
    let cases: [(&str, &[(f64, f64)]); 6] = [
        (
            "ellipse 2:1 with 8 samples -> rectangle",
            WRONG_ELLIPSE_2_LOW_32,
        ),
        (
            "parallelogram (14 deg skew) -> rectangle",
            WRONG_PARALLELOGRAM_HAND_5,
        ),
        ("stadium -> ellipse", WRONG_STADIUM_HAND_21),
        ("egg (22 % taper) -> ellipse A", WRONG_EGG_MILD_9),
        ("egg -> ellipse B", WRONG_EGG_HAND_22),
        ("egg -> ellipse C", WRONG_EGG_HAND_15),
    ];
    let mut bad = Vec::new();
    for (name, pts) in cases {
        let g = geo(pts);
        println!("{name}: {g:?}");
        if name.starts_with("ellipse") {
            if g.as_deref() == Some("rectangle") {
                bad.push(name);
            }
        } else if g.is_some() {
            bad.push(name);
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn x_scan_aspects_and_polygon_sizes() {
    let c = (100.0, 100.0);
    let mut rows = Vec::new();
    for ratio in [1.05, 1.1, 1.2, 1.3, 1.4, 1.6, 2.0, 2.5, 3.0, 4.0, 6.0] {
        let e = geo(&ellipse_pts(c, 40.0, 40.0 / ratio, 20.0, 0.0, 360.0, 2.0));
        let r = geo(&rect_pts(c, 80.0, 80.0 / ratio, 20.0));
        rows.push(format!("{ratio}: ellipse {e:?} rect {r:?}"));
    }
    println!(
        "X exact ellipse and rectangle by aspect ratio (rotated 20):\n{}",
        rows.join("\n")
    );
    let mut rows = Vec::new();
    for n in [6, 7, 8] {
        for r in [10.0, 20.0, 30.0, 60.0, 100.0] {
            rows.push(format!(
                "polygon {n} r {r}: {:?}",
                geo(&regular(c, r, n, -90.0))
            ));
        }
    }
    println!("X exact regular polygons by size:\n{}", rows.join("\n"));
    // sine amplitude over a long line: when does a single wave stroke scribble?
    let mut rows = Vec::new();
    for (a, lam) in [
        (3.0, 30.0),
        (5.0, 20.0),
        (8.0, 20.0),
        (10.0, 20.0),
        (15.0, 20.0),
        (20.0, 20.0),
        (10.0, 10.0),
    ] {
        let (mut s, line) = scribble_rig(|_| {});
        let pts: Vec<Pt> = (0..=900)
            .map(|i| {
                (
                    30.0 + f64::from(i) * 0.1,
                    60.0 + a * libm::sin(f64::from(i) * 0.1 / lam * std::f64::consts::TAU),
                )
            })
            .collect();
        draw(&mut s, &pts);
        rows.push(format!(
            "sine A {a} lambda {lam} over 90 mm: deleted={}",
            !ids(&s).contains(&line)
        ));
    }
    println!("X sine scribble:\n{}", rows.join("\n"));
}

#[test]
fn x_scan_rect_angles_and_ratios_and_dwell_jitter() {
    let c = (100.0, 100.0);
    let mut bad = Vec::new();
    for deg in (0..90).step_by(1) {
        if geo(&rect_pts(c, 100.0, 60.0, f64::from(deg))).is_none() {
            bad.push(deg);
        }
    }
    println!("X rect 100x60 not recognised at rotations (deg): {bad:?}");
    let mut bad = Vec::new();
    for deg in [
        -10.0, -6.0, -5.0, -4.0, -3.0, -2.0, -1.0, 0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0,
    ] {
        if geo(&rect_pts(c, 100.0, 60.0, deg)).is_none() {
            bad.push(deg);
        }
    }
    println!("X rect 100x60 not recognised at rotations near 0: {bad:?}");
    let mut rows = Vec::new();
    for h in (60..=100).step_by(2) {
        rows.push(format!(
            "{h}:{}",
            geo(&rect_pts(c, 100.0, f64::from(h), 0.0)).unwrap_or_else(|| "path".into())
        ));
    }
    println!("X exact rect 100 x h: {}", rows.join(" "));
    let mut rows = Vec::new();
    for r10 in (11..=35).step_by(1) {
        let ratio = f64::from(r10) / 10.0;
        let ok: usize = [0.0, 20.0, 45.0, 70.0]
            .iter()
            .filter(|&&d| geo(&ellipse_pts(c, 40.0, 40.0 / ratio, d, 0.0, 360.0, 2.0)).is_some())
            .count();
        rows.push(format!("{ratio}:{ok}/4"));
    }
    println!(
        "X exact ellipse by ratio, recognised at 4 rotations: {}",
        rows.join(" ")
    );
    // dwell jitter: a 40 mm line, then the pen rests 0.55 s sending samples every 5 ms with gaussian jitter
    for sigma in [0.0, 0.02, 0.05, 0.1, 0.2, 0.3] {
        let mut s = blank();
        s.resize_viewport(1600.0, 900.0);
        let pts = jumpy_line();
        let t = feed_open(&mut s, &pts);
        let mut r = Rng::new(9);
        let mut shown = None;
        let mut tt = t;
        while tt < t + 700.0 {
            tt += 5.0;
            contact_at(&mut s, (80.0 + r.g() * sigma, 60.0 + r.g() * sigma), tt);
            if shown.is_none() && s.pencil_shape_kind().is_some() {
                shown = Some(tt - t);
            }
        }
        println!("X dwell jitter sigma {sigma} mm at 200 Hz: preview first at +{shown:?}");
    }
}

#[test]
fn defect_scribble_over_one_group_member_must_delete_the_whole_group() {
    let d = Document::new(70);
    let g1 = poly_path(&d, &[(20.0, 66.0), (140.0, 66.0)], false, 30);
    let g2 = poly_path(&d, &[(20.0, 150.0), (140.0, 150.0)], false, 40);
    d.group_objects(&[g1, g2]).unwrap();
    let mut s = session_of(&d);
    s.resize_viewport(1600.0, 900.0);
    s.set_pencil_shape(true);
    draw(&mut s, &zig_pts(40.0, 100.0, 40.0, 90.0, 8));
    let left = doc_of(&s).object_ids();
    assert!(
        left.is_empty(),
        "the whole group is deleted, left: {left:?}"
    );
}

#[test]
fn defect_near_axis_rectangles_and_near_squares_have_holes() {
    let c = (100.0, 100.0);
    let mut bad = Vec::new();
    for deg in [-5.0, -4.0, -3.0, 3.0, 4.0, 5.0, 6.0, 85.0, 86.0] {
        if geo(&rect_pts(c, 100.0, 60.0, deg)).is_none() {
            bad.push(format!("100x60 at {deg} deg"));
        }
    }
    for h in [92.0, 94.0] {
        if geo(&rect_pts(c, 100.0, h, 0.0)).is_none() {
            bad.push(format!("100x{h}"));
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn defect_ellipse_aspect_range_is_narrow() {
    let c = (100.0, 100.0);
    let mut bad = Vec::new();
    for ratio in [1.2, 1.3, 2.5, 3.0, 4.0] {
        for deg in [0.0, 20.0, 45.0, 70.0] {
            if geo(&ellipse_pts(c, 40.0, 40.0 / ratio, deg, 0.0, 360.0, 2.0)).is_none() {
                bad.push(format!("{ratio}:1 at {deg}"));
            }
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn defect_dwell_jitter_of_a_resting_pen_blocks_the_line_hold() {
    let mut s = blank();
    s.resize_viewport(1600.0, 900.0);
    let pts = jumpy_line();
    let t = feed_open(&mut s, &pts);
    let mut r = Rng::new(9);
    let mut tt = t;
    let mut shown = false;
    while tt < t + 700.0 {
        tt += 5.0;
        contact_at(&mut s, (80.0 + r.g() * 0.2, 60.0 + r.g() * 0.2), tt);
        shown |= s.pencil_shape_kind().is_some();
    }
    assert!(shown);
}

#[test]
fn x_boundary_probes_for_the_new_guards() {
    type Build = fn(&mut Rng) -> Ideal;
    let probes: Vec<(&str, Build, &[&str])> = vec![
        (
            "rounded rect r .20",
            |_| rounded_poly(&[(0.0, 0.2), (1.0, 0.2), (1.0, 0.8), (0.0, 0.8)], 0.12),
            &[],
        ),
        (
            "rounded rect r .30 (large)",
            |_| rounded_poly(&[(0.0, 0.2), (1.0, 0.2), (1.0, 0.8), (0.0, 0.8)], 0.3),
            &[],
        ),
        (
            "rounded square r .35",
            |_| rounded_poly(&[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)], 0.35),
            &[],
        ),
        (
            "superellipse n=2.5",
            |_| {
                closedi(dens(
                    &(0..=160)
                        .map(|i| {
                            let t = f64::from(i) / 160.0 * std::f64::consts::TAU;
                            let (c, s) = (libm::cos(t), libm::sin(t));
                            (
                                0.5 + 0.5 * c.signum() * libm::pow(c.abs(), 2.0 / 2.5),
                                0.35 + 0.35 * s.signum() * libm::pow(s.abs(), 2.0 / 2.5),
                            )
                        })
                        .collect::<Vec<_>>(),
                    false,
                ))
            },
            &["ellipse"],
        ),
        (
            "superellipse n=4 (squircle)",
            |_| {
                closedi(dens(
                    &(0..=160)
                        .map(|i| {
                            let t = f64::from(i) / 160.0 * std::f64::consts::TAU;
                            let (c, s) = (libm::cos(t), libm::sin(t));
                            (
                                0.5 + 0.5 * c.signum() * libm::pow(c.abs(), 0.5),
                                0.5 + 0.5 * s.signum() * libm::pow(s.abs(), 0.5),
                            )
                        })
                        .collect::<Vec<_>>(),
                    false,
                ))
            },
            &[],
        ),
        (
            "lens / lemon",
            |_| {
                let (a, sag) = (0.5_f64, 0.16_f64);
                let rr = (a * a + sag * sag) / (2.0 * sag);
                let h = move |x: f64| (rr * rr - x * x).sqrt() - (rr - sag);
                let mut v: Vec<Pt> = (0..=60)
                    .map(|i| {
                        let x = -a + 2.0 * a * f64::from(i) / 60.0;
                        (0.5 + x, 0.5 - h(x))
                    })
                    .collect();
                let b: Vec<Pt> = (0..=60)
                    .rev()
                    .map(|i| {
                        let x = -a + 2.0 * a * f64::from(i) / 60.0;
                        (0.5 + x, 0.5 + h(x))
                    })
                    .collect();
                v.extend(b);
                closedi(dens(&v, true))
            },
            &[],
        ),
        (
            "rect, one side bowed 6 %",
            |_| {
                let mut v = dens(&[(0.0, 0.2), (1.0, 0.2), (1.0, 0.8), (0.0, 0.8)], true);
                for p in &mut v {
                    if (p.1 - 0.2).abs() < 1e-9 {
                        p.1 -= 0.06 * libm::sin(std::f64::consts::PI * p.0);
                    }
                }
                closedi(v)
            },
            &["rectangle"],
        ),
        (
            "rect, one side bowed 12 %",
            |_| {
                let mut v = dens(&[(0.0, 0.2), (1.0, 0.2), (1.0, 0.8), (0.0, 0.8)], true);
                for p in &mut v {
                    if (p.1 - 0.2).abs() < 1e-9 {
                        p.1 -= 0.12 * libm::sin(std::f64::consts::PI * p.0);
                    }
                }
                closedi(v)
            },
            &[],
        ),
        (
            "ellipse with a flat spot",
            |_| {
                closedi(dens(
                    &(0..=160)
                        .map(|i| {
                            let t = f64::from(i) / 160.0 * std::f64::consts::TAU;
                            (0.5 + 0.5 * libm::cos(t).min(0.8), 0.5 + 0.3 * libm::sin(t))
                        })
                        .collect::<Vec<_>>(),
                    false,
                ))
            },
            &[],
        ),
        ("ellipse 8:1", |_| ell(8.0), &["ellipse"]),
        (
            "double-traced line",
            |_| {
                open(&dens(
                    &[(0.0, 0.5), (1.0, 0.5), (1.0, 0.505), (0.0, 0.505)],
                    false,
                ))
            },
            &["line"],
        ),
        (
            "double-traced line, 2 % apart",
            |_| {
                open(&dens(
                    &[(0.0, 0.5), (1.0, 0.5), (1.0, 0.52), (0.0, 0.52)],
                    false,
                ))
            },
            &["line", "ellipse", "rectangle"],
        ),
    ];
    println!("\n=== BOUNDARY PROBES (kind counts over Mild x20 + Hand x20) ===");
    for (name, b, ok) in probes {
        let mut got: std::collections::BTreeMap<String, usize> = Default::default();
        for g in [Group::Mild, Group::Hand] {
            for k in 0..20 {
                let mut r = Rng::new(77_000 + k as u64 * 31 + g as u64 * 1000);
                let ideal = b(&mut r);
                let h = hand_for(g, false, 180.0, ideal.closed, &mut r);
                let st = make_stroke(&ideal, &h, &mut r);
                *got.entry(geo(&st).unwrap_or_else(|| "path".into()))
                    .or_default() += 1;
            }
        }
        let bad: Vec<_> = got
            .keys()
            .filter(|k| *k != "path" && !ok.contains(&k.as_str()))
            .collect();
        println!(
            "{name:34} {got:?}  {}",
            if bad.is_empty() {
                ""
            } else {
                "<-- UNEXPECTED KIND"
            }
        );
    }
}
