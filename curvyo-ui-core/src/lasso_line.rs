//! The freehand line a lasso records from its press: stored once past the
//! dead zone and far enough from the last stored point.

use curvyo_document_core::Point;

use crate::transform_drag::DragOrigin;

/// How many points the lasso keeps per dead-zone width: a new point is
/// stored when it is a third of the dead zone (1 px) from the last one.
const LASSO_POINTS_PER_DEAD_ZONE: f64 = 3.0;

/// The line so far, in document space, from the press point.
#[derive(Debug, Clone)]
pub(crate) struct LassoLine {
    /// The press and the dead zone.
    pub(crate) origin: DragOrigin,
    points: Vec<Point>,
}

impl LassoLine {
    /// A line holding only the press point.
    pub(crate) fn new(origin: DragOrigin) -> Self {
        Self {
            origin,
            points: vec![origin.down_at],
        }
    }

    /// Records the pointer: stored once past the dead zone and far enough
    /// from the last stored point.
    pub(crate) fn note(&mut self, point: Point) {
        self.origin.note(point);
        if !self.origin.is_active_at(point) {
            return;
        }
        let spacing = self.origin.dead_zone_mm() / LASSO_POINTS_PER_DEAD_ZONE;
        let far_enough = self
            .points
            .last()
            .is_none_or(|last| last.vector_to(point).length() > spacing);
        if far_enough {
            self.points.push(point);
        }
    }

    /// The line with the pointer at `pointer` as its live end.
    pub(crate) fn line_to(&self, pointer: Point) -> Vec<Point> {
        let mut line = self.points.clone();
        line.push(pointer);
        line
    }
}
