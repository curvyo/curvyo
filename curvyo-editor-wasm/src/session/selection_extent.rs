//! The axis-aligned box around the selected objects, for the rulers' selection band.

use curvyo_document_core::Point;
use curvyo_ui_core::{LeafBox, object_outline_bounds};

use super::Session;

impl Session {
    /// The union of the tight outline bounds of the selected objects in document space
    /// (`(min, max)` corners, no stroke width), as they are this frame: a move or resize in
    /// flight shows its preview. A leaf of a clip group that is not entered counts by its
    /// visible part. `None` for an empty selection
    /// (`specs/0015-document-size-and-rulers/` criterion 42).
    #[must_use]
    pub fn selection_extent(&self) -> Option<(Point, Point)> {
        if self.selection.ids().is_empty() {
            return None;
        }
        let objects = self.objects();
        let live = self.select_live_edit_in(&objects);
        let shown = Self::live_objects_in(&objects, live.as_ref());
        let units = self.units();
        shown
            .iter()
            .filter(|object| self.selection.contains(object.id()))
            .filter_map(|object| {
                match units
                    .clip_mask()
                    .counted_box(object, |o| Some(object_outline_bounds(o)))?
                {
                    LeafBox::Box(min, max) => Some((min, max)),
                    LeafBox::Hidden => None,
                }
            })
            .reduce(|(min, max), (low, high)| {
                (
                    Point::new(min.x.min(low.x), min.y.min(low.y)),
                    Point::new(max.x.max(high.x), max.y.max(high.y)),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::super::align_test_support::{EPS, box_of, click, draw_rect, select_all};
    use super::*;

    /// Criterion 42: nothing selected has no extent.
    #[test]
    fn an_empty_selection_has_no_extent() {
        let mut session = Session::new(1);
        draw_rect(&mut session, (100.0, 100.0), (160.0, 140.0));
        session.selection.clear();
        assert!(session.selection_extent().is_none());
    }

    /// Criterion 40: one object's extent is its outline box.
    #[test]
    fn one_object_has_its_own_outline_box() {
        let mut session = Session::new(1);
        let id = draw_rect(&mut session, (100.0, 100.0), (160.0, 140.0));
        click(&mut session, (130.0, 120.0), false);
        let (min, max) = session.selection_extent().expect("selected");
        let own = box_of(&session, id);
        assert!((min.x - own.min.x).abs() < EPS && (max.y - own.max.y).abs() < EPS);
        assert!(max.x > min.x && max.y > min.y);
    }

    /// Criterion 41: several objects give the joint box of all of them.
    #[test]
    fn several_objects_give_the_joint_box() {
        let mut session = Session::new(1);
        let a = draw_rect(&mut session, (100.0, 100.0), (160.0, 140.0));
        let b = draw_rect(&mut session, (200.0, 180.0), (260.0, 240.0));
        select_all(&mut session);
        let (min, max) = session.selection_extent().expect("selected");
        let (first, second) = (box_of(&session, a), box_of(&session, b));
        assert!((min.x - first.min.x.min(second.min.x)).abs() < EPS);
        assert!((min.y - first.min.y.min(second.min.y)).abs() < EPS);
        assert!((max.x - first.max.x.max(second.max.x)).abs() < EPS);
        assert!((max.y - first.max.y.max(second.max.y)).abs() < EPS);
    }
}
