//! The points of a Drill (`specs/0161-cnc-output` criteria 37 and 38, `adrs.md` CN14, CN16): each
//! item drilled once at the centre of its bounding box, the items larger than the drill counted,
//! and the peck moves as plain rapids and plunges.

use curvyo_document_core::Point;

use crate::profile_toolpath::{FLATTEN_TOLERANCE_MM, ItemLoops, ItemOutline, polyline};

/// How far above Z 0 a peck retracts, mm (CN16): the retract plane the writer's canned cycle
/// names, so the crate's constant is the one definition.
pub use machine_formats_core::gcode::{PECK_CLEAR_MM, PECK_REENTRY_MM};
/// How much wider than the drill a closed item may be before the warn check counts it, mm.
pub const LARGER_TOLERANCE_MM: f64 = 0.01;

/// Where a Drill drills one item.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrillPoint {
    /// The centre of the item's bounding box, page mm.
    pub at: Point,
    /// The item is closed and wider than the drill both ways: drilled at its centre only
    /// (criterion 37's warn check).
    pub larger: bool,
}

/// The drill point of `outlines` with a drill of `diameter_mm`: every item is drilled, open
/// paths and other shapes included ("permit over refuse"); an item with no point is Open path.
#[must_use]
pub fn drill_point(outlines: &[ItemOutline], diameter_mm: f64) -> ItemLoops {
    let (mut min, mut max) = (
        Point::new(f64::INFINITY, f64::INFINITY),
        Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
    );
    for o in outlines {
        for p in polyline(&o.anchors, o.closed, FLATTEN_TOLERANCE_MM) {
            min = Point::new(min.x.min(p.x), min.y.min(p.y));
            max = Point::new(max.x.max(p.x), max.y.max(p.y));
        }
    }
    if !(min.x.is_finite() && max.x.is_finite()) {
        return ItemLoops::OpenPath;
    }
    let closed = outlines.iter().all(|o| o.closed);
    let smaller_side = (max.x - min.x).min(max.y - min.y);
    ItemLoops::Point(DrillPoint {
        at: Point::new(f64::midpoint(min.x, max.x), f64::midpoint(min.y, max.y)),
        larger: closed && smaller_side > diameter_mm + LARGER_TOLERANCE_MM,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use curvyo_document_core::Vec2;

    fn circle(cx: f64, cy: f64, r: f64) -> ItemOutline {
        let k = 0.552_284_749_830_793_4 * r;
        ItemOutline {
            anchors: vec![
                (
                    Point::new(cx + r, cy),
                    Vec2::new(0.0, -k),
                    Vec2::new(0.0, k),
                ),
                (
                    Point::new(cx, cy + r),
                    Vec2::new(k, 0.0),
                    Vec2::new(-k, 0.0),
                ),
                (
                    Point::new(cx - r, cy),
                    Vec2::new(0.0, k),
                    Vec2::new(0.0, -k),
                ),
                (
                    Point::new(cx, cy - r),
                    Vec2::new(-k, 0.0),
                    Vec2::new(k, 0.0),
                ),
            ],
            closed: true,
        }
    }

    #[test]
    fn c37_a_circle_is_drilled_at_its_centre_and_a_larger_one_is_counted() {
        let ItemLoops::Point(p) = drill_point(&[circle(20.0, 30.0, 2.5)], 5.0) else {
            panic!()
        };
        assert!(p.at.vector_to(Point::new(20.0, 30.0)).length() < 0.01);
        assert!(!p.larger);
        let ItemLoops::Point(p) = drill_point(&[circle(20.0, 30.0, 4.0)], 5.0) else {
            panic!()
        };
        assert!(p.larger);
    }
}
