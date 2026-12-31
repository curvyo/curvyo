//! The nine reference points of the typed move
//! (`specs/0047-transform-polish/` Part C, criteria 37 to 40, 43 and 50): the four corners,
//! the four edge midpoints and the centre of the true bounding box, the screen-pixel rule
//! that decides which of their marks a press is on, and when the marks are shown. The
//! choice of a point is view state of the open move chip: nothing here is stored.
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

use curvyo_document_core::{Point, ViewTransform};

pub use curvyo_document_core::BoxAnchor as ReferencePoint;

/// The marks are drawn and clickable from a shorter side of this many screen pixels
/// (criterion 39); below it the Reference control is the way.
pub const MARKS_MIN_SIDE_PX: f64 = 32.0;
/// The radius of a mark's hit target, screen pixels (criterion 40).
const HIT_RADIUS_PX: f64 = 12.0;
/// The same for a touch or a pen.
const TOUCH_HIT_RADIUS_PX: f64 = 22.0;
/// The hit radius never exceeds this fraction of the shorter side, so that the nine
/// targets, which lie `s / 2` apart, never overlap.
const HIT_RADIUS_SIDE_FRACTION: f64 = 0.24;

/// The shorter side of `bounds` on a screen that shows `px_per_mm` pixels to a millimetre.
#[must_use]
pub fn shorter_side_px(bounds: (Point, Point), px_per_mm: f64) -> f64 {
    let (min, max) = bounds;
    (max.x - min.x).min(max.y - min.y) * px_per_mm
}

/// Whether the marks are shown for a box whose shorter side is `side_px` screen pixels.
#[must_use]
pub fn marks_are_shown(side_px: f64) -> bool {
    side_px >= MARKS_MIN_SIDE_PX
}

/// The hit radius of a mark of a box with shorter side `side_px`, in screen pixels:
/// `min(12, 0.24 s)`, or `min(22, 0.24 s)` for a touch.
#[must_use]
pub fn mark_hit_radius_px(side_px: f64, touch: bool) -> f64 {
    let base = if touch {
        TOUCH_HIT_RADIUS_PX
    } else {
        HIT_RADIUS_PX
    };
    base.min(HIT_RADIUS_SIDE_FRACTION * side_px)
}

/// The marks of the box `bounds` that are drawn and clickable: none unless the shorter side
/// is at least [`MARKS_MIN_SIDE_PX`], and only those inside the viewport, a screen
/// `viewport_px` wide and high; a mark outside it is not pulled in (criterion 39). `view` maps
/// document points to screen pixels.
#[must_use]
pub fn visible_marks(
    bounds: (Point, Point),
    view: ViewTransform,
    viewport_px: (f64, f64),
) -> Vec<ReferencePoint> {
    if !marks_are_shown(shorter_side_px(bounds, view.scale())) {
        return Vec::new();
    }
    ReferencePoint::ALL
        .into_iter()
        .filter(|mark| {
            let (x, y) = view.document_to_screen(mark.point(bounds));
            x >= 0.0 && y >= 0.0 && x <= viewport_px.0 && y <= viewport_px.1
        })
        .collect()
}

/// The mark a press at screen position `pointer_px` is on, if any: the nearest mark centre
/// within the hit radius of [`mark_hit_radius_px`], the centre winning an exact tie
/// (criterion 40). `marks` are the [`visible_marks`], `view` as there.
#[must_use]
pub fn hit_mark(
    bounds: (Point, Point),
    marks: &[ReferencePoint],
    view: ViewTransform,
    pointer_px: (f64, f64),
    touch: bool,
) -> Option<ReferencePoint> {
    let radius = mark_hit_radius_px(shorter_side_px(bounds, view.scale()), touch);
    let mut best: Option<(ReferencePoint, f64)> = None;
    // The centre is tried first, and only a strictly nearer mark replaces it.
    let centre_first = std::iter::once(ReferencePoint::Centre)
        .chain(ReferencePoint::ALL.into_iter().filter(|m| !m.is_centre()));
    for mark in centre_first.filter(|mark| marks.contains(mark)) {
        let (x, y) = view.document_to_screen(mark.point(bounds));
        let distance = libm::hypot(x - pointer_px.0, y - pointer_px.1);
        if distance <= radius && best.is_none_or(|(_, nearest)| distance < nearest) {
            best = Some((mark, distance));
        }
    }
    best.map(|(mark, _)| mark)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds(x0: f64, y0: f64, x1: f64, y1: f64) -> (Point, Point) {
        (Point::new(x0, y0), Point::new(x1, y1))
    }

    /// One screen pixel is one millimetre.
    fn identity() -> ViewTransform {
        ViewTransform::identity()
    }

    /// Criterion 37 and the rectangle of criterion 40: a 30 x 40 box at (10, 20) has the
    /// centre (25, 40) and the nine points on its corners, edge midpoints and centre.
    #[test]
    fn the_nine_points_lie_on_the_box() {
        let b = bounds(10.0, 20.0, 40.0, 60.0);
        let want = [
            (10.0, 20.0),
            (25.0, 20.0),
            (40.0, 20.0),
            (10.0, 40.0),
            (25.0, 40.0),
            (40.0, 40.0),
            (10.0, 60.0),
            (25.0, 60.0),
            (40.0, 60.0),
        ];
        for (mark, (x, y)) in ReferencePoint::ALL.iter().zip(want) {
            let at = mark.point(b);
            assert_eq!((at.x, at.y), (x, y), "{mark:?}");
        }
        assert_eq!(ReferencePoint::default(), ReferencePoint::Centre);
    }

    /// The order is the row-by-row order of the radios, with their names (criterion 41).
    #[test]
    fn the_order_and_the_names_are_those_of_the_radios() {
        let names: Vec<&str> = ReferencePoint::ALL.iter().map(|m| m.name()).collect();
        assert_eq!(
            names,
            [
                "Top left",
                "Top centre",
                "Top right",
                "Left middle",
                "Centre",
                "Right middle",
                "Bottom left",
                "Bottom centre",
                "Bottom right"
            ]
        );
        for (index, mark) in ReferencePoint::ALL.iter().enumerate() {
            assert_eq!(mark.index(), index);
            assert_eq!(ReferencePoint::from_index(index), Some(*mark));
        }
        assert_eq!(ReferencePoint::from_index(9), None);
        assert_eq!(ReferencePoint::TopLeft.hint_name(), "Top left corner");
        assert_eq!(ReferencePoint::TopCentre.hint_name(), "Top centre");
        assert_eq!(ReferencePoint::Centre.hint_name(), "Centre");
    }

    /// Criterion 39: shown from 32 px, the radius is `min(12, 0.24 s)` and `min(22, 0.24 s)`
    /// for a touch.
    #[test]
    fn the_marks_show_from_32_px_and_the_radius_shrinks_with_the_box() {
        assert!(!marks_are_shown(31.9));
        assert!(marks_are_shown(32.0));
        assert!((mark_hit_radius_px(32.0, false) - 7.68).abs() < 1e-9);
        assert_eq!(mark_hit_radius_px(50.0, false), 12.0);
        assert_eq!(mark_hit_radius_px(500.0, false), 12.0);
        assert!((mark_hit_radius_px(50.0, true) - 12.0).abs() < 1e-9);
        assert_eq!(mark_hit_radius_px(500.0, true), 22.0);
    }

    /// Criterion 40: the targets never overlap, at any size: two neighbouring marks are
    /// `s / 2` apart and the radius is at most `0.24 s`.
    #[test]
    fn no_two_targets_overlap() {
        for side in [32.0, 40.0, 50.0, 100.0, 5000.0] {
            for touch in [false, true] {
                assert!(2.0 * mark_hit_radius_px(side, touch) < side / 2.0 + 1e-9);
            }
        }
    }

    /// Criterion 50: a 2 mm square at 3.78 px per mm (about 7.6 px) has no marks.
    #[test]
    fn a_small_box_has_no_marks() {
        let b = bounds(0.0, 0.0, 2.0, 2.0);
        assert_eq!(
            visible_marks(
                b,
                ViewTransform::new(3.78, Point::new(0.0, 0.0)),
                (1000.0, 800.0)
            ),
            []
        );
    }

    /// Criterion 39: a mark outside the viewport is not drawn and not pulled in.
    #[test]
    fn marks_outside_the_viewport_are_dropped() {
        let b = bounds(-100.0, 100.0, 200.0, 400.0);
        let shown = visible_marks(b, identity(), (500.0, 800.0));
        assert!(!shown.contains(&ReferencePoint::TopLeft));
        assert!(!shown.contains(&ReferencePoint::LeftMiddle));
        assert!(!shown.contains(&ReferencePoint::BottomLeft));
        assert!(shown.contains(&ReferencePoint::Centre));
        assert!(shown.contains(&ReferencePoint::TopRight));
    }

    /// Criterion 40: the nearest mark within the radius, the centre cross winning a tie; a
    /// press beyond the radius of every mark is on none.
    #[test]
    fn a_press_is_on_the_nearest_mark_within_the_radius() {
        let b = bounds(0.0, 0.0, 100.0, 100.0);
        let marks = visible_marks(b, identity(), (1000.0, 1000.0));
        let hit = |x: f64, y: f64| hit_mark(b, &marks, identity(), (x, y), false);
        assert_eq!(hit(0.0, 0.0), Some(ReferencePoint::TopLeft));
        assert_eq!(hit(11.0, 3.0), Some(ReferencePoint::TopLeft));
        assert_eq!(hit(50.0, 50.0), Some(ReferencePoint::Centre));
        assert_eq!(hit(50.0, 100.0), Some(ReferencePoint::BottomCentre));
        assert_eq!(hit(100.0, 50.0), Some(ReferencePoint::RightMiddle));
        assert_eq!(hit(24.0, 24.0), None, "between the corner and the centre");
        assert_eq!(hit(13.0, 0.0), None, "13 px from the corner is outside 12");
        // A touch reaches 22 px, but never past 0.24 s = 24 px of this box.
        assert_eq!(
            hit_mark(b, &marks, identity(), (21.0, 0.0), true),
            Some(ReferencePoint::TopLeft)
        );
    }

    /// An exact tie goes to the centre. With a real box a tie cannot happen (two targets are
    /// `s / 2` apart and each radius is at most `0.24 s`), so the rule is tested with a box
    /// that has collapsed to a point, where the top centre and the centre coincide.
    #[test]
    fn the_centre_wins_an_exact_tie() {
        let b = bounds(5.0, 5.0, 5.0, 5.0);
        let marks = [ReferencePoint::TopCentre, ReferencePoint::Centre];
        assert_eq!(
            hit_mark(b, &marks, identity(), (5.0, 5.0), false),
            Some(ReferencePoint::Centre)
        );
        let marks = [ReferencePoint::Centre, ReferencePoint::TopCentre];
        assert_eq!(
            hit_mark(b, &marks, identity(), (5.0, 5.0), false),
            Some(ReferencePoint::Centre),
            "whatever the order of the list"
        );
    }
}
