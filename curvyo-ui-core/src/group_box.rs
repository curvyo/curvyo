//! The group box of a multi-selection and the handles on it
//! (`specs/0019-multi-object-transform/`, criteria 1 to 15): the axis-aligned
//! tight bounds of the drawn outlines of the selected objects and the handle
//! layout over the box (the same handles whatever kinds the selection holds,
//! `specs/0047-transform-polish/` criterion 1), which is the single-object layout of [`crate::transform_handle_layout`]
//! on an angle-0 [`OrientedBox`].
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

use std::collections::HashSet;

use curvyo_document_core::{Angle, NodeId, ObjectSnapshot, Point};

use crate::ResizeDirection;
use crate::clip::ClipMask;
use crate::clip_visible::LeafBox;
use crate::conversion::GEOMETRIC_TOLERANCE_MM;
use crate::object_bounds::object_outline_bounds_with_artwork;
use crate::oriented_box::OrientedBox;
use crate::transform_handle_layout::{
    ALL_EIGHT, EditHandle, HandleSpec, TransformHandleTolerances, at_least,
    hit_transform_handle_for_side, transform_handles,
};

/// The shape of a group box on screen: a box, one line when one axis has no
/// extent, or a single point (criteria 8 and 13).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupBoxShape {
    /// Both axes have an extent.
    Box,
    /// One axis has none: the box is a line, drawn once.
    Line,
    /// Neither axis has an extent: all selected objects are one point.
    Point,
}

/// What a multi-selection is, as far as its group box and handles go.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupSelection {
    box_: OrientedBox,
    count: usize,
}

impl GroupSelection {
    /// The group of the objects named by `ids` that exist in `objects`; `None`
    /// unless there are at least two (a single object keeps its own box,
    /// criterion 6).
    #[must_use]
    pub fn from_objects(objects: &[ObjectSnapshot], ids: &[NodeId]) -> Option<Self> {
        Self::from_objects_with_artwork(
            objects,
            ids,
            &crate::variable_artwork::synchronous_artwork,
            &ClipMask::default(),
        )
    }

    /// Computes a group box using cached variable-stroke artwork, each leaf of a clip group that
    /// is not entered by the box of its visible part (`specs/0067-clipping` criterion 9).
    #[must_use]
    pub fn from_objects_with_artwork(
        objects: &[ObjectSnapshot],
        ids: &[NodeId],
        artwork: &crate::VariableArtworkLookup<'_>,
        clips: &ClipMask,
    ) -> Option<Self> {
        let wanted: HashSet<NodeId> = ids.iter().copied().collect();
        let mut bounds: Option<(Point, Point)> = None;
        let mut count = 0;
        for object in objects.iter().filter(|o| wanted.contains(&o.id())) {
            let counted =
                clips.counted_box(object, |o| object_outline_bounds_with_artwork(o, artwork))?;
            if let LeafBox::Box(low, high) = counted {
                bounds = Some(bounds.map_or((low, high), |(min, max)| {
                    (
                        Point::new(min.x.min(low.x), min.y.min(low.y)),
                        Point::new(max.x.max(high.x), max.y.max(high.y)),
                    )
                }));
            }
            count += 1;
        }
        let (min, max) = bounds?;
        (count >= 2).then(|| Self {
            box_: axis_aligned_box(min, max),
            count,
        })
    }

    /// The group box: axis-aligned, the tight bounds of the drawn outlines,
    /// without stroke width (criteria 1 to 3).
    #[must_use]
    pub const fn bounds(&self) -> &OrientedBox {
        &self.box_
    }

    /// The number of selected objects the group holds.
    #[must_use]
    pub const fn count(&self) -> usize {
        self.count
    }

    /// Whether the box has no extent in its x axis (width under the tolerance).
    fn flat_x(&self) -> bool {
        self.box_.width() < GEOMETRIC_TOLERANCE_MM
    }

    /// Whether the box has no extent in its y axis.
    fn flat_y(&self) -> bool {
        self.box_.height() < GEOMETRIC_TOLERANCE_MM
    }

    /// Whether the box is a box, a line or a point (criteria 8 and 13).
    #[must_use]
    pub fn shape(&self) -> GroupBoxShape {
        match (self.flat_x(), self.flat_y()) {
            (true, true) => GroupBoxShape::Point,
            (false, false) => GroupBoxShape::Box,
            _ => GroupBoxShape::Line,
        }
    }

    /// `s`, the "shorter side" the size tiers and hit radii use: the shorter
    /// side of a box, the one extent of a line, 0 for a point (criteria 10, 12, 13).
    #[must_use]
    pub fn side_mm(&self) -> f64 {
        match self.shape() {
            GroupBoxShape::Box => self.box_.width().min(self.box_.height()),
            GroupBoxShape::Line => self.box_.width().max(self.box_.height()),
            GroupBoxShape::Point => 0.0,
        }
    }
}

/// The angle-0 box with corners `min` and `max`. Its pivot is its centre, as
/// the box of a primitive has.
fn axis_aligned_box(min: Point, max: Point) -> OrientedBox {
    OrientedBox {
        min,
        max,
        angle: Angle::from_radians(0.0),
        pivot: Point::new(f64::midpoint(min.x, max.x), f64::midpoint(min.y, max.y)),
    }
}

/// The edge resize handles of a box that is flat in y: only the two on its x
/// extent change something (criterion 12).
const HORIZONTAL_EDGES: [ResizeDirection; 2] = [ResizeDirection::E, ResizeDirection::W];

/// The edge resize handles of a box that is flat in x.
const VERTICAL_EDGES: [ResizeDirection; 2] = [ResizeDirection::N, ResizeDirection::S];

impl GroupSelection {
    /// The resize handles the group offers (criteria 12 and 18): the four corners
    /// and four edges for every selection, whatever it holds; for a box flat in
    /// one axis, only what changes the other axis.
    fn resize_directions(&self) -> &'static [ResizeDirection] {
        let (flat_x, flat_y) = (self.flat_x(), self.flat_y());
        if flat_x && flat_y {
            return &[];
        }
        match (flat_x, flat_y) {
            (false, true) => &HORIZONTAL_EDGES,
            (true, false) => &VERTICAL_EDGES,
            _ => &ALL_EIGHT,
        }
    }
}

/// Every handle of the group the hit rule sees, in document space, on `box_`
/// (the group box, or, in a rotate drag, the box at the press turned by the
/// live angle). The edge resize handles of a box under 24 px are in the set
/// although not drawn ([`is_drawn_group_handle`]); a handle that is not drawn
/// and has no hit area is not in it (criterion 14). A single point has none.
#[must_use]
pub fn group_handles(
    group: &GroupSelection,
    box_: &OrientedBox,
    tolerances: &TransformHandleTolerances,
    side_rotate: bool,
) -> Vec<(EditHandle, Point)> {
    if group.shape() == GroupBoxShape::Point {
        return Vec::new();
    }
    let spec = HandleSpec {
        resize_directions: group.resize_directions(),
        side_rotate,
    };
    // The layout of a single object's box, on the group box. Its centre handle
    // uses the shorter side, which is zero for a flat box, so the centre is
    // decided here with the group's own `s` (criterion 12).
    let mut handles: Vec<(EditHandle, Point)> = transform_handles(box_, spec, tolerances)
        .into_iter()
        .filter(|(handle, _)| *handle != EditHandle::Move)
        .collect();
    if at_least(group.side_mm(), tolerances.center_min_side_mm) {
        handles.push((EditHandle::Move, box_.to_document(box_.local_center())));
    }
    if tolerances.move_only {
        handles.retain(|(handle, _)| *handle == EditHandle::Move);
    }
    handles.retain(|(handle, _)| !tolerances.drops_for_corners_only(*handle));
    handles
}

/// Whether `handle` of `group` is drawn (criterion 10): every handle of
/// [`group_handles`] is, except an edge resize handle on a box under 24 px.
#[must_use]
pub fn is_drawn_group_handle(
    handle: EditHandle,
    group: &GroupSelection,
    tolerances: &TransformHandleTolerances,
) -> bool {
    match handle {
        EditHandle::Resize(direction) => {
            crate::transform_handle_layout::is_corner(direction)
                || at_least(group.side_mm(), tolerances.edge_handle_min_side_mm)
        }
        _ => true,
    }
}

/// The group handle under `point`: the one nearest-centre test over the drawn
/// group handles (criterion 11), with the centre handle tested last and only
/// inside its hover region when `include_move`.
#[must_use]
pub fn hit_group_handle(
    group: &GroupSelection,
    handles: &[(EditHandle, Point)],
    box_: &OrientedBox,
    point: Point,
    tolerances: &TransformHandleTolerances,
    include_move: bool,
) -> Option<EditHandle> {
    hit_transform_handle_for_side(
        handles,
        box_,
        point,
        tolerances,
        include_move,
        group.side_mm(),
    )
}

#[cfg(test)]
mod tests {
    use curvyo_document_core::{
        AnchorId, Document, Length, NewAnchor, PointCount, RectBounds, StarFrame,
    };

    use super::*;
    use crate::transform_handle_layout::Side;

    fn rect(document: &Document, x: f64, y: f64, w: f64, h: f64) -> NodeId {
        document.create_rect(RectBounds {
            origin: Point::new(x, y),
            width: Length::from_mm(w),
            height: Length::from_mm(h),
        })
    }

    fn objects_of(document: &Document) -> Vec<ObjectSnapshot> {
        document
            .object_ids()
            .into_iter()
            .filter_map(|id| document.object(id))
            .collect()
    }

    fn group_of(document: &Document, ids: &[NodeId]) -> Option<GroupSelection> {
        GroupSelection::from_objects(&objects_of(document), ids)
    }

    fn line_path(document: &Document, n: u64, a: Point, b: Point) -> NodeId {
        document.create_path(
            &[
                NewAnchor::corner(AnchorId::new(1, n), a),
                NewAnchor::corner(AnchorId::new(1, n + 1), b),
            ],
            false,
        )
    }

    /// Criterion 1, worked example: a 20 x 10 rectangle at (10, 5) turned by 30
    /// degrees and a circle of radius 5 at (40, 5) have the box x -1.16 to 45.00
    /// and y -4.33 to 14.33.
    #[test]
    fn the_group_box_is_the_tight_bounds_of_the_drawn_outlines() {
        let document = Document::new(1);
        let turned = rect(&document, 0.0, 0.0, 20.0, 10.0);
        let circle = document.create_ellipse(curvyo_document_core::EllipseFrame {
            center: Point::new(40.0, 5.0),
            rx: Length::from_mm(5.0),
            ry: Length::from_mm(5.0),
        });
        let object = document.object(turned).expect("exists").rotated(
            Point::new(10.0, 5.0),
            Angle::from_radians(30.0_f64 * (core::f64::consts::PI / 180.0)),
        );
        document.rotate_object(&object).expect("rotates");
        let group = group_of(&document, &[turned, circle]).expect("two objects");
        let b = group.bounds();
        assert!((b.min.x + 1.160_254).abs() < 1e-5, "{b:?}");
        assert!((b.max.x - 45.0).abs() < 1e-9);
        assert!((b.min.y + 4.330_127).abs() < 1e-5);
        assert!((b.max.y - 14.330_127).abs() < 1e-5);
        assert_eq!(b.angle.as_radians(), 0.0);
        assert_eq!(group.count(), 2);
    }

    /// Criterion 6: one object has no group; ids that do not exist are ignored.
    #[test]
    fn a_single_object_has_no_group_box() {
        let document = Document::new(1);
        let a = rect(&document, 0.0, 0.0, 10.0, 10.0);
        let b = rect(&document, 20.0, 0.0, 10.0, 10.0);
        assert!(group_of(&document, &[a]).is_none());
        assert!(group_of(&document, &[]).is_none());
        assert!(group_of(&document, &[a, b]).is_some());
        document.delete_objects(&[b]).expect("deletes");
        assert!(group_of(&document, &[a, b]).is_none(), "b is gone");
    }

    /// Criterion 2: the stroke width is not part of the box.
    #[test]
    fn the_stroke_width_does_not_change_the_box() {
        let document = Document::new(1);
        let a = rect(&document, 0.0, 0.0, 10.0, 10.0);
        let b = rect(&document, 20.0, 0.0, 10.0, 10.0);
        let before = group_of(&document, &[a, b]).expect("group");
        let mut wide = objects_of(&document);
        for object in &mut wide {
            object.style_mut().stroke.width = Length::from_mm(8.0);
        }
        let after = GroupSelection::from_objects(&wide, &[a, b]).expect("group");
        assert_eq!(before.bounds(), after.bounds());
    }

    /// Criteria 8 and 13: a flat box is a line, a single point is a point.
    #[test]
    fn a_flat_box_is_a_line_and_one_point_is_a_point() {
        let document = Document::new(1);
        let a = line_path(&document, 1, Point::new(0.0, 5.0), Point::new(10.0, 5.0));
        let b = line_path(&document, 3, Point::new(20.0, 5.0), Point::new(30.0, 5.0));
        let line = group_of(&document, &[a, b]).expect("group");
        assert_eq!(line.shape(), GroupBoxShape::Line);
        assert!(
            (line.side_mm() - 30.0).abs() < 1e-9,
            "s is the extent that exists"
        );
        let c = line_path(&document, 5, Point::new(7.0, 7.0), Point::new(7.0, 7.0));
        let d = line_path(&document, 7, Point::new(7.0, 7.0), Point::new(7.0, 7.0));
        let point = group_of(&document, &[c, d]).expect("group");
        assert_eq!(point.shape(), GroupBoxShape::Point);
        assert_eq!(point.side_mm(), 0.0);
    }

    /// `specs/0028` `ux-notes.md` 6.5: a move-only group box keeps its centre move and nothing else.
    #[test]
    fn a_move_only_group_box_shows_the_centre_move_only() {
        let document = Document::new(1);
        let a = rect(&document, 0.0, 0.0, 40.0, 40.0);
        let b = rect(&document, 60.0, 0.0, 40.0, 40.0);
        let group = group_of(&document, &[a, b]).expect("group");
        let tolerances = TransformHandleTolerances {
            move_only: true,
            ..TransformHandleTolerances::at_scale(5.0)
        };
        let handles: Vec<EditHandle> = group_handles(&group, group.bounds(), &tolerances, true)
            .into_iter()
            .map(|(handle, _)| handle)
            .collect();
        assert_eq!(handles, vec![EditHandle::Move]);
    }

    /// Criterion 10: the centre handle from 48 px, not before; corner resize and
    /// corner rotate always; the edge resize handles from 24 px are drawn, below
    /// that they are hit-testable but not drawn.
    #[test]
    fn the_size_tiers_follow_the_shorter_side() {
        let document = Document::new(1);
        let a = rect(&document, 0.0, 0.0, 10.0, 10.0);
        let b = rect(&document, 20.0, 0.0, 10.0, 10.0);
        let group = group_of(&document, &[a, b]).expect("group");
        // 30 x 10 mm: the shorter side is 10 mm.
        let drawn = |scale: f64| -> Vec<EditHandle> {
            let tolerances = TransformHandleTolerances::at_scale(scale);
            group_handles(&group, group.bounds(), &tolerances, false)
                .into_iter()
                .map(|(handle, _)| handle)
                .filter(|handle| is_drawn_group_handle(*handle, &group, &tolerances))
                .collect()
        };
        let has = |handles: &[EditHandle], wanted: EditHandle| handles.contains(&wanted);
        let centre = |scale: f64| {
            let tolerances = TransformHandleTolerances::at_scale(scale);
            group_handles(&group, group.bounds(), &tolerances, false)
                .into_iter()
                .find(|(handle, _)| *handle == EditHandle::Move)
                .map(|(_, at)| at)
        };
        // 50 px: everything; the centre is at the middle of the box.
        let at_50 = drawn(5.0);
        assert!(has(&at_50, EditHandle::Move));
        assert!(has(&at_50, EditHandle::Resize(ResizeDirection::N)));
        let middle = centre(5.0).expect("centre handle");
        assert!((middle.x - 15.0).abs() < 1e-9 && (middle.y - 5.0).abs() < 1e-9);
        // 40 px: no centre handle; the edge handles stay.
        let at_40 = drawn(4.0);
        assert!(!has(&at_40, EditHandle::Move));
        assert!(has(&at_40, EditHandle::Resize(ResizeDirection::N)));
        // 20 px: corners only are drawn, the edge handles are still in the set.
        let at_20 = drawn(2.0);
        assert!(!has(&at_20, EditHandle::Resize(ResizeDirection::N)));
        assert!(has(&at_20, EditHandle::Resize(ResizeDirection::Ne)));
        assert!(has(&at_20, EditHandle::Rotate(ResizeDirection::Ne)));
        let tolerances = TransformHandleTolerances::at_scale(2.0);
        assert!(
            group_handles(&group, group.bounds(), &tolerances, false)
                .iter()
                .any(|(handle, _)| *handle == EditHandle::Resize(ResizeDirection::N)),
            "an edge handle under 24 px stays hit-testable"
        );
    }

    /// Criterion 12: a box flat in y keeps the two edge handles on its x extent
    /// and the centre handle; the corners and the other edges are not offered.
    #[test]
    fn a_flat_box_keeps_only_the_resize_handles_that_change_something() {
        let document = Document::new(1);
        let a = line_path(&document, 1, Point::new(0.0, 5.0), Point::new(10.0, 5.0));
        let b = line_path(&document, 3, Point::new(70.0, 5.0), Point::new(80.0, 5.0));
        let group = group_of(&document, &[a, b]).expect("group");
        let tolerances = TransformHandleTolerances::at_scale(2.0); // 160 px wide
        let handles: Vec<EditHandle> = group_handles(&group, group.bounds(), &tolerances, false)
            .into_iter()
            .map(|(handle, _)| handle)
            .collect();
        let resize: Vec<_> = handles
            .iter()
            .filter(|h| matches!(h, EditHandle::Resize(_)))
            .collect();
        assert_eq!(
            resize,
            [
                &EditHandle::Resize(ResizeDirection::E),
                &EditHandle::Resize(ResizeDirection::W)
            ]
        );
        assert!(handles.contains(&EditHandle::Move));
        assert_eq!(
            handles
                .iter()
                .filter(|h| matches!(h, EditHandle::Rotate(_)))
                .count(),
            4,
            "the corner rotate handles stand at the notional square's corners"
        );
        assert!(
            !handles
                .iter()
                .any(|h| matches!(h, EditHandle::Skew(Side::Top | Side::Bottom))),
            "zero height removes the top and bottom skew handles"
        );
    }

    /// Criterion 13: one point offers no handle at all.
    #[test]
    fn a_single_point_has_no_handle() {
        let document = Document::new(1);
        let c = line_path(&document, 5, Point::new(7.0, 7.0), Point::new(7.0, 7.0));
        let d = line_path(&document, 7, Point::new(7.0, 7.0), Point::new(7.0, 7.0));
        let group = group_of(&document, &[c, d]).expect("group");
        let tolerances = TransformHandleTolerances::at_scale(5.0);
        assert_eq!(
            group_handles(&group, group.bounds(), &tolerances, true),
            Vec::new()
        );
    }

    /// Criterion 18: every selection offers all eight resize handles, whatever it
    /// holds.
    #[test]
    fn every_selection_has_the_edge_handles() {
        let document = Document::new(1);
        let star = document.create_star(
            StarFrame {
                center: Point::new(50.0, 50.0),
                radius: Length::from_mm(20.0),
                angle: Angle::from_radians(0.0),
            },
            PointCount::new(5).expect("count"),
            curvyo_document_core::InnerRatio::new(0.5).expect("ratio"),
        );
        let plain = rect(&document, 0.0, 0.0, 10.0, 10.0);
        let group = group_of(&document, &[star, plain]).expect("group");
        let tolerances = TransformHandleTolerances::at_scale(5.0);
        let handles = group_handles(&group, group.bounds(), &tolerances, false);
        let edges = handles.iter().filter(|(h, _)| {
            matches!(h, EditHandle::Resize(d) if !crate::transform_handle_layout::is_corner(*d))
        });
        assert_eq!(edges.count(), 4);
        assert_eq!(
            handles
                .iter()
                .filter(|(h, _)| matches!(h, EditHandle::Resize(_)))
                .count(),
            8
        );
    }

    /// `0047` criterion 1: four skew handles for every selection, whatever kinds it holds.
    #[test]
    fn every_selection_has_the_skew_handles() {
        let document = Document::new(1);
        let a = line_path(&document, 1, Point::new(0.0, 0.0), Point::new(60.0, 40.0));
        let b = line_path(&document, 3, Point::new(70.0, 0.0), Point::new(90.0, 40.0));
        let plain = rect(&document, 0.0, 100.0, 10.0, 10.0);
        let star = document.create_star(
            StarFrame {
                center: Point::new(50.0, 50.0),
                radius: Length::from_mm(20.0),
                angle: Angle::from_radians(0.0),
            },
            PointCount::new(5).expect("count"),
            curvyo_document_core::InnerRatio::new(0.5).expect("ratio"),
        );
        let tolerances = TransformHandleTolerances::at_scale(3.0);
        let skews = |ids: &[NodeId]| {
            let group = group_of(&document, ids).expect("group");
            group_handles(&group, group.bounds(), &tolerances, false)
                .iter()
                .filter(|(h, _)| matches!(h, EditHandle::Skew(_)))
                .count()
        };
        assert_eq!(skews(&[a, b]), 4);
        assert_eq!(skews(&[a, plain]), 4);
        assert_eq!(skews(&[plain, star]), 4);
    }
}
