//! Draw-time width presets at session level (`specs/0158-pen-display` slice 4 part 4c, criteria 23 to
//! 27): strokes fed as flat `PenSample` records.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_precision_loss,
    clippy::float_cmp,
    clippy::assert_is_empty,
    missing_docs
)]

use curvyo_document_core::{
    AnchorId, Direction, Document, NewAnchor, NodeId, PathSnapshot, Point, pack, unpack,
};
use curvyo_editor_wasm::{Session, Tool};
use curvyo_ui_core::{Brush, DrawProfile, WidthPreset};

const TIP: f64 = 0.0;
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

#[test]
fn c23_the_profile_is_pressure_by_default_and_ignored_by_outline_brushes() {
    let mut session = pencil(Brush::Round);
    assert_eq!(session.pencil_profile(), DrawProfile::Pressure);
    session.set_pencil_profile(DrawProfile::Preset(WidthPreset::TaperBoth));
    session.set_pencil_brush(Brush::Marker);
    session.pen_samples(&through(&session, &wave(200, 60.0)));
    let shape = &paths(&session)[0];
    assert!(
        shape.closed && shape.width_points.is_empty(),
        "a Marker shape, no taper"
    );
    assert_eq!(undo_name(&mut session).as_deref(), Some("Marker stroke"));
}

#[test]
fn c24_c27_a_taper_is_the_style_panels_ramps_at_max_and_survives_a_reopen() {
    for preset in [
        WidthPreset::TaperBoth,
        WidthPreset::TaperStart,
        WidthPreset::TaperEnd,
    ] {
        let mut session = pencil(Brush::Round);
        session.set_pencil_profile(DrawProfile::Preset(preset));
        // A 100 mm mouse stroke, with pressure to show it is ignored.
        let points = line(Point::new(20.0, 50.0), Point::new(120.0, 50.0), 400);
        let pressures: Vec<f64> = (0..points.len()).map(|i| 0.1 + 0.002 * i as f64).collect();
        session.pen_samples(&through_with(&session, &points, &pressures));
        let path = &paths(&session)[0];
        assert!((path.style.stroke.width.as_mm() - 2.0).abs() < 1e-9, "Max");
        let mut got: Vec<(f64, f64)> = path
            .width_points
            .iter()
            .map(|w| (w.position, w.multiplier))
            .collect();
        got.sort_by(|a, b| a.0.total_cmp(&b.0));
        let expected = preset.points();
        assert_eq!(got.len(), expected.len(), "{preset:?}");
        for (g, e) in got.iter().zip(expected) {
            assert!(
                (g.0 - e.0).abs() < 1e-9 && ((g.1 - e.1) * 2.0).abs() <= 0.01,
                "{preset:?}"
            );
        }
        assert_eq!(
            WidthPreset::matching(&got),
            Some(preset),
            "the Style panel's button"
        );
        assert_eq!(undo_name(&mut session).as_deref(), Some("Pencil stroke"));
        // Save and reopen: the same centre line and profile.
        let reopened = Session::open(9, &session.pack("test").unwrap()).unwrap();
        let again = &paths(&reopened)[0];
        assert_eq!(again.anchors, path.anchors);
        assert_eq!(again.width_points, path.width_points);
    }
}

#[test]
fn c24_uniform_is_a_stroke_at_max_without_a_profile() {
    let mut session = pencil(Brush::Round);
    session.set_pencil_profile(DrawProfile::Preset(WidthPreset::Uniform));
    let points = line(Point::new(20.0, 50.0), Point::new(120.0, 50.0), 300);
    let pressures = vec![0.7; points.len()];
    session.pen_samples(&through_with(&session, &points, &pressures));
    let path = &paths(&session)[0];
    assert!(path.width_points.is_empty());
    assert!((path.style.stroke.width.as_mm() - 2.0).abs() < 1e-9);
}

#[test]
fn c25_a_preset_continue_holds_the_junctions_width() {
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
    session.set_pencil_profile(DrawProfile::Preset(WidthPreset::TaperBoth));
    session.pen_samples(&through(&session, &[Point::new(50.0, 100.2)]));
    session.pen_samples(&through(
        &session,
        &line(Point::new(60.3, 100.0), Point::new(100.0, 100.0), 200),
    ));
    assert_eq!(undo_name(&mut session).as_deref(), Some("Continue stroke"));
    let path = paths(&session).into_iter().find(|p| p.id == id).unwrap();
    assert!(path.width_points.is_empty(), "no taper on a continue");
}
