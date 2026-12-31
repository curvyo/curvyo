//! Tests of the live fit (`specs/0158-pen-display` slice 3 criteria 8 to 10).

use kurbo::{BezPath, ParamCurve, ParamCurveNearest};

use super::*;
use crate::PathMeasure;
use crate::stroke_fit::fit_stroke;
use crate::stroke_fit::tests::s_curve;

fn path_of(anchors: &[OutlineTriple]) -> BezPath {
    let mut path = BezPath::new();
    path.move_to(Point::new(anchors[0].0.x, anchors[0].0.y));
    for pair in anchors.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        path.curve_to(
            Point::new(a.0.x + a.2.x, a.0.y + a.2.y),
            Point::new(b.0.x + b.1.x, b.0.y + b.1.y),
            Point::new(b.0.x, b.0.y),
        );
    }
    path
}

/// The preview's curve and its widths every 0.25 mm: `(point, arc, width)`.
fn preview(live: &LiveFit) -> (BezPath, Vec<(Point, f64, Option<f64>)>) {
    let mut path = BezPath::new();
    let mut along = Vec::new();
    let mut offset = 0.0;
    for chunk in live.chunks() {
        let p = path_of(chunk.anchors);
        if path.elements().is_empty() {
            path.move_to(p.elements()[0].end_point().unwrap());
        }
        for e in p.elements().iter().skip(1) {
            path.push(*e);
        }
        let samples = chunk.samples(Length::from_mm(0.25));
        let mut last = samples[0].0;
        for (point, width) in samples {
            offset += libm::hypot(point.x - last.x, point.y - last.y);
            last = point;
            along.push((Point::new(point.x, point.y), offset, width));
        }
    }
    (path, along)
}

fn distance(path: &BezPath, p: Point) -> f64 {
    path.segments()
        .map(|s| s.nearest(p, 1e-9).distance_sq)
        .fold(f64::INFINITY, f64::min)
        .sqrt()
}

fn node_count(live: &LiveFit) -> usize {
    let chunks = live.chunks();
    chunks.iter().map(|c| c.anchors.len()).sum::<usize>() + 1 - chunks.len()
}

fn fed(samples: &[StrokeSample], accuracy: f64, batch: usize) -> LiveFit {
    let mut live = LiveFit::new(Length::from_mm(accuracy), Some(Length::from_mm(0.09)));
    for end in (batch..samples.len() + batch).step_by(batch) {
        let end = end.min(samples.len());
        live.extend(&samples[..end], end.saturating_sub(3));
        live.refresh();
    }
    live
}

#[test]
fn forced_end_tangents_are_kept_by_the_fitter() {
    let points: Vec<Point> = (0..=60)
        .map(|i| {
            let a = f64::from(i) / 60.0 * 1.2;
            Point::new(20.0 * libm::cos(a), 20.0 * libm::sin(a))
        })
        .collect();
    let start = kurbo::Vec2::new(0.05, 1.0);
    let end = kurbo::Vec2::new(-0.95, 0.35);
    let path = crate::cubic_fit::fit_piece_between(&points, 0.4, Some(start), Some(end));
    let segments: Vec<_> = path.segments().collect();
    let first = segments[0].to_cubic();
    let last = segments[segments.len() - 1].to_cubic();
    let (a, b) = (first.p1 - first.p0, last.p3 - last.p2);
    assert!(
        a.cross(start).abs() < 1e-6 * a.hypot() * start.hypot(),
        "{a:?}"
    );
    assert!(a.dot(start) > 0.0);
    assert!(b.cross(end).abs() < 1e-6 * b.hypot() * end.hypot(), "{b:?}");
    assert!(b.dot(end) > 0.0);
}

#[test]
fn batch_splits_never_change_the_stroke() {
    let samples = s_curve(2000, 300.0, 0.05, (0.2, 2.0));
    let whole = fed(&samples, 0.4, samples.len());
    let reference = whole.finish(None).unwrap();
    for batch in [1, 7, 64] {
        let live = fed(&samples, 0.4, batch);
        let fitted = live.finish(None).unwrap();
        assert_eq!(fitted.anchors, reference.anchors, "batch {batch}");
        assert_eq!(
            fitted
                .profile
                .as_ref()
                .map(|p| p.positions().collect::<Vec<_>>()),
            reference
                .profile
                .as_ref()
                .map(|p| p.positions().collect::<Vec<_>>())
        );
        assert_eq!(live.final_count(), whole.final_count());
    }
}

#[test]
fn criterion_8_every_preview_keeps_the_accuracy_and_the_node_density() {
    let samples = s_curve(2000, 300.0, 0.05, (0.2, 2.0));
    for accuracy in [0.0, 0.4, 1.0] {
        let mut live = LiveFit::new(Length::from_mm(accuracy), None);
        for end in (64..=samples.len()).step_by(64) {
            live.extend(&samples[..end], end - 3);
            live.refresh();
            let (path, along) = preview(&live);
            let worst = samples[..end]
                .iter()
                .map(|s| distance(&path, Point::new(s.point.x, s.point.y)))
                .fold(0.0, f64::max);
            let bound = accuracy.max(MIN_ACCURACY_MM) + 1e-9;
            assert!(worst <= bound, "{worst} at {end} samples, {accuracy} mm");
            let length = along.last().unwrap().1;
            let nodes = node_count(&live);
            #[allow(clippy::cast_precision_loss)]
            let density = (nodes - 1) as f64 / length.max(3.0);
            assert!(
                accuracy == 0.0 || density <= 1.0 / 3.0,
                "{nodes} nodes on {length} mm at {accuracy} mm"
            );
        }
    }
}

#[test]
fn criterion_8_a_higher_smoothing_never_gives_the_preview_more_nodes() {
    let every = if cfg!(debug_assertions) { 5 } else { 1 };
    for samples in [
        s_curve(500, 50.0, 0.05, (1.0, 1.0)),
        s_curve(400, 40.0, 0.15, (1.0, 1.0)),
    ] {
        let mut last = usize::MAX;
        for step in (0..=100).step_by(every) {
            let accuracy = f64::from(step) / 100.0;
            let live = fed(&samples, accuracy, 64);
            let nodes = node_count(&live);
            assert!(nodes <= last, "{nodes} nodes at {accuracy} mm after {last}");
            last = nodes;
        }
    }
}

/// Criterion 10 at `accuracy` with batches of `batch` samples.
fn frozen_prefix(accuracy: f64, batch: usize) {
    let samples = s_curve(2000, 300.0, 0.05, (0.2, 2.0));
    let spread = 2.0 - 0.2;
    let mut live = LiveFit::new(
        Length::from_mm(accuracy),
        Some(Length::from_mm(0.05 * spread)),
    );
    let mut before: Option<Vec<(Point, f64, Option<f64>)>> = None;
    for end in (batch..=samples.len()).step_by(batch) {
        live.extend(&samples[..end], end - 3);
        live.refresh();
        let (path, along) = preview(&live);
        let total = along.last().unwrap().1;
        if let Some(old) = before {
            for &(point, arc, width) in &old {
                if arc >= total - 12.0 {
                    break;
                }
                let moved = distance(&path, point);
                assert!(moved <= 0.05, "moved {moved} at {arc} of {total} mm");
                let now = along
                    .iter()
                    .min_by(|a, b| (a.0 - point).hypot().total_cmp(&(b.0 - point).hypot()))
                    .unwrap();
                let change = (now.2.unwrap() - width.unwrap()).abs();
                assert!(change <= 0.01 * spread + 0.01, "width {change} at {arc} mm");
            }
        }
        before = Some(along);
    }
}

#[test]
fn criterion_10_only_the_last_12_mm_move() {
    frozen_prefix(0.4, 8);
}

#[test]
fn criterion_10_only_the_last_12_mm_move_at_smoothing_100() {
    frozen_prefix(1.0, 8);
}

#[test]
fn criterion_9_the_release_lies_on_the_last_preview() {
    let samples = s_curve(2000, 300.0, 0.05, (0.2, 2.0));
    let spread = 1.8;
    let mut live = LiveFit::new(Length::from_mm(0.4), Some(Length::from_mm(0.05 * spread)));
    live.extend(&samples, 0);
    live.refresh();
    let (_, along) = preview(&live);
    let fitted = live.finish(None).unwrap();
    let released = path_of(&fitted.anchors);
    let measure = PathMeasure::new(&fitted.anchors, false);
    let total = measure.length().as_mm();
    let profile = fitted.profile.unwrap();
    for &(point, _, width) in &along {
        assert!(
            distance(&released, point) <= 0.1,
            "{point:?} {}",
            distance(&released, point)
        );
        let at = measure.nearest(DocPoint::new(point.x, point.y)).as_mm() / total;
        let w = profile.sample(at).unwrap() * fitted.width.as_mm();
        assert!(
            (w - width.unwrap()).abs() <= 0.05 * spread + 0.01,
            "{w} vs {width:?}"
        );
    }
    // A straight stroke stays one segment through the chunks.
    let straight: Vec<StrokeSample> = (0..=400)
        .map(|i| StrokeSample {
            point: DocPoint::new(10.0 + f64::from(i) * 0.25, 30.0),
            width: Length::from_mm(1.0),
        })
        .collect();
    let fitted = fit_stroke(&straight, Length::from_mm(0.4), None).unwrap();
    assert_eq!(fitted.anchors.len(), 2);
    let _ = released.segments().next().unwrap().eval(0.5);
}

#[test]
fn a_catch_up_ends_the_stroke_on_the_pen_and_a_pin_starts_it_on_the_node() {
    let samples = s_curve(300, 40.0, 0.0, (1.0, 1.0));
    let mut live = LiveFit::new(Length::from_mm(0.4), None);
    live.extend(&samples[..1], 0);
    live.pin_start(StartPin {
        point: DocPoint::new(20.0, 59.0),
        tangent: Some(DocVec::new(1.0, 0.0)),
    });
    live.extend(&samples, 0);
    let pen = StrokeSample {
        point: DocPoint::new(70.0, 70.0),
        width: Length::from_mm(1.0),
    };
    let fitted = live.finish(Some(pen)).unwrap();
    let first = fitted.anchors[0];
    let last = fitted.anchors[fitted.anchors.len() - 1];
    assert_eq!(first.0, DocPoint::new(20.0, 59.0));
    assert!(first.2.y.abs() < 1e-9 && first.2.x > 0.0, "{:?}", first.2);
    assert_eq!(last.0, pen.point);
    // The catch-up is a straight stretch: zero handles at the pen's end.
    assert_eq!(last.1, DocVec::ZERO);
}
