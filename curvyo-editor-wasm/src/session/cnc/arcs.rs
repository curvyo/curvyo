//! The chords a CNC job's arcs run along (`specs/0161-cnc-output` criteria 89 and 90, `adrs.md`
//! CN35): GRBL's own segmentation, so the Toolpath view draws and times what the machine runs.

use curvyo_cnc_core::{Move, WorkPoint};
use curvyo_connector_core::virtual_grbl::arc_segments;

/// GRBL's default arc tolerance `$12` in mm, the chords the Toolpath view draws.
pub(super) const ARC_TOLERANCE_MM: f64 = 0.002;

/// The points `m` runs through from `from` with its arc cut into chords within `tolerance`; a
/// straight move is its end alone.
pub(super) fn chords(from: WorkPoint, m: &Move, tolerance: f64) -> Vec<WorkPoint> {
    let Some(arc) = m.arc else {
        return vec![m.to];
    };
    let offset = [arc.centre.x() - from.x(), arc.centre.y() - from.y()];
    let radius = libm::hypot(offset[0], offset[1]);
    let start = [from.x(), from.y(), from.z()];
    let target = [m.to.x(), m.to.y(), m.to.z()];
    arc_segments(start, target, offset, radius, arc.clockwise, tolerance)
        .into_iter()
        .map(|p| WorkPoint::mm(p[0], p[1], p[2]))
        .collect()
}

/// The point the fraction `f` along `m` from `from`, along its chords for an arc.
pub(super) fn point_along(from: WorkPoint, m: &Move, f: f64) -> WorkPoint {
    let lerp = |a: WorkPoint, b: WorkPoint, f: f64| {
        WorkPoint::mm(
            a.x() + (b.x() - a.x()) * f,
            a.y() + (b.y() - a.y()) * f,
            a.z() + (b.z() - a.z()) * f,
        )
    };
    if m.arc.is_none() {
        return lerp(from, m.to, f);
    }
    let points = chords(from, m, ARC_TOLERANCE_MM);
    let total = m.length_from(from);
    let mut left = f * total;
    let mut at = from;
    for p in points {
        let d = at.distance(p);
        if d >= left && d > 0.0 {
            return lerp(at, p, left / d);
        }
        left -= d;
        at = p;
    }
    m.to
}

#[cfg(test)]
mod tests {
    use super::*;
    use curvyo_cnc_core::{ArcTo, MoveKind};

    #[test]
    fn a_half_circle_is_drawn_on_its_circle_and_ends_at_its_end() {
        let m = Move {
            kind: MoveKind::Cut,
            to: WorkPoint::mm(-10.0, 0.0, -1.0),
            feed: None,
            operation: 0,
            pass: 1,
            arc: Some(ArcTo {
                centre: WorkPoint::mm(0.0, 0.0, -1.0),
                clockwise: false,
            }),
        };
        let from = WorkPoint::mm(10.0, 0.0, -1.0);
        let points = chords(from, &m, ARC_TOLERANCE_MM);
        assert!(points.len() > 50);
        assert_eq!(*points.last().unwrap(), m.to);
        assert!(
            points
                .iter()
                .all(|p| (libm::hypot(p.x(), p.y()) - 10.0).abs() < 1e-4 && p.y() >= -1e-9)
        );
        let half = point_along(from, &m, 0.5);
        assert!(
            half.x().abs() < 0.01 && (half.y() - 10.0).abs() < 0.01,
            "{half:?}"
        );
    }
}
