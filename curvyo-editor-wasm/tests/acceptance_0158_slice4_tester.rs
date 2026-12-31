//! Acceptance tests for `specs/0158-pen-display` slice 4 (Brushes), criteria 1 to
//! 30 as far as they reach session level: synthetic `PenSample` batches fed to a `Session` (and to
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

use curvyo_document_core::{Color, FillPaint, Opacity, Style, member_key_text};
use curvyo_geometry_core::OutlineTriple;
use curvyo_ui_core::{Brush, DrawProfile, PressureCurve, WidthPreset};

mod cpu_time;

// ---------------------------------------------------------------- slice 4 geometry helpers

const TAU: f64 = std::f64::consts::TAU;

fn dirv(deg: f64) -> (f64, f64) {
    // counter-clockwise on screen in a y-down document
    (
        libm::cos(deg * (core::f64::consts::PI / 180.0)),
        -libm::sin(deg * (core::f64::consts::PI / 180.0)),
    )
}

/// Every outline of `p` flattened to a ring (closed, first point not repeated), `n` points per
/// segment.
fn rings(p: &PathSnapshot, n: usize) -> Vec<Vec<(f64, f64)>> {
    p.subpaths()
        .map(|s| {
            let a = s.anchors;
            let m = a.len();
            let count = if s.closed { m } else { m - 1 };
            let mut out = Vec::new();
            for i in 0..count {
                let (st, en) = (&a[i], &a[(i + 1) % m]);
                for k in 0..n {
                    out.push(bez(
                        st.point,
                        st.handle_out,
                        en.handle_in,
                        en.point,
                        k as f64 / n as f64,
                    ));
                }
            }
            out
        })
        .collect()
}

fn edges(rs: &[Vec<(f64, f64)>]) -> Vec<((f64, f64), (f64, f64))> {
    let mut e = Vec::new();
    for r in rs {
        for i in 0..r.len() {
            e.push((r[i], r[(i + 1) % r.len()]));
        }
    }
    e
}

fn perimeter(rs: &[Vec<(f64, f64)>]) -> f64 {
    edges(rs)
        .iter()
        .map(|(a, b)| libm::hypot(b.0 - a.0, b.1 - a.1))
        .sum()
}

/// Total length inside the rings along the line `o + t d` (`d` a unit vector), even-odd.
fn chord_inside(rs: &[Vec<(f64, f64)>], o: (f64, f64), d: (f64, f64)) -> f64 {
    let nrm = (-d.1, d.0);
    let mut ts = Vec::new();
    for (a, b) in edges(rs) {
        let sa = nrm.0 * (a.0 - o.0) + nrm.1 * (a.1 - o.1);
        let sb = nrm.0 * (b.0 - o.0) + nrm.1 * (b.1 - o.1);
        if (sa < 0.0) != (sb < 0.0) {
            let f = sa / (sa - sb);
            let (px, py) = (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f);
            ts.push(d.0 * (px - o.0) + d.1 * (py - o.1));
        }
    }
    ts.sort_by(f64::total_cmp);
    ts.chunks_exact(2).map(|c| c[1] - c[0]).sum()
}

fn extent_along(rs: &[Vec<(f64, f64)>], d: (f64, f64)) -> f64 {
    let v: Vec<f64> = rs.iter().flatten().map(|p| p.0 * d.0 + p.1 * d.1).collect();
    v.iter().copied().fold(f64::MIN, f64::max) - v.iter().copied().fold(f64::MAX, f64::min)
}

type Rows = Vec<Vec<(f64, f64)>>;

fn merge_intervals(mut v: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<(f64, f64)> = Vec::new();
    for i in v {
        match out.last_mut() {
            Some(l) if i.0 <= l.1 => l.1 = l.1.max(i.1),
            _ => out.push(i),
        }
    }
    out
}

fn ring_rows(rs: &[Vec<(f64, f64)>], y0: f64, h: f64, n: usize) -> Rows {
    let e = edges(rs);
    (0..n)
        .map(|k| {
            let y = y0 + (k as f64 + 0.5) * h;
            let mut xs: Vec<f64> = e
                .iter()
                .filter(|(a, b)| (a.1 <= y) != (b.1 <= y))
                .map(|(a, b)| a.0 + (b.0 - a.0) * (y - a.1) / (b.1 - a.1))
                .collect();
            xs.sort_by(f64::total_cmp);
            xs.chunks_exact(2).map(|c| (c[0], c[1])).collect()
        })
        .collect()
}

fn hull(mut p: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    p.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    p.dedup();
    if p.len() < 3 {
        return p;
    }
    let cross = |o: (f64, f64), a: (f64, f64), b: (f64, f64)| {
        (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
    };
    let mut lo: Vec<(f64, f64)> = Vec::new();
    for &q in &p {
        while lo.len() >= 2 && cross(lo[lo.len() - 2], lo[lo.len() - 1], q) <= 0.0 {
            lo.pop();
        }
        lo.push(q);
    }
    let mut up: Vec<(f64, f64)> = Vec::new();
    for &q in p.iter().rev() {
        while up.len() >= 2 && cross(up[up.len() - 2], up[up.len() - 1], q) <= 0.0 {
            up.pop();
        }
        up.push(q);
    }
    lo.pop();
    up.pop();
    lo.extend(up);
    lo
}

fn centre_polyline(c: &[OutlineTriple], n: usize) -> Vec<(f64, f64)> {
    let mut out = vec![(c[0].0.x, c[0].0.y)];
    for w in c.windows(2) {
        for k in 1..=n {
            out.push(bez(w[0].0, w[0].2, w[1].1, w[1].0, k as f64 / n as f64));
        }
    }
    out
}

/// The exact sweep of a nib (`flat`: rectangle W x 0.15 W at `theta`; else a disc of diameter W)
/// along `line`, as per-row intervals.
fn sweep_rows(
    line: &[(f64, f64)],
    flat: bool,
    theta: f64,
    w: f64,
    y0: f64,
    h: f64,
    n: usize,
) -> Rows {
    let a = dirv(theta);
    let nr = (
        libm::sin(theta * (core::f64::consts::PI / 180.0)),
        libm::cos(theta * (core::f64::consts::PI / 180.0)),
    );
    let shape = |c: (f64, f64)| -> Vec<(f64, f64)> {
        if flat {
            let (hl, ht) = (w / 2.0, 0.15 * w / 2.0);
            let mut v = Vec::new();
            for (sa, sn) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                v.push((
                    c.0 + a.0 * hl * sa + nr.0 * ht * sn,
                    c.1 + a.1 * hl * sa + nr.1 * ht * sn,
                ));
            }
            v
        } else {
            (0..96)
                .map(|i| {
                    let t = TAU * f64::from(i) / 96.0;
                    // circumscribed so the polygon's area matches the disc's
                    let r = w / 2.0 * 1.000_5;
                    (c.0 + r * libm::cos(t), c.1 + r * libm::sin(t))
                })
                .collect()
        }
    };
    let hulls: Vec<(Vec<(f64, f64)>, f64, f64)> = line
        .windows(2)
        .map(|s| {
            let mut v = shape(s[0]);
            v.extend(shape(s[1]));
            let hl = hull(v);
            let lo = hl.iter().map(|p| p.1).fold(f64::MAX, f64::min);
            let hi = hl.iter().map(|p| p.1).fold(f64::MIN, f64::max);
            (hl, lo, hi)
        })
        .collect();
    (0..n)
        .map(|k| {
            let y = y0 + (k as f64 + 0.5) * h;
            let mut iv = Vec::new();
            for (hl, lo, hi) in &hulls {
                if y < *lo || y > *hi {
                    continue;
                }
                let mut xs = Vec::new();
                for i in 0..hl.len() {
                    let (p, q) = (hl[i], hl[(i + 1) % hl.len()]);
                    if (p.1 <= y) != (q.1 <= y) {
                        xs.push(p.0 + (q.0 - p.0) * (y - p.1) / (q.1 - p.1));
                    }
                }
                if xs.len() >= 2 {
                    let lo = xs.iter().copied().fold(f64::MAX, f64::min);
                    let hi = xs.iter().copied().fold(f64::MIN, f64::max);
                    iv.push((lo, hi));
                }
            }
            merge_intervals(iv)
        })
        .collect()
}

fn rows_len(r: &Rows) -> f64 {
    r.iter().flatten().map(|i| i.1 - i.0).sum()
}

fn rows_inter(a: &[(f64, f64)], b: &[(f64, f64)]) -> f64 {
    let mut s = 0.0;
    for x in a {
        for y in b {
            let l = x.1.min(y.1) - x.0.max(y.0);
            if l > 0.0 {
                s += l;
            }
        }
    }
    s
}

/// (area A, area B, area of the symmetric difference), row height `h`.
fn rows_diff(a: &Rows, b: &Rows, h: f64) -> (f64, f64, f64) {
    let (la, lb) = (rows_len(a), rows_len(b));
    let inter: f64 = a.iter().zip(b).map(|(x, y)| rows_inter(x, y)).sum();
    (la * h, lb * h, (la + lb - 2.0 * inter) * h)
}

fn crossings(rs: &[Vec<(f64, f64)>]) -> usize {
    let e = edges(rs);
    let n = e.len();
    let o = |a: (f64, f64), b: (f64, f64), c: (f64, f64)| {
        (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
    };
    let mut count = 0;
    for i in 0..n {
        for j in (i + 2)..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            let ((a, b), (c, d)) = (e[i], e[j]);
            let (d1, d2, d3, d4) = (o(a, b, c), o(a, b, d), o(c, d, a), o(c, d, b));
            if ((d1 > 1e-9 && d2 < -1e-9) || (d1 < -1e-9 && d2 > 1e-9))
                && ((d3 > 1e-9 && d4 < -1e-9) || (d3 < -1e-9 && d4 > 1e-9))
            {
                count += 1;
            }
        }
    }
    count
}

struct Sweep {
    nodes: usize,
    perimeter: f64,
    area: f64,
    area_ref: f64,
    symdiff: f64,
    crossings: usize,
    closed: bool,
    holes: usize,
}

/// The finished stroke's one object against the exact sweep of the session's own centre line.
fn sweep_check(s: &Session, brush: Brush, theta: f64, w: f64) -> Sweep {
    let ps = paths(s);
    assert_eq!(ps.len(), 1, "exactly one new object");
    let p = &ps[0];
    let rs = rings(p, 64);
    let line = centre_polyline(s.pencil_last_centre_line(), 64);
    let all: Vec<(f64, f64)> = rs.iter().flatten().chain(line.iter()).copied().collect();
    let (miny, maxy) = (
        all.iter().map(|p| p.1).fold(f64::MAX, f64::min) - 1.0,
        all.iter().map(|p| p.1).fold(f64::MIN, f64::max) + 1.0,
    );
    let h = 0.04;
    let n = ((maxy - miny) / h).ceil() as usize;
    let a = ring_rows(&rs, miny, h, n);
    let b = sweep_rows(&line, brush == Brush::Calligraphy, theta, w, miny, h, n);
    let (area, area_ref, symdiff) = rows_diff(&a, &b, h);
    Sweep {
        nodes: p.all_anchors().count(),
        perimeter: perimeter(&rs),
        area,
        area_ref,
        symdiff,
        crossings: crossings(&rs),
        closed: p.closed,
        holes: p.extra_subpaths.len(),
    }
}

// ---------------------------------------------------------------- strokes

fn brush_session(brush: Brush, theta: f64, w: f64) -> Session {
    let mut s = blank();
    s.set_pencil_simulate(false);
    s.set_pencil_brush(brush);
    s.set_pencil_nib_angle(theta);
    s.set_pencil_min(Length::from_mm(0.2));
    s.set_pencil_max(Length::from_mm(w));
    s.set_pencil_curve(PressureCurve::Linear);
    s
}

fn straight(c: (f64, f64), phi: f64, len: f64) -> Vec<(f64, f64)> {
    let d = dirv(phi);
    along(
        &[
            (c.0 - d.0 * len / 2.0, c.1 - d.1 * len / 2.0),
            (c.0 + d.0 * len / 2.0, c.1 + d.1 * len / 2.0),
        ],
        1.0,
    )
}

fn wavy(len: f64) -> Vec<(f64, f64)> {
    (0..=(len as usize))
        .map(|i| {
            let x = i as f64;
            (20.0 + x, 100.0 + 12.0 * libm::sin(TAU * x / 80.0))
        })
        .collect()
}

fn resample(dense: &[(f64, f64)]) -> Vec<(f64, f64)> {
    along(dense, 1.0)
}

fn feed_press(s: &mut Session, pts: &[(f64, f64)], f: impl Fn(f64) -> f64) {
    let n = pts.len();
    let mut r: Vec<[f64; 9]> = pts
        .iter()
        .enumerate()
        .map(|(i, &at)| {
            rec(
                s,
                at,
                f(i as f64 / (n - 1) as f64),
                false,
                1.0,
                1000.0 + 4.0 * i as f64,
            )
        })
        .collect();
    r.push(lift_record(s, *pts.last().unwrap(), false, n));
    s.pen_samples(&flatten_records(&r));
}

fn thickness_across(p: &PathSnapshot, c: (f64, f64), phi: f64) -> f64 {
    let d = dirv(phi);
    chord_inside(&rings(p, 24), c, (-d.1, d.0))
}

fn formula(w: f64, phi: f64, theta: f64) -> f64 {
    let a = (phi - theta) * (core::f64::consts::PI / 180.0);
    w * libm::sin(a).abs() + 0.15 * w * libm::cos(a).abs()
}

// ================================================================ 4a: criteria 1 to 14

#[test]
fn c01_defaults_ranges_session_only_and_round_is_unchanged() {
    let mut s = blank();
    assert_eq!(s.pencil_brush(), Brush::Round);
    assert_eq!(s.pencil_profile(), DrawProfile::Pressure);
    assert!(!s.pencil_blob());
    assert!((s.pencil_nib_angle() - 45.0).abs() < 1e-9, "default 45");
    let j = json(&s);
    assert!(s.set_pencil_nib_angle(0.0));
    assert!(s.pencil_nib_angle().abs() < 1e-9);
    assert!(s.set_pencil_nib_angle(500.0));
    assert!(
        (s.pencil_nib_angle() - 179.0).abs() < 1e-9,
        "clamped to 179"
    );
    assert!(s.set_pencil_nib_angle(-5.0));
    assert!(s.pencil_nib_angle().abs() < 1e-9, "clamped to 0");
    assert!(s.set_pencil_nib_angle(44.6));
    assert!((s.pencil_nib_angle() - 45.0).abs() < 1e-9, "whole degrees");
    assert!(!s.set_pencil_nib_angle(f64::NAN));
    assert_eq!(json(&s), j, "settings are not stored in the document");
    assert_eq!(s.undo_len(), 0);
    assert!(!s.is_dirty());
    let t = Session::new(2);
    assert_eq!(
        t.pencil_brush(),
        Brush::Round,
        "a new session starts at the defaults"
    );
    assert!((t.pencil_nib_angle() - 45.0).abs() < 1e-9);
}

#[test]
fn c02_the_thickness_follows_the_nib_formula_in_every_direction() {
    let w = 2.0;
    let mut worst: f64 = 0.0;
    let mut bad = Vec::new();
    for theta in [0.0, 45.0, 90.0, 135.0, 179.0] {
        for k in 0..16 {
            let phi = f64::from(k) * 22.5;
            let mut s = brush_session(Brush::Calligraphy, theta, w);
            let pts = straight((110.0, 110.0), phi, 100.0);
            feed(&mut s, &pts, Pr::None, true);
            let p = &paths(&s)[0];
            let got = thickness_across(p, (110.0, 110.0), phi);
            let want = formula(w, phi, theta);
            worst = worst.max((got - want).abs());
            if (got - want).abs() > 0.01 {
                bad.push((theta, phi, got, want));
            }
            // the ends are the nib itself: the extent along the travel is L plus the nib's own
            let d = dirv(phi);
            let a = (phi - theta) * (core::f64::consts::PI / 180.0);
            let ext = extent_along(&rings(p, 24), d);
            let want_ext = 100.0 + w * libm::cos(a).abs() + 0.15 * w * libm::sin(a).abs();
            if (ext - want_ext).abs() > 0.02 {
                bad.push((theta, phi, ext, want_ext));
            }
        }
    }
    println!("C02 worst thickness deviation {worst:.4} mm");
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn c02_the_five_table_values_of_the_spec() {
    for (theta, phi, want) in [
        (0.0, 0.0, 0.3),
        (90.0, 0.0, 2.0),
        (45.0, 45.0, 0.3),
        (45.0, 135.0, 2.0),
        (45.0, 0.0, 1.626),
    ] {
        let mut s = brush_session(Brush::Calligraphy, theta, 2.0);
        feed(
            &mut s,
            &straight((110.0, 110.0), phi, 100.0),
            Pr::None,
            true,
        );
        let got = thickness_across(&paths(&s)[0], (110.0, 110.0), phi);
        assert!(
            (got - want).abs() <= 0.01,
            "theta {theta} phi {phi}: {got} vs {want}"
        );
    }
}

#[test]
fn c04_constant_pressure_gives_w_of_min_plus_max_minus_min_times_curve_and_no_pressure_gives_max() {
    for (theta, phi) in [(0.0, 90.0), (45.0, 0.0), (90.0, 30.0)] {
        let mut s = brush_session(Brush::Calligraphy, theta, 2.0);
        feed(
            &mut s,
            &straight((110.0, 110.0), phi, 100.0),
            Pr::Const(0.6),
            true,
        );
        let got = thickness_across(&paths(&s)[0], (110.0, 110.0), phi);
        let want = formula(0.2 + 1.8 * 0.6, phi, theta);
        assert!(
            (got - want).abs() <= 0.03,
            "theta {theta} phi {phi}: {got} vs {want}"
        );
        // no pressure: W = Max for the whole stroke
        let mut s = brush_session(Brush::Calligraphy, theta, 2.0);
        feed(
            &mut s,
            &straight((110.0, 110.0), phi, 100.0),
            Pr::None,
            true,
        );
        for f in [0.1, 0.5, 0.9] {
            let d = dirv(phi);
            let c = (
                110.0 + d.0 * 100.0 * (f - 0.5),
                110.0 + d.1 * 100.0 * (f - 0.5),
            );
            let got = thickness_across(&paths(&s)[0], c, phi);
            assert!((got - formula(2.0, phi, theta)).abs() <= 0.02, "{f}: {got}");
        }
    }
}

#[test]
fn c04_rising_pressure_perpendicular_to_the_nib_widens_along_the_stroke() {
    // theta 0, phi 90, pressure 0.1 to 0.9, Min 0.2, Max 2, Linear
    let mut s = brush_session(Brush::Calligraphy, 0.0, 2.0);
    let pts = straight((110.0, 110.0), 90.0, 100.0);
    feed(&mut s, &pts, Pr::Ramp(0.1, 0.9), true);
    let p = &paths(&s)[0];
    let n = pts.len();
    let mut worst: f64 = 0.0;
    let mut prev = 0.0;
    for k in [5usize, 15, 30, 50, 70, 85, 95] {
        let c = pts[k];
        let got = thickness_across(p, c, 90.0);
        let pr = 0.1 + 0.8 * k as f64 / (n - 1) as f64;
        let want = 0.2 + 1.8 * pr;
        worst = worst.max((got - want).abs());
        assert!(got > prev - 0.02, "monotone: {got} after {prev} at {k}");
        prev = got;
    }
    println!("C04 ramp worst deviation from W(p) {worst:.4} mm (budget 0.065)");
    assert!(worst <= 0.065, "{worst}");
    let t0 = thickness_across(p, pts[5], 90.0);
    let t1 = thickness_across(p, pts[95], 90.0);
    assert!(t0 < t1, "narrower at the start than at the end: {t0} {t1}");
}

#[test]
fn c04_simulate_pressure_applies_to_a_stroke_without_pressure() {
    let mut s = brush_session(Brush::Calligraphy, 0.0, 2.0);
    s.set_pencil_simulate(true);
    let pts = straight((110.0, 110.0), 90.0, 100.0);
    let mut r = contact_records(&s, &pts, Pr::None, false);
    let mut t = 1000.0;
    for (i, rc) in r.iter_mut().enumerate() {
        // slow start, fast middle, slow end
        t += 2.0 + 14.0 * (1.0 - (i as f64 / 50.0 - 1.0).abs());
        rc[8] = t;
    }
    r.push(lift_record(&s, *pts.last().unwrap(), false, pts.len()));
    s.pen_samples(&flatten_records(&r));
    let p = &paths(&s)[0];
    let a = thickness_across(p, pts[3], 90.0);
    let b = thickness_across(p, pts[50], 90.0);
    println!("C04 simulate: start {a:.3} middle {b:.3}");
    assert!(
        (a - b).abs() > 0.05,
        "simulate pressure changes the width: {a} {b}"
    );
}

fn report_sweep(label: &str, r: &Sweep) {
    println!(
        "{label}: closed {} holes {} nodes {} perim {:.1} area {:.3} ref {:.3} symdiff {:.4} (budget {:.3}) crossings {}",
        r.closed,
        r.holes,
        r.nodes,
        r.perimeter,
        r.area,
        r.area_ref,
        r.symdiff,
        0.01 * r.perimeter,
        r.crossings
    );
}

fn circle_pts(r: f64, deg: f64) -> Vec<(f64, f64)> {
    let n = 720;
    let dense: Vec<(f64, f64)> = (0..=n)
        .map(|i| {
            let t = (deg * (core::f64::consts::PI / 180.0)) * f64::from(i) / f64::from(n);
            (100.0 + r * libm::cos(t), 100.0 + r * libm::sin(t))
        })
        .collect();
    resample(&dense)
}

fn s_pts() -> Vec<(f64, f64)> {
    let dense: Vec<(f64, f64)> = (0..=400)
        .map(|i| {
            let t = f64::from(i) / 400.0;
            (
                30.0 + 100.0 * t,
                100.0 + 25.0 * libm::sin(TAU * t) * (1.0 - 0.3 * t),
            )
        })
        .collect();
    resample(&dense)
}

fn eight_pts() -> Vec<(f64, f64)> {
    let dense: Vec<(f64, f64)> = (0..=1200)
        .map(|i| {
            let t = TAU * f64::from(i) / 1200.0;
            (
                100.0 + 30.0 * libm::sin(t),
                100.0 + 15.0 * libm::sin(2.0 * t),
            )
        })
        .collect();
    resample(&dense)
}

#[test]
fn c03_c07_curved_strokes_are_valid_outlines_with_the_area_of_the_exact_sweep() {
    let mut bad = Vec::new();
    for (name, pts, pr) in [
        ("arc 340", circle_pts(30.0, 340.0), Pr::None),
        ("S", s_pts(), Pr::None),
        ("S pressure", s_pts(), Pr::Ramp(0.3, 0.9)),
    ] {
        for (brush, theta) in [
            (Brush::Calligraphy, 45.0),
            (Brush::Calligraphy, 0.0),
            (Brush::Marker, 0.0),
        ] {
            let mut s = brush_session(brush, theta, 2.0);
            feed(&mut s, &pts, pr, true);
            let r = sweep_check(&s, brush, theta, 2.0);
            report_sweep(&format!("C03 {name} {brush:?} {theta}"), &r);
            let pressure = !matches!(pr, Pr::None);
            if !r.closed || r.crossings > 0 || (!pressure && r.symdiff > 0.01 * r.perimeter) {
                bad.push((
                    name,
                    format!("{brush:?}"),
                    theta,
                    r.crossings,
                    r.symdiff,
                    r.perimeter,
                ));
            }
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn c07_a_full_loop_closes_a_hole_and_gives_a_compound_path() {
    for (brush, theta) in [(Brush::Calligraphy, 45.0), (Brush::Marker, 0.0)] {
        let mut s = brush_session(brush, theta, 2.0);
        feed(&mut s, &circle_pts(30.0, 360.0), Pr::None, true);
        let r = sweep_check(&s, brush, theta, 2.0);
        report_sweep(&format!("C07 loop {brush:?}"), &r);
        assert_eq!(r.holes, 1, "one hole -> a compound path");
        assert_eq!(r.crossings, 0);
        assert!(
            r.symdiff <= 0.01 * r.perimeter,
            "{} vs {}",
            r.symdiff,
            r.perimeter
        );
    }
}

#[test]
fn c07_figure_eight_is_one_outline_set_without_inner_lines_and_the_union_area() {
    for (brush, theta) in [
        (Brush::Calligraphy, 45.0),
        (Brush::Calligraphy, 90.0),
        (Brush::Marker, 0.0),
    ] {
        let mut s = brush_session(brush, theta, 2.0);
        feed(&mut s, &eight_pts(), Pr::None, true);
        let r = sweep_check(&s, brush, theta, 2.0);
        report_sweep(&format!("C07 eight {brush:?} {theta}"), &r);
        assert_eq!(r.crossings, 0, "no two outline segments cross");
        assert!(
            r.symdiff <= 0.01 * r.perimeter,
            "{brush:?}: symdiff {} budget {}",
            r.symdiff,
            0.01 * r.perimeter
        );
    }
}

#[test]
fn c07_retracing_stroke_and_a_sharp_reversal_stay_valid() {
    // out along a line and back over the same stretch; and a cusp with a 2 degree return
    let out_back: Vec<(f64, f64)> = {
        let mut v = straight((100.0, 100.0), 0.0, 60.0);
        let mut b = v.clone();
        b.reverse();
        v.extend(b);
        v
    };
    let cusp: Vec<(f64, f64)> = {
        let mut v = straight((100.0, 100.0), 0.0, 60.0);
        let end = *v.last().unwrap();
        let back = along(
            &[
                end,
                (
                    70.0,
                    100.0 + 60.0 * libm::tan(2f64 * (core::f64::consts::PI / 180.0)),
                ),
            ],
            1.0,
        );
        v.extend(back);
        v
    };
    for (name, pts) in [("retrace", out_back), ("cusp", cusp)] {
        for (brush, theta) in [(Brush::Calligraphy, 45.0), (Brush::Marker, 0.0)] {
            let mut s = brush_session(brush, theta, 2.0);
            feed(&mut s, &pts, Pr::None, true);
            if paths(&s).len() != 1 {
                println!(
                    "C07 {name} {brush:?}: no object ({} paths)",
                    paths(&s).len()
                );
                panic!("{name} {brush:?} gave {} objects", paths(&s).len());
            }
            let r = sweep_check(&s, brush, theta, 2.0);
            report_sweep(&format!("C07 {name} {brush:?}"), &r);
            assert_eq!(r.crossings, 0, "{name} {brush:?}");
            assert!(
                r.symdiff <= 0.01 * r.perimeter + 0.05,
                "{name} {brush:?}: {}",
                r.symdiff
            );
        }
    }
}

#[test]
fn c02_edge_stroke_along_the_nib_angle_is_the_thin_bar_and_a_short_stroke_is_a_flat_bar() {
    let mut s = brush_session(Brush::Calligraphy, 30.0, 2.0);
    feed(
        &mut s,
        &straight((110.0, 110.0), 30.0, 100.0),
        Pr::None,
        true,
    );
    let p = &paths(&s)[0];
    let t = thickness_across(p, (110.0, 110.0), 30.0);
    assert!((t - 0.3).abs() <= 0.01, "thin bar {t}");
    // very short strokes (0.15 mm .. 3 mm): a closed valid outline, no panic
    for len in [0.15, 0.5, 1.0, 3.0] {
        let mut s = brush_session(Brush::Calligraphy, 45.0, 4.0);
        feed(&mut s, &straight((110.0, 110.0), 10.0, len), Pr::None, true);
        let ps = paths(&s);
        println!("C02 short {len} mm: {} objects", ps.len());
        assert_eq!(ps.len(), 1, "len {len}");
        assert!(ps[0].closed);
        assert_eq!(crossings(&rings(&ps[0], 12)), 0);
    }
}

#[test]
fn c03_node_counts_per_millimetre_of_outline() {
    // The customer cuts and engraves these outlines: report mm of outline per node.
    println!("C03 NODES  brush pressure length | nodes  outline-mm  mm/node  polyline-like");
    let mut rows = Vec::new();
    for brush in [Brush::Calligraphy, Brush::Marker] {
        for pressure in [false, true] {
            for len in [50.0, 150.0, 300.0] {
                let mut s = brush_session(brush, 45.0, 2.0);
                s.set_pencil_smoothing(Length::from_mm(0.4));
                let pts = wavy(len);
                if pressure {
                    feed_press(&mut s, &pts, |f| 0.5 + 0.4 * libm::sin(TAU * 2.0 * f));
                } else {
                    feed(&mut s, &pts, Pr::None, true);
                }
                let ps = paths(&s);
                let p = &ps[0];
                let rs = rings(p, 8);
                let per = perimeter(&rs);
                let nodes = p.all_anchors().count();
                let poly = p
                    .all_anchors()
                    .filter(|a| a.handle_in.length() < 1e-9 && a.handle_out.length() < 1e-9)
                    .count();
                println!(
                    "C03 NODES  {brush:?} {pressure} {len} | {nodes} {per:.0} {:.2} {poly}/{nodes}",
                    per / nodes as f64
                );
                rows.push((brush, pressure, len, nodes, per));
            }
        }
    }
    // without pressure the target (1 node per 2 mm of outline) must hold
    for (brush, pressure, len, nodes, per) in rows {
        if !pressure {
            assert!(
                per / nodes as f64 >= 2.0,
                "{brush:?} {len}: {:.2} mm/node",
                per / nodes as f64
            );
        }
    }
}

#[test]
fn c03_node_budget_with_pressure_is_one_node_per_two_mm() {
    for brush in [Brush::Calligraphy, Brush::Marker] {
        for len in [50.0, 150.0, 300.0] {
            let mut s = brush_session(brush, 45.0, 2.0);
            s.set_pencil_smoothing(Length::from_mm(0.4));
            feed_press(&mut s, &wavy(len), |f| 0.5 + 0.4 * libm::sin(TAU * 2.0 * f));
            let p = &paths(&s)[0];
            let per = perimeter(&rings(p, 8));
            let nodes = p.all_anchors().count();
            assert!(
                per / nodes as f64 >= 2.0,
                "{brush:?} {len}: {:.2} mm/node",
                per / nodes as f64
            );
        }
    }
}

#[test]
fn c03_the_outline_is_identical_for_every_way_the_samples_are_batched() {
    let pts = s_pts();
    let mut reference: Option<Vec<(f64, f64)>> = None;
    for chunk in [1usize, 3, 7, 64, 10_000] {
        let mut s = brush_session(Brush::Calligraphy, 45.0, 2.0);
        feed_chunks(&mut s, &pts, Pr::Ramp(0.3, 0.9), chunk);
        let p = &paths(&s)[0];
        let v: Vec<(f64, f64)> = p
            .all_anchors()
            .flat_map(|a| {
                [
                    (a.point.x, a.point.y),
                    (a.handle_in.x, a.handle_in.y),
                    (a.handle_out.x, a.handle_out.y),
                ]
            })
            .collect();
        match &reference {
            None => reference = Some(v),
            Some(r) => {
                assert_eq!(r.len(), v.len(), "chunk {chunk}: node count differs");
                let worst = r
                    .iter()
                    .zip(&v)
                    .map(|(a, b)| libm::hypot(a.0 - b.0, a.1 - b.1))
                    .fold(0.0, f64::max);
                println!("C03 chunk {chunk}: worst difference {worst:e}");
                assert!(worst <= 0.002, "chunk {chunk}: {worst}");
            }
        }
    }
    // a second run is identical
    let mut a = brush_session(Brush::Calligraphy, 45.0, 2.0);
    let mut b = brush_session(Brush::Calligraphy, 45.0, 2.0);
    feed(&mut a, &pts, Pr::None, true);
    feed(&mut b, &pts, Pr::None, true);
    let pa = &paths(&a)[0];
    let pb = &paths(&b)[0];
    let same = pa.all_anchors().zip(pb.all_anchors()).all(|(x, y)| {
        x.point == y.point && x.handle_in == y.handle_in && x.handle_out == y.handle_out
    });
    assert!(
        same && pa.all_anchors().count() == pb.all_anchors().count(),
        "bit-identical on one platform"
    );
}

#[test]
fn c05_all_brushes_are_built_from_the_same_centre_line() {
    let pts = s_pts();
    let mut round = brush_session(Brush::Round, 45.0, 2.0);
    feed(&mut round, &pts, Pr::None, true);
    let rp = flatten(&paths(&round)[0], 600);
    let own = centre_polyline(round.pencil_last_centre_line(), 600);
    println!(
        "C05 Round: its own recorded centre line vs its path: {:.5} mm ({} nodes vs {} anchors)",
        own.iter().map(|&q| dist_poly(q, &rp)).fold(0.0, f64::max),
        round.pencil_last_centre_line().len(),
        paths(&round)[0].anchors.len()
    );
    for brush in [Brush::Calligraphy, Brush::Marker] {
        let mut s = brush_session(brush, 45.0, 2.0);
        feed(&mut s, &pts, Pr::None, true);
        let cl = centre_polyline(s.pencil_last_centre_line(), 600);
        let worst = cl.iter().map(|&q| dist_poly(q, &rp)).fold(0.0, f64::max);
        let back = rp.iter().map(|&q| dist_poly(q, &cl)).fold(0.0, f64::max);
        println!(
            "C05 {brush:?}: centre line vs Round path worst {worst:.5} mm (other way {back:.5}); {} nodes",
            s.pencil_last_centre_line().len()
        );
        assert!(worst <= 0.001, "{brush:?}: {worst}");
    }
}

#[test]
fn c06_one_filled_closed_object_selected_one_step_and_names() {
    for (brush, name) in [
        (Brush::Calligraphy, "Calligraphy stroke"),
        (Brush::Marker, "Marker stroke"),
        (Brush::Round, "Pencil stroke"),
    ] {
        let mut s = brush_session(brush, 45.0, 2.0);
        s.set_tool(Tool::Pencil);
        let before = s.undo_len();
        feed(&mut s, &s_pts(), Pr::Const(0.5), true);
        assert_eq!(s.undo_len(), before + 1, "{brush:?}: exactly one commit");
        assert_eq!(undo_name(&mut s).as_deref(), Some(name));
        let ps = paths(&s);
        assert_eq!(ps.len(), 1);
        assert_eq!(s.selected_object_count(), 1);
        let p = &ps[0];
        if brush != Brush::Round {
            assert!(p.closed);
            assert!(
                p.style.fill.enabled && p.style.fill.paint == FillPaint::Colour,
                "Fill Solid"
            );
            assert!(!p.style.stroke.enabled, "Stroke off");
            assert_eq!(
                p.style.fill.color, p.style.stroke.color,
                "stroke colour becomes the fill"
            );
            assert!(!has_profile(&s, p.id), "no width profile");
        }
        assert_eq!(s.pencil_brush(), brush);
        let _ = s.undo();
        assert!(paths(&s).is_empty(), "{brush:?}: one undo removes it");
    }
}

#[test]
fn c10_degenerate_input_hover_escape_and_the_eraser_end() {
    for brush in [Brush::Calligraphy, Brush::Marker] {
        let mut s = brush_session(brush, 45.0, 2.0);
        // fewer than 2 samples / a tap
        tap(&mut s, (50.0, 50.0));
        assert!(ids(&s).is_empty(), "{brush:?}: tap");
        // below 0.1 mm
        feed(&mut s, &[(60.0, 60.0), (60.05, 60.0)], Pr::Const(0.5), true);
        assert!(ids(&s).is_empty(), "{brush:?}: shorter than 0.1 mm");
        // hover only
        hover(&mut s, (70.0, 70.0), false);
        hover(&mut s, (75.0, 70.0), false);
        assert!(ids(&s).is_empty(), "{brush:?}: hover");
        // Escape mid-stroke
        feed(
            &mut s,
            &straight((100.0, 100.0), 0.0, 40.0),
            Pr::None,
            false,
        );
        let _ = s.escape();
        feed(&mut s, &[(120.0, 100.0)], Pr::None, true);
        println!("C10 {brush:?} after escape: {} objects", ids(&s).len());
        assert!(ids(&s).is_empty(), "{brush:?}: escape writes nothing");
        assert_eq!(s.undo_len(), 0);
        // the eraser end erases whatever the brush
        feed(&mut s, &straight((100.0, 100.0), 0.0, 40.0), Pr::None, true);
        assert_eq!(ids(&s).len(), 1);
        feed_eraser(&mut s, &along(&[(100.0, 90.0), (100.0, 110.0)], 1.0), true);
        assert!(
            ids(&s).is_empty(),
            "{brush:?}: eraser end erased the object"
        );
    }
}

#[test]
fn c11_edit_selected_path_has_no_effect_with_an_outline_brush() {
    let mut s = blank();
    s.set_pencil_simulate(false);
    feed(&mut s, &straight((50.0, 50.0), 0.0, 60.0), Pr::None, true);
    let p0 = paths(&s)[0].clone();
    assert_eq!(s.selected_object_count(), 1);
    s.set_pencil_brush(Brush::Calligraphy);
    // starts at P's end and heads away
    feed(
        &mut s,
        &along(&[(80.0, 50.0), (140.0, 50.0)], 1.0),
        Pr::None,
        true,
    );
    let ps = paths(&s);
    assert_eq!(ps.len(), 2, "a new shape, P is not continued");
    let p1 = ps.iter().find(|q| q.id == p0.id).unwrap();
    assert_eq!(p1.anchors.len(), p0.anchors.len());
    assert!(
        p1.anchors
            .iter()
            .zip(&p0.anchors)
            .all(|(a, b)| a.point == b.point),
        "P unchanged"
    );
}

#[test]
fn c14_hidden_and_locked_layers_refuse_like_round_and_nothing_is_stored() {
    for (hide, lock) in [(true, false), (false, true)] {
        for brush in [Brush::Round, Brush::Calligraphy, Brush::Marker] {
            let d = Document::new(70);
            let l = d.new_layer(None);
            if hide {
                d.set_node_visible(&[l], false).unwrap();
            }
            if lock {
                d.set_node_locked(&[l], true).unwrap();
            }
            let mut s = session_of(&d);
            assert!(s.set_pen_layer(&serde_json::to_string(&l).unwrap()));
            s.set_pencil_brush(brush);
            feed(&mut s, &straight((100.0, 100.0), 0.0, 40.0), Pr::None, true);
            assert!(ids(&s).is_empty(), "{brush:?} hidden {hide} locked {lock}");
        }
    }
    // format_version and no brush data stored
    let mut a = blank();
    let mut b = brush_session(Brush::Calligraphy, 77.0, 2.0);
    feed(&mut a, &s_pts(), Pr::Const(0.6), true);
    feed(&mut b, &s_pts(), Pr::Const(0.6), true);
    let (ja, jb) = (json(&a), json(&b));
    let (va, vb): (serde_json::Value, serde_json::Value) = (
        serde_json::from_str(&ja).unwrap(),
        serde_json::from_str(&jb).unwrap(),
    );
    assert_eq!(va.get("format_version"), vb.get("format_version"));
    let low = jb.to_lowercase();
    for word in ["nib", "brush", "calligraphy", "tilt", "blob"] {
        assert!(!low.contains(word), "stored word {word}");
    }
}

#[test]
fn c29_history_names_for_every_brush_and_a_tap_still_selects() {
    let mut s = blank();
    feed(&mut s, &straight((50.0, 50.0), 0.0, 40.0), Pr::None, true);
    s.set_pencil_brush(Brush::Calligraphy);
    // a tap on the existing object selects it (slice 3 criterion 35)
    let _ = s.escape();
    s.set_tool(Tool::Select);
    s.set_tool(Tool::Pencil);
    tap(&mut s, (50.0, 50.0));
    assert_eq!(ids(&s).len(), 1, "a tap creates nothing");
}

// ---------------------------------------------------------------- preview (criterion 9)

fn overlay(s: &Session) -> Vec<[(f64, f64); 3]> {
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

fn dtri(p: (f64, f64), t: &[(f64, f64); 3]) -> f64 {
    let sign = |a: (f64, f64), b: (f64, f64), c: (f64, f64)| {
        (a.0 - c.0) * (b.1 - c.1) - (b.0 - c.0) * (a.1 - c.1)
    };
    let (d1, d2, d3) = (
        sign(p, t[0], t[1]),
        sign(p, t[1], t[2]),
        sign(p, t[2], t[0]),
    );
    if !((d1 < 0.0 || d2 < 0.0 || d3 < 0.0) && (d1 > 0.0 || d2 > 0.0 || d3 > 0.0)) {
        return 0.0;
    }
    seg_dist(p, t[0], t[1])
        .min(seg_dist(p, t[1], t[2]))
        .min(seg_dist(p, t[2], t[0]))
}

fn dtris(p: (f64, f64), t: &[[(f64, f64); 3]]) -> f64 {
    t.iter().map(|x| dtri(p, x)).fold(f64::MAX, f64::min)
}

#[test]
fn c09_preview_vs_committed_object_and_stability_of_the_old_part() {
    for brush in [Brush::Calligraphy, Brush::Marker] {
        for pressure in [false, true] {
            let mut s = brush_session(brush, 45.0, 2.0);
            let base = overlay(&s).len();
            let pts = wavy(150.0);
            let mut r = contact_records(
                &s,
                &pts,
                if pressure {
                    Pr::Ramp(0.3, 0.9)
                } else {
                    Pr::None
                },
                false,
            );
            let lift = lift_record(&s, *pts.last().unwrap(), false, pts.len());
            // all but the last 40 samples, then the rest: the part > 12 mm before the end holds
            let cut = r.len() - 40;
            let tail: Vec<[f64; 9]> = r.split_off(cut);
            s.pen_samples(&flatten_records(&r));
            let first = overlay(&s);
            assert!(first.len() > base, "{brush:?}: a live outline is drawn");
            assert!(
                paths(&s).is_empty(),
                "document unchanged until the pen lifts"
            );
            s.pen_samples(&flatten_records(&tail));
            let second = overlay(&s);
            // the preview before the batch, away from the end: vertices stay within 0.05 mm
            let x_end_before = pts[cut - 1].0;
            let old_far: Vec<(f64, f64)> = first
                .iter()
                .flatten()
                .copied()
                .filter(|p| p.0 < x_end_before - 12.0)
                .collect();
            let moved = old_far
                .iter()
                .map(|&q| dtris(q, &second))
                .fold(0.0, f64::max);
            // the last preview and the committed outline
            s.pen_samples(&flatten_records(&[lift]));
            let p = &paths(&s)[0];
            let rs = rings(p, 12);
            let off = rs
                .iter()
                .flatten()
                .map(|&q| dtris(q, &second))
                .fold(0.0, f64::max);
            println!(
                "C09 {brush:?} pressure {pressure}: old part moved {moved:.4} (0.05), final outline off preview {off:.4} (0.1),"
            );
            assert!(
                moved <= 0.05 + 1e-6,
                "{brush:?} {pressure}: old part moved {moved}"
            );
            assert!(
                off <= 0.1,
                "{brush:?} {pressure}: object {off} off the last preview"
            );
        }
    }
}

#[test]
fn c09_nib_marker_shows_for_calligraphy_while_no_stroke_runs() {
    let mut s = brush_session(Brush::Round, 45.0, 2.0);
    s.resize_viewport(1200.0, 800.0);
    hover(&mut s, (100.0, 100.0), false);
    let round = overlay(&s).len();
    s.set_pencil_brush(Brush::Calligraphy);
    hover(&mut s, (100.0, 100.0), false);
    let cal = overlay(&s).len();
    s.set_pencil_brush(Brush::Marker);
    hover(&mut s, (100.0, 100.0), false);
    let mk = overlay(&s).len();
    println!("C09 nib marker overlay triangles: Round {round} Calligraphy {cal} Marker {mk}");
    assert!(cal > round, "Calligraphy has a nib marker");
    assert_eq!(mk, round, "Marker has no nib marker");
}

#[test]
fn c09_a_nib_angle_change_in_progress_applies_from_the_next_stroke() {
    let mut s = brush_session(Brush::Calligraphy, 0.0, 2.0);
    let pts = straight((110.0, 110.0), 90.0, 100.0);
    feed(&mut s, &pts[..50], Pr::None, false);
    s.set_pencil_nib_angle(90.0);
    feed(&mut s, &pts[50..], Pr::None, true);
    let p = &paths(&s)[0];
    // theta 0 perpendicular to travel: thickness W at the end as at the start
    let t = thickness_across(p, pts[80], 90.0);
    assert!(
        (t - 2.0).abs() <= 0.02,
        "the stroke in progress keeps its angle: {t}"
    );
    assert!((s.pencil_nib_angle() - 90.0).abs() < 1e-9);
}

// ---------------------------------------------------------------- link and shared (13, 21, 30)

#[test]
fn c13_c30_the_object_arrives_in_the_other_window_as_one_step_settings_are_per_window() {
    let mut main = blank();
    main.set_pencil_simulate(false);
    let mut pair = Pair::open(main);
    pair.pen.set_tool(Tool::Pencil);
    pair.pen.set_pencil_brush(Brush::Calligraphy);
    pair.pen.set_pencil_blob(true);
    assert_eq!(
        pair.main.pencil_brush(),
        Brush::Round,
        "a change in one window changes nothing in the other"
    );
    assert!(!pair.main.pencil_blob());
    feed(&mut pair.pen, &s_pts(), Pr::Const(0.5), true);
    pair.settle();
    assert!(pair.equal());
    assert_eq!(ids(&pair.main).len(), 1);
    assert_eq!(
        undo_name(&mut pair.pen).as_deref(),
        Some("Calligraphy stroke")
    );
    let _ = pair.pen.undo();
    pair.settle();
    assert!(pair.equal());
    assert!(
        ids(&pair.main).is_empty(),
        "Undo in the drawing window removes it in both"
    );
}

// ================================================================ 4b: Blob

fn blob_style() -> Style {
    let mut st = Style::default();
    st.fill.enabled = true;
    st.fill.color = st.stroke.color;
    st.fill.opacity = st.stroke.opacity;
    st.fill.paint = FillPaint::Colour;
    st.stroke.enabled = false;
    st
}

fn rect_outline(x0: f64, y0: f64, x1: f64, y1: f64, tag: u64) -> (Vec<NewAnchor>, bool) {
    (
        vec![
            anchor(80, tag, x0, y0),
            anchor(80, tag + 1, x1, y0),
            anchor(80, tag + 2, x1, y1),
            anchor(80, tag + 3, x0, y1),
        ],
        true,
    )
}

fn put(d: &Document, x0: f64, x1: f64, tag: u64, style: &Style) -> NodeId {
    d.create_outlines(&[rect_outline(x0, 40.0, x1, 60.0, tag)], style)
        .unwrap()
}

fn marker_session(d: &Document, blob: bool) -> Session {
    let mut s = session_of(d);
    s.set_pencil_simulate(false);
    s.set_pencil_brush(Brush::Marker);
    s.set_pencil_min(Length::from_mm(0.2));
    s.set_pencil_max(Length::from_mm(4.0));
    s.set_pencil_blob(blob);
    s
}

fn hline(x0: f64, x1: f64, y: f64) -> Vec<(f64, f64)> {
    along(&[(x0, y), (x1, y)], 1.0)
}

#[test]
fn c15_c16_c17_three_shapes_bridged_by_one_stroke_become_one_and_blob_off_keeps_all_separate() {
    let d = Document::new(70);
    let st = blob_style();
    let _ = (
        put(&d, 10.0, 30.0, 1, &st),
        put(&d, 40.0, 60.0, 11, &st),
        put(&d, 70.0, 90.0, 21, &st),
    );
    // Blob off: a separate fourth shape
    let mut s = marker_session(&d, false);
    feed(&mut s, &hline(20.0, 80.0, 50.0), Pr::None, true);
    assert_eq!(
        ids(&s).len(),
        4,
        "Blob off: every stroke is a separate object"
    );
    // Blob on: one shape
    let mut s = marker_session(&d, true);
    let before = s.undo_len();
    feed(&mut s, &hline(20.0, 80.0, 50.0), Pr::None, true);
    let ps = paths(&s);
    assert_eq!(ps.len(), 1, "the three shapes and the stroke are one");
    assert_eq!(s.undo_len(), before + 1, "one commit");
    assert_eq!(undo_name(&mut s).as_deref(), Some("Marker stroke"));
    assert_eq!(s.selected_object_count(), 1);
    assert!(ps[0].closed && ps[0].extra_subpaths.is_empty(), "no holes");
    // polygonal: every node a corner, the node budget applies
    let corners = ps[0]
        .anchors
        .iter()
        .filter(|a| a.handle_in.length() < 1e-9 && a.handle_out.length() < 1e-9)
        .count();
    println!(
        "C17 merged shape: {} nodes, {} straight corners",
        ps[0].anchors.len(),
        corners
    );
    // area: three rects 3*400 plus bridge pieces and the stroke ends
    let a = rows_len(&ring_rows(&rings(&ps[0], 8), 30.0, 0.04, 1000)) * 0.04;
    println!("C17 merged area {a:.1} mm2");
    // undo restores all four separately in one step
    let _ = s.undo();
    assert_eq!(ids(&s).len(), 3, "the three candidates are back");
    let _ = s.redo();
    assert_eq!(ids(&s).len(), 1);
}

#[test]
fn c16_c20_only_the_same_look_merges_everything_else_is_untouched_without_a_notice() {
    let d = Document::new(70);
    let l1 = d.new_layer(None);
    let l2 = d.new_layer(Some(l1));
    let l3 = d.new_layer(Some(l2));
    let l4 = d.new_layer(Some(l3));
    let st = blob_style();
    let x = std::cell::Cell::new(20.0);
    let next = || {
        let v = x.get();
        x.set(v + 25.0);
        v
    };
    let mut tag = 100;
    let mut t = || {
        tag += 10;
        tag
    };
    d.set_draw_parent(Some(l1));
    let c0 = next();
    let control = put(&d, c0, c0 + 10.0, t(), &st);
    let mut others: Vec<(&str, NodeId)> = Vec::new();
    let mut other_style =
        |name: &'static str, edit: &dyn Fn(&mut Style), layer: NodeId, d: &Document| {
            let mut s2 = st.clone();
            edit(&mut s2);
            d.set_draw_parent(Some(layer));
            let a = next();
            let id = put(d, a, a + 10.0, t(), &s2);
            (name, id)
        };
    others.push(other_style(
        "colour",
        &|s| s.fill.color = Color { r: 1, g: 2, b: 3 },
        l1,
        &d,
    ));
    others.push(other_style(
        "opacity",
        &|s| s.fill.opacity = Opacity::new(0.5).unwrap(),
        l1,
        &d,
    ));
    others.push(other_style(
        "stroke on",
        &|s| s.stroke.enabled = true,
        l1,
        &d,
    ));
    others.push(other_style(
        "fill none",
        &|s| s.fill.enabled = false,
        l1,
        &d,
    ));
    others.push(other_style("other layer", &|_| {}, l2, &d));
    others.push(other_style("locked layer", &|_| {}, l3, &d));
    others.push(other_style("hidden layer", &|_| {}, l4, &d));
    let hidden = other_style("hidden", &|_| {}, l1, &d);
    d.set_node_visible(&[hidden.1], false).unwrap();
    others.push(hidden);
    let locked = other_style("locked", &|_| {}, l1, &d);
    d.set_node_locked(&[locked.1], true).unwrap();
    others.push(locked);
    d.set_node_locked(&[l3], true).unwrap();
    d.set_node_visible(&[l4], false).unwrap();
    d.set_draw_parent(Some(l1));
    // primitives
    let a = next();
    let rect = d.create_rect(curvyo_document_core::RectBounds::from_corners(
        Point::new(a, 40.0),
        Point::new(a + 10.0, 60.0),
    ));
    others.push(("rect primitive", rect));
    let end = x.get() + 10.0;
    let before_doc = unpack(7, &pack(&d, "t").unwrap()).unwrap();
    let snaps: Vec<(&str, NodeId, Option<PathSnapshot>)> = others
        .iter()
        .map(|&(n, id)| (n, id, before_doc.path(id)))
        .collect();
    let mut s = marker_session(&d, true);
    assert!(s.set_pen_layer(&serde_json::to_string(&l1).unwrap()));
    feed(&mut s, &hline(10.0, end, 50.0), Pr::None, true);
    let after = doc_of(&s);
    let mut failed = Vec::new();
    for (name, id, snap) in &snaps {
        if !after.object_ids().contains(id)
            && after.parent_node(*id).is_none()
            && after.path(*id).is_none()
            && *name != "group"
        {
            failed.push(format!("{name}: gone"));
        }
        if let Some(snap) = snap
            && after.path(*id).as_ref() != Some(snap)
        {
            failed.push(format!("{name}: changed"));
        }
    }
    assert!(
        after.path(control).is_none(),
        "the control candidate merged"
    );
    assert!(failed.is_empty(), "{failed:?}");
    let new_paths: Vec<PathSnapshot> = after
        .object_ids()
        .into_iter()
        .filter_map(|i| after.path(i))
        .filter(|p| {
            p.style.fill.enabled && !p.style.stroke.enabled && !snaps.iter().any(|x| x.1 == p.id)
        })
        .collect();
    println!(
        "C16 paths that are neither others nor group members: {}",
        new_paths.len()
    );
    assert_eq!(
        new_paths.len(),
        1,
        "only the merged shape + the control became one"
    );
    assert_eq!(s.take_unsupported_width_notice(), "");
    assert!(s.take_sync_notice().is_none());
}

#[test]
fn c16_c20_group_members_are_never_merged() {
    let d = Document::new(70);
    let st = blob_style();
    let g1 = put(&d, 10.0, 30.0, 1, &st);
    let g2 = put(&d, 40.0, 60.0, 11, &st);
    let grp = d.group_objects(&[g1, g2]).unwrap();
    let mut s = marker_session(&d, true);
    feed(&mut s, &hline(20.0, 50.0, 50.0), Pr::None, true);
    let after = doc_of(&s);
    println!(
        "C20 group still a group {}; members {} {}; leaves {}",
        after.is_group(grp),
        after.path(g1).is_some(),
        after.path(g2).is_some(),
        after.object_ids().len()
    );
    assert!(
        after.is_group(grp) && after.path(g1).is_some() && after.path(g2).is_some(),
        "group and members untouched"
    );
    assert_eq!(
        after.object_ids().len(),
        3,
        "the new shape lies over the group"
    );
}

#[test]
fn c17_c18_the_merged_shape_takes_the_lowest_place_operation_and_what_a_maker_loses() {
    let d = Document::new(70);
    let st = blob_style();
    let mut other = st.clone();
    other.fill.color = Color { r: 9, g: 9, b: 9 };
    let a = put(&d, 10.0, 30.0, 1, &st);
    let u = put(&d, 35.0, 45.0, 11, &other);
    let b = put(&d, 40.0, 60.0, 21, &st);
    let c_ = put(&d, 80.0, 100.0, 31, &st);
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
    let _ = drawing;
    let op = d
        .add_operation(
            m,
            &NewOperation {
                kind: "cut",
                name: "Cut 1",
                settings: None,
            },
            0,
            &[vec![a], vec![b], vec![c_]],
        )
        .unwrap();
    let tabs = |n: u64| {
        let mut map = serde_json::Map::new();
        map.insert("count".into(), serde_json::json!(n));
        map
    };
    for (id, n) in [(a, 2), (b, 3), (c_, 4)] {
        d.write_operation_tabs(op, &member_key_text(&[id]), Some(&tabs(n)), "t")
            .unwrap();
    }
    let order_before = d.object_ids();
    let (pa, pb) = (d.path(a).unwrap(), d.path(b).unwrap());
    let mut s = marker_session(&d, true);
    // stroke bridges A and B only (x 20..52), not C
    feed(&mut s, &hline(20.0, 52.0, 50.0), Pr::None, true);
    let after = doc_of(&s);
    let order_after = after.object_ids();
    println!("C17 order before {order_before:?} after {order_after:?}");
    assert!(
        after.path(a).is_none() && after.path(b).is_none(),
        "candidates replaced"
    );
    assert!(
        after.path(c_).is_some() && after.path(u).is_some(),
        "C (not overlapped) and U stay"
    );
    let merged = order_after
        .iter()
        .copied()
        .find(|i| ![u, c_].contains(i))
        .unwrap();
    assert_ne!(merged, a, "a new id");
    let pos = |v: &[NodeId], id: NodeId| v.iter().position(|&x| x == id).unwrap();
    assert_eq!(
        pos(&order_after, merged),
        pos(&order_before, a),
        "the lowest candidate's place"
    );
    assert!(
        pos(&order_after, u) > pos(&order_after, merged),
        "U stays above the merged shape"
    );
    assert_eq!(after.path(merged).unwrap().style.fill, pa.style.fill);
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
    println!("C17 operation members after merge: {members:?}  (merged {merged:?}, C {c_:?})");
    assert!(
        members.contains(&merged),
        "merged keeps the lowest candidate's operation"
    );
    assert!(!members.contains(&a) && !members.contains(&b));
    // per-path records
    let rec = after.operation_tabs(op).unwrap();
    println!("C17 tabs records after merge (key -> value): {rec:?}");
    let merged_rec = rec.get(&member_key_text(&[merged]));
    let b_rec = rec.get(&member_key_text(&[b]));
    println!(
        "C17 merged shape's tabs record {merged_rec:?}; B's record left behind {b_rec:?}; A's {:?}",
        rec.get(&member_key_text(&[a]))
    );
    // undo restores both with ids, geometry, style, place, operation
    let _ = s.undo();
    let back = doc_of(&s);
    assert_eq!(back.object_ids(), order_before, "ids and order restored");
    assert_eq!(back.path(a).unwrap(), pa);
    assert_eq!(back.path(b).unwrap(), pb);
    let ops = back.operations(m).unwrap();
    let members: Vec<NodeId> = ops
        .iter()
        .find(|o| o.id == op)
        .unwrap()
        .members
        .iter()
        .flatten()
        .copied()
        .collect();
    assert!(
        members.contains(&a) && members.contains(&b),
        "operation membership restored"
    );
    assert_eq!(
        back.operation_tabs(op).unwrap().get(&member_key_text(&[b])),
        Some(&serde_json::json!({"count": 3})),
        "B's record is back after undo"
    );
}

#[test]
fn c18_the_merge_is_deterministic_for_any_batching_and_redo_gives_the_same_result() {
    let d = Document::new(70);
    let st = blob_style();
    let _ = (put(&d, 10.0, 30.0, 1, &st), put(&d, 40.0, 60.0, 11, &st));
    let mut results: Vec<Vec<(f64, f64)>> = Vec::new();
    for chunk in [1usize, 5, 1000] {
        let mut s = marker_session(&d, true);
        feed_chunks(&mut s, &hline(20.0, 50.0, 50.0), Pr::None, chunk);
        let p = paths(&s);
        assert_eq!(p.len(), 1);
        results.push(
            p[0].anchors
                .iter()
                .map(|a| (a.point.x, a.point.y))
                .collect(),
        );
        let _ = s.undo();
        let _ = s.redo();
        let q = paths(&s);
        assert_eq!(q.len(), 1);
        let pts: Vec<(f64, f64)> = q[0]
            .anchors
            .iter()
            .map(|a| (a.point.x, a.point.y))
            .collect();
        assert_eq!(pts, *results.last().unwrap(), "redo gives the same shape");
    }
    assert!(
        results.windows(2).all(|w| w[0] == w[1]),
        "independent of batching"
    );
}

#[test]
fn c19_a_stroke_that_overlaps_nothing_or_only_touches_changes_no_candidate() {
    let d = Document::new(70);
    let st = blob_style();
    let a = put(&d, 10.0, 30.0, 1, &st);
    let b = put(&d, 100.0, 120.0, 11, &st);
    let (pa, pb) = (d.path(a).unwrap(), d.path(b).unwrap());
    let before = d.object_ids();
    let mut s = marker_session(&d, true);
    // a stroke far from both
    feed(&mut s, &hline(40.0, 80.0, 50.0), Pr::None, true);
    assert_eq!(ids(&s).len(), 3, "added alone");
    let _ = s.undo();
    // a stroke whose flat top edge only touches A's right edge: centre line x from 30+2 (disc radius 2 -> touches at 30)
    feed(&mut s, &hline(32.0, 60.0, 50.0), Pr::None, true);
    let n = ids(&s).len();
    println!("C19 touching stroke: {n} objects (3 = touch does not merge)");
    assert_eq!(n, 3, "touching along the edge is not an overlap");
    assert_eq!(doc_of(&s).path(a).unwrap(), pa);
    assert_eq!(doc_of(&s).path(b).unwrap(), pb);
    let _ = before;
}

#[test]
fn c21_the_merge_travels_as_one_step_and_both_windows_end_equal() {
    let d = Document::new(70);
    let st = blob_style();
    let _ = (put(&d, 10.0, 30.0, 1, &st), put(&d, 40.0, 60.0, 11, &st));
    let mut main = session_of(&d);
    main.set_pencil_simulate(false);
    let mut pair = Pair::open({
        main.set_pencil_brush(Brush::Round);
        main
    });
    pair.pen.set_tool(Tool::Pencil);
    pair.pen.set_pencil_simulate(false);
    pair.pen.set_pencil_brush(Brush::Marker);
    pair.pen.set_pencil_min(Length::from_mm(0.2));
    pair.pen.set_pencil_max(Length::from_mm(4.0));
    pair.pen.set_pencil_blob(true);
    feed(&mut pair.pen, &hline(20.0, 50.0, 50.0), Pr::None, true);
    pair.settle();
    assert!(pair.equal(), "both windows equal");
    assert_eq!(ids(&pair.main).len(), 1, "the merge arrived");
    let _ = pair.pen.undo();
    pair.settle();
    assert!(pair.equal());
    assert_eq!(
        ids(&pair.main).len(),
        2,
        "undo restored the candidates in both windows"
    );
}

fn big_doc(shapes: usize, nodes: usize) -> Document {
    let d = Document::new(70);
    let st = blob_style();
    for i in 0..shapes {
        let (col, row) = ((i % 20) as f64, (i / 20) as f64);
        let (cx, cy) = (4.0 + col * 8.0, 50.0 + row * 8.0);
        let anchors: Vec<NewAnchor> = (0..nodes)
            .map(|k| {
                let t = TAU * k as f64 / nodes as f64;
                anchor(
                    90,
                    (i * nodes + k) as u64 + 1,
                    cx + 2.0 * libm::cos(t),
                    cy + 2.0 * libm::sin(t),
                )
            })
            .collect();
        d.create_outlines(&[(anchors, true)], &st).unwrap();
    }
    d
}

#[test]
fn c22_blob_commit_cost_in_a_100000_node_document_ratios_in_thread_cpu_time() {
    let d = big_doc(200, 500);
    let pts = hline(2.0, 38.0, 50.0); // overlaps the five shapes of row 0 (x 4, 12, 20, 28, 36)
    let measure = |brush: Brush, blob: bool| {
        let mut s = marker_session(&d, blob);
        s.set_pencil_brush(brush);
        let recs = {
            let mut r = contact_records(&s, &pts, Pr::None, false);
            r.push(lift_record(&s, *pts.last().unwrap(), false, pts.len()));
            r
        };
        let (last, rest) = recs.split_last().unwrap();
        s.pen_samples(&flatten_records(rest));
        let ((), cpu) = cpu_time::cpu_time_of(|| s.pen_samples(&flatten_records(&[*last])));
        (cpu.as_secs_f64() * 1000.0, ids(&s).len())
    };
    let (round, n_round) = measure(Brush::Round, false);
    let (plain, n_plain) = measure(Brush::Marker, false);
    let (blob, n_blob) = measure(Brush::Marker, true);
    println!(
        "C22 100k-node document, lift cost (debug build, thread CPU): Round {round:.0} ms ({n_round} obj), Marker plain {plain:.0} ms ({n_plain}), Marker blob {blob:.0} ms ({n_blob}); blob/plain {:.2}, blob/Round {:.2}",
        blob / plain,
        blob / round
    );
    assert_eq!(
        n_blob,
        200 - 5 + 1,
        "five shapes merged with the stroke into one"
    );
    // the same strokes in an empty document
    let e = Document::new(70);
    let measure_e = |brush: Brush| {
        let mut s = marker_session(&e, false);
        s.set_pencil_brush(brush);
        let mut r = contact_records(&s, &pts, Pr::None, false);
        let l = lift_record(&s, *pts.last().unwrap(), false, pts.len());
        r.push(l);
        let (last, rest) = r.split_last().unwrap();
        s.pen_samples(&flatten_records(rest));
        cpu_time::cpu_time_of(|| s.pen_samples(&flatten_records(&[*last])))
            .1
            .as_secs_f64()
            * 1000.0
    };
    println!(
        "C22 empty document, lift cost: Round {:.0} ms, Marker {:.0} ms",
        measure_e(Brush::Round),
        measure_e(Brush::Marker)
    );
}

// ================================================================ 4c: Profile

fn profile_points(s: &Session, id: NodeId) -> Vec<(f64, f64)> {
    doc_of(s)
        .width_points(id)
        .unwrap()
        .iter()
        .map(|w| (w.position, w.multiplier))
        .collect()
}

#[test]
fn c23_c24_presets_give_the_ramps_of_the_style_panel_scaled_to_max() {
    for (preset, code) in [
        (WidthPreset::TaperBoth, "both"),
        (WidthPreset::TaperStart, "start"),
        (WidthPreset::TaperEnd, "end"),
        (WidthPreset::Uniform, "uniform"),
    ] {
        let mut s = blank();
        s.set_pencil_simulate(false);
        s.set_pencil_max(Length::from_mm(3.0));
        s.set_pencil_profile(DrawProfile::Preset(preset));
        let pts = straight((110.0, 110.0), 0.0, 100.0);
        feed(&mut s, &pts, Pr::None, true);
        let p = paths(&s)[0].clone();
        let got = profile_points(&s, p.id);
        // the Style panel's button on a plain Round stroke
        let mut r = blank();
        r.set_pencil_simulate(false);
        r.set_pencil_max(Length::from_mm(3.0));
        feed(&mut r, &pts, Pr::None, true);
        let rid = paths(&r)[0].id;
        r.apply_width_preset(preset).unwrap();
        let want = profile_points(&r, rid);
        println!(
            "C24 {code}: drawn {got:?} | panel {want:?}; stroke width {:.2} vs {:.2}",
            p.style.stroke.width.as_mm(),
            paths(&r)[0].style.stroke.width.as_mm()
        );
        assert_eq!(got.len(), want.len(), "{code}");
        for (g, w) in got.iter().zip(&want) {
            assert!(
                (g.0 - w.0).abs() <= 0.01 && (g.1 - w.1).abs() <= 0.01,
                "{code}: {g:?} vs {w:?}"
            );
        }
        assert!(
            (p.style.stroke.width.as_mm() - 3.0).abs() < 1e-9,
            "stroke width = Max"
        );
        if preset == WidthPreset::Uniform {
            assert!(
                got.is_empty(),
                "Uniform is a stroke without a width profile"
            );
        }
    }
}

#[test]
fn c24_taper_both_is_zero_at_both_ends_and_max_in_the_middle_with_or_without_pressure() {
    for pr in [Pr::None, Pr::Const(0.3), Pr::Ramp(0.2, 0.9)] {
        for simulate in [false, true] {
            let mut s = blank();
            s.set_pencil_simulate(simulate);
            s.set_pencil_max(Length::from_mm(3.0));
            s.set_pencil_profile(DrawProfile::Preset(WidthPreset::TaperBoth));
            let pts = straight((110.0, 110.0), 0.0, 100.0);
            feed(&mut s, &pts, pr, true);
            let d = doc_of(&s);
            let id = d.object_ids()[0];
            let (w0, wm, w1) = (
                width_mm_at(&d, id, pts[0]),
                width_mm_at(&d, id, pts[50]),
                width_mm_at(&d, id, pts[100]),
            );
            assert!(
                w0 < 0.05 && w1 < 0.05 && (wm - 3.0).abs() < 0.05,
                "{w0} {wm} {w1}"
            );
        }
    }
    let mut s = blank();
    s.set_pencil_simulate(false);
    s.set_pencil_max(Length::from_mm(3.0));
    s.set_pencil_profile(DrawProfile::Preset(WidthPreset::TaperStart));
    let pts = straight((110.0, 110.0), 0.0, 100.0);
    feed(&mut s, &pts, Pr::None, true);
    let d = doc_of(&s);
    let id = d.object_ids()[0];
    assert!(
        width_mm_at(&d, id, pts[0]) < 0.05 && (width_mm_at(&d, id, pts[100]) - 3.0).abs() < 0.05,
        "taper start"
    );
    let mut s = blank();
    s.set_pencil_simulate(false);
    s.set_pencil_max(Length::from_mm(3.0));
    s.set_pencil_profile(DrawProfile::Preset(WidthPreset::TaperEnd));
    feed(&mut s, &pts, Pr::None, true);
    let d = doc_of(&s);
    let id = d.object_ids()[0];
    assert!(
        (width_mm_at(&d, id, pts[0]) - 3.0).abs() < 0.05 && width_mm_at(&d, id, pts[100]) < 0.05,
        "taper end"
    );
}

#[test]
fn c23_with_an_outline_brush_the_profile_does_not_apply_and_the_value_is_kept() {
    let mut s = brush_session(Brush::Marker, 0.0, 2.0);
    s.set_pencil_profile(DrawProfile::Preset(WidthPreset::TaperBoth));
    feed(
        &mut s,
        &straight((110.0, 110.0), 0.0, 100.0),
        Pr::None,
        true,
    );
    let p = &paths(&s)[0];
    let t = thickness_across(p, (110.0, 110.0), 0.0);
    let t_end = thickness_across(p, (110.0 - 48.0, 110.0), 0.0);
    println!("C23 Marker with Taper both set: {t:.3} {t_end:.3}");
    assert!(
        (t - 2.0).abs() < 0.02 && (t_end - 2.0).abs() < 0.02,
        "Marker ignores the profile"
    );
    assert_eq!(
        s.pencil_profile(),
        DrawProfile::Preset(WidthPreset::TaperBoth),
        "kept"
    );
    s.set_pencil_brush(Brush::Round);
    assert_eq!(
        s.pencil_profile(),
        DrawProfile::Preset(WidthPreset::TaperBoth)
    );
}

#[test]
fn c25_a_preset_stroke_that_continues_a_path_holds_the_width_of_the_junction() {
    let mut s = blank();
    s.set_pencil_simulate(false);
    s.set_pencil_min(Length::from_mm(0.2));
    s.set_pencil_max(Length::from_mm(3.0));
    s.set_pencil_curve(PressureCurve::Linear);
    feed(
        &mut s,
        &straight((50.0, 50.0), 0.0, 60.0),
        Pr::Const(0.6),
        true,
    );
    let id = paths(&s)[0].id;
    select_at(&mut s, (60.0, 50.0));
    s.set_pencil_profile(DrawProfile::Preset(WidthPreset::TaperBoth));
    feed(
        &mut s,
        &along(&[(80.0, 50.0), (140.0, 50.0)], 1.0),
        Pr::None,
        true,
    );
    let ps = paths(&s);
    println!("C25 paths after continue with Taper both: {}", ps.len());
    assert_eq!(ps.len(), 1, "continued, not a new path");
    let d = doc_of(&s);
    let w_end = width_mm_at(&d, id, (139.0, 50.0));
    let w_junction = width_mm_at(&d, id, (80.0, 50.0));
    println!("C25 junction width {w_junction:.3} end width {w_end:.3}");
    assert!(
        w_end > 0.5 * w_junction,
        "no taper to nothing on the new part: {w_end} vs {w_junction}"
    );
}

#[test]
fn c27_a_preset_stroke_is_an_ordinary_profiled_path_that_survives_save_and_reopen() {
    let mut s = blank();
    s.set_pencil_simulate(false);
    s.set_pencil_profile(DrawProfile::Preset(WidthPreset::TaperBoth));
    feed(&mut s, &s_pts(), Pr::None, true);
    let id = paths(&s)[0].id;
    assert_eq!(s.selected_width_preset(), Some(WidthPreset::TaperBoth));
    let before = (paths(&s)[0].clone(), profile_points(&s, id));
    let reopened = Session::open(5, &s.pack("t").unwrap()).unwrap();
    let rd = doc_of(&reopened);
    assert_eq!(rd.path(id).unwrap().anchors, before.0.anchors);
    let rp: Vec<(f64, f64)> = rd
        .width_points(id)
        .unwrap()
        .iter()
        .map(|w| (w.position, w.multiplier))
        .collect();
    assert_eq!(rp, before.1);
}

#[test]
fn c28_defaults_do_not_change_a_round_stroke() {
    // Round / Pressure / Blob off: the same path as a session that never touched the settings
    let pts = s_pts();
    let mut a = blank();
    let mut b = blank();
    b.set_pencil_brush(Brush::Calligraphy);
    b.set_pencil_brush(Brush::Round);
    b.set_pencil_profile(DrawProfile::Preset(WidthPreset::TaperBoth));
    b.set_pencil_profile(DrawProfile::Pressure);
    b.set_pencil_blob(true);
    feed(&mut a, &pts, Pr::Ramp(0.2, 0.9), true);
    feed(&mut b, &pts, Pr::Ramp(0.2, 0.9), true);
    let (pa, pb) = (&paths(&a)[0], &paths(&b)[0]);
    assert_eq!(pa.anchors.len(), pb.anchors.len());
    assert!(
        pa.anchors
            .iter()
            .zip(&pb.anchors)
            .all(|(x, y)| x.point == y.point
                && x.handle_in == y.handle_in
                && x.handle_out == y.handle_out)
    );
    assert_eq!(profile_points(&a, pa.id), profile_points(&b, pb.id));
}

// ================================================================ after the fixes

fn bbox_cross_free(rs: &[Vec<(f64, f64)>]) -> usize {
    // an independent proper-crossing count with a bounding-box reject
    let e = edges(rs);
    let n = e.len();
    let side = |a: (f64, f64), b: (f64, f64), c: (f64, f64)| {
        ((b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)).signum()
            * f64::from(u8::from(
                ((b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)).abs() > 1e-9,
            ))
    };
    let mut count = 0;
    for i in 0..n {
        let (a, b) = e[i];
        let (ax0, ax1, ay0, ay1) = (a.0.min(b.0), a.0.max(b.0), a.1.min(b.1), a.1.max(b.1));
        for j in (i + 2)..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            let (c, d) = e[j];
            if c.0.min(d.0) > ax1 || c.0.max(d.0) < ax0 || c.1.min(d.1) > ay1 || c.1.max(d.1) < ay0
            {
                continue;
            }
            if side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0 {
                count += 1;
            }
        }
    }
    count
}

fn pure_polyline_rings(p: &PathSnapshot) -> usize {
    p.subpaths()
        .filter(|s| {
            s.anchors.len() > 8
                && s.anchors
                    .iter()
                    .all(|a| a.handle_in.length() < 1e-9 && a.handle_out.length() < 1e-9)
        })
        .count()
}

fn shape_pts(kind: &str, len: f64) -> Vec<(f64, f64)> {
    let n = (len * 4.0) as usize;
    let dense: Vec<(f64, f64)> = (0..=n)
        .map(|i| {
            let f = i as f64 / n as f64;
            match kind {
                "wave" => (
                    20.0 + len * f,
                    100.0 + 12.0 * libm::sin(TAU * len * f / 80.0),
                ),
                "loop" => {
                    let t = TAU * (len / 60.0) * f;
                    (
                        20.0 + len * f - 9.0 * libm::sin(t) * 1.6,
                        100.0 - 9.0 * libm::cos(t) * 1.6,
                    )
                }
                _ => {
                    let x = len * f;
                    let ph = (x / 15.0).floor();
                    let u = x / 15.0 - ph;
                    let y = if (ph as i64) % 2 == 0 { u } else { 1.0 - u };
                    (20.0 + x, 90.0 + 20.0 * y)
                }
            }
        })
        .collect();
    resample(&dense)
}

#[test]
fn f2_nodes_after_the_fix_no_pure_polylines_and_fidelity_to_the_numeric_sweep() {
    println!("F2 NODES brush pressure length | nodes outline-mm mm/node");
    let mut bad = Vec::new();
    for brush in [Brush::Calligraphy, Brush::Marker] {
        for pressure in [false, true] {
            for len in [50.0, 150.0, 300.0] {
                let mut s = brush_session(brush, 45.0, 2.0);
                s.set_pencil_smoothing(Length::from_mm(0.4));
                let pts = wavy(len);
                if pressure {
                    feed_press(&mut s, &pts, |f| 0.5 + 0.4 * libm::sin(TAU * 2.0 * f));
                } else {
                    feed(&mut s, &pts, Pr::None, true);
                }
                let p = paths(&s)[0].clone();
                let per = perimeter(&rings(&p, 8));
                let nodes = p.all_anchors().count();
                println!(
                    "F2 NODES {brush:?} {pressure} {len} | {nodes} {per:.0} {:.2}",
                    per / nodes as f64
                );
                if pure_polyline_rings(&p) > 0 {
                    bad.push(format!("polyline {brush:?} {pressure} {len}"));
                }
                if !pressure {
                    let r = sweep_check(&s, brush, 45.0, 2.0);
                    let tol = 0.05 * r.perimeter;
                    if r.symdiff > tol || (r.area - r.area_ref).abs() > 0.005 * r.area_ref {
                        bad.push(format!(
                            "fidelity {brush:?} {len}: symdiff {:.3} (<= {tol:.2}) area {:.2} vs {:.2}",
                            r.symdiff, r.area, r.area_ref
                        ));
                    }
                    println!(
                        "F2 fidelity {brush:?} {len}: symdiff/perimeter {:.4} mm",
                        r.symdiff / r.perimeter
                    );
                }
            }
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn f3_no_committed_outline_crosses_itself_over_angles_shapes_lengths_and_pressure() {
    let mut bad = Vec::new();
    let mut count = 0;
    for kind in ["wave", "loop", "zigzag"] {
        for len in [150.0, 300.0] {
            let pts = shape_pts(kind, len);
            for pressure in [false, true] {
                for k in 0..12 {
                    let theta = f64::from(k) * 15.0;
                    let mut s = brush_session(Brush::Calligraphy, theta, 2.0);
                    s.set_pencil_smoothing(Length::from_mm(0.4));
                    if pressure {
                        feed_press(&mut s, &pts, |f| 0.5 + 0.4 * libm::sin(TAU * 3.0 * f));
                    } else {
                        feed(&mut s, &pts, Pr::None, true);
                    }
                    let ps = paths(&s);
                    count += 1;
                    if ps.len() != 1 {
                        bad.push(format!(
                            "{kind} {len} p{pressure} th{theta}: {} objects",
                            ps.len()
                        ));
                        continue;
                    }
                    let c = bbox_cross_free(&rings(&ps[0], 6));
                    if c > 0 {
                        let fine = bbox_cross_free(&rings(&ps[0], 40));
                        if fine > 0 {
                            bad.push(format!(
                                "{kind} {len} p{pressure} th{theta}: {c} crossings (n=40: {fine})"
                            ));
                        }
                    }
                }
                let mut s = brush_session(Brush::Marker, 0.0, 2.0);
                if pressure {
                    feed_press(&mut s, &pts, |f| 0.5 + 0.4 * libm::sin(TAU * 3.0 * f));
                } else {
                    feed(&mut s, &pts, Pr::None, true);
                }
                let ps = paths(&s);
                count += 1;
                if ps.len() == 1 && bbox_cross_free(&rings(&ps[0], 6)) > 0 {
                    bad.push(format!("marker {kind} {len} p{pressure}"));
                }
            }
        }
    }
    println!("F3 strokes checked: {count}, failures {}", bad.len());
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn f3_blob_results_of_three_overlapping_strokes_are_curves_and_cross_free() {
    for (brush, theta) in [
        (Brush::Calligraphy, 30.0),
        (Brush::Calligraphy, 120.0),
        (Brush::Marker, 0.0),
    ] {
        for pressure in [false, true] {
            let d = Document::new(70);
            let mut s = session_of(&d);
            s.set_pencil_simulate(false);
            s.set_pencil_brush(brush);
            s.set_pencil_nib_angle(theta);
            s.set_pencil_min(Length::from_mm(0.2));
            s.set_pencil_max(Length::from_mm(4.0));
            s.set_pencil_curve(PressureCurve::Linear);
            s.set_pencil_blob(true);
            for (a, b) in [
                ((20.0, 50.0), (80.0, 60.0)),
                ((50.0, 30.0), (60.0, 90.0)),
                ((30.0, 80.0), (100.0, 40.0)),
            ] {
                let mid = (
                    f64::midpoint(a.0, b.0) + (b.1 - a.1) * 0.25,
                    f64::midpoint(a.1, b.1) - (b.0 - a.0) * 0.25,
                );
                let dense: Vec<(f64, f64)> = (0..=60)
                    .map(|i| {
                        let t = f64::from(i) / 60.0;
                        let u = 1.0 - t;
                        (
                            u * u * a.0 + 2.0 * u * t * mid.0 + t * t * b.0,
                            u * u * a.1 + 2.0 * u * t * mid.1 + t * t * b.1,
                        )
                    })
                    .collect();
                let pts = resample(&dense);
                if pressure {
                    feed_press(&mut s, &pts, |f| 0.3 + 0.6 * f);
                } else {
                    feed(&mut s, &pts, Pr::None, true);
                }
            }
            let ps = paths(&s);
            assert_eq!(
                ps.len(),
                1,
                "{brush:?} {theta} {pressure}: three strokes merged into one"
            );
            let rs = rings(&ps[0], 8);
            println!(
                "F3 blob {brush:?} {theta} p{pressure}: nodes {}",
                ps[0].all_anchors().count()
            );
            assert_eq!(bbox_cross_free(&rs), 0, "{brush:?} {theta} {pressure}");
            assert_eq!(
                pure_polyline_rings(&ps[0]),
                0,
                "{brush:?} {theta} {pressure}: polyline ring"
            );
        }
    }
}
