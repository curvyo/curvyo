//! Outline brushes in a shared project and across the pen window's link (`specs/0158-pen-display`
//! slice 4 criteria 13, 21, 26): two sessions and a byte shuttle, the in-process relay.
#![allow(clippy::assert_is_empty)]

use curvyo_document_core::{Direction, Length, Point};
use curvyo_ui_core::{Brush, DrawProfile, WidthPreset};

use super::sync_test_support::shared_pair;
use super::window_link_tests::Pair;
use super::{Session, Tool};

/// One Pencil stroke of 120 samples along x from `from`, pressure rising 0.1 to 0.9 (NaN for
/// none), then a hover.
fn stroke(session: &mut Session, from: Point, pressure: bool) {
    session.set_tool(Tool::Pencil);
    let origin = session.screen_to_document(0.0, 0.0);
    let unit = session.screen_to_document(1.0, 0.0);
    let px = 1.0 / (unit.x - origin.x);
    let record = |at: Point, p: f64, phase: f64, time: f64| {
        vec![
            (at.x - origin.x) * px,
            (at.y - origin.y) * px,
            p,
            f64::NAN,
            f64::NAN,
            0.0,
            phase,
            0.0,
            time,
        ]
    };
    let mut flat = Vec::new();
    for i in 0..120 {
        let t = f64::from(i) / 119.0;
        let p = if pressure { 0.1 + 0.8 * t } else { f64::NAN };
        flat.extend(record(
            Point::new(from.x + 60.0 * t, from.y),
            p,
            1.0,
            f64::from(i) * 4.0,
        ));
    }
    flat.extend(record(Point::new(from.x + 60.0, from.y), 0.0, 0.0, 600.0));
    let _ = session.draw_list();
    session.pen_samples(&flat);
}

/// Criterion 13: in a shared project an outline stroke with pressure is written as it is, as one
/// filled shape, with no notice; it carries no width points.
#[test]
fn c13_a_shared_outline_stroke_keeps_its_pressure_shape_without_a_notice() {
    let (mut net, a, _) = shared_pair();
    let session = net.s(a);
    session.set_pencil_brush(Brush::Marker);
    let before = session.document.object_ids().len();
    stroke(session, Point::new(20.0, 80.0), true);
    let ids = session.document.object_ids();
    assert_eq!(ids.len(), before + 1);
    let shape = session.document.path(ids[ids.len() - 1]).unwrap();
    assert!(shape.closed && shape.style.fill.enabled && shape.width_points.is_empty());
    // Not reduced to a uniform stroke: the outline is narrower at the start than at the end.
    let ys = |x: f64| {
        let near: Vec<f64> = shape
            .anchors
            .iter()
            .filter(|a| (a.point.x - x).abs() < 3.0)
            .map(|a| a.point.y)
            .collect();
        near.iter().copied().fold(f64::MIN, f64::max)
            - near.iter().copied().fold(f64::MAX, f64::min)
    };
    assert!(ys(25.0) < ys(75.0), "{} {}", ys(25.0), ys(75.0));
    assert_eq!(session.take_unsupported_width_notice(), "");
}

/// Criterion 26: in a shared project a Taper preset is a uniform stroke at Max with the notice
/// once; Uniform shows none.
#[test]
fn c26_a_shared_taper_is_uniform_at_max_with_the_notice_once() {
    let (mut net, a, _) = shared_pair();
    let session = net.s(a);
    session.set_pencil_profile(DrawProfile::Preset(WidthPreset::Uniform));
    stroke(session, Point::new(20.0, 60.0), false);
    assert_eq!(
        session.take_unsupported_width_notice(),
        "",
        "Uniform says nothing"
    );
    session.set_pencil_profile(DrawProfile::Preset(WidthPreset::TaperBoth));
    stroke(session, Point::new(20.0, 80.0), false);
    let ids = session.document.object_ids();
    let path = session.document.path(ids[ids.len() - 1]).unwrap();
    assert!(path.width_points.is_empty());
    assert!((path.style.stroke.width.as_mm() - 2.0).abs() < 1e-9, "Max");
    assert_eq!(
        session.history_target_name(Direction::Undo).as_deref(),
        Some("Pencil stroke")
    );
    assert_eq!(
        session.take_unsupported_width_notice(),
        super::pencil::SHARED_PROFILE_NOTICE
    );
    stroke(session, Point::new(20.0, 100.0), false);
    assert_eq!(
        session.take_unsupported_width_notice(),
        "",
        "once per session"
    );
}

/// Criteria 13 and 21: a Blob merge drawn in the pen window arrives in the main window as one
/// ordinary step, the two documents end equal, and Undo in the pen window removes it in both.
#[test]
fn c13_c21_a_blob_merge_travels_as_one_step_and_undoes_in_both_windows() {
    let mut pair = Pair::open(Session::new(1));
    pair.pen.set_pencil_brush(Brush::Marker);
    pair.pen.set_pencil_blob(true);
    pair.pen.set_pencil_max(Length::from_mm(4.0));
    stroke(&mut pair.pen, Point::new(20.0, 50.0), false);
    pair.arrive();
    assert!(pair.equal());
    let first = pair.main.document.object_ids();
    assert_eq!(first.len(), 1);
    // A second stroke over the first merges with it.
    stroke(&mut pair.pen, Point::new(30.0, 51.0), false);
    pair.arrive();
    assert!(pair.equal());
    let merged = pair.main.document.object_ids();
    assert_eq!(merged.len(), 1);
    assert_ne!(merged, first, "a new id");
    pair.pen.undo();
    pair.arrive();
    assert!(pair.equal());
    assert_eq!(
        pair.main.document.object_ids(),
        first,
        "the first shape is back in both"
    );
}
