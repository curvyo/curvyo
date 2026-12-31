//! Brushes at session level (`specs/0158-pen-display` slice 4, parts 4a and 4c): every behaviour is
//! fed as batches of flat `PenSample` records, so no tablet is needed.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_precision_loss,
    clippy::float_cmp,
    clippy::assert_is_empty,
    missing_docs
)]

use curvyo_document_core::{
    AnchorId, Direction, Document, Length, NewAnchor, NodeId, PathSnapshot, Point, pack, unpack,
};
use curvyo_editor_wasm::{KeyInput, Session, Tool};
use curvyo_render_core::{OP_INK, PREVIEW_FILL};
use curvyo_ui_core::{Brush, PressureCurve};

const TIP: f64 = 0.0;
const ERASER: f64 = 1.0;
const HOVER: f64 = 0.0;
const CONTACT: f64 = 1.0;
const NONE: f64 = f64::NAN;

fn record(
    session: &Session,
    at: Point,
    pressure: f64,
    (end, phase): (f64, f64),
    time: f64,
) -> Vec<f64> {
    let origin = session.screen_to_document(0.0, 0.0);
    let unit = session.screen_to_document(1.0, 0.0);
    let px_per_mm = 1.0 / (unit.x - origin.x);
    vec![
        (at.x - origin.x) * px_per_mm,
        (at.y - origin.y) * px_per_mm,
        pressure,
        f64::NAN,
        f64::NAN,
        end,
        phase,
        0.0,
        time,
    ]
}

/// Contact samples through `points` (8 ms apart) with `pressures`, then a hover at the last.
fn through_with(session: &Session, points: &[Point], pressures: &[f64]) -> Vec<f64> {
    let mut flat = Vec::new();
    for (i, &p) in points.iter().enumerate() {
        flat.extend(record(
            session,
            p,
            pressures[i],
            (TIP, CONTACT),
            i as f64 * 8.0,
        ));
    }
    flat.extend(record(
        session,
        points[points.len() - 1],
        0.0,
        (TIP, HOVER),
        points.len() as f64 * 8.0,
    ));
    flat
}

fn through(session: &Session, points: &[Point]) -> Vec<f64> {
    through_with(session, points, &vec![NONE; points.len()])
}

fn line(a: Point, b: Point, n: usize) -> Vec<Point> {
    (0..=n)
        .map(|i| {
            let t = i as f64 / n as f64;
            Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
        })
        .collect()
}

fn wave(n: usize, length: f64) -> Vec<Point> {
    (0..n)
        .map(|i| {
            let t = i as f64 / (n - 1) as f64;
            Point::new(20.0 + t * length, 80.0 + 6.0 * libm::sin(t * 9.0))
        })
        .collect()
}

fn pencil(brush: Brush) -> Session {
    let mut session = Session::new(1);
    let _ = session.draw_list();
    session.set_tool(Tool::Pencil);
    assert!(session.restore_view_text("1 100 100"));
    session.set_pencil_brush(brush);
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

fn undo_name(session: &mut Session) -> Option<String> {
    session.history_target_name(Direction::Undo)
}

/// Every node of `path`'s outlines flattened into polygons, 32 points per segment.
fn polygons(path: &PathSnapshot) -> Vec<Vec<Point>> {
    let mut rings: Vec<Vec<curvyo_document_core::AnchorSnapshot>> = vec![path.anchors.clone()];
    rings.extend(path.extra_subpaths.iter().map(|s| s.anchors.clone()));
    rings
        .iter()
        .map(|anchors| {
            let mut out = Vec::new();
            for (i, a) in anchors.iter().enumerate() {
                let b = &anchors[(i + 1) % anchors.len()];
                let (p0, p3) = (a.point, b.point);
                let p1 = Point::new(p0.x + a.handle_out.x, p0.y + a.handle_out.y);
                let p2 = Point::new(p3.x + b.handle_in.x, p3.y + b.handle_in.y);
                for s in 0..32 {
                    let t = f64::from(s) / 32.0;
                    let u = 1.0 - t;
                    let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
                    out.push(Point::new(
                        w[0] * p0.x + w[1] * p1.x + w[2] * p2.x + w[3] * p3.x,
                        w[0] * p0.y + w[1] * p1.y + w[2] * p2.y + w[3] * p3.y,
                    ));
                }
            }
            out
        })
        .collect()
}

fn area(path: &PathSnapshot) -> f64 {
    polygons(path)
        .iter()
        .map(|p| curvyo_geometry_core::signed_area_mm2(p))
        .sum::<f64>()
        .abs()
}

/// The extent of `path` across the horizontal line `y`.
fn width_at_y(path: &PathSnapshot, y: f64) -> f64 {
    let (mut low, mut high) = (f64::MAX, f64::MIN);
    for polygon in polygons(path) {
        for i in 0..polygon.len() {
            let (a, b) = (polygon[i], polygon[(i + 1) % polygon.len()]);
            if (a.y - y) * (b.y - y) <= 0.0 && a.y != b.y {
                let x = a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y);
                low = low.min(x);
                high = high.max(x);
            }
        }
    }
    high - low
}

#[test]
fn c1_the_brush_and_nib_angle_are_session_settings() {
    let mut session = pencil(Brush::Round);
    assert_eq!(
        Session::new(3).pencil_brush(),
        Brush::Round,
        "Round by default"
    );
    assert!(
        (session.pencil_nib_angle() - 45.0).abs() < 1e-9,
        "45 degrees by default"
    );
    assert!(session.set_pencil_nib_angle(200.0));
    assert!((session.pencil_nib_angle() - 179.0).abs() < 1e-9);
    assert!(session.set_pencil_nib_angle(-4.0));
    assert!(session.pencil_nib_angle().abs() < 1e-9);
    assert!(session.set_pencil_nib_angle(12.4));
    assert!(
        (session.pencil_nib_angle() - 12.0).abs() < 1e-9,
        "whole degrees"
    );
    assert!(!session.set_pencil_nib_angle(f64::NAN));
    session.set_pencil_brush(Brush::Calligraphy);
    assert_eq!(session.pencil_brush(), Brush::Calligraphy);
}

#[test]
fn c6_c29_a_calligraphy_stroke_is_one_filled_shape_in_one_step() {
    let mut session = pencil(Brush::Calligraphy);
    session.pen_samples(&through(&session, &wave(300, 90.0)));
    let all = paths(&session);
    assert_eq!(all.len(), 1);
    let shape = &all[0];
    assert!(shape.closed);
    assert!(shape.style.fill.enabled, "Fill Solid");
    assert_eq!(
        shape.style.fill.color, shape.style.stroke.color,
        "in the stroke colour"
    );
    assert!(!shape.style.stroke.enabled, "Stroke off");
    assert!(shape.width_points.is_empty(), "no width profile");
    assert_eq!(session.selected_object_count(), 1);
    assert_eq!(session.tool(), Tool::Pencil);
    assert_eq!(
        undo_name(&mut session).as_deref(),
        Some("Calligraphy stroke")
    );
    session.undo();
    assert!(paths(&session).is_empty(), "one undo step");
    session.set_pencil_brush(Brush::Marker);
    session.pen_samples(&through(&session, &wave(300, 90.0)));
    assert_eq!(undo_name(&mut session).as_deref(), Some("Marker stroke"));
}

#[test]
fn c4_the_nib_follows_the_pressure() {
    // Theta 0 (a horizontal nib) and a stroke straight up the screen (phi 90): the outline's
    // width across is W at each point.
    let mut session = pencil(Brush::Calligraphy);
    assert!(session.set_pencil_nib_angle(0.0));
    session.set_pencil_min(curvyo_document_core::Length::from_mm(0.2));
    session.set_pencil_max(curvyo_document_core::Length::from_mm(2.0));
    session.set_pencil_curve(PressureCurve::Linear);
    let points = line(Point::new(50.0, 150.0), Point::new(50.0, 50.0), 500);
    let pressures: Vec<f64> = (0..points.len())
        .map(|i| 0.1 + 0.8 * i as f64 / (points.len() - 1) as f64)
        .collect();
    session.pen_samples(&through_with(&session, &points, &pressures));
    let shape = &paths(&session)[0];
    let tolerance = 0.025 * 1.8 + 0.02;
    for k in 1..10 {
        let i = k * 50;
        let smoothed = (pressures[i] + pressures[i - 1] + pressures[i - 2]) / 3.0;
        let expected = 0.2 + 1.8 * smoothed;
        let got = width_at_y(shape, points[i].y);
        assert!(
            (got - expected).abs() <= tolerance,
            "at {i}: {got} against {expected}"
        );
    }
    assert!(
        width_at_y(shape, 140.0) < width_at_y(shape, 60.0),
        "narrower at the start"
    );
}

#[test]
fn c4_without_pressure_the_nib_is_max() {
    let mut session = pencil(Brush::Calligraphy);
    assert!(session.set_pencil_nib_angle(0.0));
    let points = line(Point::new(50.0, 150.0), Point::new(50.0, 50.0), 300);
    session.pen_samples(&through(&session, &points));
    let shape = &paths(&session)[0];
    for y in [140.0, 100.0, 60.0] {
        assert!(
            (width_at_y(shape, y) - 2.0).abs() < 0.02,
            "{}",
            width_at_y(shape, y)
        );
    }
}

#[test]
fn c5_every_brush_draws_from_the_same_centre_line() {
    let points = wave(400, 100.0);
    let pressures: Vec<f64> = (0..400).map(|i| 0.2 + 0.6 * f64::from(i) / 399.0).collect();
    let mut centres = Vec::new();
    for brush in [Brush::Round, Brush::Calligraphy, Brush::Marker] {
        let mut session = pencil(brush);
        session.pen_samples(&through_with(&session, &points, &pressures));
        centres.push(session.pencil_last_centre_line().to_vec());
        if brush == Brush::Round {
            let round = &paths(&session)[0];
            let recorded = &centres[0];
            assert_eq!(round.anchors.len(), recorded.len());
            for (a, r) in round.anchors.iter().zip(recorded) {
                assert!(a.point.vector_to(r.0).length() <= 0.001);
            }
        }
    }
    for other in &centres[1..] {
        assert_eq!(other.len(), centres[0].len());
        for (a, b) in other.iter().zip(&centres[0]) {
            assert!(a.0.vector_to(b.0).length() <= 0.001);
            assert!(libm::hypot(a.1.x - b.1.x, a.1.y - b.1.y) <= 0.001);
            assert!(libm::hypot(a.2.x - b.2.x, a.2.y - b.2.y) <= 0.001);
        }
    }
}

#[test]
fn c3_the_outline_is_the_same_for_every_batch_split() {
    let points = wave(400, 100.0);
    let one = {
        let mut session = pencil(Brush::Calligraphy);
        session.pen_samples(&through(&session, &points));
        paths(&session)[0]
            .anchors
            .iter()
            .map(|a| a.point)
            .collect::<Vec<_>>()
    };
    for size in [7, 64] {
        let mut session = pencil(Brush::Calligraphy);
        let flat = through(&session, &points);
        for batch in flat.chunks(size * curvyo_ui_core::PEN_SAMPLE_STRIDE) {
            session.pen_samples(batch);
        }
        let split: Vec<Point> = paths(&session)[0].anchors.iter().map(|a| a.point).collect();
        assert_eq!(split, one, "batches of {size}");
    }
}

#[test]
fn c7_a_loop_closes_a_hole_and_gives_one_compound_path() {
    let mut session = pencil(Brush::Marker);
    // A circle of radius 20 with its ends running past each other.
    let points: Vec<Point> = (0..=420)
        .map(|i| {
            let a = f64::from(i) / 400.0 * std::f64::consts::TAU;
            Point::new(100.0 + 20.0 * libm::cos(a), 100.0 + 20.0 * libm::sin(a))
        })
        .collect();
    session.pen_samples(&through(&session, &points));
    let all = paths(&session);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].extra_subpaths.len(), 1, "the hole");
    // A 2 mm ring of radius 20: 2 pi r w.
    let expected = std::f64::consts::TAU * 20.0 * 2.0;
    assert!(
        (area(&all[0]) - expected).abs() < 0.01 * 260.0,
        "{}",
        area(&all[0])
    );
}

#[test]
fn c8_a_marker_stroke_paints_the_round_strokes_area() {
    let mut session = pencil(Brush::Marker);
    session.pen_samples(&through(
        &session,
        &line(Point::new(20.0, 50.0), Point::new(120.0, 50.0), 400),
    ));
    let shape = &paths(&session)[0];
    let expected = 2.0 * 100.0 + std::f64::consts::PI;
    assert!(
        (area(shape) - expected).abs() < 0.01 * 210.0,
        "{}",
        area(shape)
    );
    let xs: Vec<f64> = polygons(shape)[0].iter().map(|p| p.x).collect();
    let low = xs.iter().copied().fold(f64::MAX, f64::min);
    assert!(
        (low - 19.0).abs() < 0.02,
        "a round end one radius before the start: {low}"
    );
}

#[test]
fn c9_the_live_outline_is_tinted_and_the_document_waits_for_the_lift() {
    let mut session = pencil(Brush::Calligraphy);
    let flat = through(&session, &wave(200, 60.0));
    let contact = &flat[..flat.len() - curvyo_ui_core::PEN_SAMPLE_STRIDE];
    session.pen_samples(contact);
    let list = session.draw_list();
    assert!(
        list.triangles.iter().any(|v| v.color == PREVIEW_FILL),
        "the tint"
    );
    assert!(paths(&session).is_empty(), "nothing until the lift");
    session.pen_samples(&flat[flat.len() - curvyo_ui_core::PEN_SAMPLE_STRIDE..]);
    assert_eq!(paths(&session).len(), 1);
    // Round keeps the hollow outline.
    let mut round = pencil(Brush::Round);
    let flat = through_with(&round, &wave(200, 60.0), &[0.5; 200].map(|p| p + 0.1));
    round.pen_samples(&flat[..flat.len() - curvyo_ui_core::PEN_SAMPLE_STRIDE]);
    assert!(
        !round
            .draw_list()
            .triangles
            .iter()
            .any(|v| v.color == PREVIEW_FILL)
    );
}

#[test]
fn c9_the_nib_marker_shows_while_hovering_with_calligraphy_only() {
    let mut session = pencil(Brush::Calligraphy);
    let hover = record(&session, Point::new(60.0, 60.0), NONE, (TIP, HOVER), 0.0);
    session.pen_samples(&hover);
    assert!(
        session
            .draw_list()
            .triangles
            .iter()
            .any(|v| v.color == OP_INK)
    );
    session.set_pencil_brush(Brush::Marker);
    assert!(
        !session
            .draw_list()
            .triangles
            .iter()
            .any(|v| v.color == OP_INK)
    );
}

#[test]
fn c10_escape_a_tap_and_the_eraser_behave_as_with_round() {
    let mut session = pencil(Brush::Calligraphy);
    let flat = through(&session, &wave(100, 40.0));
    session.pen_samples(&flat[..50 * curvyo_ui_core::PEN_SAMPLE_STRIDE]);
    session.key_down(KeyInput {
        key: "Escape",
        ..Default::default()
    });
    session.pen_samples(&flat[50 * curvyo_ui_core::PEN_SAMPLE_STRIDE..]);
    assert!(paths(&session).is_empty(), "Escape drops the stroke");
    session.pen_samples(&through(&session, &[Point::new(30.0, 30.0)]));
    assert!(paths(&session).is_empty(), "a tap creates nothing");
    session.pen_samples(&through(&session, &wave(100, 40.0)));
    assert_eq!(paths(&session).len(), 1);
    // The eraser end over the shape deletes it.
    let mut erase = Vec::new();
    for (i, p) in line(Point::new(20.0, 60.0), Point::new(20.0, 100.0), 80)
        .iter()
        .enumerate()
    {
        erase.extend(record(&session, *p, 0.5, (ERASER, CONTACT), i as f64 * 8.0));
    }
    erase.extend(record(
        &session,
        Point::new(20.0, 100.0),
        0.0,
        (ERASER, HOVER),
        700.0,
    ));
    session.pen_samples(&erase);
    assert!(paths(&session).is_empty(), "erased");
}

#[test]
fn c11_an_outline_brush_never_continues_the_selected_path() {
    let doc = Document::new(70);
    let anchors: Vec<NewAnchor> = [(40.0, 100.0), (60.0, 100.0)]
        .iter()
        .enumerate()
        .map(|(i, &(x, y))| NewAnchor::corner(AnchorId::new(70, i as u64), Point::new(x, y)))
        .collect();
    let id: NodeId = doc.create_path(&anchors, false);
    let mut session = Session::open(71, &pack(&doc, "test").unwrap()).unwrap();
    let _ = session.draw_list();
    session.set_tool(Tool::Pencil);
    assert!(session.restore_view_text("1 100 100"));
    session.set_pencil_brush(Brush::Calligraphy);
    session.pen_samples(&through(&session, &[Point::new(50.0, 100.2)]));
    assert_eq!(session.selected_object_count(), 1, "a tap still selects");
    session.pen_samples(&through(
        &session,
        &line(Point::new(60.3, 100.0), Point::new(100.0, 100.0), 200),
    ));
    let all = paths(&session);
    assert_eq!(all.len(), 2, "a new shape, not a continue");
    assert_eq!(all.iter().find(|p| p.id == id).unwrap().anchors.len(), 2);
    assert_eq!(
        undo_name(&mut session).as_deref(),
        Some("Calligraphy stroke")
    );
}

#[test]
fn c14_a_hidden_layer_refuses_the_stroke() {
    let doc = Document::new(70);
    let layer = doc.new_layer(None);
    doc.set_node_visible(&[layer], false).unwrap();
    let mut session = Session::open(71, &pack(&doc, "test").unwrap()).unwrap();
    let _ = session.draw_list();
    session.set_tool(Tool::Pencil);
    session.set_pencil_brush(Brush::Marker);
    session.pen_samples(&through(&session, &wave(100, 40.0)));
    assert!(paths(&session).is_empty());
    assert!(!session.take_layer_notice().is_empty());
}

#[test]
fn c14_c29_nothing_about_the_brush_is_stored() {
    let mut session = pencil(Brush::Calligraphy);
    assert!(session.set_pencil_nib_angle(33.0));
    session.pen_samples(&through(&session, &wave(200, 60.0)));
    let json = unpack(2, &session.pack("test").unwrap())
        .unwrap()
        .export_json()
        .unwrap();
    let json = String::from_utf8(json).unwrap();
    for word in ["calligraphy", "Calligraphy", "nib", "brush", "pressure"] {
        assert!(!json.contains(word), "{word} is stored");
    }
}

/// Every outline of `path` flattened within 0.002 mm.
fn fine(path: &PathSnapshot) -> Vec<Vec<Point>> {
    path.subpaths()
        .map(|sub| {
            let triples: Vec<(
                Point,
                curvyo_document_core::Vec2,
                curvyo_document_core::Vec2,
            )> = sub
                .anchors
                .iter()
                .map(|a| (a.point, a.handle_in, a.handle_out))
                .collect();
            curvyo_geometry_core::flatten_outline(
                &triples,
                true,
                curvyo_document_core::Tolerance::from_mm(0.002),
            )
        })
        .collect()
}

/// The proper crossings of non-adjacent edges of `polygons` (closed), found through a grid.
fn crossing_count(polygons: &[Vec<Point>]) -> usize {
    let edges: Vec<(usize, usize, Point, Point)> = polygons
        .iter()
        .enumerate()
        .flat_map(|(r, p)| (0..p.len()).map(move |i| (r, i, p[i], p[(i + 1) % p.len()])))
        .collect();
    let mut grid: std::collections::HashMap<(i64, i64), Vec<usize>> =
        std::collections::HashMap::new();
    #[allow(clippy::cast_possible_truncation)]
    let cell = |v: f64| (v / 0.5).floor() as i64;
    for (k, edge) in edges.iter().enumerate() {
        for x in cell(edge.2.x.min(edge.3.x))..=cell(edge.2.x.max(edge.3.x)) {
            for y in cell(edge.2.y.min(edge.3.y))..=cell(edge.2.y.max(edge.3.y)) {
                grid.entry((x, y)).or_default().push(k);
            }
        }
    }
    let side = |o: Point, p: Point, q: Point| (p.x - o.x) * (q.y - o.y) - (p.y - o.y) * (q.x - o.x);
    let mut pairs = std::collections::HashSet::new();
    for members in grid.values() {
        for (k, &i) in members.iter().enumerate() {
            for &j in &members[k + 1..] {
                let ((ra, ia, a0, a1), (rb, ib, b0, b1)) = (edges[i], edges[j]);
                let n = polygons[ra].len();
                let adjacent = ra == rb && ((ia + 1) % n == ib || (ib + 1) % n == ia);
                if !adjacent
                    && side(a0, a1, b0) * side(a0, a1, b1) < 0.0
                    && side(b0, b1, a0) * side(b0, b1, a1) < 0.0
                {
                    pairs.insert((i, j));
                }
            }
        }
    }
    pairs.len()
}

/// Every outline of `path` sampled 40 points per segment by parameter.
fn sampled(path: &PathSnapshot) -> Vec<Vec<Point>> {
    path.subpaths()
        .map(|sub| {
            let a = sub.anchors;
            let mut out = Vec::new();
            for i in 0..a.len() {
                let (from, to) = (&a[i], &a[(i + 1) % a.len()]);
                let p1 = Point::new(
                    from.point.x + from.handle_out.x,
                    from.point.y + from.handle_out.y,
                );
                let p2 = Point::new(to.point.x + to.handle_in.x, to.point.y + to.handle_in.y);
                for k in 0..40 {
                    let t = f64::from(k) / 40.0;
                    let u = 1.0 - t;
                    let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
                    out.push(Point::new(
                        w[0] * from.point.x + w[1] * p1.x + w[2] * p2.x + w[3] * to.point.x,
                        w[0] * from.point.y + w[1] * p1.y + w[2] * p2.y + w[3] * to.point.y,
                    ));
                }
            }
            out
        })
        .collect()
}

type Shape = (&'static str, fn(f64, f64) -> Point);

/// The shapes of the check: this file's and the acceptance tests' (wave 12 mm high every 80 mm,
/// loop of 14.4 mm every 60 mm, zigzag 20 mm high every 15 mm), `f` along a stroke `len` long.
const SHAPES: [Shape; 5] = [
    ("wave", |f, len| {
        Point::new(
            20.0 + len * f,
            80.0 + 8.0 * libm::sin(f * len * std::f64::consts::TAU / 40.0),
        )
    }),
    ("spiral", |f, len| {
        let (t, r) = (f * len / 100.0 * std::f64::consts::TAU, 4.0 + 12.0 * f);
        Point::new(80.0 + r * libm::cos(t), 80.0 + r * libm::sin(t))
    }),
    ("tester wave", |f, len| {
        Point::new(
            20.0 + len * f,
            100.0 + 12.0 * libm::sin(std::f64::consts::TAU * len * f / 80.0),
        )
    }),
    ("tester loop", |f, len| {
        let t = std::f64::consts::TAU * (len / 60.0) * f;
        Point::new(
            20.0 + len * f - 14.4 * libm::sin(t),
            100.0 - 14.4 * libm::cos(t),
        )
    }),
    ("tester zigzag", |f, len| {
        let u = (len * f / 15.0).rem_euclid(2.0);
        Point::new(
            20.0 + len * f,
            90.0 + 20.0 * if u < 1.0 { u } else { 2.0 - u },
        )
    }),
];

/// Criterion 7 at the commit: whatever the brush, nib angle, pressure, shape and length, the
/// committed outline crosses nowhere, flattened within 0.002 mm or sampled 40 points per segment;
/// the strokes written as raw polygons are counted.
#[test]
fn c7_a_committed_outline_never_crosses_itself() {
    use std::f64::consts::TAU;
    let mut failures = Vec::new();
    let (mut strokes, mut polygons_written) = (0, Vec::new());
    for (name, shape) in SHAPES {
        for len in [150.0, 300.0] {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let count = (len * 4.0) as usize;
            let points: Vec<Point> = (0..=count)
                .map(|i| shape(i as f64 / count as f64, len))
                .collect();
            for brush in [Brush::Calligraphy, Brush::Marker] {
                for pressure in [false, true] {
                    let pressures: Vec<f64> = (0..=count)
                        .map(|i| {
                            let f = i as f64 / count as f64;
                            if pressure {
                                0.5 + 0.4 * libm::sin(TAU * 3.0 * f)
                            } else {
                                NONE
                            }
                        })
                        .collect();
                    let angles = if brush == Brush::Marker { 1 } else { 12 };
                    for step in 0..angles {
                        let theta = f64::from(step) * 15.0;
                        let mut session = pencil(brush);
                        session.set_pencil_simulate(false);
                        session.set_pencil_min(Length::from_mm(0.2));
                        session.set_pencil_max(Length::from_mm(2.0));
                        session.set_pencil_curve(PressureCurve::Linear);
                        session.set_pencil_smoothing(Length::from_mm(0.4));
                        assert!(session.set_pencil_nib_angle(theta));
                        let flat = through_with(&session, &points, &pressures);
                        session.pen_samples(&flat);
                        let shapes = paths(&session);
                        assert_eq!(shapes.len(), 1, "{name} {brush:?} {theta}");
                        strokes += 1;
                        let path = &shapes[0];
                        let count = crossing_count(&fine(path)) + crossing_count(&sampled(path));
                        if count > 0 {
                            failures.push(format!(
                                "{name} {len} {brush:?} pressure {pressure} theta {theta}: {count}"
                            ));
                        }
                        let nodes = path.all_anchors().count();
                        if path
                            .all_anchors()
                            .all(|a| a.handle_in.length() == 0.0 && a.handle_out.length() == 0.0)
                        {
                            polygons_written.push(format!(
                                "{name} {len} {brush:?} {pressure} {theta}: {nodes}"
                            ));
                        }
                    }
                }
            }
        }
    }
    println!(
        "C7 {strokes} strokes, {} written as polygons: {polygons_written:?}",
        polygons_written.len()
    );
    assert!(failures.is_empty(), "{failures:#?}");
}
