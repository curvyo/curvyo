//! The shape builder at session level (`specs/0158-pen-display` slice 5 parts 5a and 5b): every
//! behaviour is fed as flat `PenSample` batches with integer-ms times, and the hold's frame clock
//! through `pen_frame`, so no tablet is needed.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::assert_is_empty,
    missing_docs
)]

use curvyo_document_core::{
    AnchorId, Direction, Document, NewAnchor, ObjectSnapshot, Point, Shape, pack, unpack,
};
use curvyo_editor_wasm::{Session, Tool};
use curvyo_ui_core::{Brush, PEN_SAMPLE_STRIDE};

// ---- helpers

fn mm_per_px(s: &Session) -> f64 {
    s.screen_to_document(1.0, 0.0).x - s.screen_to_document(0.0, 0.0).x
}

fn record(s: &Session, at: (f64, f64), pressure: f64, phase: f64, time: f64) -> Vec<f64> {
    let o = s.screen_to_document(0.0, 0.0);
    let k = mm_per_px(s);
    vec![
        (at.0 - o.x) / k,
        (at.1 - o.y) / k,
        pressure,
        f64::NAN,
        f64::NAN,
        0.0,
        phase,
        0.0,
        time,
    ]
}

/// The polyline resampled every `step` mm, both ends included.
fn along(pts: &[(f64, f64)], step: f64) -> Vec<(f64, f64)> {
    let mut out = vec![pts[0]];
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let n = ((libm::hypot(b.0 - a.0, b.1 - a.1) / step).ceil() as usize).max(1);
        for k in 1..=n {
            let f = k as f64 / n as f64;
            out.push((a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f));
        }
    }
    out
}

fn rect_pts() -> Vec<(f64, f64)> {
    along(
        &[
            (40.0, 30.0),
            (140.0, 30.0),
            (140.0, 90.0),
            (40.0, 90.0),
            (40.0, 30.0),
        ],
        1.0,
    )
}

fn circle_pts(c: (f64, f64), r: f64) -> Vec<(f64, f64)> {
    (0..=360)
        .map(|i| {
            let a = std::f64::consts::TAU * f64::from(i) / 360.0;
            (c.0 + r * libm::cos(a), c.1 + r * libm::sin(a))
        })
        .collect()
}

/// Contact samples of `pts` 4 ms apart from `t0` with `pressure` (NaN: none).
fn contact(s: &Session, pts: &[(f64, f64)], pressure: f64, t0: f64) -> Vec<f64> {
    pts.iter()
        .enumerate()
        .flat_map(|(i, &at)| record(s, at, pressure, 1.0, t0 + 4.0 * i as f64))
        .collect()
}

/// A whole stroke in one batch, lifted 5 ms after its last sample.
fn draw(s: &mut Session, pts: &[(f64, f64)], pressure: f64) {
    let mut flat = contact(s, pts, pressure, 1000.0);
    let end = 1000.0 + 4.0 * pts.len() as f64 + 5.0;
    flat.extend(record(s, *pts.last().unwrap(), 0.0, 0.0, end));
    s.pen_samples(&flat);
}

fn doc_of(s: &Session) -> Document {
    unpack(7, &s.pack("t").unwrap()).unwrap()
}

fn objects(s: &Session) -> Vec<ObjectSnapshot> {
    let d = doc_of(s);
    d.object_ids()
        .into_iter()
        .filter_map(|id| d.object(id))
        .collect()
}

fn the_primitive(s: &Session) -> curvyo_document_core::PrimitiveSnapshot {
    let all = objects(s);
    assert_eq!(all.len(), 1, "one object");
    let ObjectSnapshot::Primitive(p) = &all[0] else {
        panic!("a primitive, got {:?}", all[0]);
    };
    p.clone()
}

fn undo_name(s: &mut Session) -> Option<String> {
    s.history_target_name(Direction::Undo)
}

/// A deliberate select with the Select tool at document `at`, then back to the Pencil.
fn select_at(s: &mut Session, at: (f64, f64)) {
    s.set_tool(Tool::Select);
    let p = Point::new(at.0, at.1);
    s.pointer_hover(p, false, false);
    s.pointer_down(p, false);
    s.pointer_up(p, false, false);
    s.set_tool(Tool::Pencil);
}

fn pencil() -> Session {
    let mut s = Session::new(1);
    let _ = s.draw_list();
    s.set_tool(Tool::Pencil);
    s
}

fn shape_pencil() -> Session {
    let mut s = pencil();
    s.set_pencil_shape(true);
    s
}

// ---- 5a, criteria 1, 2

#[test]
fn c1_a_rectangle_in_shape_mode_is_two_steps_and_undo_gives_back_the_stroke() {
    let mut s = shape_pencil();
    draw(&mut s, &rect_pts(), f64::NAN);
    let p = the_primitive(&s);
    assert!(matches!(p.shape, Shape::Rect { .. }), "{:?}", p.shape);
    assert_eq!(s.undo_len(), 2);
    assert_eq!(undo_name(&mut s).as_deref(), Some("Convert to shape"));
    assert_eq!(s.selection_kinds(), vec!["rectangle"]);
    let _ = s.undo();
    let all = objects(&s);
    assert_eq!(all.len(), 1);
    assert!(matches!(all[0], ObjectSnapshot::Path(_)), "the raw stroke");
    assert_eq!(s.selected_object_count(), 1, "the raw stroke is selected");
    assert_eq!(undo_name(&mut s).as_deref(), Some("Pencil stroke"));
    let _ = s.undo();
    assert!(objects(&s).is_empty());
}

#[test]
fn c2_the_shape_takes_the_stroke_style_at_max_with_fill_none_and_stays_in_the_pencil() {
    let mut s = shape_pencil();
    s.set_pencil_max(curvyo_document_core::Length::from_mm(3.0));
    // A pressure stroke: the profile goes, the width is Max.
    draw(&mut s, &circle_pts((90.0, 90.0), 30.0), 0.7);
    let p = the_primitive(&s);
    let Shape::Ellipse {
        frame, arc: None, ..
    } = p.shape
    else {
        panic!("a circle, {:?}", p.shape);
    };
    assert_eq!(frame.rx, frame.ry);
    assert!((frame.rx.as_mm() - 30.0).abs() < 1.0);
    assert!((p.style.stroke.width.as_mm() - 3.0).abs() < 1e-9);
    assert!(!p.style.fill.enabled);
    assert!(p.style.stroke.enabled);
    assert_eq!(s.tool(), Tool::Pencil);
    assert_eq!(s.selected_object_count(), 1);
    // The stroke's colour, as a Pencil path of the session has it.
    let mut plain = pencil();
    plain.set_pencil_max(curvyo_document_core::Length::from_mm(3.0));
    draw(&mut plain, &circle_pts((90.0, 90.0), 30.0), 0.7);
    let ObjectSnapshot::Path(path) = &objects(&plain)[0] else {
        panic!()
    };
    assert_eq!(p.style.stroke.color, path.style.stroke.color);
    assert_eq!(p.style.stroke.opacity, path.style.stroke.opacity);
}

#[test]
fn c3_c22_a_straight_stroke_becomes_a_two_node_horizontal_path() {
    let mut s = shape_pencil();
    let pts: Vec<(f64, f64)> = (0..=80)
        .map(|i| (20.0 + f64::from(i), 50.0 + 0.02 * f64::from(i)))
        .collect();
    draw(&mut s, &pts, f64::NAN);
    let all = objects(&s);
    let ObjectSnapshot::Path(path) = &all[0] else {
        panic!("a path")
    };
    assert_eq!(path.anchors.len(), 2);
    assert!((path.anchors[0].point.y - path.anchors[1].point.y).abs() < 1e-9);
    assert_eq!(undo_name(&mut s).as_deref(), Some("Convert to shape"));
}

#[test]
fn c6_c20_with_shape_off_nothing_converts_and_a_scrawl_stays_a_path_with_shape_on() {
    let mut s = pencil();
    draw(&mut s, &rect_pts(), f64::NAN);
    assert!(matches!(objects(&s)[0], ObjectSnapshot::Path(_)));
    assert_eq!(s.undo_len(), 1);
    let mut s = shape_pencil();
    let wave: Vec<(f64, f64)> = (0..=100)
        .map(|i| {
            (
                20.0 + f64::from(i),
                50.0 + 6.0 * libm::sin(f64::from(i) / 8.0),
            )
        })
        .collect();
    draw(&mut s, &wave, f64::NAN);
    assert!(matches!(objects(&s)[0], ObjectSnapshot::Path(_)));
    assert_eq!(s.undo_len(), 1, "no second step, no notice");
    assert_eq!(s.take_unsupported_width_notice(), "");
}

// ---- criterion 9: edits, the eraser, Escape and the outline brushes never convert

#[test]
fn c9_a_stroke_that_continues_the_edit_target_is_the_edit() {
    let d = Document::new(70);
    let a = |t: u64, x: f64, y: f64| NewAnchor::corner(AnchorId::new(70, t), Point::new(x, y));
    let id = d.create_path(&[a(1, 20.0, 20.0), a(2, 60.0, 20.0)], false);
    let mut s = Session::open(71, &pack(&d, "t").unwrap()).unwrap();
    let _ = s.draw_list();
    select_at(&mut s, (40.0, 20.0));
    assert_eq!(s.selected_object_count(), 1);
    let _ = id;
    s.set_pencil_shape(true);
    // From the end node on: a straight continuation is a continue, not a line.
    let pts = along(&[(60.0, 20.0), (120.0, 20.0)], 1.0);
    draw(&mut s, &pts, f64::NAN);
    assert_eq!(undo_name(&mut s).as_deref(), Some("Continue stroke"));
    assert_eq!(objects(&s).len(), 1);
}

#[test]
fn c9_escape_and_outline_brushes_convert_nothing() {
    let mut s = shape_pencil();
    let pts = rect_pts();
    let flat = contact(&s, &pts, f64::NAN, 1000.0);
    s.pen_samples(&flat[..100 * PEN_SAMPLE_STRIDE]);
    let _ = s.escape();
    let mut rest = flat[100 * PEN_SAMPLE_STRIDE..].to_vec();
    rest.extend(record(&s, (40.0, 30.0), 0.0, 0.0, 9000.0));
    s.pen_samples(&rest);
    assert!(objects(&s).is_empty());
    let mut s = shape_pencil();
    s.set_pencil_brush(Brush::Marker);
    draw(&mut s, &rect_pts(), f64::NAN);
    assert_eq!(undo_name(&mut s).as_deref(), Some("Marker stroke"));
    assert_eq!(s.undo_len(), 1);
}

// ---- criterion 10: an ordinary primitive

#[test]
fn c10_the_shape_is_an_ordinary_primitive_and_object_to_path_turns_it_into_a_path() {
    let mut s = shape_pencil();
    draw(&mut s, &rect_pts(), f64::NAN);
    let json_shape = String::from_utf8(doc_of(&s).export_json().unwrap()).unwrap();
    assert!(
        !json_shape.contains("recogn"),
        "no recognition data is stored"
    );
    s.set_tool(Tool::Select);
    let _ = s.object_to_path();
    assert!(matches!(objects(&s)[0], ObjectSnapshot::Path(_)));
}

// ---- criterion 12: a shared project

#[test]
fn c12_in_a_shared_project_a_pressure_stroke_converts_without_a_notice() {
    let d = Document::new(70);
    d.mark_shared();
    let mut s = Session::open(71, &pack(&d, "t").unwrap()).unwrap();
    let _ = s.draw_list();
    s.set_tool(Tool::Pencil);
    s.set_pencil_shape(true);
    draw(&mut s, &circle_pts((90.0, 90.0), 30.0), 0.7);
    let p = the_primitive(&s);
    assert!(matches!(p.shape, Shape::Ellipse { .. }));
    assert_eq!(s.take_unsupported_width_notice(), "", "no notice");
}

// ---- criteria 11, 13, 14: batches, zoom and pressure do not matter

fn shape_of_strokes(zoom_text: &str, pressure: f64, chunk: usize) -> Shape {
    let mut s = shape_pencil();
    assert!(s.restore_view_text(zoom_text));
    let pts = circle_pts((90.0, 90.0), 30.0);
    let mut flat = contact(&s, &pts, pressure, 1000.0);
    flat.extend(record(&s, *pts.last().unwrap(), 0.0, 0.0, 9000.0));
    for part in flat.chunks(chunk * PEN_SAMPLE_STRIDE) {
        s.pen_samples(part);
        let _ = s.draw_list();
    }
    the_primitive(&s).shape
}

#[test]
fn c11_c13_c14_batches_zoom_and_pressure_give_the_same_shape() {
    let one = shape_of_strokes("1 0 0", 0.6, 10_000);
    assert_eq!(shape_of_strokes("1 0 0", 0.6, 7), one, "batches");
    assert_eq!(shape_of_strokes("1 0 0", f64::NAN, 64), one, "a mouse");
    let near = |a: &Shape, b: &Shape| {
        let (Shape::Ellipse { frame: f, .. }, Shape::Ellipse { frame: g, .. }) = (a, b) else {
            return false;
        };
        (f.rx.as_mm() - g.rx.as_mm()).abs() < 1e-6 && (f.center.x - g.center.x).abs() < 1e-6
    };
    assert!(near(&shape_of_strokes("3 0 0", 0.6, 64), &one), "zoom");
}

// ---- criterion 15 (pen window): the Shapes tool draws Round whatever the brush

#[test]
fn c15_the_shapes_tool_draws_round_and_keeps_the_brush() {
    let mut s = pencil();
    s.set_pencil_brush(Brush::Calligraphy);
    s.set_pencil_shapes_tool(true);
    draw(&mut s, &rect_pts(), f64::NAN);
    assert!(matches!(the_primitive(&s).shape, Shape::Rect { .. }));
    assert_eq!(s.pencil_brush(), Brush::Calligraphy, "the brush is kept");
    s.set_pencil_shapes_tool(false);
    assert!(!s.pencil_shape(), "the main switch is separate");
}

// ---- 5b: hold-to-snap

/// Contact samples at `at` every 10 ms from `from` to `to` ms (both included).
fn still(s: &Session, at: (f64, f64), from: u32, to: u32) -> Vec<f64> {
    (from..=to)
        .step_by(10)
        .flat_map(|t| record(s, at, f64::NAN, 1.0, f64::from(t)))
        .collect()
}

/// The stroke `pts` (4 ms apart from 1000 ms), returning the time of its last sample.
fn begin(s: &mut Session, pts: &[(f64, f64)]) -> u32 {
    s.pen_samples(&contact(s, pts, f64::NAN, 1000.0));
    1000 + 4 * (pts.len() as u32 - 1)
}

fn lift(s: &mut Session, at: (f64, f64), t: u32) {
    s.pen_samples(&record(s, at, 0.0, 0.0, f64::from(t)));
}

#[test]
fn c15_hold_is_half_a_second_by_default_in_tenths_from_0_to_2() {
    let mut s = pencil();
    assert!((s.pencil_hold() - 0.5).abs() < 1e-12);
    assert!(s.set_pencil_hold(1.26));
    assert!((s.pencil_hold() - 1.3).abs() < 1e-9);
    assert!(s.set_pencil_hold(7.0));
    assert!((s.pencil_hold() - 2.0).abs() < 1e-12);
    assert!(s.set_pencil_hold(-1.0));
    assert_eq!(s.pencil_hold(), 0.0);
    assert!(!s.set_pencil_hold(f64::NAN));
    assert!((pencil().pencil_hold() - 0.5).abs() < 1e-12, "per window");
}

#[test]
fn c16_c17_c18_a_rectangle_held_490_ms_shows_nothing_and_500_ms_shows_and_commits_it() {
    let mut s = pencil();
    let pts = rect_pts();
    let end = *pts.last().unwrap();
    let t = begin(&mut s, &pts);
    s.pen_samples(&still(&s, end, t + 10, t + 490));
    assert_eq!(s.pencil_shape_kind(), None, "0.49 s");
    s.pen_samples(&still(&s, end, t + 500, t + 500));
    assert_eq!(s.pencil_shape_kind(), Some("rectangle"), "0.50 s");
    assert!(objects(&s).is_empty(), "a preview is never in the document");
    lift(&mut s, end, t + 520);
    assert!(matches!(the_primitive(&s).shape, Shape::Rect { .. }));
    assert_eq!(s.undo_len(), 2);
    assert_eq!(s.pencil_shape_kind(), None);
}

#[test]
fn c18_the_frame_clock_holds_when_the_pen_sends_nothing() {
    let mut s = pencil();
    let pts = rect_pts();
    let end = *pts.last().unwrap();
    s.pen_frame(5000.0);
    let t = begin(&mut s, &pts);
    for frame in (5016..=5480).step_by(16) {
        s.pen_frame(f64::from(frame));
    }
    s.pen_frame(5489.0);
    assert_eq!(s.pencil_shape_kind(), None, "0.489 s on the frame clock");
    s.pen_frame(5500.0);
    assert_eq!(
        s.pencil_shape_kind(),
        Some("rectangle"),
        "0.50 s on the frame clock"
    );
    lift(&mut s, end, t + 10);
    assert!(matches!(the_primitive(&s).shape, Shape::Rect { .. }));
}

#[test]
fn c16_a_held_scrawl_shows_nothing_and_stays_a_path() {
    let mut s = pencil();
    let wave: Vec<(f64, f64)> = (0..=100)
        .map(|i| {
            (
                20.0 + f64::from(i),
                50.0 + 6.0 * libm::sin(f64::from(i) / 8.0),
            )
        })
        .collect();
    let end = *wave.last().unwrap();
    let t = begin(&mut s, &wave);
    s.pen_samples(&still(&s, end, t + 10, t + 900));
    assert_eq!(s.pencil_shape_kind(), None);
    lift(&mut s, end, t + 910);
    assert!(matches!(objects(&s)[0], ObjectSnapshot::Path(_)));
    assert_eq!(s.undo_len(), 1);
}

#[test]
fn c17_a_slip_within_8_px_keeps_the_shape_and_moving_on_drops_it() {
    let px = mm_per_px(&pencil());
    // A slip of 6 px at the lift keeps the shape.
    let mut s = pencil();
    let pts = rect_pts();
    let end = *pts.last().unwrap();
    let t = begin(&mut s, &pts);
    s.pen_samples(&still(&s, end, t + 10, t + 500));
    assert_eq!(s.pencil_shape_kind(), Some("rectangle"));
    let slip = (end.0 + 6.0 * px, end.1);
    s.pen_samples(&record(&s, slip, f64::NAN, 1.0, f64::from(t + 510)));
    assert_eq!(s.pencil_shape_kind(), Some("rectangle"));
    lift(&mut s, slip, t + 520);
    assert!(matches!(the_primitive(&s).shape, Shape::Rect { .. }));
    // Moving on removes the preview and the stroke carries on as an ordinary one.
    let mut s = pencil();
    let t = begin(&mut s, &pts);
    s.pen_samples(&still(&s, end, t + 10, t + 500));
    let tail = along(&[end, (40.0, 60.0)], 1.0);
    s.pen_samples(&contact(&s, &tail, f64::NAN, f64::from(t + 510)));
    assert_eq!(s.pencil_shape_kind(), None);
    lift(&mut s, (40.0, 60.0), t + 700);
    assert!(matches!(objects(&s)[0], ObjectSnapshot::Path(_)));
    assert_eq!(s.undo_len(), 1);
    // A lift before the Hold time is an ordinary path.
    let mut s = pencil();
    let t = begin(&mut s, &pts);
    s.pen_samples(&still(&s, end, t + 10, t + 300));
    lift(&mut s, end, t + 310);
    assert!(matches!(objects(&s)[0], ObjectSnapshot::Path(_)));
    // Escape while the preview shows writes nothing.
    let mut s = pencil();
    let t = begin(&mut s, &pts);
    s.pen_samples(&still(&s, end, t + 10, t + 500));
    let _ = s.escape();
    assert_eq!(s.pencil_shape_kind(), None);
    lift(&mut s, end, t + 600);
    assert!(objects(&s).is_empty());
}

#[test]
fn c19_with_the_stabiliser_the_tip_is_held_and_the_shape_ends_where_the_tip_is() {
    let mut s = pencil();
    assert!(s.set_pencil_stabiliser(20.0));
    let pts = rect_pts();
    let end = *pts.last().unwrap();
    let t = begin(&mut s, &pts);
    s.pen_samples(&still(&s, end, t + 10, t + 520));
    assert_eq!(s.pencil_shape_kind(), Some("rectangle"));
    lift(&mut s, end, t + 530);
    assert!(matches!(the_primitive(&s).shape, Shape::Rect { .. }));
}

#[test]
fn c22_hatching_stays_ten_paths_and_a_held_straight_stroke_becomes_a_line() {
    let mut s = pencil();
    for k in 0..10 {
        let y = 30.0 + 3.0 * f64::from(k);
        draw(&mut s, &along(&[(20.0, y), (60.0, y)], 1.0), 0.5);
    }
    let all = objects(&s);
    assert_eq!(all.len(), 10);
    assert!(all.iter().all(|o| matches!(o, ObjectSnapshot::Path(_))));
    assert_eq!(s.undo_len(), 10);
    let line = along(&[(20.0, 100.0), (40.0, 100.0)], 1.0);
    let end = *line.last().unwrap();
    let t = begin(&mut s, &line);
    s.pen_samples(&still(&s, end, t + 10, t + 500));
    assert_eq!(s.pencil_shape_kind(), Some("line"));
    lift(&mut s, end, t + 510);
    let all = objects(&s);
    assert_eq!(all.len(), 11);
    let ObjectSnapshot::Path(last) = &all[10] else {
        panic!()
    };
    assert_eq!(last.anchors.len(), 2);
}

/// Contact samples every 5 ms (200 Hz) from `from` to `to` ms that jitter about `at` within
/// `reach` mm (a golden-angle spread over the disc).
fn jittering(s: &Session, at: (f64, f64), reach: f64, (from, to): (u32, u32)) -> Vec<f64> {
    (from..=to)
        .step_by(5)
        .enumerate()
        .flat_map(|(k, t)| {
            let a = k as f64 * 2.399_963;
            let d = reach * ((k % 7) as f64 / 6.0).sqrt();
            record(
                s,
                (at.0 + d * libm::cos(a), at.1 + d * libm::sin(a)),
                f64::NAN,
                1.0,
                f64::from(t),
            )
        })
        .collect()
}

#[test]
fn c16_a_resting_pen_that_jitters_within_r_still_holds_a_line() {
    for share in [0.25, 0.5, 0.9] {
        let mut s = pencil();
        let r = 4.0 * mm_per_px(&s);
        let line = along(&[(20.0, 100.0), (60.0, 100.0)], 1.0);
        let end = *line.last().unwrap();
        let t = begin(&mut s, &line);
        // The dwell of half a second at 200 Hz, fed frame by frame.
        for frame in 0..32 {
            let from = t + 5 + 16 * frame;
            s.pen_frame(f64::from(from + 15));
            s.pen_samples(&jittering(&s, end, share * r, (from, from + 15)));
        }
        assert_eq!(s.pencil_shape_kind(), Some("line"), "jitter {share} r");
        lift(&mut s, end, t + 600);
        let ObjectSnapshot::Path(path) = &objects(&s)[0] else {
            panic!("a path")
        };
        assert_eq!(path.anchors.len(), 2, "jitter {share} r: the line");
    }
}

#[test]
fn c20_shape_mode_judges_the_stroke_without_the_dwell_at_its_end() {
    let mut s = shape_pencil();
    s.set_pencil_hold(0.0);
    let r = 4.0 * mm_per_px(&s);
    let line = along(&[(20.0, 100.0), (60.0, 100.0)], 1.0);
    let end = *line.last().unwrap();
    let t = begin(&mut s, &line);
    s.pen_samples(&jittering(&s, end, 0.9 * r, (t + 5, t + 500)));
    lift(&mut s, end, t + 505);
    assert_eq!(undo_name(&mut s).as_deref(), Some("Convert to shape"));
}

#[test]
fn c23_hover_and_the_eraser_end_never_hold() {
    let mut s = pencil();
    let hover: Vec<f64> = (0..=100)
        .flat_map(|t| record(&s, (50.0, 50.0), f64::NAN, 0.0, f64::from(t * 10)))
        .collect();
    s.pen_samples(&hover);
    assert_eq!(s.pencil_shape_kind(), None);
    assert!(objects(&s).is_empty());
    let mut s = pencil();
    let mut flat = contact(&s, &rect_pts(), f64::NAN, 1000.0);
    for chunk in flat.chunks_mut(PEN_SAMPLE_STRIDE) {
        chunk[5] = 1.0;
    }
    s.pen_samples(&flat);
    let mut tail = still(&s, (40.0, 30.0), 3000, 3600);
    for chunk in tail.chunks_mut(PEN_SAMPLE_STRIDE) {
        chunk[5] = 1.0;
    }
    s.pen_samples(&tail);
    assert_eq!(s.pencil_shape_kind(), None);
    assert!(objects(&s).is_empty());
}

#[test]
fn c16_the_preview_draws_over_the_dimmed_stroke() {
    let mut s = pencil();
    let pts = rect_pts();
    let end = *pts.last().unwrap();
    let t = begin(&mut s, &pts);
    s.pen_samples(&still(&s, end, t + 10, t + 200));
    let ringing = s.draw_list();
    s.pen_samples(&still(&s, end, t + 210, t + 500));
    let previewing = s.draw_list();
    assert_ne!(ringing, previewing, "the ring gives way to the preview");
}

#[test]
fn ux_14_2_shape_mode_shows_the_shapes_cursor() {
    let mut s = pencil();
    assert_eq!(s.cursor_hint(), "crosshair");
    s.set_pencil_shape(true);
    assert_eq!(s.cursor_hint(), "pencil-shapes");
    s.set_pencil_shape(false);
    s.set_pencil_shapes_tool(true);
    assert_eq!(s.cursor_hint(), "pencil-shapes");
}

// ---- criteria 13, 31, 34: the two windows

struct Pair {
    main: Session,
    pen: Session,
    next_peer: u64,
}

impl Pair {
    fn open() -> Self {
        let mut main = pencil();
        main.resize_viewport(1600.0, 900.0);
        main.link_start(curvyo_editor_wasm::LinkRole::Main);
        let mut pen = Session::new(0xB0);
        pen.resize_viewport(1200.0, 720.0);
        pen.link_start(curvyo_editor_wasm::LinkRole::Pen);
        let mut pair = Self {
            main,
            pen,
            next_peer: 0xB1,
        };
        pair.settle();
        assert_eq!(pair.pen.link_state(), curvyo_editor_wasm::LinkState::Live);
        pair
    }

    fn frame(&mut self) {
        let from_main = self.main.link_frame();
        let from_pen = self.pen.link_frame();
        if let Some(bytes) = from_main {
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
}

#[test]
fn c13_c34_a_shape_drawn_in_the_pen_window_reaches_the_main_window_as_two_steps() {
    let mut pair = Pair::open();
    pair.pen.set_tool(Tool::Pencil);
    pair.pen.set_pencil_shapes_tool(true);
    assert!(pair.pen.set_pencil_hold(1.0));
    assert!(
        !pair.main.pencil_shape(),
        "a change in one window changes nothing in the other"
    );
    assert!((pair.main.pencil_hold() - 0.5).abs() < 1e-12);
    draw(&mut pair.pen, &rect_pts(), f64::NAN);
    pair.settle();
    assert!(matches!(
        the_primitive(&pair.main).shape,
        Shape::Rect { .. }
    ));
    assert_eq!(
        undo_name(&mut pair.pen).as_deref(),
        Some("Convert to shape")
    );
    let _ = pair.pen.undo();
    pair.settle();
    assert!(
        matches!(objects(&pair.main)[0], ObjectSnapshot::Path(_)),
        "the raw stroke in both"
    );
    let _ = pair.pen.undo();
    pair.settle();
    assert!(objects(&pair.main).is_empty());
}

// ---- slice 5 extension: the pen's own times mark the corners of a 7- or 8-gon

/// An octagon of radius 30 about (90, 60) started mid-side, one sample about every 0.6 mm at a
/// pace of 4 ms; with `stops` the hand slows to a fifth into each corner and dwells 60 ms there.
fn octagon_timed(s: &Session, stops: bool) -> Vec<f64> {
    let corner = |k: usize| {
        let a = -std::f64::consts::FRAC_PI_2 + std::f64::consts::TAU * (k % 8) as f64 / 8.0;
        (90.0 + 30.0 * libm::cos(a), 60.0 + 30.0 * libm::sin(a))
    };
    let mut flat = Vec::new();
    let mut time = 1000.0;
    for k in 0..=8 {
        let (a, b) = (corner(k), corner(k + 1));
        let (from, to) = if k == 0 {
            (0.5, 1.0)
        } else if k == 8 {
            (0.0, 0.5)
        } else {
            (0.0, 1.0)
        };
        for i in 0..40 {
            let share = from + (to - from) * f64::from(i) / 40.0;
            let at = (a.0 + share * (b.0 - a.0), a.1 + share * (b.1 - a.1));
            // Slow near either corner of the side.
            let near = share.min(1.0 - share);
            let pace = if stops {
                0.2 + 0.8 * (near / 0.2).min(1.0)
            } else {
                1.0
            };
            if stops && i == 0 && k > 0 {
                for _ in 0..15 {
                    flat.extend(record(s, at, 0.5, 1.0, time));
                    time += 4.0;
                }
            }
            flat.extend(record(s, at, 0.5, 1.0, time));
            time += 4.0 / pace;
        }
    }
    flat.extend(record(s, (90.0 + 30.0 * 0.0, 30.0), 0.0, 0.0, time + 5.0));
    flat
}

fn octagon_kind(stops: bool, chunk: usize) -> String {
    let mut s = shape_pencil();
    let flat = octagon_timed(&s, stops);
    for part in flat.chunks(chunk * PEN_SAMPLE_STRIDE) {
        s.pen_samples(part);
        let _ = s.draw_list();
    }
    match &objects(&s)[..] {
        [ObjectSnapshot::Primitive(p)] => match &p.shape {
            Shape::Polygon { point_count, .. } => format!("polygon{}", point_count.get()),
            other => format!("{other:?}"),
        },
        [ObjectSnapshot::Path(_)] => "path".into(),
        other => format!("{other:?}"),
    }
}

#[test]
fn an_octagon_whose_pen_stops_at_its_corners_converts_and_an_even_one_stays_a_path() {
    let stopped = octagon_kind(true, 10_000);
    assert_eq!(stopped, "polygon8");
    assert_eq!(octagon_kind(true, 7), stopped, "any batch split");
    assert_eq!(octagon_kind(false, 10_000), "path");
}
