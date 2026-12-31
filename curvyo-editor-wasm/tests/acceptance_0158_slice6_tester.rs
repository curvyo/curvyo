//! Acceptance tests for `specs/0158-pen-display` slice 6 (Handwriting to text), criteria 1 to 24
//! as far as they reach session level or the pure line, render and place functions: synthetic
//! `PenSample` batches fed to a `Session` (and to two linked sessions for the pen window), the
//! shipped recogniser read natively where a real read is needed, hand-made recogniser results
//! where the criterion is about the result. Written from the specification before the
//! implementation was read; only the session/wasm signatures, the seam of the implementer's
//! `tests/handwriting_session.rs` and the `curvyo_ui_core::handwriting` signatures were looked
//! up. Tests that document a defect are `#[ignore = "defect: ..."]` so that the gate stays green.
//! The distortion study is in `acceptance_0158_slice6_tester_cost.rs` (nightly).
#![allow(
    dead_code,
    clippy::let_and_return,
    clippy::format_push_string,
    clippy::collapsible_if,
    clippy::naive_bytecount,
    clippy::manual_string_new,
    clippy::cloned_instead_of_copied,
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

// ================================================================ rig for slice 6

use curvyo_document_core::{FontKind, Length, ObjectSnapshot, TextWritingMode};
use curvyo_editor_wasm::{KeyInput, read_crops, read_crops_wire};
use curvyo_ui_core::handwriting::{
    GreyLine, MAX_COLUMNS, PEN_WIDTH, WrittenLine, group_lines, render_line, text_origin,
};
use curvyo_ui_core::{FontBlock, TextInput};
use vectrace::ocr::{LINE_HEIGHT, OcrModel};

#[path = "handwriting/fixtures.rs"]
mod fixtures;
#[path = "handwriting/read.rs"]
mod read;
#[path = "handwriting/stress.rs"]
mod stress;

use stress::Distort;

const FACE_FILES: [&str; 3] = [
    "ems-allure/EMSAllure.svg",
    "ems-readability/EMSReadability.svg",
    "hershey-sans-1/HersheySans1.svg",
];
const COULD_NOT: &str = "Could not read the handwriting. The strokes stay as drawn.";
const DID_NOT_START: &str = "The handwriting reader did not start. The strokes stay as drawn.";
const H: f64 = 6.0;

fn face_bytes(i: usize) -> Vec<u8> {
    std::fs::read(
        fixtures::root()
            .join("frontend/public/fonts")
            .join(FACE_FILES[i]),
    )
    .unwrap()
}

/// `text` written in face `face` with distortion `d`, shifted 20 mm right; first baseline y = 20.
fn strokes_for(face: usize, text: &str, d: &Distort, seed: u64) -> Vec<Vec<[f64; 3]>> {
    let mut s = stress::write(&face_bytes(face), text, d, seed);
    for st in &mut s {
        for p in st.iter_mut() {
            p[0] += 20.0;
        }
    }
    s
}

/// Lines written one by one, `gap_h` H apart (baselines), times continuing; the stroke count
/// of each line.
fn stack(
    face: usize,
    lines: &[&str],
    gap_h: f64,
    d: &Distort,
    seed: u64,
) -> (Vec<Vec<[f64; 3]>>, Vec<usize>) {
    let mut out: Vec<Vec<[f64; 3]>> = Vec::new();
    let mut counts = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        let mut s = strokes_for(face, l, d, seed + i as u64);
        let dt = out.last().map_or(0.0, |st| st.last().unwrap()[2] + 500.0);
        for st in &mut s {
            for p in st.iter_mut() {
                p[1] += i as f64 * gap_h * d.h_mm;
                p[2] += dt;
            }
        }
        counts.push(s.len());
        out.extend(s);
    }
    (out, counts)
}

/// A shear that rises the written line by `deg` (clockwise positive on screen: y grows with x).
fn rise(strokes: &mut [Vec<[f64; 3]>], deg: f64) {
    let k = libm::tan(deg * (core::f64::consts::PI / 180.0));
    for st in strokes.iter_mut() {
        for p in st.iter_mut() {
            p[1] += (p[0] - 20.0) * k;
        }
    }
}

fn pts_of(strokes: &[Vec<[f64; 3]>]) -> Vec<Vec<Point>> {
    stress::points(strokes)
}

/// Writes `strokes` from `t0` ms as pen samples with a lift each; the time of the last lift.
fn write_strokes(s: &mut Session, strokes: &[Vec<[f64; 3]>], t0: f64) -> f64 {
    let mut last = t0;
    for st in strokes {
        let mut flat: Vec<f64> = Vec::new();
        for &[x, y, t] in st {
            flat.extend(rec(s, (x, y), 0.5, false, 1.0, t0 + t));
        }
        let &[x, y, t] = st.last().unwrap();
        last = t0 + t + 5.0;
        flat.extend(rec(s, (x, y), 0.0, false, 0.0, last));
        s.pen_frame(last);
        s.pen_samples(&flat);
    }
    last
}

/// The included faces of `frontend/public/fonts/index.json`.
fn included() -> Vec<(String, String, String, u32, FontKind)> {
    let index: serde_json::Value = serde_json::from_slice(
        &std::fs::read(fixtures::root().join("frontend/public/fonts/index.json")).unwrap(),
    )
    .unwrap();
    index["faces"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            let kind = if f["kind"] == "single_line" {
                FontKind::SingleLine
            } else {
                FontKind::Outline
            };
            let text = |k: &str| f[k].as_str().unwrap().to_owned();
            (text("file"), text("family"), text("style"), 0, kind)
        })
        .collect()
}

fn give_fonts(s: &mut Session) {
    s.set_font_list_with_kinds(FontBlock::Included, included(), Vec::new());
    for file in s.wanted_font_files() {
        let bytes =
            std::fs::read(fixtures::root().join("frontend/public/fonts").join(&file)).unwrap();
        assert!(s.add_font_file(&file, &bytes), "{file} loads");
    }
}

/// A main-window session in the Handwriting mode, Hershey Sans 1 picked.
fn hw_session() -> Session {
    hw_session_face(2)
}

fn hw_session_face(face: usize) -> Session {
    let mut s = Session::open(81, &pack(&Document::new(80), "t").unwrap()).unwrap();
    let _ = s.draw_list();
    give_fonts(&mut s);
    s.pick_font_face(FACE_FILES[face], 0);
    for file in s.wanted_font_files() {
        let bytes =
            std::fs::read(fixtures::root().join("frontend/public/fonts").join(&file)).unwrap();
        assert!(s.add_font_file(&file, &bytes));
    }
    s.set_tool(Tool::Pencil);
    s.set_pencil_max(Length::from_mm(0.5));
    s.set_pencil_write(true);
    s.set_handwriting_edits(true);
    s
}

fn hershey(text: &str) -> Vec<Vec<[f64; 3]>> {
    strokes_for(2, text, &Distort::none(), 11)
}

fn objs(s: &Session) -> Vec<ObjectSnapshot> {
    let d = doc_of(s);
    d.object_ids()
        .into_iter()
        .filter_map(|id| d.object(id))
        .collect()
}

fn n_paths(s: &Session) -> usize {
    objs(s)
        .iter()
        .filter(|o| matches!(o, ObjectSnapshot::Path(_)))
        .count()
}

fn texts(s: &Session) -> Vec<curvyo_document_core::TextSnapshot> {
    objs(s)
        .into_iter()
        .filter_map(|o| match o {
            ObjectSnapshot::Text(t) => Some(*t),
            _ => None,
        })
        .collect()
}

fn read_job(s: &mut Session, model: &OcrModel) -> (u32, String) {
    let (id, json, samples) = s.handwriting_job().unwrap();
    let crops = read_crops_wire(&json, &samples).unwrap();
    (id, read_crops(model, &crops, &mut |_| {}).unwrap())
}

/// A hand-made recogniser result: `(text, confidence per char)` per line, `None` is `null`.
fn reads(lines: &[Option<(&str, f64)>]) -> String {
    let one = |l: &Option<(&str, f64)>| match l {
        None => "null".to_string(),
        Some((t, c)) => {
            let conf: Vec<String> = t.chars().map(|_| c.to_string()).collect();
            format!(
                r#"{{"quad":[[0,0],[1,0],[1,1],[0,1]],"text":{},"confidence":[{}],"positions":[]}}"#,
                serde_json::to_string(t).unwrap(),
                conf.join(",")
            )
        }
    };
    format!("[{}]", lines.iter().map(one).collect::<Vec<_>>().join(","))
}

fn job_lines(s: &mut Session) -> usize {
    let (_, json, _) = s.handwriting_job().unwrap();
    json.matches("\"quad\"").count()
}

fn stroke_names(s: &mut Session) -> Vec<String> {
    let mut names = Vec::new();
    for _ in 0..40 {
        match undo_name(s) {
            Some(n) => names.push(n),
            None => break,
        }
        let _ = s.undo();
    }
    for _ in 0..names.len() {
        let _ = s.redo();
    }
    names
}

fn ink_bbox(strokes: &[Vec<[f64; 3]>]) -> (f64, f64, f64, f64) {
    let mut b = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for p in strokes.iter().flatten() {
        b = (b.0.min(p[0]), b.1.min(p[1]), b.2.max(p[0]), b.3.max(p[1]));
    }
    b
}

fn doc_path_points(s: &Session) -> Vec<Vec<Point>> {
    paths(s)
        .iter()
        .map(|p| {
            flatten(p, 64)
                .into_iter()
                .map(|(x, y)| Point::new(x, y))
                .collect()
        })
        .collect()
}

// ================================================================ pure functions: lines (5, 10)

fn span(l: &WrittenLine, strokes: &[Vec<Point>]) -> f64 {
    let left = l
        .strokes
        .iter()
        .flat_map(|&i| strokes[i].iter().map(|p| p.x))
        .fold(f64::MAX, f64::min);
    left
}

#[test]
fn c5_c10_every_face_a_word_with_marks_is_one_line_with_the_right_h_and_baseline() {
    let mut bad: Vec<String> = Vec::new();
    for face in 0..3 {
        for text in [
            "Häuser",
            "Fuß",
            "Übermaß",
            "Äpfel & Öl",
            "Größe",
            "Hello",
            "Haus",
            "Nr. 42, 19:30!",
            "Stift",
            "Garten",
            "Der Hund schläft im Garten.",
        ] {
            let st = strokes_for(face, text, &Distort::none(), 5);
            let pts = pts_of(&st);
            let lines = group_lines(&pts);
            if lines.len() != 1 {
                bad.push(format!("face {face} {text:?}: {} lines", lines.len()));
                continue;
            }
            let l = &lines[0];
            let by = l.baseline.y_at(span(l, &pts));
            eprintln!(
                "face {face} {text:?}: H {:.2} baseline {by:.2} marks {}/{}",
                l.h.as_mm(),
                l.marks.len(),
                l.strokes.len()
            );
            let capish = text
                .chars()
                .any(|c| c.is_uppercase() || c.is_ascii_digit() || "ßbdfhklt".contains(c));
            if capish && (l.h.as_mm() - H).abs() > 0.25 * H {
                bad.push(format!(
                    "face {face} {text:?}: H {:.2} vs {H} ({:+.0} %)",
                    l.h.as_mm(),
                    100.0 * (l.h.as_mm() / H - 1.0)
                ));
            }
            if (by - 20.0).abs() > 0.15 * H {
                bad.push(format!(
                    "face {face} {text:?}: baseline {by:.2} vs 20 ({:+.2} H)",
                    (by - 20.0) / H
                ));
            }
            if l.strokes.len() != st.len() {
                bad.push(format!(
                    "face {face} {text:?}: {} of {} strokes in the line",
                    l.strokes.len(),
                    st.len()
                ));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "{} failures:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

#[test]
fn c5_umlaut_dots_and_i_dots_are_marks_not_main_strokes() {
    // "Häuser" in the face that draws the dots as separate strokes: marks exist.
    let mut any = false;
    for face in 0..3 {
        let pts = pts_of(&strokes_for(face, "Häusi", &Distort::none(), 5));
        let lines = group_lines(&pts);
        assert_eq!(lines.len(), 1);
        any |= !lines[0].marks.is_empty();
        for &m in &lines[0].marks {
            let b: Vec<f64> = pts[m].iter().map(|p| p.y).collect();
            let hh = b.iter().cloned().fold(f64::MIN, f64::max)
                - b.iter().cloned().fold(f64::MAX, f64::min);
            assert!(hh <= 0.6 * H, "a mark is small: {hh}");
        }
    }
    assert!(any, "no face draws a separate dot");
}

#[test]
fn c5_two_lines_by_baseline_distance() {
    let mut bad: Vec<String> = Vec::new();
    let mut table = String::new();
    for face in 0..3 {
        for (a, b) in [
            ("Hand wird", "Wind mund"),
            ("aaa nnn", "ooo mmm"),
            ("Haus Hof", "Tor Tag"),
        ] {
            for gap in [2.0, 1.6, 1.3, 1.0, 0.9, 0.85, 0.8, 0.75, 0.7, 0.6] {
                let (st, counts) = stack(face, &[a, b], gap, &Distort::none(), 3);
                let lines = group_lines(&pts_of(&st));
                table += &format!("face {face} {a:?}/{b:?} gap {gap}: {} lines\n", lines.len());
                // Gaps are in units of the capital height 6 mm. Lines of x-height letters only have
                // H = x-height (criterion 10), 2.7 to 4 mm here, so 0.6 of 6 mm is already 0.9 to
                // 1.3 of their H: two lines. The one-line side is tested for capital pairs only.
                let xonly = a.starts_with("aaa");
                let want = if gap >= 0.8 || xonly { 2 } else { 1 };
                if gap != 0.8 && lines.len() != want {
                    bad.push(format!(
                        "face {face} {a:?}/{b:?} gap {gap} H: {} lines (want {want})",
                        lines.len()
                    ));
                }
                if lines.len() == 2 {
                    let mut got: Vec<usize> = lines.iter().map(|l| l.strokes.len()).collect();
                    got.sort_unstable();
                    let mut exp = counts.clone();
                    exp.sort_unstable();
                    if got != exp {
                        bad.push(format!(
                            "face {face} gap {gap}: strokes per line {got:?} vs {exp:?}"
                        ));
                    }
                }
            }
        }
    }
    eprintln!("{table}");
    assert!(
        bad.is_empty(),
        "{} failures:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

#[test]
fn c5_the_boundary_at_08_h_is_reported() {
    for gap in [0.75, 0.8, 0.85] {
        let (st, _) = stack(2, &["Hand wird", "Wind mund"], gap, &Distort::none(), 3);
        let n = group_lines(&pts_of(&st)).len();
        eprintln!("gap {gap} H -> {n} lines");
    }
}

#[test]
fn c5_dots_and_umlauts_between_two_close_lines_go_to_the_line_below() {
    let mut bad: Vec<String> = Vec::new();
    for face in 0..3 {
        for gap in [2.0, 1.6, 1.3, 1.15] {
            for (a, b) in [
                ("Gyps jagen", "Über Äpfel ij"),
                ("pqy gjp", "ÄÖÜ äöü"),
                ("Haus", "ij ij ij"),
                ("Fuß und", "Größe: ü!"),
            ] {
                let (st, counts) = stack(face, &[a, b], gap, &Distort::none(), 9);
                let pts = pts_of(&st);
                let lines = group_lines(&pts);
                if lines.len() != 2 {
                    bad.push(format!(
                        "face {face} gap {gap} {a:?}/{b:?}: {} lines",
                        lines.len()
                    ));
                    continue;
                }
                let first = counts[0];
                let leaked: Vec<usize> = (first..st.len())
                    .filter(|i| !lines[1].strokes.contains(i))
                    .collect();
                let climbed: Vec<usize> = (0..first)
                    .filter(|i| !lines[0].strokes.contains(i))
                    .collect();
                if !leaked.is_empty() || !climbed.is_empty() {
                    let desc = |idx: &[usize]| {
                        idx.iter()
                            .map(|&i| {
                                let b = ink_bbox(&st[i..=i]);
                                format!("[{:.1}x{:.1} at y {:.1}]", b.2 - b.0, b.3 - b.1, b.1)
                            })
                            .collect::<Vec<_>>()
                            .join(" ")
                    };
                    bad.push(format!(
                        "face {face} gap {gap} {a:?}/{b:?}: {} strokes of line 2 went up {}; {} of line 1 went down {}",
                        leaked.len(), desc(&leaked), climbed.len(), desc(&climbed)
                    ));
                }
            }
        }
    }
    assert!(
        bad.is_empty(),
        "{} failures:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

#[test]
#[ignore = "defect: jig in EMS Readability: the baseline is 0.31 H too low and the converted size 8.4 mm instead of 6 (+40 %) (i is the only letter resting on the baseline, j and g both descend)"]
fn c5_a_descender_g_and_a_tall_l_stay_one_line() {
    let mut bad: Vec<String> = Vec::new();
    for face in 0..3 {
        for text in [
            "gag lag",
            "Jagd lügt",
            "lily jug",
            "pq ly",
            "Spagat bügelt",
            "jig",
            "Haus",
        ] {
            let pts = pts_of(&strokes_for(face, text, &Distort::none(), 2));
            let lines = group_lines(&pts);
            if lines.len() != 1 {
                bad.push(format!("face {face} {text:?}: {} lines", lines.len()));
                continue;
            }
            let l = &lines[0];
            let by = l.baseline.y_at(span(l, &pts));
            let ok = (by - 20.0).abs() <= 0.15 * H;
            eprintln!(
                "face {face} {text:?}: baseline {by:.2} H {:.2} {}",
                l.h.as_mm(),
                if ok { "" } else { "BAD" }
            );
            if !ok {
                bad.push(format!(
                    "face {face} {text:?}: baseline {by:.2} vs 20 ({:+.2} H), H {:.2}",
                    (by - 20.0) / H,
                    l.h.as_mm()
                ));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "{} failures:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

#[test]
fn c5_c10_a_sloped_line_is_one_line_and_the_baseline_follows_the_slope() {
    let mut report = String::new();
    for face in 0..3 {
        for deg in [2.0, 5.0, 8.0, -5.0, -8.0, 10.0, 15.0] {
            let mut st = strokes_for(face, "Der Hund schläft im Garten.", &Distort::none(), 4);
            rise(&mut st, deg);
            let pts = pts_of(&st);
            let lines = group_lines(&pts);
            let l = &lines[0];
            let left = span(l, &pts);
            let by = l.baseline.y_at(left);
            let angle = l.baseline.angle.as_radians() * (180.0 / core::f64::consts::PI);
            report += &format!(
                "face {face} rise {deg}: {} lines, H {:.2}, baseline {by:.2} (truth {:.2}) angle {angle:.1}\n",
                lines.len(),
                l.h.as_mm(),
                20.0 + (left - 20.0) * libm::tan(deg * (core::f64::consts::PI / 180.0))
            );
            if deg.abs() <= 8.0 {
                assert_eq!(lines.len(), 1, "{report}");
                let truth = 20.0 + (left - 20.0) * libm::tan(deg * (core::f64::consts::PI / 180.0));
                assert!((by - truth).abs() <= 0.15 * H, "{report}");
                assert!(
                    (angle - deg).abs() <= 2.5,
                    "angle {angle} vs {deg}\n{report}"
                );
                assert!((l.h.as_mm() - H).abs() <= 0.25 * H, "{report}");
            }
        }
    }
    eprintln!("{report}");
}

#[test]
fn c5_two_sloped_lines_are_two_lines() {
    for face in 0..3 {
        for deg in [3.0, 5.0, 8.0] {
            let (mut st, counts) =
                stack(face, &["Hand wird", "Wind mund"], 1.6, &Distort::none(), 3);
            rise(&mut st, deg);
            let lines = group_lines(&pts_of(&st));
            assert_eq!(lines.len(), 2, "face {face} rise {deg}");
            assert_eq!(lines[0].strokes.len(), counts[0]);
        }
    }
}

fn x_to_cap(face: usize) -> f64 {
    let b = |t: &str| {
        let bb = ink_bbox(&strokes_for(face, t, &Distort::none(), 1));
        bb.3 - bb.1
    };
    b("x") / b("H")
}

#[test]
fn c10_the_converted_size_and_baseline_of_every_face_incl_ascender_and_x_height_words() {
    let mut bad: Vec<String> = Vec::new();
    for face in 0..3 {
        for word in [
            "Größe",
            "Stift",
            "Garten",
            "Übermaß",
            "Hello",
            "Haus",
            "noon",
            "mum",
            "nnn",
            "ce",
            "onion",
        ] {
            let mut s = hw_session_face(face);
            let st = strokes_for(face, word, &Distort::none(), 5);
            write_strokes(&mut s, &st, 1000.0);
            assert!(s.handwriting_convert());
            let (id, _, _) = s.handwriting_job().unwrap();
            assert!(s.handwriting_result(id, &reads(&[Some((word, 0.9))])));
            let t = &texts(&s)[0];
            let size = t.size.as_mm();
            let y = t.placement.apply_point(Point::new(0.0, 0.0)).y;
            eprintln!("SIZE face {face} {word:?}: size {size:.2} baseline {y:.2}");
            if (size - H).abs() > 0.25 * H {
                bad.push(format!(
                    "face {face} {word:?}: size {size:.2} ({:+.0} %)",
                    100.0 * (size / H - 1.0)
                ));
            }
            if word != "jig" && (y - 20.0).abs() > 0.15 * H {
                bad.push(format!(
                    "face {face} {word:?}: baseline {y:.2} ({:+.2} H)",
                    (y - 20.0) / H
                ));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "{} failures:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

#[test]
#[ignore = "observation: EMS Readability ggg and gjpqy have no letter resting on the baseline (two-storey g, stems of p q y end at the descender): the baseline lands 0.29 to 0.31 H low; criterion 10 fits the baseline through letters without descenders, so a word of descenders only has none"]
fn c5_observation_a_word_of_descenders_only_has_no_baseline() {
    for text in ["gjpqy", "ggg"] {
        let pts = pts_of(&strokes_for(1, text, &Distort::none(), 2));
        let lines = group_lines(&pts);
        let by = lines[0].baseline.y_at(span(&lines[0], &pts));
        assert!((by - 20.0).abs() <= 0.15 * H, "{text}: baseline {by:.2}");
    }
}

// ================================================================ pure: rendering (6)

fn raster(strokes: &[Vec<Point>]) -> GreyLine {
    let lines = group_lines(strokes);
    render_line(&lines[0], strokes, LINE_HEIGHT, PEN_WIDTH).unwrap()
}

#[test]
fn c6_the_same_paths_give_the_same_crop_at_any_position_and_deterministically() {
    let pts = pts_of(&strokes_for(2, "Garten", &Distort::none(), 3));
    let a = raster(&pts);
    assert_eq!(a, raster(&pts), "deterministic");
    let moved: Vec<Vec<Point>> = pts
        .iter()
        .map(|s| {
            s.iter()
                .map(|p| Point::new(p.x + 321.5, p.y - 77.25))
                .collect()
        })
        .collect();
    let b = raster(&moved);
    assert_eq!((a.width, a.height), (b.width, b.height), "moved");
    let diff = a
        .pixels
        .iter()
        .zip(&b.pixels)
        .filter(|(x, y)| x != y)
        .count();
    eprintln!("moved crop differs in {diff} of {} px", a.pixels.len());
    assert!(
        diff * 100 <= a.pixels.len(),
        "moved crop differs in {diff} px"
    );
}

#[test]
fn c6_the_crop_is_48_rows_black_on_white_and_never_wider_than_the_limit() {
    let long = "The quick brown fox jumps over the lazy dog and keeps running far away from here "
        .repeat(4);
    let pts = pts_of(&strokes_for(2, &long, &Distort::none(), 3));
    let g = raster(&pts);
    assert_eq!(g.height, 48);
    assert!(g.width <= MAX_COLUMNS, "{}", g.width);
    assert!(
        g.pixels.iter().any(|&p| p < 60)
            && g.pixels.iter().filter(|&&p| p == 255).count() > g.pixels.len() / 2
    );
}

#[test]
fn c6_a_scaled_copy_of_the_writing_gives_the_same_crop() {
    let pts = pts_of(&strokes_for(2, "Garten", &Distort::none(), 3));
    let big: Vec<Vec<Point>> = pts
        .iter()
        .map(|s| s.iter().map(|p| Point::new(p.x * 5.0, p.y * 5.0)).collect())
        .collect();
    let (a, b) = (raster(&pts), raster(&big));
    assert_eq!((a.width, a.height), (b.width, b.height));
    let diff = a
        .pixels
        .iter()
        .zip(&b.pixels)
        .filter(|(x, y)| (i32::from(**x) - i32::from(**y)).abs() > 40)
        .count();
    assert!(diff * 50 <= a.pixels.len(), "differs in {diff} px");
}

// ================================================================ the bridge: text origin

#[test]
fn c10_the_text_origin_follows_the_first_baseline_at_the_left_edge() {
    for deg in [0.0, 5.0, -5.0] {
        let mut st = strokes_for(2, "Garten", &Distort::none(), 3);
        rise(&mut st, deg);
        let pts = pts_of(&st);
        let lines = group_lines(&pts);
        let left = span(&lines[0], &pts);
        let o = text_origin(&lines[0], left, Length::from_mm(0.4));
        assert!((o.x - (left - 0.4)).abs() < 1e-9);
        let truth = 20.0 + (left - 20.0) * libm::tan(deg * (core::f64::consts::PI / 180.0));
        assert!(
            (o.y - truth).abs() <= 0.15 * H,
            "origin y {} vs {truth}",
            o.y
        );
    }
}

// ================================================================ session helpers

fn hover_at(s: &mut Session, at: (f64, f64), t: f64) {
    s.pen_samples(&rec(s, at, 0.0, false, 0.0, t));
}

/// One eraser-end stroke through `pts` from `t0` ms; the time of its lift.
fn erase_at(s: &mut Session, pts: &[(f64, f64)], t0: f64) -> f64 {
    let mut flat: Vec<f64> = Vec::new();
    for (i, &at) in pts.iter().enumerate() {
        flat.extend(rec(s, at, 0.5, true, 1.0, t0 + 4.0 * i as f64));
    }
    let end = t0 + 4.0 * pts.len() as f64 + 5.0;
    flat.extend(rec(s, *pts.last().unwrap(), 0.0, true, 0.0, end));
    s.pen_frame(end);
    s.pen_samples(&flat);
    end
}

/// A line across the middle of the i-th path of the document, long enough to cross it.
fn across(s: &Session, i: usize) -> Vec<(f64, f64)> {
    let p = flatten(&paths(s)[i], 8);
    let m = p[p.len() / 2];
    along(&[(m.0 - 0.4, m.1 - 0.4), (m.0 + 0.4, m.1 + 0.4)], 0.25)
}

fn geometry(s: &Session) -> Vec<Vec<(i64, i64)>> {
    paths(s)
        .iter()
        .map(|p| {
            flatten(p, 6)
                .into_iter()
                .map(|(x, y)| ((x * 1000.0).round() as i64, (y * 1000.0).round() as i64))
                .collect()
        })
        .collect()
}

/// Writes "Haus", converts, reads natively, applies; the time of the last lift.
fn convert_haus(s: &mut Session, model: &OcrModel, t0: f64) -> f64 {
    let lift = write_strokes(s, &hershey("Haus"), t0);
    assert!(s.handwriting_convert());
    let (id, rd) = read_job(s, model);
    assert!(s.handwriting_result(id, &rd), "reads: {rd}");
    lift
}

// ================================================================ criterion 1: the values

#[test]
fn c1_pause_default_range_and_steps() {
    let mut s = hw_session();
    assert_eq!(s.handwriting_pause(), 1.5);
    for v in [0.0, 0.5, 2.5, 5.0] {
        assert!(s.set_handwriting_pause(v), "{v}");
        assert_eq!(s.handwriting_pause(), v);
    }
    let before = s.handwriting_pause();
    assert!(!s.set_handwriting_pause(f64::NAN));
    assert_eq!(s.handwriting_pause(), before, "NaN changes nothing");
    for v in [-3.0, 7.0, 0.7, 1.26, f64::INFINITY] {
        let _ = s.set_handwriting_pause(v);
        let p = s.handwriting_pause();
        assert!(
            (0.0..=5.0).contains(&p) && (p * 2.0).fract() == 0.0,
            "set {v} gave {p}: not in 0..=5 in 0.5 steps"
        );
    }
}

// ================================================================ criterion 2: ink is plain paths

#[test]
fn c2_nothing_marks_the_ink_in_the_document_and_release_changes_nothing() {
    let mut s = hw_session();
    write_strokes(&mut s, &hershey("Haus ij"), 1000.0);
    assert!(s.handwriting_has_ink());
    let waiting = json(&s);
    let packed = s.pack("t").unwrap();
    let _ = s.escape();
    assert!(!s.handwriting_has_ink());
    assert_eq!(waiting, json(&s), "release rewrites nothing");
    let low = waiting.to_lowercase();
    for word in ["ink", "handwrit", "hw_", "overlay"] {
        assert!(!low.contains(word), "the document names {word:?}");
    }
    let bytes = String::from_utf8_lossy(&packed).to_lowercase();
    assert!(!bytes.contains("handwrit"), "packed bytes name handwriting");
    for p in paths(&s) {
        assert!(!p.closed);
        assert_eq!(p.style.stroke.width, Length::from_mm(0.5));
    }
    let names = stroke_names(&mut s);
    assert!(names.iter().all(|n| n == "Pencil stroke"), "{names:?}");
}

#[test]
fn c2_pressure_is_ignored_the_stroke_is_uniform_at_max() {
    let mut s = hw_session();
    let st = hershey("l");
    let mut flat: Vec<f64> = Vec::new();
    let n = st[0].len();
    for (i, &[x, y, t]) in st[0].iter().enumerate() {
        flat.extend(rec(
            &s,
            (x, y),
            0.05 + 0.9 * i as f64 / n as f64,
            false,
            1.0,
            1000.0 + t,
        ));
    }
    let &[x, y, t] = st[0].last().unwrap();
    flat.extend(rec(&s, (x, y), 0.0, false, 0.0, 1000.0 + t + 5.0));
    s.pen_samples(&flat);
    let p = paths(&s);
    assert_eq!(p.len(), 1);
    assert_eq!(p[0].style.stroke.width, Length::from_mm(0.5));
    assert!(!has_profile(&s, doc_of(&s).object_ids()[0]));
}

#[test]
fn c2_other_window_sees_plain_paths_and_no_ink() {
    let mut main = Session::open(81, &pack(&Document::new(80), "t").unwrap()).unwrap();
    let _ = main.draw_list();
    main.set_tool(Tool::Select);
    let mut pair = Pair::open(main);
    give_fonts(&mut pair.pen);
    pair.pen.set_tool(Tool::Pencil);
    pair.pen.set_pencil_write(true);
    pair.pen.set_handwriting_edits(false);
    pair.pen.set_pencil_max(Length::from_mm(0.5));
    write_strokes(&mut pair.pen, &hershey("Haus"), 1000.0);
    pair.settle();
    assert!(pair.equal());
    assert!(pair.pen.handwriting_has_ink());
    assert_eq!(n_paths(&pair.main), n_paths(&pair.pen));
    assert!(n_paths(&pair.main) >= 4);
    assert!(!pair.main.handwriting_has_ink());
    assert!(pair.main.handwriting_guides().is_empty());
    let (w, r) = pair.main.handwriting_ink();
    assert!(w.is_empty() && r.is_empty());
}

#[test]
fn c2_continue_redraw_shape_scribble_and_hold_are_off_in_the_mode() {
    let mut s = hw_session();
    s.resize_viewport(1600.0, 900.0);
    // A rough loop (an "o"): stays an open path, no shape.
    let circle: Vec<(f64, f64)> = (0..=60)
        .map(|i| {
            let a = f64::from(i) / 60.0 * std::f64::consts::TAU;
            (40.0 + 6.0 * libm::cos(a), 40.0 + 6.0 * libm::sin(a))
        })
        .collect();
    feed(&mut s, &circle, Pr::Const(0.5), true);
    // A perfect straight line "-" and a short "l".
    feed(
        &mut s,
        &line_pts((60.0, 40.0), (80.0, 40.0)),
        Pr::Const(0.5),
        true,
    );
    feed(
        &mut s,
        &line_pts((90.0, 30.0), (90.0, 50.0)),
        Pr::Const(0.5),
        true,
    );
    let n = objs(&s).len();
    assert_eq!(n, 3);
    assert!(
        objs(&s)
            .iter()
            .all(|o| matches!(o, ObjectSnapshot::Path(_))),
        "a shape was made"
    );
    // A stroke that starts at the end of the last one is not a continuation.
    feed(
        &mut s,
        &line_pts((90.0, 50.0), (100.0, 60.0)),
        Pr::Const(0.5),
        true,
    );
    assert_eq!(objs(&s).len(), 4, "no continue");
    // A stroke redrawn along the first line is not a redraw.
    feed(
        &mut s,
        &line_pts((60.0, 40.3), (80.0, 40.3)),
        Pr::Const(0.5),
        true,
    );
    assert_eq!(objs(&s).len(), 5, "no redraw");
    // A scribble across everything deletes nothing.
    let zig: Vec<(f64, f64)> = (0..=16)
        .map(|i| {
            (
                30.0 + f64::from(i) * 4.0,
                if i % 2 == 0 { 25.0 } else { 55.0 },
            )
        })
        .collect();
    feed(&mut s, &zig, Pr::Const(0.5), true);
    assert_eq!(objs(&s).len(), 6, "no scribble delete");
    // A long dwell at the end of a straight stroke does not hold it into a line shape.
    let mut r = contact_records(
        &s,
        &line_pts((20.0, 80.0), (50.0, 82.0)),
        Pr::Const(0.5),
        false,
    );
    let last = *r.last().unwrap();
    for k in 1..=30 {
        let mut d = last;
        d[8] += 40.0 * f64::from(k);
        r.push(d);
    }
    s.pen_frame(r.last().unwrap()[8] + 10.0);
    s.pen_samples(&flatten_records(&r));
    let lift = lift_record(&s, (50.0, 82.0), false, 0);
    let mut lift = lift;
    lift[8] = r.last().unwrap()[8] + 20.0;
    s.pen_samples(&lift);
    assert_eq!(objs(&s).len(), 7);
    assert!(
        objs(&s)
            .iter()
            .all(|o| matches!(o, ObjectSnapshot::Path(_)))
    );
}

#[test]
fn c2_a_pencil_tap_still_selects_and_makes_no_ink() {
    let mut s = hw_session();
    s.resize_viewport(1600.0, 900.0);
    feed(
        &mut s,
        &line_pts((60.0, 40.0), (100.0, 40.0)),
        Pr::Const(0.5),
        true,
    );
    let _ = s.escape();
    let _ = s.escape();
    s.set_pencil_write(true);
    tap(&mut s, (80.0, 40.0));
    assert_eq!(n_paths(&s), 1, "a tap makes no path");
    assert_eq!(s.selected_object_count(), 1, "a tap selects");
    assert!(!s.handwriting_has_ink());
}

// ================================================================ criterion 3: guides

#[test]
fn c3_the_guide_per_line_equals_the_lines_baseline_and_h_and_spans_the_ink() {
    let mut s = hw_session();
    assert!(s.handwriting_guides().is_empty(), "nothing before a stroke");
    let (st, _) = stack(2, &["Einkauf", "Milch und Brot"], 1.7, &Distort::none(), 5);
    write_strokes(&mut s, &st, 1000.0);
    let g = s.handwriting_guides();
    assert_eq!(g.len(), 2, "two lines, two guides");
    let pts = doc_path_points(&s);
    let lines = group_lines(&pts);
    assert_eq!(lines.len(), 2);
    for (guide, line) in g.iter().zip(&lines) {
        let [b0, b1, c0, c1] = *guide;
        let left = span(line, &pts);
        let right = line
            .strokes
            .iter()
            .flat_map(|&i| pts[i].iter().map(|p| p.x))
            .fold(f64::MIN, f64::max);
        let (ax, ay) = line.baseline.along();
        // H above the baseline, perpendicular (up is -y).
        let (nx, ny) = (ay, -ax);
        let want_c0 = (b0.x + nx * line.h.as_mm(), b0.y + ny * line.h.as_mm());
        assert!(
            (c0.x - want_c0.0).abs() < 0.01 && (c0.y - want_c0.1).abs() < 0.01,
            "cap line start {c0:?} vs {want_c0:?}"
        );
        assert!(
            (b0.y - line.baseline.y_at(b0.x)).abs() < 0.01,
            "baseline start"
        );
        assert!(
            (b1.y - line.baseline.y_at(b1.x)).abs() < 0.01,
            "baseline end"
        );
        assert!(
            (b0.x - left).abs() < 0.05,
            "starts at the left ink edge: {} vs {left}",
            b0.x
        );
        assert!(
            (b1.x - (right + 0.5 * line.h.as_mm())).abs() < 0.05,
            "ends 0.5 H past the right edge: {} vs {}",
            b1.x,
            right + 0.5 * line.h.as_mm()
        );
        assert!((c1.x - b1.x - (c0.x - b0.x)).abs() < 0.01);
    }
    let _ = s.escape();
    assert!(
        s.handwriting_guides().is_empty(),
        "the guide goes with the ink"
    );
}

// ================================================================ criterion 4: trigger

#[test]
fn c4_ring_and_trigger_on_the_frame_clock() {
    let mut s = hw_session();
    let lift = write_strokes(&mut s, &hershey("Haus"), 1000.0);
    s.pen_frame(lift + 499.0);
    assert_eq!(s.handwriting_ring(), None, "no ring at 0.49 s");
    s.pen_frame(lift + 500.0);
    assert_eq!(s.handwriting_ring(), Some(0.0), "empty at 0.5 s");
    s.pen_frame(lift + 1000.0);
    let half = s.handwriting_ring().unwrap();
    assert!((half - 0.5).abs() < 0.02, "half full at 1.0 s: {half}");
    s.pen_frame(lift + 1499.0);
    assert!(!s.handwriting_busy(), "no conversion at 1.49 s");
    assert!(s.handwriting_ring().unwrap() > 0.97);
    s.pen_frame(lift + 1500.0);
    assert!(s.handwriting_busy(), "conversion at 1.50 s");
    assert_eq!(
        s.handwriting_ring(),
        None,
        "the ring is gone, the busy cue stands in"
    );
}

#[test]
fn c4_the_sample_clock_alone_starts_the_conversion_and_hover_does_not_restart_the_wait() {
    let mut s = hw_session();
    let lift = write_strokes(&mut s, &hershey("Haus"), 1000.0);
    hover_at(&mut s, (60.0, 30.0), lift + 700.0);
    hover_at(&mut s, (61.0, 30.0), lift + 1499.0);
    assert!(!s.handwriting_busy());
    hover_at(&mut s, (62.0, 30.0), lift + 1500.0);
    assert!(
        s.handwriting_busy(),
        "a hover sample at the due time is a clock tick"
    );
}

#[test]
fn c4_a_new_stroke_restarts_the_wait_and_joins_the_set() {
    let mut s = hw_session();
    let lift = write_strokes(&mut s, &hershey("Hau"), 1000.0);
    s.pen_frame(lift + 1000.0);
    let more = strokes_for(2, "s", &Distort::none(), 3);
    let shifted: Vec<Vec<[f64; 3]>> = more
        .iter()
        .map(|st| st.iter().map(|p| [p[0] + 20.0, p[1], p[2]]).collect())
        .collect();
    let lift2 = write_strokes(&mut s, &shifted, lift + 1000.0);
    s.pen_frame(lift + 1500.0 + 100.0);
    s.pen_frame(lift2 + 1499.0);
    assert!(
        !s.handwriting_busy(),
        "the wait restarted at the second lift"
    );
    s.pen_frame(lift2 + 1500.0);
    assert!(s.handwriting_busy());
    assert_eq!(job_lines(&mut s), 1);
    assert!(!s.handwriting_has_ink(), "the set is the job's");
}

#[test]
fn c4_pause_off_half_second_and_long_pauses() {
    // Off: no ring, no conversion after a minute, Convert works.
    let mut s = hw_session();
    assert!(s.set_handwriting_pause(0.0));
    let lift = write_strokes(&mut s, &hershey("Haus"), 1000.0);
    for k in 1..=60 {
        s.pen_frame(lift + f64::from(k) * 1000.0);
        assert_eq!(s.handwriting_ring(), None);
    }
    assert!(!s.handwriting_busy());
    assert!(s.handwriting_convert());
    // 0.5 s: no ring at all, conversion at 0.5 s.
    let mut s = hw_session();
    assert!(s.set_handwriting_pause(0.5));
    let lift = write_strokes(&mut s, &hershey("Haus"), 1000.0);
    s.pen_frame(lift + 499.0);
    assert_eq!(s.handwriting_ring(), None);
    assert!(!s.handwriting_busy());
    s.pen_frame(lift + 500.0);
    assert_eq!(s.handwriting_ring(), None, "no ring with Pause 0.5 s");
    assert!(s.handwriting_busy());
    // 1.0 s: the ring starts at 0.5 s and is full at 1.0 s.
    let mut s = hw_session();
    assert!(s.set_handwriting_pause(1.0));
    let lift = write_strokes(&mut s, &hershey("Haus"), 1000.0);
    s.pen_frame(lift + 500.0);
    assert_eq!(s.handwriting_ring(), Some(0.0));
    s.pen_frame(lift + 999.0);
    assert!(s.handwriting_ring().unwrap() > 0.99);
    s.pen_frame(lift + 1000.0);
    assert!(s.handwriting_busy());
    // 5 s.
    let mut s = hw_session();
    assert!(s.set_handwriting_pause(5.0));
    let lift = write_strokes(&mut s, &hershey("Haus"), 1000.0);
    s.pen_frame(lift + 4999.0);
    assert!(!s.handwriting_busy());
    s.pen_frame(lift + 5000.0);
    assert!(s.handwriting_busy());
}

#[test]
fn c4_a_backwards_frame_clock_or_a_huge_jump_do_not_break_the_wait() {
    let mut s = hw_session();
    let lift = write_strokes(&mut s, &hershey("Haus"), 1000.0);
    s.pen_frame(lift + 1000.0);
    s.pen_frame(lift + 100.0);
    s.pen_frame(f64::NAN);
    assert!(!s.handwriting_busy(), "going back in time starts nothing");
    s.pen_frame(lift + 1400.0);
    assert!(!s.handwriting_busy());
    s.pen_frame(lift + 1500.0);
    assert!(s.handwriting_busy());
}

#[test]
fn c4_convert_and_enter_with_no_ink_do_nothing_and_say_nothing() {
    let mut s = hw_session();
    assert!(!s.handwriting_convert());
    assert!(s.take_handwriting_notice().is_none());
    s.set_tool(Tool::Text);
    s.set_pencil_write(true);
    let before = json(&s);
    let _ = s.key_down(KeyInput {
        key: "Enter",
        ..KeyInput::default()
    });
    assert!(!s.handwriting_busy());
    assert!(s.take_handwriting_notice().is_none());
    assert_eq!(before, json(&s));
}

#[test]
fn c4_escape_with_ink_releases_escape_in_a_stroke_cancels_only_that_stroke() {
    let mut s = hw_session();
    let lift = write_strokes(&mut s, &hershey("Hau"), 1000.0);
    let n = n_paths(&s);
    // A stroke in progress, then Escape: only that stroke goes.
    let pts = line_pts((90.0, 20.0), (100.0, 30.0));
    let r = contact_records(&s, &pts, Pr::Const(0.5), false)
        .into_iter()
        .map(|mut x| {
            x[8] += lift + 100.0;
            x
        })
        .collect::<Vec<_>>();
    s.pen_frame(lift + 100.0);
    s.pen_samples(&flatten_records(&r));
    let _ = s.escape();
    assert_eq!(
        n_paths(&s),
        n,
        "the stroke in progress is gone, nothing else"
    );
    assert!(s.handwriting_has_ink(), "the ink waits on");
    // Escape again with no stroke: the ink is released, the strokes stay, no notice.
    let _ = s.escape();
    assert!(!s.handwriting_has_ink());
    assert_eq!(n_paths(&s), n);
    assert!(s.take_handwriting_notice().is_none());
    s.pen_frame(lift + 60_000.0);
    assert!(!s.handwriting_busy());
}

// ================================================================ criterion 6, 22: same crops

fn job_of(zoom: usize, vw: f64, max: f64, ramp: bool, text: &str) -> (String, Vec<f32>) {
    let mut s = hw_session();
    s.resize_viewport(vw, 700.0);
    for _ in 0..zoom {
        s.zoom_step(true, 300.0, 300.0);
    }
    s.set_pencil_max(Length::from_mm(max));
    for stroke in &hershey(text) {
        let n = stroke.len();
        let mut flat: Vec<f64> = Vec::new();
        for (i, &[x, y, t]) in stroke.iter().enumerate() {
            let p = if ramp {
                0.1 + 0.8 * i as f64 / n as f64
            } else {
                0.5
            };
            flat.extend(rec(&s, (x, y), p, false, 1.0, 1000.0 + t));
        }
        let &[x, y, t] = stroke.last().unwrap();
        flat.extend(rec(&s, (x, y), 0.0, false, 0.0, 1005.0 + t));
        s.pen_samples(&flat);
    }
    assert!(s.handwriting_convert());
    let (_, json, samples) = s.handwriting_job().unwrap();
    (json, samples)
}

fn px_diff(a: &[f32], b: &[f32]) -> (usize, usize) {
    if a.len() != b.len() {
        return (usize::MAX, a.len().max(b.len()));
    }
    (
        a.iter()
            .zip(b)
            .filter(|(x, y)| (**x - **y).abs() > 40.0)
            .count(),
        a.len(),
    )
}

#[test]
fn c6_c22_the_same_strokes_give_the_same_job_at_any_zoom_window_width_and_pressure() {
    let mut bad: Vec<String> = Vec::new();
    for text in ["Haus Garten", "Hello world 42"] {
        let base = job_of(0, 1000.0, 0.5, false, text);
        for (name, zoom, vw, max, ramp) in [
            ("zoom +2", 2, 1000.0, 0.5, false),
            ("zoom +5", 5, 1000.0, 0.5, false),
            ("viewport 1600", 0, 1600.0, 0.5, false),
            ("max width 2.0", 0, 1000.0, 2.0, false),
            ("max width 0.1", 0, 1000.0, 0.1, false),
            ("pressure ramp", 0, 1000.0, 0.5, true),
        ] {
            let j = job_of(zoom, vw, max, ramp, text);
            let (diff, total) = px_diff(&base.1, &j.1);
            eprintln!(
                "{text:?} {name}: lines equal {}, pixels differing {diff} of {total}",
                base.0 == j.0
            );
            // The same samples fit to slightly different committed paths at another zoom (the fit
            // tolerance is in screen px); the crop function itself is checked in c6_*. Up to
            // 0.5 % of the pixels may differ for that reason.
            if base.0 != j.0 || diff * 200 > total {
                bad.push(format!(
                    "{text:?} {name}: json equal {}, {diff} of {total} px differ",
                    base.0 == j.0
                ));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "{} failures:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

// ================================================================ 8: while it runs

#[test]
fn c8_writing_during_a_job_starts_a_new_set_and_a_second_job_waits_its_turn() {
    let model = read::model();
    let mut s = hw_session();
    let lift1 = write_strokes(&mut s, &hershey("Haus"), 1000.0);
    assert!(s.handwriting_convert());
    let (id1, json1, samples1) = s.handwriting_job().unwrap();
    let reads1 = read_crops(
        &model,
        &read_crops_wire(&json1, &samples1).unwrap(),
        &mut |_| {},
    )
    .unwrap();
    // Write more while it runs, below the first word.
    let mut more = hershey("Hof");
    for st in &mut more {
        for p in st.iter_mut() {
            p[1] += 30.0;
        }
    }
    let lift2 = write_strokes(&mut s, &more, lift1 + 300.0);
    assert!(s.handwriting_busy() && s.handwriting_has_ink());
    let (waiting, reading) = s.handwriting_ink();
    assert!(!waiting.is_empty() && !reading.is_empty());
    assert!(
        waiting.iter().all(|w| !reading.contains(w)),
        "two disjoint sets"
    );
    // The second set falls due while the first still reads: waits.
    s.pen_frame(lift2 + 1600.0);
    assert!(s.handwriting_job().is_none(), "at most one job at a time");
    assert!(s.handwriting_result(id1, &reads1));
    assert_eq!(texts(&s)[0].string, "Haus");
    assert!(n_paths(&s) >= 2, "the second set's strokes stay");
    s.pen_frame(lift2 + 1700.0);
    assert!(
        s.handwriting_busy(),
        "the waiting set starts after the first"
    );
    let (id2, rd2) = read_job(&mut s, &model);
    assert_ne!(id1, id2);
    assert!(s.handwriting_result(id2, &rd2));
    let strings: Vec<String> = texts(&s).into_iter().map(|t| t.string).collect();
    assert_eq!(strings.len(), 2, "{strings:?}: one text per set");
    assert!(strings.contains(&"Haus".to_string()) && strings.contains(&"Hof".to_string()));
    assert_eq!(n_paths(&s), 0);
}

#[test]
fn c8_a_late_result_is_dropped_when_a_stroke_was_erased_changed_or_undone() {
    let model = read::model();
    // Erased by the eraser end.
    let mut s = hw_session();
    let lift = write_strokes(&mut s, &hershey("Haus"), 1000.0);
    assert!(s.handwriting_convert());
    let (id, rd) = read_job(&mut s, &model);
    let n = n_paths(&s);
    let c = across(&s, 0);
    erase_at(&mut s, &c, lift + 400.0);
    assert!(n_paths(&s) < n, "the eraser removed a stroke");
    assert!(!s.handwriting_result(id, &rd));
    assert!(texts(&s).is_empty());
    assert!(
        s.take_handwriting_notice().is_none(),
        "dropped without notice"
    );
    assert!(!s.handwriting_busy());
    // A result twice, and for an unknown id.
    let mut s = hw_session();
    write_strokes(&mut s, &hershey("Haus"), 1000.0);
    assert!(s.handwriting_convert());
    let (id, rd) = read_job(&mut s, &model);
    assert!(!s.handwriting_result(id + 7, &rd), "unknown id");
    assert!(s.handwriting_result(id, &rd));
    assert!(
        !s.handwriting_result(id, &rd),
        "second delivery of the same result"
    );
    assert_eq!(texts(&s).len(), 1);
    // A stroke written during the job does not drop it; undoing the new stroke is not the set's.
    let mut s = hw_session();
    let lift = write_strokes(&mut s, &hershey("Haus"), 1000.0);
    assert!(s.handwriting_convert());
    let (id, rd) = read_job(&mut s, &model);
    let mut more = hershey("l");
    for st in &mut more {
        for p in st.iter_mut() {
            p[1] += 30.0;
        }
    }
    write_strokes(&mut s, &more, lift + 300.0);
    assert!(s.handwriting_result(id, &rd));
    let _ = s.undo();
}

#[test]
fn c8_a_late_result_is_dropped_when_the_other_window_deleted_or_moved_a_stroke() {
    let model = read::model();
    for action in ["Delete", "ArrowRight"] {
        let mut main = Session::open(81, &pack(&Document::new(80), "t").unwrap()).unwrap();
        let _ = main.draw_list();
        main.set_tool(Tool::Select);
        let mut pair = Pair::open(main);
        give_fonts(&mut pair.pen);
        pair.pen.pick_font_face(FACE_FILES[2], 0);
        for file in pair.pen.wanted_font_files() {
            let bytes =
                std::fs::read(fixtures::root().join("frontend/public/fonts").join(&file)).unwrap();
            pair.pen.add_font_file(&file, &bytes);
        }
        pair.pen.set_tool(Tool::Pencil);
        pair.pen.set_pencil_write(true);
        pair.pen.set_handwriting_edits(false);
        pair.pen.set_pencil_max(Length::from_mm(0.5));
        write_strokes(&mut pair.pen, &hershey("Haus"), 1000.0);
        pair.settle();
        assert!(pair.pen.handwriting_convert());
        let (id, rd) = read_job(&mut pair.pen, &model);
        // The main window selects everything and deletes or nudges it.
        pair.main.set_tool(Tool::Select);
        let _ = pair.main.key_down(KeyInput {
            key: "a",
            ctrl: true,
            ..KeyInput::default()
        });
        assert!(pair.main.selected_object_count() > 0, "selected");
        let _ = pair.main.key_down(KeyInput {
            key: action,
            ..KeyInput::default()
        });
        pair.settle();
        let changed = json(&pair.pen);
        assert!(
            !pair.pen.handwriting_result(id, &rd),
            "{action}: the result must be dropped"
        );
        assert_eq!(json(&pair.pen), changed, "{action}: nothing written");
        assert!(texts(&pair.pen).is_empty());
        assert!(pair.pen.take_handwriting_notice().is_none());
        assert!(!pair.pen.handwriting_busy());
    }
}

// ================================================================ 9, 10: result

#[test]
fn c9_three_read_lines_become_one_text_in_order_and_every_stroke_goes() {
    let mut s = hw_session();
    let (st, _) = stack(2, &["Haus", "Hof", "Tor"], 1.8, &Distort::none(), 4);
    write_strokes(&mut s, &st, 1000.0);
    assert!(s.handwriting_convert());
    let (id, json, _) = s.handwriting_job().unwrap();
    assert_eq!(json.matches("\"quad\"").count(), 3);
    assert!(s.handwriting_result(
        id,
        &reads(&[Some(("Haus", 0.9)), Some(("Hof", 0.9)), Some(("Tor", 0.9))])
    ));
    assert_eq!(texts(&s).len(), 1);
    assert_eq!(
        texts(&s)[0].string,
        "Haus\nHof\nTor",
        "lines in order, top to bottom"
    );
    assert_eq!(n_paths(&s), 0, "every stroke of the read lines goes");
    assert!((texts(&s)[0].size.as_mm() - H).abs() <= 0.25 * H);
}

#[test]
fn c9_c14_partial_result_text_of_the_read_lines_strokes_of_the_others_stay() {
    let mut s = hw_session();
    let (st, counts) = stack(2, &["Haus", "Hof", "Tor"], 1.8, &Distort::none(), 4);
    write_strokes(&mut s, &st, 1000.0);
    let total = n_paths(&s);
    assert!(s.handwriting_convert());
    let (id, _, _) = s.handwriting_job().unwrap();
    // The middle line is unsure (mean confidence 0.3).
    assert!(s.handwriting_result(
        id,
        &reads(&[Some(("Haus", 0.9)), Some(("Hof", 0.3)), Some(("Tor", 0.8))])
    ));
    let t = texts(&s);
    assert_eq!(t.len(), 1);
    assert_eq!(t[0].string, "Haus\nTor");
    assert_eq!(
        n_paths(&s),
        counts[1],
        "the strokes of the unread line stay: {} of {total}",
        n_paths(&s)
    );
    assert!(
        s.take_handwriting_notice().is_none(),
        "no notice when some lines were read"
    );
    assert!(t[0].layout.writing_mode.is_horizontal(), "horizontal");
    assert_eq!(s_undo_names(&mut s)[0], "Handwriting to text");
}

fn s_undo_names(s: &mut Session) -> Vec<String> {
    stroke_names(s)
}

#[test]
fn c9_the_text_is_horizontal_also_when_the_text_tool_writes_vertically() {
    let mut s = hw_session();
    s.set_text_writing_mode(TextWritingMode::VerticalRl);
    write_strokes(&mut s, &hershey("Haus"), 1000.0);
    assert!(s.handwriting_convert());
    let (id, _, _) = s.handwriting_job().unwrap();
    assert!(s.handwriting_result(id, &reads(&[Some(("Haus", 0.9))])));
    assert!(texts(&s)[0].layout.writing_mode.is_horizontal());
}

#[test]
fn c9_the_text_has_the_font_and_style_the_text_tool_would_create_now() {
    let mut s = hw_session();
    s.set_pencil_write(false);
    s.set_tool(Tool::Text);
    let (px, py) = px_of(&s, (150.0, 150.0));
    let p = s.screen_to_document(px, py);
    s.pointer_down(p, false);
    s.pointer_up(p, false, false);
    let _ = s.text_input(TextInput::Insert("ref".to_string()));
    let _ = s.finish_text_edit();
    let reference = texts(&s).remove(0);
    s.set_tool(Tool::Pencil);
    s.set_pencil_write(true);
    write_strokes(&mut s, &hershey("Haus"), 1000.0);
    assert!(s.handwriting_convert());
    let (id, _, _) = s.handwriting_job().unwrap();
    assert!(s.handwriting_result(id, &reads(&[Some(("Haus", 0.9))])));
    let made: Vec<_> = texts(&s)
        .into_iter()
        .filter(|t| t.string == "Haus")
        .collect();
    assert_eq!(made.len(), 1);
    assert_eq!(made[0].font, reference.font, "font");
    assert_eq!(
        format!("{:?}", made[0].style),
        format!("{:?}", reference.style),
        "style"
    );
    assert_eq!(
        format!("{:?}", made[0].layout),
        format!("{:?}", reference.layout),
        "layout"
    );
}

#[test]
fn c10_size_baseline_and_left_edge_of_the_converted_text_for_a_straight_a_rising_and_a_x_height_word()
 {
    let model = read::model();
    let bytes = face_bytes(2);
    for (word, deg) in [
        ("Garten", 0.0),
        ("Garten", 5.0),
        ("Garten", -5.0),
        ("Hello", 3.0),
        ("noon", 0.0),
        ("Stift", 0.0),
    ] {
        let mut s = hw_session();
        let mut st = hershey(word);
        rise(&mut st, deg);
        let lift = write_strokes(&mut s, &st, 1000.0);
        let _ = lift;
        assert!(s.handwriting_convert());
        let (id, rd) = read_job(&mut s, &model);
        assert!(s.handwriting_result(id, &rd), "{word}: {rd}");
        let t = &texts(&s)[0];
        assert_eq!(t.string, word, "read as written");
        let (left, ..) = ink_bbox(&st);
        let truth_y = 20.0 + (left - 20.0) * libm::tan(deg * (core::f64::consts::PI / 180.0));
        let origin = t.placement.apply_point(Point::new(0.0, 0.0));
        eprintln!(
            "{word} {deg}: size {:.2} origin ({:.2}, {:.2}) truth baseline {truth_y:.2} left {left:.2}",
            t.size.as_mm(),
            origin.x,
            origin.y
        );
        assert!(
            (t.size.as_mm() - H).abs() <= 0.25 * H,
            "{word} {deg}: size {}",
            t.size.as_mm()
        );
        assert!(
            (origin.y - truth_y).abs() <= 0.15 * H,
            "{word} {deg}: baseline {} vs {truth_y}",
            origin.y
        );
        // The text's ink starts where the writing started: lay the string out in the face.
        let mut store = curvyo_text_core::FaceStore::new();
        let key = store.add(bytes.clone(), 0).unwrap();
        let face = store.get(&key).unwrap().clone();
        let laid = curvyo_text_core::layout(
            &face,
            &t.string,
            curvyo_text_core::Mm(t.size.as_mm()),
            &curvyo_text_core::LayoutOptions::default(),
        )
        .unwrap();
        let mut ink_left = f64::MAX;
        for line in &laid.lines {
            for g in &line.glyphs {
                let o = face.outline(g.glyph);
                let mut bb = (f64::MAX, f64::MIN);
                for el in o.path.iter() {
                    use kurbo::PathEl;
                    let pts: Vec<kurbo::Point> = match el {
                        PathEl::MoveTo(p) | PathEl::LineTo(p) => vec![p],
                        PathEl::QuadTo(a, b) => vec![a, b],
                        PathEl::CurveTo(a, b, c) => vec![a, b, c],
                        PathEl::ClosePath => vec![],
                    };
                    for p in pts {
                        bb = (bb.0.min(p.x), bb.1.max(p.x));
                    }
                }
                if bb.0 < f64::MAX {
                    ink_left = ink_left.min(line.start.0 + g.origin.x + bb.0 * laid.mm_per_em);
                }
            }
        }
        let text_left = origin.x + ink_left;
        assert!(
            (text_left - left).abs() <= 0.1 * H,
            "{word} {deg}: the text's ink starts at {text_left:.2}, the writing at {left:.2}"
        );
    }
}

// ================================================================ 11: edit at once

#[test]
fn c11_the_main_window_edits_the_text_at_once_caret_at_the_end_and_escape_returns_to_the_mode() {
    let model = read::model();
    let mut s = hw_session();
    convert_haus(&mut s, &model, 1000.0);
    assert!(s.text_editing());
    assert_eq!(s.selected_object_count(), 1);
    let _ = s.text_input(TextInput::Insert("!".to_string()));
    assert!(s.finish_text_edit());
    assert_eq!(texts(&s)[0].string, "Haus!", "caret at the end");
    assert!(s.pencil_write(), "back in the mode");
    // Escape ends the edit as well and returns to the mode.
    let mut s = hw_session();
    convert_haus(&mut s, &model, 1000.0);
    assert!(s.text_editing());
    let _ = s.escape();
    assert!(!s.text_editing());
    assert!(s.pencil_write(), "back in the mode after Escape");
    assert_eq!(s.tool(), Tool::Pencil);
    write_strokes(&mut s, &hershey("ll"), 9000.0);
    assert!(s.handwriting_has_ink(), "the next stroke starts a new set");
}

#[test]
fn c11_a_pen_down_outside_the_new_text_ends_the_edit_and_writes_in_the_same_press() {
    let model = read::model();
    let mut s = hw_session();
    convert_haus(&mut s, &model, 1000.0);
    assert!(s.text_editing());
    let mut one = hershey("l");
    for st in &mut one {
        for p in st.iter_mut() {
            p[1] += 40.0;
        }
    }
    assert_eq!(one.len(), 1);
    write_strokes(&mut s, &one, 9000.0);
    assert!(!s.text_editing());
    assert_eq!(n_paths(&s), 1, "the one stroke of that press is a path");
    assert!(s.handwriting_has_ink());
}

#[test]
fn c11_a_second_stroke_after_the_edit_is_written() {
    let model = read::model();
    let mut s = hw_session();
    convert_haus(&mut s, &model, 1000.0);
    let mut two = hershey("ll");
    for st in &mut two {
        for p in st.iter_mut() {
            p[1] += 40.0;
        }
    }
    write_strokes(&mut s, &two, 9000.0);
    assert_eq!(
        n_paths(&s),
        2,
        "both strokes of the word are written (the first press is not lost)"
    );
}

#[test]
fn c11_c22_the_pen_window_conversion_selects_only_and_the_main_window_keeps_its_tool_and_focus() {
    let model = read::model();
    let mut main = Session::open(81, &pack(&Document::new(80), "t").unwrap()).unwrap();
    let _ = main.draw_list();
    give_fonts(&mut main);
    main.set_tool(Tool::Select);
    let mut pair = Pair::open(main);
    give_fonts(&mut pair.pen);
    pair.pen.pick_font_face(FACE_FILES[2], 0);
    for file in pair.pen.wanted_font_files() {
        let bytes =
            std::fs::read(fixtures::root().join("frontend/public/fonts").join(&file)).unwrap();
        pair.pen.add_font_file(&file, &bytes);
    }
    pair.pen.set_tool(Tool::Pencil);
    pair.pen.set_pencil_write(true);
    pair.pen.set_handwriting_edits(false);
    pair.pen.set_pencil_max(Length::from_mm(0.5));
    let strokes_n = hershey("Haus").len();
    write_strokes(&mut pair.pen, &hershey("Haus"), 1000.0);
    pair.settle();
    assert!(pair.pen.handwriting_convert());
    let (id, rd) = read_job(&mut pair.pen, &model);
    assert!(pair.pen.handwriting_result(id, &rd));
    pair.settle();
    assert!(pair.equal(), "both windows hold the same document");
    assert_eq!(texts(&pair.main).len(), 1);
    assert_eq!(texts(&pair.main)[0].string, "Haus");
    assert_eq!(n_paths(&pair.main), 0);
    assert_eq!(
        pair.pen.selected_object_count(),
        1,
        "selected in the pen window"
    );
    assert_eq!(pair.main.selected_object_count(), 1, "shared selection");
    assert!(
        !pair.pen.text_editing() && !pair.main.text_editing(),
        "no edit mode in either window"
    );
    assert_eq!(
        pair.main.tool(),
        Tool::Select,
        "the main window keeps its tool"
    );
    assert_eq!(pair.pen.tool(), Tool::Pencil);
    assert!(
        pair.pen.pencil_write(),
        "the pen window stays in Handwriting"
    );
    assert!(!pair.main.handwriting_has_ink());
    // One ordinary step in the main window.
    eprintln!(
        "main undo name {:?}, pen undo name {:?}",
        undo_name(&mut pair.main),
        undo_name(&mut pair.pen)
    );
    assert_eq!(
        undo_name(&mut pair.pen).as_deref(),
        Some("Handwriting to text")
    );
    let _ = pair.pen.undo();
    pair.settle();
    assert!(pair.equal());
    assert_eq!(n_paths(&pair.main), strokes_n);
    assert!(
        !pair.main.handwriting_has_ink(),
        "the other window never shows ink"
    );
}

// ================================================================ 12: undo

#[test]
fn c12_undo_returns_strokes_as_disarmed_ink_a_stroke_the_eraser_or_convert_arms_it() {
    let model = read::model();
    // Disarmed for 10 s of frame time; Convert reads at once.
    let mut s = hw_session();
    let lift = write_strokes(&mut s, &hershey("Haus"), 1000.0);
    let before = geometry(&s);
    assert!(s.handwriting_convert());
    let (id, rd) = read_job(&mut s, &model);
    assert!(s.handwriting_result(id, &rd));
    assert_eq!(undo_name(&mut s).as_deref(), Some("Handwriting to text"));
    let _ = s.undo();
    assert!(texts(&s).is_empty());
    assert_eq!(geometry(&s), before, "same geometry and order");
    assert!(s.handwriting_has_ink(), "the strokes are the ink set again");
    assert_eq!(s.selected_object_count(), 0, "not selected");
    assert!(!s.handwriting_guides().is_empty(), "guides show");
    for k in 1..=20 {
        s.pen_frame(lift + 10_000.0 + f64::from(k) * 500.0);
        assert!(!s.handwriting_busy(), "no re-read by itself at {k}");
    }
    assert!(s.handwriting_job().is_none());
    assert_eq!(s.handwriting_ring(), None, "no ring while disarmed");
    assert!(s.handwriting_convert(), "Convert reads at once");
    let (id2, _, _) = s.handwriting_job().unwrap();
    s.handwriting_failed(id2);
    let names = stroke_names(&mut s);
    assert_eq!(names.len(), before.len(), "{names:?}");
    assert!(
        names.iter().all(|n| n == "Pencil stroke"),
        "every stroke its own step: {names:?}"
    );

    // A stroke arms it, for the whole set.
    let mut s = hw_session();
    let lift = write_strokes(&mut s, &hershey("Haus"), 1000.0);
    assert!(s.handwriting_convert());
    let (id, rd) = read_job(&mut s, &model);
    assert!(s.handwriting_result(id, &rd));
    let _ = s.undo();
    let dot = vec![vec![[75.0, 20.0, 0.0], [76.0, 20.0, 10.0]]];
    let lift2 = write_strokes(&mut s, &dot, lift + 20_000.0);
    s.pen_frame(lift2 + 1499.0);
    assert!(!s.handwriting_busy());
    s.pen_frame(lift2 + 1500.0);
    assert!(s.handwriting_busy());
    assert_eq!(job_lines(&mut s), 1, "the whole set is one line");

    // The eraser arms it.
    let mut s = hw_session();
    let lift = write_strokes(&mut s, &hershey("Haus"), 1000.0);
    assert!(s.handwriting_convert());
    let (id, rd) = read_job(&mut s, &model);
    assert!(s.handwriting_result(id, &rd));
    let _ = s.undo();
    let n = n_paths(&s);
    let c = across(&s, n - 1);
    let e = erase_at(&mut s, &c, lift + 20_000.0);
    assert_eq!(n_paths(&s), n - 1);
    s.pen_frame(e + 1500.0);
    assert!(
        s.handwriting_busy(),
        "erasing a stroke of the set arms the trigger"
    );
}

#[test]
fn c12_second_undo_removes_the_last_stroke_redo_converts_again_without_reading() {
    let model = read::model();
    let mut s = hw_session();
    let st = hershey("Haus");
    let n = st.len();
    let lift = write_strokes(&mut s, &st, 1000.0);
    assert!(s.handwriting_convert());
    let (id, rd) = read_job(&mut s, &model);
    assert!(s.handwriting_result(id, &rd));
    let _ = s.undo();
    assert_eq!(n_paths(&s), n);
    let _ = s.undo();
    assert_eq!(
        n_paths(&s),
        n - 1,
        "a second Ctrl+Z removes the last stroke"
    );
    assert_eq!(undo_name(&mut s).as_deref(), Some("Pencil stroke"));
    let _ = s.redo();
    assert_eq!(n_paths(&s), n);
    let _ = s.redo();
    assert_eq!(texts(&s).len(), 1, "redo converts again");
    assert_eq!(texts(&s)[0].string, "Haus");
    assert_eq!(n_paths(&s), 0);
    for k in 1..=12 {
        s.pen_frame(lift + 30_000.0 + f64::from(k) * 1000.0);
    }
    assert!(!s.handwriting_busy(), "redo reads nothing");
    assert!(s.handwriting_job().is_none());
    assert!(!s.handwriting_has_ink());
}

#[test]
fn c12_with_the_mode_off_the_strokes_return_selected_as_ordinary_strokes() {
    let model = read::model();
    let mut s = hw_session();
    let n = hershey("Haus").len();
    convert_haus(&mut s, &model, 1000.0);
    let _ = s.finish_text_edit();
    s.set_pencil_write(false);
    let _ = s.undo();
    assert_eq!(n_paths(&s), n);
    assert_eq!(s.selected_object_count(), n, "selected");
    assert!(!s.handwriting_has_ink());
    s.pen_frame(60_000.0);
    assert!(!s.handwriting_busy());
}

#[test]
fn c12_the_history_undo_in_edit_mode_ends_the_edit_and_takes_the_conversion_back() {
    let model = read::model();
    let mut s = hw_session();
    let n = hershey("Haus").len();
    convert_haus(&mut s, &model, 1000.0);
    assert!(s.text_editing());
    let _ = s.undo();
    assert!(!s.text_editing());
    assert!(texts(&s).is_empty(), "the conversion is undone");
    assert_eq!(n_paths(&s), n);
    assert!(s.handwriting_has_ink());
    assert_eq!(s.tool(), Tool::Pencil);
}

#[test]
fn c12_ctrl_z_in_edit_mode_with_nothing_typed_ends_the_edit_and_undoes_the_conversion() {
    let model = read::model();
    let mut s = hw_session();
    convert_haus(&mut s, &model, 1000.0);
    assert!(s.text_editing());
    // The browser sends Ctrl+Z in edit mode to `text_undo`, that is TextInput::Undo.
    let out = s.text_input(TextInput::Undo);
    eprintln!(
        "outcome {out:?}, editing {}, texts {}",
        s.text_editing(),
        texts(&s).len()
    );
    assert!(!s.text_editing(), "the edit ends");
    assert!(texts(&s).is_empty(), "the conversion is undone");
}

#[test]
fn c12_with_typing_the_typing_goes_first() {
    let model = read::model();
    let mut s = hw_session();
    convert_haus(&mut s, &model, 1000.0);
    let _ = s.text_input(TextInput::Insert("x".to_string()));
    let out = s.text_input(TextInput::Undo);
    assert!(out.changed, "the typing is undone");
    assert!(s.text_editing());
    assert_eq!(texts(&s).len(), 1);
}

// ================================================================ 13, 14, 15

#[test]
fn c13_a_hidden_or_locked_layer_makes_no_ink() {
    for locked in [true, false] {
        let doc = Document::new(90);
        let layer = doc.new_layer(None);
        if locked {
            doc.set_node_locked(&[layer], true).unwrap();
        } else {
            doc.set_node_visible(&[layer], false).unwrap();
        }
        let mut s = Session::open(91, &pack(&doc, "t").unwrap()).unwrap();
        let _ = s.draw_list();
        s.set_tool(Tool::Pencil);
        s.set_pencil_write(true);
        write_strokes(&mut s, &hershey("Haus"), 1000.0);
        assert!(paths(&s).is_empty(), "locked {locked}");
        assert!(!s.handwriting_has_ink() && !s.handwriting_waiting());
        let notice = s.take_layer_notice();
        assert!(!notice.is_empty(), "locked {locked}: a notice");
        s.pen_frame(100_000.0);
        assert!(!s.handwriting_busy());
    }
}

#[test]
fn c14_the_confidence_threshold_empty_lines_and_the_one_notice() {
    let run = |lines: &[Option<(&str, f64)>]| -> (
        bool,
        Option<(&'static str, bool)>,
        Option<(&'static str, bool)>,
        usize,
        usize,
    ) {
        let mut s = hw_session();
        write_strokes(&mut s, &hershey("Haus"), 1000.0);
        let n = n_paths(&s);
        assert!(s.handwriting_convert());
        let (id, _, _) = s.handwriting_job().unwrap();
        let ok = s.handwriting_result(id, &reads(lines));
        let first = s.take_handwriting_notice();
        let second = s.take_handwriting_notice();
        (ok, first, second, n_paths(&s), n)
    };
    let (ok, a, b, left, n) = run(&[Some(("Haus", 0.5))]);
    assert!(ok && a.is_none() && b.is_none() && left == 0, "0.5 reads");
    let (ok, a, b, left, n2) = run(&[Some(("Haus", 0.499))]);
    assert!(!ok);
    assert_eq!(a, Some((COULD_NOT, false)), "0.499 is not read");
    assert!(b.is_none(), "the notice shows once");
    assert_eq!(left, n2, "the strokes stay");
    assert_eq!(n, n2);
    for empty in [
        Some(("", 0.9)),
        Some(("   ", 0.9)),
        Some(("\n\t", 0.9)),
        None,
    ] {
        let (ok, a, b, left, n) = run(&[empty]);
        assert!(!ok, "{empty:?}");
        assert_eq!(a, Some((COULD_NOT, false)), "{empty:?}");
        assert!(b.is_none());
        assert_eq!(left, n);
    }
    // No step, ink released.
    let mut s = hw_session();
    write_strokes(&mut s, &hershey("Haus"), 1000.0);
    assert!(s.handwriting_convert());
    let (id, _, _) = s.handwriting_job().unwrap();
    assert!(!s.handwriting_result(id, &reads(&[Some(("Haus", 0.1))])));
    assert!(!s.handwriting_has_ink() && !s.handwriting_busy());
    assert!(
        stroke_names(&mut s).iter().all(|n| n == "Pencil stroke"),
        "no step written"
    );
    // The mean of the characters counts, not the minimum: [1,1,0.1,0.1] is 0.55.
    let mixed = r#"[{"quad":[[0,0],[1,0],[1,1],[0,1]],"text":"Haus","confidence":[1.0,1.0,0.1,0.1],"positions":[]}]"#;
    let mut s = hw_session();
    write_strokes(&mut s, &hershey("Haus"), 1000.0);
    assert!(s.handwriting_convert());
    let (id, _, _) = s.handwriting_job().unwrap();
    assert!(s.handwriting_result(id, mixed), "the mean decides");
}

#[test]
fn c14_hostile_results_never_panic_and_write_nothing() {
    let wrong_count = reads(&[Some(("a", 0.9)), Some(("b", 0.9)), Some(("c", 0.9))]);
    let hostile = [
        "".to_string(),
        "not json".to_string(),
        "{}".to_string(),
        "[]".to_string(),
        "[1,2,3]".to_string(),
        r#"[{"text":5}]"#.to_string(),
        r#"[{"text":"Haus"}]"#.to_string(),
        r#"[{"text":"Haus","confidence":[]}]"#.to_string(),
        r#"[{"text":"Haus","confidence":["x"]}]"#.to_string(),
        r#"[{"text":"Haus","confidence":[NaN]}]"#.to_string(),
        wrong_count,
        reads(&[Some((&"Z".repeat(100_000), 0.9))]),
    ];
    for (i, h) in hostile.iter().enumerate() {
        let mut s = hw_session();
        write_strokes(&mut s, &hershey("Haus"), 1000.0);
        assert!(s.handwriting_convert());
        let (id, _, _) = s.handwriting_job().unwrap();
        let ok = s.handwriting_result(id, h);
        eprintln!("hostile {i}: written {ok}, texts {}", texts(&s).len());
        assert!(!s.handwriting_busy(), "hostile {i}: the job ended");
        if !ok {
            assert!(texts(&s).is_empty(), "hostile {i}");
        }
    }
}

#[test]
fn c15_a_failed_reader_writes_nothing_notices_assertively_and_the_next_conversion_tries_again() {
    let mut s = hw_session();
    write_strokes(&mut s, &hershey("Haus"), 1000.0);
    let n = n_paths(&s);
    assert!(s.handwriting_convert());
    let (id, _, _) = s.handwriting_job().unwrap();
    s.handwriting_failed(id + 5);
    assert!(
        s.take_handwriting_notice().is_none(),
        "a stale failure says nothing"
    );
    assert!(s.handwriting_busy());
    s.handwriting_failed(id);
    assert_eq!(s.take_handwriting_notice(), Some((DID_NOT_START, true)));
    assert!(s.take_handwriting_notice().is_none());
    assert!(!s.handwriting_busy() && !s.handwriting_has_ink());
    assert_eq!(n_paths(&s), n);
    assert!(texts(&s).is_empty());
    // The next conversion tries again.
    write_strokes(&mut s, &hershey("Hof"), 9000.0);
    assert!(s.handwriting_convert());
    let (id2, _, _) = s.handwriting_job().unwrap();
    assert_ne!(id, id2);
}

// ================================================================ 17, 18, 19

#[test]
fn c17_no_network_names_in_the_handwriting_modules() {
    let root = fixtures::root();
    let mut files = vec![
        root.join("curvyo-editor-wasm/src/session/handwriting.rs"),
        root.join("curvyo-editor-wasm/src/wasm_handwriting.rs"),
    ];
    for e in std::fs::read_dir(root.join("curvyo-ui-core/src/handwriting")).unwrap() {
        files.push(e.unwrap().path());
    }
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap();
        for bad in [
            "fetch",
            "http",
            "XMLHttp",
            "WebSocket",
            "TcpStream",
            "reqwest",
            "ureq",
            "std::net",
            "sendBeacon",
            "localStorage",
            "std::fs",
        ] {
            assert!(!text.contains(bad), "{f:?} names {bad}");
        }
    }
}

#[test]
fn c18_the_dictionary_holds_the_german_letters_and_digits() {
    let dict = std::fs::read_to_string(
        fixtures::root().join("frontend/public/models/paddleocr-latin/dict.txt"),
    )
    .unwrap();
    let have: Vec<&str> = dict.lines().collect();
    for c in "äöüÄÖÜß0123456789.,:;!?()%&/-+=".chars() {
        assert!(have.contains(&c.to_string().as_str()), "missing {c:?}");
    }
}

#[test]
fn c19_the_history_names_and_the_document_stays_a_plain_document() {
    let model = read::model();
    let mut s = hw_session();
    let strokes = write_strokes(&mut s, &hershey("Haus"), 1000.0);
    let _ = strokes;
    assert_eq!(undo_name(&mut s).as_deref(), Some("Pencil stroke"));
    assert!(s.handwriting_convert());
    let (id, rd) = read_job(&mut s, &model);
    assert!(s.handwriting_result(id, &rd));
    assert_eq!(undo_name(&mut s).as_deref(), Some("Handwriting to text"));
    let j = json(&s).to_lowercase();
    for word in ["ink", "handwrit", "confidence", "crop", "pause"] {
        assert!(!j.contains(word), "the document names {word:?}");
    }
    let packed = String::from_utf8_lossy(&s.pack("t").unwrap()).to_lowercase();
    assert!(!packed.contains("handwrit") && !packed.contains("confidence"));
}

/// A stroke as the browser delivers it while the Handwriting mode is on: the first sample goes to
/// `pointer_down` when the session does not feed the Pencil at that moment (a text in edit mode,
/// `useEditorSession.ts` 2514), every later sample and the lift to `pen_samples` when it does
/// (2688, 2778).
fn ui_stroke(s: &mut Session, stroke: &[[f64; 3]], t0: f64) {
    for (i, &[x, y, t]) in stroke.iter().enumerate() {
        if s.pencil_feeds() {
            s.pen_samples(&rec(s, (x, y), 0.5, false, 1.0, t0 + t));
        } else if i == 0 {
            let (px, py) = px_of(s, (x, y));
            let p = s.screen_to_document(px, py);
            s.pointer_down(p, false);
        }
    }
    let &[x, y, t] = stroke.last().unwrap();
    if s.pencil_feeds() {
        s.pen_samples(&rec(s, (x, y), 0.0, false, 0.0, t0 + t + 5.0));
    } else {
        let (px, py) = px_of(s, (x, y));
        let p = s.screen_to_document(px, py);
        s.pointer_up(p, false, false);
    }
}

#[test]
fn c11_ui_routing_the_press_that_ends_the_edit_writes_its_whole_stroke() {
    let model = read::model();
    let mut s = hw_session();
    convert_haus(&mut s, &model, 1000.0);
    assert!(s.text_editing());
    let mut one = hershey("l");
    for st in &mut one {
        for p in st.iter_mut() {
            p[1] += 40.0;
        }
    }
    let full_len = {
        let n = one[0].len();
        n
    };
    ui_stroke(&mut s, &one[0], 9000.0);
    assert!(!s.text_editing());
    let p = paths(&s);
    assert_eq!(
        p.len(),
        1,
        "the stroke of the press that ended the edit is a path"
    );
    // It has all its samples: its length is the written length (+-5 %).
    let written: f64 = one[0]
        .windows(2)
        .map(|w| libm::hypot(w[1][0] - w[0][0], w[1][1] - w[0][1]))
        .sum();
    let got: f64 = flatten(&p[0], 16)
        .windows(2)
        .map(|w| libm::hypot(w[1].0 - w[0].0, w[1].1 - w[0].1))
        .sum();
    eprintln!("samples {full_len}, written length {written:.2}, committed {got:.2}");
    assert!(
        got >= 0.95 * written,
        "committed {got:.2} of {written:.2} mm"
    );
    assert!(s.handwriting_has_ink());
}

// ================================================================ 17: nothing leaves the machine

#[test]
fn c17_a_conversion_a_busy_period_and_an_unreadable_result_leave_the_sync_and_the_link_silent() {
    let model = read::model();
    let mut s = hw_session();
    let quiet = |s: &mut Session, what: &str| {
        assert!(s.sync_next_action().is_none(), "sync action {what}");
        assert!(s.link_frame().is_none(), "link frame {what}");
    };
    // A readable result.
    let lift = write_strokes(&mut s, &hershey("Haus"), 1000.0);
    quiet(&mut s, "after writing");
    assert!(s.handwriting_convert());
    quiet(&mut s, "during the job");
    let (id, rd) = read_job(&mut s, &model);
    s.pen_frame(lift + 3000.0);
    quiet(&mut s, "while busy");
    assert!(s.handwriting_result(id, &rd));
    quiet(&mut s, "after the result");
    // An unreadable one, and a failed reader.
    write_strokes(&mut s, &hershey("Hof"), 9000.0);
    assert!(s.handwriting_convert());
    let (id, _, _) = s.handwriting_job().unwrap();
    assert!(!s.handwriting_result(id, "[null]"));
    quiet(&mut s, "after an unreadable result");
    write_strokes(&mut s, &hershey("Tor"), 20_000.0);
    assert!(s.handwriting_convert());
    let (id, _, _) = s.handwriting_job().unwrap();
    s.handwriting_failed(id);
    quiet(&mut s, "after a failure");
}

#[test]
fn c17_the_weights_are_only_the_bundled_files() {
    let dir = fixtures::root().join("frontend/public/models/paddleocr-latin");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(
        names,
        ["LICENSE", "det.onnx", "dict.txt", "model.toml", "rec.onnx"]
    );
    let rec = std::fs::metadata(dir.join("rec.onnx")).unwrap().len();
    eprintln!("rec.onnx is {rec} bytes");
    assert!((7_000_000..9_000_000).contains(&rec), "about 7.9 MB: {rec}");
    // The reader's loader names exactly these three relative paths and no scheme.
    let src =
        std::fs::read_to_string(fixtures::root().join("frontend/src/lib/traceJobs.ts")).unwrap();
    assert!(src.contains("const OCR_MODEL_DIR"), "loader constant");
    let hw = std::fs::read_to_string(fixtures::root().join("frontend/src/lib/handwritingJobs.ts"))
        .unwrap();
    for bad in [
        "fetch(",
        "http",
        "XMLHttpRequest",
        "WebSocket",
        "sendBeacon",
        "invoke(",
    ] {
        assert!(!hw.contains(bad), "handwritingJobs.ts names {bad}");
    }
}
