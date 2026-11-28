//! The cut-area check of a plotter page (`specs/0159-cutting-plotter` criterion 6, `adrs.md`
//! PL9): which items lie outside the page, which is the machine's work area.

use curvyo_document_core::Point;

/// An axis-aligned rectangle in page mm, Y down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    /// Left edge.
    pub x: f64,
    /// Top edge.
    pub y: f64,
    /// Width.
    pub w: f64,
    /// Height.
    pub h: f64,
}

impl Rect {
    /// The rectangle from `(x, y)` of size `w` x `h`.
    #[must_use]
    pub const fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }

    /// Whether the box from `min` to `max` lies inside, edges included, within `tolerance_mm`.
    #[must_use]
    pub fn holds(self, min: Point, max: Point, tolerance_mm: f64) -> bool {
        min.x >= self.x - tolerance_mm
            && min.y >= self.y - tolerance_mm
            && max.x <= self.x + self.w + tolerance_mm
            && max.y <= self.y + self.h + tolerance_mm
    }
}

/// The tolerance of the check: an item may touch the edge (µm rounding of the job).
pub const CUT_AREA_TOLERANCE_MM: f64 = 0.001;

/// The indices of the items whose bounds (`min`, `max` in page mm) do not lie wholly inside
/// `area`; an item partly outside counts as outside.
#[must_use]
pub fn outside_cut_area(bounds: &[(Point, Point)], area: Rect) -> Vec<usize> {
    bounds
        .iter()
        .enumerate()
        .filter(|(_, (min, max))| !area.holds(*min, *max, CUT_AREA_TOLERANCE_MM))
        .map(|(index, _)| index)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_square_one_mm_past_the_edge_is_outside() {
        let area = Rect::new(0.0, 0.0, 292.1, 292.1);
        let inside = (Point::new(10.0, 10.0), Point::new(20.0, 20.0));
        let edge = 292.1;
        let past = (Point::new(edge - 9.0, 10.0), Point::new(edge + 1.0, 20.0));
        let touching = (Point::new(edge - 10.0, 10.0), Point::new(edge, 20.0));
        assert_eq!(outside_cut_area(&[inside, past, touching], area), [1]);
    }
}
