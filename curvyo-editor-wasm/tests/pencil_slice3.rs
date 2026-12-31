//! Stroke quality on the go at session level (`specs/0158-pen-display` slice 3): every behaviour
//! is fed as batches of flat `PenSample` records, so no tablet is needed.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::assert_is_empty,
    missing_docs
)]

use curvyo_document_core::{
    AnchorId, Direction, Document, NewAnchor, NodeId, PathSnapshot, Point, pack, unpack,
};
use curvyo_editor_wasm::{KeyInput, Session, Tool};
use curvyo_render_core::{PEN_ROPE, PREVIEW_NEW};
use curvyo_ui_core::PEN_SAMPLE_STRIDE;

const TIP: f64 = 0.0;
const HOVER: f64 = 0.0;
const CONTACT: f64 = 1.0;
const NONE: f64 = f64::NAN;

/// One flat record at document point `at`, converted to canvas CSS px for `session`.
fn record(session: &Session, at: Point, pressure: f64, phase: f64, time: f64) -> Vec<f64> {
    let origin = session.screen_to_document(0.0, 0.0);
    let unit = session.screen_to_document(1.0, 0.0);
    let px_per_mm = 1.0 / (unit.x - origin.x);
    vec![
        (at.x - origin.x) * px_per_mm,
        (at.y - origin.y) * px_per_mm,
        pressure,
        f64::NAN,
        f64::NAN,
        TIP,
        phase,
        0.0,
        time,
    ]
}

/// Contact samples through `points` (8 ms apart), with `pressure`, then one hover at the last.
fn through(session: &Session, points: &[Point], pressure: f64) -> Vec<f64> {
    let mut flat = Vec::new();
    for (i, &p) in points.iter().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        flat.extend(record(session, p, pressure, CONTACT, i as f64 * 8.0));
    }
    let last = points[points.len() - 1];
    #[allow(clippy::cast_precision_loss)]
    flat.extend(record(session, last, 0.0, HOVER, points.len() as f64 * 8.0));
    flat
}

/// `n + 1` points on the straight line from `a` to `b`.
fn line(a: Point, b: Point, n: usize) -> Vec<Point> {
    (0..=n)
        .map(|i| {
            #[allow(clippy::cast_precision_loss)]
            let t = i as f64 / n as f64;
            Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
        })
        .collect()
}

/// A wavy stroke of `n` points over `length` mm from `(20, 80)`.
fn wave(n: usize, length: f64) -> Vec<Point> {
    (0..n)
        .map(|i| {
            #[allow(clippy::cast_precision_loss)]
            let t = i as f64 / (n - 1) as f64;
            Point::new(20.0 + t * length, 80.0 + 6.0 * libm::sin(t * 9.0))
        })
        .collect()
}

fn pencil() -> Session {
    let mut session = Session::new(1);
    let _ = session.draw_list();
    session.set_tool(Tool::Pencil);
    session
}

fn paths(session: &Session) -> Vec<PathSnapshot> {
    let document = unpack(2, &session.pack("test").unwrap()).unwrap();
    document
        .object_ids()
        .into_iter()
        .filter_map(|id| document.path(id))
        .collect()
}

fn distance(a: Point, b: Point) -> f64 {
    libm::hypot(a.x - b.x, a.y - b.y)
}

/// The colours drawn by the session's frame.
fn has_colour(session: &Session, colour: curvyo_render_core::RgbaColor) -> bool {
    session
        .draw_list()
        .triangles
        .iter()
        .any(|v| v.color == colour)
}

#[test]
fn criterion_1_the_stabiliser_is_a_session_setting_from_0_to_100() {
    let mut session = pencil();
    assert!((session.pencil_stabiliser() - 0.0).abs() < f64::EPSILON);
    assert!(session.set_pencil_stabiliser(150.0));
    assert!((session.pencil_stabiliser() - 100.0).abs() < f64::EPSILON);
    assert!(session.set_pencil_stabiliser(-3.0));
    assert!((session.pencil_stabiliser() - 0.0).abs() < f64::EPSILON);
    assert!(!session.set_pencil_stabiliser(f64::NAN));
    // At 0 every sample is a tip: the stroke equals the fit of the pen's own samples.
    let points = wave(300, 90.0);
    let flat = through(&session, &points, NONE);
    session.pen_samples(&flat);
    let path = &paths(&session)[0];
    let samples: Vec<curvyo_geometry_core::StrokeSample> = flat
        .chunks(PEN_SAMPLE_STRIDE)
        .filter(|r| (r[6] - CONTACT).abs() < f64::EPSILON)
        .map(|r| curvyo_geometry_core::StrokeSample {
            point: session.screen_to_document(r[0], r[1]),
            width: curvyo_document_core::Length::from_mm(2.0),
        })
        .collect();
    let expected =
        curvyo_geometry_core::fit_stroke(&samples, session.pencil_settings().smoothing, None)
            .unwrap();
    let got: Vec<Point> = path.anchors.iter().map(|a| a.point).collect();
    let want: Vec<Point> = expected.anchors.iter().map(|a| a.0).collect();
    assert_eq!(got, want);
    // Never in the document: the saved project has no word of it.
    let text = String::from_utf8_lossy(&session.pack("test").unwrap()).to_lowercase();
    assert!(!text.contains("stabil"));
}

/// A session at zoom `zoom` (1 = 100 %) with the Stabiliser at `px`.
fn roped(zoom: f64, px: f64) -> Session {
    let mut session = pencil();
    assert!(session.restore_view_text(&format!("{zoom} 100 100")));
    assert!(session.set_pencil_stabiliser(px));
    session
}

#[test]
fn criteria_2_6_the_rope_trails_by_its_length_converted_at_the_first_sample() {
    for (zoom, mm) in [(1.0, 5.29), (4.0, 1.32)] {
        let mut session = roped(zoom, 20.0);
        let points = line(Point::new(80.0, 100.0), Point::new(110.0, 100.0), 600);
        let flat = through(&session, &points, NONE);
        session.pen_samples(&flat[..flat.len() - PEN_SAMPLE_STRIDE]);
        let (tip, pen) = session.pencil_rope().unwrap();
        assert!(
            (distance(tip, pen) - mm).abs() <= 0.01,
            "{zoom}: {tip:?} {pen:?}"
        );
        assert!((tip.y - 100.0).abs() < 1e-6, "on the line");
        // A zoom during the stroke (a Follow view) keeps the rope.
        session.zoom_step(true, 10.0, 10.0);
        let more = line(Point::new(110.0, 100.0), Point::new(120.0, 100.0), 100);
        let flat = through(&session, &more, NONE);
        session.pen_samples(&flat[..flat.len() - PEN_SAMPLE_STRIDE]);
        let (tip, pen) = session.pencil_rope().unwrap();
        assert!((distance(tip, pen) - mm).abs() <= 0.01);
    }
}

#[test]
fn criterion_3_the_lift_catches_up_and_short_strokes_stay_nothing() {
    let mut session = roped(1.0, 40.0);
    let points = line(Point::new(80.0, 100.0), Point::new(130.0, 100.0), 500);
    session.pen_samples(&through(&session, &points, NONE));
    let path = &paths(&session)[0];
    let end = path.anchors[path.anchors.len() - 1].point;
    assert!(distance(end, Point::new(130.0, 100.0)) <= 0.01, "{end:?}");
    assert!(session.pencil_rope().is_none(), "the rope is gone");
    // A stroke shorter than the rope still ends on the pen: one straight stretch.
    let short = line(Point::new(80.0, 120.0), Point::new(84.0, 120.0), 40);
    session.pen_samples(&through(&session, &short, NONE));
    let path = &paths(&session)[1];
    assert_eq!(path.anchors.len(), 2);
    assert!(distance(path.anchors[1].point, Point::new(84.0, 120.0)) <= 0.01);
    // Too short or Escape: nothing, no catch-up.
    let tiny = line(Point::new(80.0, 140.0), Point::new(80.05, 140.0), 3);
    session.pen_samples(&through(&session, &tiny, NONE));
    let flat = through(
        &session,
        &line(Point::new(80.0, 150.0), Point::new(90.0, 150.0), 50),
        NONE,
    );
    session.pen_samples(&flat[..10 * PEN_SAMPLE_STRIDE]);
    session.key_down(KeyInput {
        key: "Escape",
        ..Default::default()
    });
    session.pen_samples(&flat[10 * PEN_SAMPLE_STRIDE..]);
    assert_eq!(paths(&session).len(), 2);
}

#[test]
fn criterion_5_batch_splits_and_a_mouse_give_the_same_stroke() {
    let draw = |pressure: f64, split: usize| {
        let mut session = roped(1.0, 12.0);
        let flat = through(&session, &wave(400, 120.0), pressure);
        for part in flat.chunks(split * PEN_SAMPLE_STRIDE) {
            session.pen_samples(part);
        }
        paths(&session)[0]
            .anchors
            .iter()
            .map(|a| (a.point, a.handle_in, a.handle_out))
            .collect::<Vec<_>>()
    };
    let whole = draw(NONE, 10_000);
    assert_eq!(draw(NONE, 1), whole);
    assert_eq!(draw(NONE, 64), whole);
    assert_eq!(draw(0.7, 1), draw(0.7, 10_000));
    // The pen's pressure changes widths, never the tips.
    assert_eq!(
        draw(0.7, 7).iter().map(|a| a.0).collect::<Vec<_>>(),
        whole.iter().map(|a| a.0).collect::<Vec<_>>()
    );
}

#[test]
fn criterion_7_the_rope_hairline_shows_only_while_tip_and_pen_differ() {
    let mut session = roped(1.0, 30.0);
    let points = line(Point::new(80.0, 100.0), Point::new(110.0, 100.0), 300);
    let flat = through(&session, &points, NONE);
    session.pen_samples(&flat[..3 * PEN_SAMPLE_STRIDE]);
    assert!(!has_colour(&session, PEN_ROPE), "slack: under 2 px apart");
    session.pen_samples(&flat[3 * PEN_SAMPLE_STRIDE..flat.len() - PEN_SAMPLE_STRIDE]);
    assert!(has_colour(&session, PEN_ROPE));
    assert!(has_colour(&session, PREVIEW_NEW));
    session.pen_samples(&flat[flat.len() - PEN_SAMPLE_STRIDE..]);
    assert!(!has_colour(&session, PEN_ROPE), "gone on release");
}

#[test]
fn criteria_8_12_the_preview_is_the_fit_and_the_document_waits_for_the_lift() {
    let mut session = pencil();
    let flat = through(&session, &wave(600, 150.0), 0.6);
    let steps = session.history_len();
    let contact = flat.len() - PEN_SAMPLE_STRIDE;
    for part in flat[..contact].chunks(64 * PEN_SAMPLE_STRIDE) {
        session.pen_samples(part);
        assert!(has_colour(&session, PREVIEW_NEW));
        assert_eq!(
            session.history_len(),
            steps,
            "nothing written while drawing"
        );
        assert!(paths(&session).is_empty());
    }
    session.pen_samples(&flat[contact..]);
    assert_eq!(session.history_len(), steps + 1);
    assert_eq!(paths(&session).len(), 1);
}

/// A session at 100 % with the Pencil and one open path through `points` (not selected).
fn with_path(points: &[(f64, f64)], closed: bool) -> (Session, NodeId) {
    let doc = Document::new(70);
    let anchors: Vec<NewAnchor> = points
        .iter()
        .enumerate()
        .map(|(i, &(x, y))| NewAnchor::corner(AnchorId::new(70, i as u64), Point::new(x, y)))
        .collect();
    let id = doc.create_path(&anchors, closed);
    let mut session = Session::open(71, &pack(&doc, "test").unwrap()).unwrap();
    let _ = session.draw_list();
    session.set_tool(Tool::Pencil);
    assert!(session.restore_view_text("1 100 100"));
    (session, id)
}

/// A Pencil tap at `at`: one contact sample, then a hover (criterion 35).
fn tap(session: &mut Session, at: Point) {
    let flat = through(session, &[at], NONE);
    session.pen_samples(&flat);
}

fn path(session: &Session, id: NodeId) -> PathSnapshot {
    paths(session).into_iter().find(|p| p.id == id).unwrap()
}

fn undo_name(session: &mut Session) -> Option<String> {
    session.history_target_name(Direction::Undo)
}

#[test]
fn criteria_14_35_a_tap_selects_and_a_stroke_from_the_end_continues() {
    let (mut session, p) = with_path(&[(40.0, 100.0), (50.0, 100.0), (60.0, 100.0)], false);
    let before = path(&session, p);
    tap(&mut session, Point::new(50.0, 100.3));
    assert_eq!(session.selected_object_count(), 1);
    assert_eq!(paths(&session).len(), 1, "a tap writes nothing");
    let stroke = line(Point::new(60.5, 100.0), Point::new(100.0, 100.0), 300);
    session.pen_samples(&through(&session, &stroke, NONE));
    assert_eq!(paths(&session).len(), 1);
    assert_eq!(undo_name(&mut session).as_deref(), Some("Continue stroke"));
    let grown = path(&session, p);
    assert_eq!(
        &grown.anchors[..3],
        &before.anchors[..],
        "P unchanged to its end"
    );
    assert!(
        distance(
            grown.anchors.last().unwrap().point,
            Point::new(100.0, 100.0)
        ) < 0.01
    );
    // From the first node the new nodes come before it, in reversed drawing order.
    let back = line(Point::new(39.6, 100.0), Point::new(10.0, 100.0), 200);
    session.pen_samples(&through(&session, &back, NONE));
    let grown = path(&session, p);
    assert!(distance(grown.anchors[0].point, Point::new(10.0, 100.0)) < 0.01);
    assert!(grown.anchors.iter().any(|a| a.id == before.anchors[0].id));
    // Undo restores P exactly and keeps it the target.
    session.undo();
    session.undo();
    assert_eq!(path(&session, p).anchors, before.anchors);
    session.pen_samples(&through(&session, &stroke, NONE));
    assert_eq!(paths(&session).len(), 1, "still the target after Undo");
}

#[test]
fn criteria_13_35_off_or_a_tap_on_empty_canvas_draws_a_new_path() {
    let (mut session, p) = with_path(&[(40.0, 100.0), (60.0, 100.0)], false);
    let stroke = line(Point::new(60.5, 100.0), Point::new(90.0, 100.0), 200);
    tap(&mut session, Point::new(50.0, 100.0));
    session.set_pencil_edit_selected(false);
    assert!(!session.pencil_edit_selected());
    session.pen_samples(&through(&session, &stroke, NONE));
    assert_eq!(paths(&session).len(), 2);
    session.set_pencil_edit_selected(true);
    tap(&mut session, Point::new(50.0, 100.0));
    tap(&mut session, Point::new(150.0, 150.0));
    assert_eq!(
        session.selected_object_count(),
        0,
        "a tap on empty canvas deselects"
    );
    session.pen_samples(&through(&session, &stroke, NONE));
    assert_eq!(paths(&session).len(), 3);
    assert_eq!(path(&session, p).anchors.len(), 2);
}

#[test]
fn criterion_16_a_pressure_stroke_gives_a_uniform_path_a_profile_that_keeps_its_old_part() {
    let (mut session, p) = with_path(&[(40.0, 100.0), (60.0, 100.0)], false);
    tap(&mut session, Point::new(50.0, 100.0));
    let width = path(&session, p).style.stroke.width.as_mm();
    let stroke = line(Point::new(60.0, 100.0), Point::new(100.0, 100.0), 300);
    session.pen_samples(&through(&session, &stroke, 0.8));
    let grown = path(&session, p);
    assert!(!grown.width_points.is_empty());
    assert!(
        (grown.style.stroke.width.as_mm() - width).abs() < 1e-12,
        "stroke width untouched"
    );
    // The old part (the first third of the arc) keeps multiplier 1.
    for w in grown.width_points.iter().filter(|w| w.position < 0.32) {
        assert!((w.multiplier - 1.0).abs() < 0.005, "{w:?}");
    }
}

#[test]
fn criterion_17_a_continue_that_ends_on_the_other_end_closes_the_path() {
    let (mut session, p) = with_path(&[(40.0, 100.0), (60.0, 100.0), (60.0, 120.0)], false);
    tap(&mut session, Point::new(50.0, 100.0));
    let mut stroke = line(Point::new(60.0, 120.0), Point::new(40.0, 120.0), 100);
    stroke.extend(line(Point::new(40.0, 120.0), Point::new(40.6, 100.8), 100));
    session.pen_samples(&through(&session, &stroke, NONE));
    let closed = path(&session, p);
    assert!(closed.closed);
    assert_eq!(undo_name(&mut session).as_deref(), Some("Continue stroke"));
    assert_eq!(
        closed.anchors[0].point,
        Point::new(40.0, 100.0),
        "F keeps its place"
    );
    assert_eq!(paths(&session).len(), 1);
}

#[test]
fn criterion_19_a_stroke_from_the_line_back_to_the_line_redraws_that_part() {
    for reversed in [false, true] {
        let (mut session, p) = with_path(&[(20.0, 100.0), (120.0, 100.0)], false);
        let before = path(&session, p);
        tap(&mut session, Point::new(30.0, 100.0));
        let mut stroke = line(Point::new(50.0, 100.5), Point::new(70.0, 110.0), 100);
        stroke.extend(line(Point::new(70.0, 110.0), Point::new(90.0, 100.5), 100));
        if reversed {
            stroke.reverse();
        }
        session.pen_samples(&through(&session, &stroke, NONE));
        assert_eq!(paths(&session).len(), 1);
        assert_eq!(undo_name(&mut session).as_deref(), Some("Redraw stroke"));
        let redrawn = path(&session, p);
        let points: Vec<Point> = redrawn.anchors.iter().map(|a| a.point).collect();
        assert_eq!(points[0], Point::new(20.0, 100.0));
        assert_eq!(*points.last().unwrap(), Point::new(120.0, 100.0));
        assert!(
            points
                .iter()
                .any(|q| distance(*q, Point::new(50.0, 100.0)) < 1e-6)
        );
        assert!(
            points
                .iter()
                .any(|q| distance(*q, Point::new(90.0, 100.0)) < 1e-6)
        );
        assert!(points.iter().any(|q| q.y > 105.0), "the bump");
        assert_eq!(redrawn.anchors[0].id, before.anchors[0].id);
        session.undo();
        assert_eq!(path(&session, p).anchors, before.anchors);
    }
}

#[test]
fn criterion_21_a_stroke_that_leaves_the_line_or_loops_back_is_a_new_path() {
    let (mut session, p) = with_path(&[(20.0, 100.0), (120.0, 100.0)], false);
    tap(&mut session, Point::new(30.0, 100.0));
    let away = line(Point::new(50.0, 100.5), Point::new(70.0, 130.0), 100);
    session.pen_samples(&through(&session, &away, NONE));
    assert_eq!(paths(&session).len(), 2);
    tap(&mut session, Point::new(30.0, 100.0));
    let mut looped = line(Point::new(50.0, 100.5), Point::new(52.0, 110.0), 50);
    looped.extend(line(Point::new(52.0, 110.0), Point::new(51.0, 100.5), 50));
    session.pen_samples(&through(&session, &looped, NONE));
    assert_eq!(paths(&session).len(), 3);
    assert_eq!(path(&session, p).anchors.len(), 2);
}

#[test]
fn criterion_22_the_target_shows_its_ends_and_a_ring_near_them() {
    let (mut session, _) = with_path(&[(40.0, 100.0), (60.0, 100.0)], false);
    let plain = session.draw_list().triangle_count();
    tap(&mut session, Point::new(50.0, 100.0));
    let hover = |session: &mut Session, at: Point| {
        let flat = record(session, at, NONE, HOVER, 0.0);
        session.pen_samples(&flat);
        session.draw_list().triangle_count()
    };
    let far = hover(&mut session, Point::new(150.0, 150.0));
    let near = hover(&mut session, Point::new(60.5, 100.0));
    assert!(far > plain, "end glyphs on the target");
    assert!(near > far, "the ring near an end");
    session.set_pencil_edit_selected(false);
    assert!(
        hover(&mut session, Point::new(60.5, 100.0)) < far,
        "no cues when off"
    );
}

#[test]
fn criterion_36_hatching_and_lettering_strokes_stay_separate_paths() {
    for zoom in [1.0, 0.85] {
        let mut session = pencil();
        assert!(session.restore_view_text(&format!("{zoom} 100 100")));
        for k in 0..10 {
            let y = 60.0 + 3.0 * f64::from(k);
            let (a, b) = if k % 2 == 0 {
                (Point::new(40.0, y), Point::new(100.0, y))
            } else {
                (Point::new(100.0, y), Point::new(40.0, y))
            };
            session.pen_samples(&through(&session, &line(a, b, 120), NONE));
            assert_eq!(undo_name(&mut session).as_deref(), Some("Pencil stroke"));
        }
        assert_eq!(paths(&session).len(), 10, "zigzag hatching at {zoom}");
        for k in 0..10 {
            let y = 120.0 + 3.0 * f64::from(k);
            session.pen_samples(&through(
                &session,
                &line(Point::new(40.0, y), Point::new(100.0, y), 120),
                NONE,
            ));
        }
        assert_eq!(paths(&session).len(), 20, "same-side hatching at {zoom}");
        // A zigzag of strokes that each start where the last ended.
        let corners = [
            (40.0, 180.0),
            (50.0, 170.0),
            (60.0, 180.0),
            (70.0, 170.0),
            (80.0, 180.0),
        ];
        for pair in corners.windows(2) {
            let (a, b) = (
                Point::new(pair[0].0, pair[0].1),
                Point::new(pair[1].0, pair[1].1),
            );
            session.pen_samples(&through(&session, &line(a, b, 60), NONE));
        }
        assert_eq!(paths(&session).len(), 24);
    }
}

const ERASER: f64 = 1.0;

/// An eraser stroke across x = `x` from y = `y0` to `y1`, then a hover.
fn eraser_across(session: &Session, x: f64, y0: f64, y1: f64) -> Vec<f64> {
    let mut flat = Vec::new();
    for i in 0..=20 {
        let y = y0 + (y1 - y0) * f64::from(i) / 20.0;
        let mut r = record(session, Point::new(x, y), 0.5, CONTACT, f64::from(i));
        r[5] = ERASER;
        flat.extend(r);
    }
    let mut r = record(session, Point::new(x, y1), 0.0, HOVER, 30.0);
    r[5] = ERASER;
    flat.extend(r);
    flat
}

/// P along y = 100 from x = 20 to 120 (with a width profile when `profiled`), crossed by vertical
/// lines at x = 50 and 90; the session in Segment mode.
fn crossed(profiled: bool) -> (Session, NodeId, Vec<NodeId>) {
    let doc = Document::new(70);
    let anchors = |tag: u64, a: (f64, f64), b: (f64, f64)| {
        [
            NewAnchor::corner(AnchorId::new(70, tag), Point::new(a.0, a.1)),
            NewAnchor::corner(AnchorId::new(70, tag + 1), Point::new(b.0, b.1)),
        ]
    };
    let p = doc.create_path(&anchors(1, (20.0, 100.0), (120.0, 100.0)), false);
    if profiled {
        doc.set_width_profiles(&[(
            p,
            vec![
                (AnchorId::new(71, 1), 0.0, 0.4),
                (AnchorId::new(71, 2), 0.5, 1.6),
                (AnchorId::new(71, 3), 1.0, 0.8),
            ],
        )])
        .unwrap();
    }
    let lines = vec![
        doc.create_path(&anchors(3, (50.0, 80.0), (50.0, 120.0)), false),
        doc.create_path(&anchors(5, (90.0, 80.0), (90.0, 120.0)), false),
    ];
    let mut session = Session::open(71, &pack(&doc, "test").unwrap()).unwrap();
    let _ = session.draw_list();
    session.set_tool(Tool::Pencil);
    assert!(session.restore_view_text("1 100 100"));
    assert!(!session.pencil_erase_segment(), "Object by default");
    session.set_pencil_erase_segment(true);
    (session, p, lines)
}

#[test]
fn criteria_26_29_segment_erase_cuts_to_the_nearest_crossings_in_one_step() {
    let (mut session, p, lines) = crossed(false);
    let steps = session.history_len();
    session.pen_samples(&eraser_across(&session, 70.0, 95.0, 105.0));
    assert_eq!(session.history_len(), steps + 1);
    assert_eq!(undo_name(&mut session).as_deref(), Some("Erase"));
    let all = paths(&session);
    assert_eq!(all.len(), 4);
    assert!(all.iter().all(|path| path.id != p));
    for id in &lines {
        assert!(
            all.iter().any(|path| path.id == *id),
            "the crossing lines stay"
        );
    }
    let mut ends: Vec<(f64, f64)> = all
        .iter()
        .filter(|path| !lines.contains(&path.id))
        .map(|path| {
            (
                path.anchors[0].point.x,
                path.anchors.last().unwrap().point.x,
            )
        })
        .collect();
    ends.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert!(
        (ends[0].0 - 20.0).abs() < 0.01 && (ends[0].1 - 50.0).abs() < 0.01,
        "{ends:?}"
    );
    assert!(
        (ends[1].0 - 90.0).abs() < 0.01 && (ends[1].1 - 120.0).abs() < 0.01,
        "{ends:?}"
    );
    assert_eq!(session.selected_object_count(), 0);
    // Undo restores P exactly; an erase that touches nothing writes nothing.
    session.undo();
    assert!(paths(&session).iter().any(|path| path.id == p));
    let steps = session.history_len();
    session.pen_samples(&eraser_across(&session, 70.0, 140.0, 150.0));
    assert_eq!(session.history_len(), steps);
}

#[test]
fn criterion_28_the_pieces_keep_the_widths_by_arc_length() {
    let (mut session, p, lines) = crossed(true);
    let before = path(&session, p);
    let width_of = |path: &PathSnapshot, at: f64| {
        let points: Vec<curvyo_geometry_core::WidthPoint> = path
            .width_points
            .iter()
            .enumerate()
            .filter_map(|(i, w)| {
                curvyo_geometry_core::WidthPoint::new(i as u128, w.position, w.multiplier, false)
            })
            .collect();
        curvyo_geometry_core::WidthProfile::new(points, false)
            .unwrap()
            .sample(at)
            .unwrap()
            * path.style.stroke.width.as_mm()
    };
    session.pen_samples(&eraser_across(&session, 70.0, 95.0, 105.0));
    let pieces: Vec<PathSnapshot> = paths(&session)
        .into_iter()
        .filter(|path| !lines.contains(&path.id))
        .collect();
    assert_eq!(pieces.len(), 2);
    for piece in &pieces {
        let (a, b) = (
            piece.anchors[0].point.x,
            piece.anchors.last().unwrap().point.x,
        );
        for k in 0..=20 {
            let x = a + (b - a) * f64::from(k) / 20.0;
            let old = width_of(&before, (x - 20.0) / 100.0);
            let new = width_of(piece, (x - a) / (b - a));
            assert!((old - new).abs() <= 0.01, "at {x}: {old} vs {new}");
        }
    }
}

#[test]
fn criterion_30_31_a_group_is_left_alone_and_the_hover_shows_a_band() {
    let (mut session, p, _) = crossed(false);
    let plain = session.draw_list().triangle_count();
    let hover = |session: &mut Session, x: f64| {
        let mut r = record(session, Point::new(x, 100.0), 0.0, HOVER, 0.0);
        r[5] = ERASER;
        session.pen_samples(&r);
        session.draw_list().triangle_count()
    };
    assert!(hover(&mut session, 70.0) > plain, "the band of the piece");
    assert_eq!(hover(&mut session, 150.0), plain);
    // A path inside a group is not cut.
    let doc = Document::new(80);
    let a = doc.create_path(
        &[
            NewAnchor::corner(AnchorId::new(80, 1), Point::new(20.0, 100.0)),
            NewAnchor::corner(AnchorId::new(80, 2), Point::new(120.0, 100.0)),
        ],
        false,
    );
    let b = doc.create_path(
        &[
            NewAnchor::corner(AnchorId::new(80, 3), Point::new(20.0, 140.0)),
            NewAnchor::corner(AnchorId::new(80, 4), Point::new(120.0, 140.0)),
        ],
        false,
    );
    doc.group_objects(&[a, b]).unwrap();
    let mut session = Session::open(81, &pack(&doc, "test").unwrap()).unwrap();
    let _ = session.draw_list();
    session.set_tool(Tool::Pencil);
    session.set_pencil_erase_segment(true);
    let steps = session.history_len();
    session.pen_samples(&eraser_across(&session, 70.0, 95.0, 105.0));
    assert_eq!(session.history_len(), steps, "nothing changed");
    assert_eq!(paths(&session).len(), 2);
    let _ = p;
}
