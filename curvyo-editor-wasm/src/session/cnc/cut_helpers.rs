//! The extra shapes the Operations view draws over a CNC item's cut: a Pocket's offset outline, a
//! plunge disc, a Profile's tab bars (`specs/0161-cnc-output` criteria 24 to 29).

use curvyo_cnc_core::{BAND_TOLERANCE_MM, ItemOutline, pocket_area};
use curvyo_document_core::{Point, Vec2};

/// The flattened outline of `outlines` offset by `offset` mm (criterion 149).
pub(super) fn offset_rings(outlines: &[ItemOutline], offset: f64) -> Vec<Vec<Point>> {
    let tolerance = curvyo_document_core::Tolerance::from_mm(curvyo_cnc_core::FLATTEN_TOLERANCE_MM);
    pocket_area(outlines, offset)
        .unwrap_or_default()
        .iter()
        .map(|o| curvyo_geometry_core::flatten_outline(&o.anchors, true, tolerance))
        .collect()
}

/// A disc of radius `r` about `at` as a polygon within [`BAND_TOLERANCE_MM`] of the circle.
pub(super) fn disc(at: Point, r: f64) -> Vec<Point> {
    let step = 2.0 * libm::acos(1.0 - (BAND_TOLERANCE_MM / r).min(1.0));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    // invariant: at least 8 and at most a few thousand sides for a diameter of at most 25 mm
    let n = (std::f64::consts::TAU / step.max(1e-3)).ceil().max(8.0) as u32;
    (0..n)
        .map(|k| {
            let a = f64::from(k) * std::f64::consts::TAU / f64::from(n);
            Point::new(at.x + r * libm::cos(a), at.y + r * libm::sin(a))
        })
        .collect()
}

/// The bars across the tabs of `l` (UX 19.2): each lift's middle, the path's direction there
/// and the band's `width`.
pub(super) fn tab_bars(l: &curvyo_cnc_core::ToolLoop, width: f64) -> Vec<(Point, Vec2, f64)> {
    let path = curvyo_geometry_core::MeasuredPolyline::new(
        l.points
            .iter()
            .copied()
            .map(curvyo_geometry_core::PointUm::of_mm)
            .collect(),
        l.closed,
    );
    l.lifts
        .iter()
        .map(|lift| {
            let (arc, _) = path.nearest((lift.centre.x * 1_000.0, lift.centre.y * 1_000.0));
            let (dx, dy) = path.tangent_at(arc);
            (lift.centre, Vec2::new(dx, dy), width)
        })
        .collect()
}
