//! Lines and circular arcs fitted to an open drawn stroke (ADR 0095 amendment H1, criteria 3,
//! 5).
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

use curvyo_document_core::{Angle, Length, Point};

use super::{
    ARC_DEGREES, ARC_MIN_BOW_BANDS, ARC_MONOTONE_SHARE, BAND_FLOOR_MM, Bands, DrawnShape,
    FIT_SHARE, LINE_BAND_SHARE, LINE_LENGTH_SHARE, LINE_MIN_MM, closing, conics, segment_distance,
    snap_index, snapped,
};

/// The straight line from the first tip to the last when every tip lies within its band
/// (criterion 3), put on an axis within the snap about its midpoint.
pub(super) fn line(tips: &[Point], length: f64) -> Option<DrawnShape> {
    let (from, to) = (tips[0], tips[tips.len() - 1]);
    let chord = libm::hypot(to.x - from.x, to.y - from.y);
    if chord < LINE_MIN_MM || length > LINE_LENGTH_SHARE * chord {
        return None;
    }
    let band = (LINE_BAND_SHARE * chord).max(BAND_FLOOR_MM);
    if tips.iter().any(|&p| segment_distance(p, from, to) > band) {
        return None;
    }
    let direction = libm::atan2(to.y - from.y, to.x - from.x);
    if snap_index(direction, 0.0, std::f64::consts::FRAC_PI_2).is_none() {
        return Some(DrawnShape::Line { from, to });
    }
    let turned = snapped(direction, 0.0, std::f64::consts::FRAC_PI_2);
    let middle = Point::new(f64::midpoint(from.x, to.x), f64::midpoint(from.y, to.y));
    let (dx, dy) = (
        chord / 2.0 * libm::cos(turned),
        chord / 2.0 * libm::sin(turned),
    );
    Some(DrawnShape::Line {
        from: Point::new(middle.x - dx, middle.y - dy),
        to: Point::new(middle.x + dx, middle.y + dy),
    })
}

/// The circular arc through `tips` (criterion 5): every tip within the band of criterion 4 of
/// the least-squares circle, their angles about its centre going one way, the sweep within
/// [`ARC_DEGREES`].
pub(super) fn arc(tips: &[Point]) -> Option<DrawnShape> {
    if tips.len() < 3 {
        return None;
    }
    let (centre, radius) = conics::circle_fit(tips)?;
    let (w, h) = closing::extent(tips);
    let bands = Bands::of(w.max(h), FIT_SHARE);
    if !bands.hold(tips, |p| {
        (libm::hypot(p.x - centre.x, p.y - centre.y) - radius).abs()
    }) {
        return None;
    }
    let angle = |p: &Point| libm::atan2(p.y - centre.y, p.x - centre.x);
    let (mut total, mut travel) = (0.0, 0.0);
    for pair in tips.windows(2) {
        let d = angle(&pair[1]) - angle(&pair[0]);
        let d = libm::atan2(libm::sin(d), libm::cos(d));
        total += d;
        travel += d.abs();
    }
    let sweep = f64::abs(total);
    if travel > ARC_MONOTONE_SHARE * sweep
        || !((ARC_DEGREES.0 * (core::f64::consts::PI / 180.0))
            ..=ARC_DEGREES.1 * (core::f64::consts::PI / 180.0))
            .contains(&sweep)
    {
        return None;
    }
    // A bow no deeper than twice a line's band is a rough line, not an arc.
    let (first, last) = (tips[0], tips[tips.len() - 1]);
    let chord = libm::hypot(last.x - first.x, last.y - first.y);
    let bow = radius * (1.0 - libm::cos(sweep / 2.0));
    if bow < ARC_MIN_BOW_BANDS * (LINE_BAND_SHARE * chord).max(BAND_FLOOR_MM) {
        return None;
    }
    let start = if total > 0.0 {
        angle(&tips[0])
    } else {
        angle(&tips[tips.len() - 1])
    };
    Some(DrawnShape::Arc {
        centre,
        radius: Length::from_mm(radius),
        start: Angle::from_radians(start.rem_euclid(std::f64::consts::TAU)),
        sweep: Angle::from_radians(sweep),
    })
}
