//! The axis-aligned selection-box bounds of any object
//! (`specs/0004-canvas-navigation-and-selection/adrs.md`, feature-local
//! decision "one bounds rule, used by both drawing and the tools"): a
//! primitive's own frame box
//! ([`curvyo_document_core::shape_frame_bounds`]) or, for a path, the
//! union of [`curvyo_geometry_core::segment_bounds`] over every segment —
//! tight to the curve's own extrema, not its (looser) control-point hull
//! (acceptance criterion 14). Reaches `curvyo-render-core` as plain
//! rectangles in the decoration input, the same way `primitive-shapes`
//! passes handle positions.
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

use crate::hit_test::segment_pairs;
use curvyo_document_core::{
    Document, ObjectSnapshot, PathSnapshot, Point, Vec2, outline_of_rotated, shape_frame_bounds,
};

/// The tight bounds of a closed or open chain of anchors given as
/// `(point, handle_in, handle_out)`: the union of every segment's own
/// extrema.
pub(crate) fn anchors_bounds(anchors: &[(Point, Vec2, Vec2)], closed: bool) -> (Point, Point) {
    let mut min = Point::new(f64::INFINITY, f64::INFINITY);
    let mut max = Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
    crate::segment_box::grow_by_segments(&[(anchors.to_vec(), closed)], &mut min, &mut max);
    if min.x.is_infinite() {
        // A degenerate single-anchor path (should not exist in practice —
        // every stored path has at least two anchors — but this avoids an
        // infinite box rather than assuming it never happens).
        let only = anchors.first().map_or(Point::new(0.0, 0.0), |a| a.0);
        return (only, only);
    }
    (min, max)
}

/// The axis-aligned box of the four corners of a series' extent.
pub(crate) fn extent_bounds(corners: &[Point; 4]) -> (Point, Point) {
    corners.iter().fold(
        (
            Point::new(f64::INFINITY, f64::INFINITY),
            Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
        ),
        |(min, max), p| {
            (
                Point::new(min.x.min(p.x), min.y.min(p.y)),
                Point::new(max.x.max(p.x), max.y.max(p.y)),
            )
        },
    )
}

/// The bounds of all of a path's outlines (criterion 34: a compound path's
/// selection box is the box of every outline).
///
/// `None` when the curve cannot be evaluated (a compound Spiro path).
fn path_bounds(path: &PathSnapshot) -> Option<(Point, Point)> {
    // A QR series is where its grid is: the box of all cells and labels (ADR 0111 decision 10).
    if let Some(extent) = &path.series_extent {
        return Some(extent_bounds(&extent.0));
    }
    if !path.width_points.is_empty()
        && let Ok((fill, outline)) = crate::verified_variable_stroke_artwork(path)
    {
        let (low, high) = path_bounds(&fill)?;
        if let Some(outline) = outline {
            let (other_low, other_high) = path_bounds(&outline)?;
            return Some((
                Point::new(low.x.min(other_low.x), low.y.min(other_low.y)),
                Point::new(high.x.max(other_high.x), high.y.max(other_high.y)),
            ));
        }
        return Some((low, high));
    }
    // A Bézier path is its own evaluation: it is read where it is, not copied.
    let evaluated = if path.curve_kind.is_bezier() {
        std::borrow::Cow::Borrowed(path)
    } else {
        std::borrow::Cow::Owned(crate::evaluate_path(path).ok()?)
    };
    let chains: Vec<crate::segment_box::Chain> = evaluated
        .subpaths()
        .map(|subpath| {
            let anchors = subpath
                .anchors
                .iter()
                .map(|a| (a.point, a.handle_in, a.handle_out))
                .collect();
            (anchors, subpath.closed)
        })
        .collect();
    if chains.is_empty() {
        return Some((Point::new(0.0, 0.0), Point::new(0.0, 0.0)));
    }
    let mut min = Point::new(f64::INFINITY, f64::INFINITY);
    let mut max = Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
    crate::segment_box::grow_by_segments(&chains, &mut min, &mut max);
    // An outline without a segment counts by its one anchor, as `anchors_bounds` has it.
    for (anchors, closed) in &chains {
        if segment_pairs(anchors.len(), *closed).next().is_none() {
            let only = anchors.first().map_or(Point::new(0.0, 0.0), |a| a.0);
            min = Point::new(min.x.min(only.x), min.y.min(only.y));
            max = Point::new(max.x.max(only.x), max.y.max(only.y));
        }
    }
    Some((min, max))
}

/// The selection-box bounds of `object`, whichever kind it is (acceptance
/// criterion 14: "extended here to paths too").
#[must_use]
pub fn object_bounds(object: &ObjectSnapshot) -> (Point, Point) {
    if let Some(picture) = object.picture() {
        return union_of(picture.iter().map(object_bounds));
    }
    match object {
        // The selection box of a text is its line box (`specs/0074-text-objects`, UX notes §5).
        ObjectSnapshot::Text(text) => crate::text_box::line_box_bounds(text),
        ObjectSnapshot::Image(image) => crate::image_frame::frame_bounds(image),
        ObjectSnapshot::Dimension(dimension) => dimension_bounds(dimension),
        ObjectSnapshot::RegistrationMark(mark) => curvyo_document_core::mark_lines(mark).bounds(),
        ObjectSnapshot::Sketch(_) | ObjectSnapshot::Path(_) | ObjectSnapshot::Clone(_)
            if let Some(path) = object.drawn_path() =>
        {
            path_bounds(path).unwrap_or((Point::new(0.0, 0.0), Point::new(0.0, 0.0)))
        }
        ObjectSnapshot::Sketch(_) | ObjectSnapshot::Path(_) | ObjectSnapshot::Clone(_) => {
            (Point::new(0.0, 0.0), Point::new(0.0, 0.0))
        }
        ObjectSnapshot::Primitive(primitive) => shape_frame_bounds(&primitive.shape),
    }
}

/// The box of the points a dimension shows: it has no outline of its own.
fn dimension_bounds(dimension: &curvyo_document_core::DimensionSnapshot) -> (Point, Point) {
    dimension.shown.points.iter().fold(
        (
            Point::new(f64::INFINITY, f64::INFINITY),
            Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
        ),
        |(min, max), p| {
            (
                Point::new(min.x.min(p.x), min.y.min(p.y)),
                Point::new(max.x.max(p.x), max.y.max(p.y)),
            )
        },
    )
}

/// The tight bounds of the outline `object` is drawn with, in document space
/// (`specs/0010-edit-interaction-polish/` criterion 21, the reference of the typed
/// absolute move): a path's curve-accurate bounds, and for a primitive the
/// bounds of its rotated outline, so a rotated rectangle and a star are
/// measured on what is on screen. Not [`object_bounds`] (a primitive's
/// unrotated frame box) and without the stroke width.
#[must_use]
pub fn object_outline_bounds(object: &ObjectSnapshot) -> (Point, Point) {
    try_object_outline_bounds(object).unwrap_or((Point::new(0.0, 0.0), Point::new(0.0, 0.0)))
}

/// [`object_outline_bounds`], or `None` when the bounds cannot be computed (a path whose curve
/// cannot be evaluated, such as a compound Spiro path): a caller can tell that failure from a
/// box at the origin.
#[must_use]
pub fn try_object_outline_bounds(object: &ObjectSnapshot) -> Option<(Point, Point)> {
    if let Some(picture) = object.picture() {
        let boxes: Option<Vec<_>> = picture.iter().map(try_object_outline_bounds).collect();
        return boxes.map(|boxes| union_of(boxes.into_iter()));
    }
    Some(match object {
        ObjectSnapshot::Text(text) if text.outline.is_none() => {
            crate::text_box::line_box_bounds(text)
        }
        ObjectSnapshot::Image(image) => crate::image_frame::frame_bounds(image),
        ObjectSnapshot::Dimension(dimension) => dimension_bounds(dimension),
        ObjectSnapshot::RegistrationMark(mark) => curvyo_document_core::mark_lines(mark).bounds(),
        ObjectSnapshot::Sketch(_)
        | ObjectSnapshot::Path(_)
        | ObjectSnapshot::Clone(_)
        | ObjectSnapshot::Text(_)
            if let Some(path) = object.drawn_path() =>
        {
            return path_bounds(path);
        }
        // The exact box of an arc's drawn part, not of its cubics
        // (`specs/0021-ellipse-arcs-and-shaping/` criteria 9 and 54).
        ObjectSnapshot::Sketch(_)
        | ObjectSnapshot::Path(_)
        | ObjectSnapshot::Clone(_)
        | ObjectSnapshot::Text(_) => (Point::new(0.0, 0.0), Point::new(0.0, 0.0)),
        ObjectSnapshot::Primitive(curvyo_document_core::PrimitiveSnapshot {
            shape:
                curvyo_document_core::Shape::Ellipse {
                    frame,
                    arc: Some(arc),
                    ..
                },
            rotation,
            ..
        }) => curvyo_document_core::rotated_arc_bounds(*frame, *arc, *rotation),
        ObjectSnapshot::Primitive(primitive) => {
            let outline = outline_of_rotated(&primitive.shape, primitive.rotation);
            let anchors: Vec<_> = outline
                .iter()
                .map(|a| (a.point, a.handle_in, a.handle_out))
                .collect();
            anchors_bounds(&anchors, outline.closed)
        }
    })
}

pub(crate) fn object_outline_bounds_with_artwork(
    object: &ObjectSnapshot,
    artwork: &crate::VariableArtworkLookup<'_>,
) -> Option<(Point, Point)> {
    if let Some(picture) = profiled_picture(object) {
        return leaves_union(picture, |leaf| {
            object_outline_bounds_with_artwork(leaf, artwork)
        });
    }
    let Some(path) = object
        .drawn_path()
        .filter(|path| !path.width_points.is_empty())
    else {
        return Some(object_outline_bounds(object));
    };
    let result = artwork(path)?;
    let (low, high) = object_outline_bounds(&ObjectSnapshot::Path(result.0.clone()));
    Some(result.1.as_ref().map_or((low, high), |outline| {
        let (other_low, other_high) = object_outline_bounds(&ObjectSnapshot::Path(outline.clone()));
        (
            Point::new(low.x.min(other_low.x), low.y.min(other_low.y)),
            Point::new(high.x.max(other_high.x), high.y.max(other_high.y)),
        )
    }))
}

/// Computes object bounds using cached variable-stroke artwork.
#[must_use]
pub fn object_bounds_with_artwork(
    object: &ObjectSnapshot,
    artwork: &crate::VariableArtworkLookup<'_>,
) -> Option<(Point, Point)> {
    if let Some(picture) = profiled_picture(object) {
        return leaves_union(picture, |leaf| object_bounds_with_artwork(leaf, artwork));
    }
    if object
        .drawn_path()
        .is_some_and(|path| !path.width_points.is_empty())
    {
        object_outline_bounds_with_artwork(object, artwork)
    } else {
        Some(object_bounds(object))
    }
}

/// The box around the outlines of every effectively visible object of
/// `document`, on the pasteboard or not: the union of [`object_outline_bounds`]
/// (curve extremes, rotated outlines, no stroke width). `None` for a document
/// without visible objects. The reference of Fit to content
/// (`specs/0015-document-size-and-rulers/` criterion 23); a hidden object is
/// not part of it (`specs/0050-layers-and-objects-panel` criterion 19), nor is a guide
/// (`specs/0046-document-shapes` criterion 13): Fit to content measures artwork only.
#[must_use]
pub fn content_bounds(document: &Document) -> Option<(Point, Point)> {
    document
        .read_nodes()
        .iter()
        .filter(|read| read.visible && !read.guide)
        .filter_map(|read| read.object())
        .map(object_outline_bounds)
        .reduce(|(min, max), (other_min, other_max)| {
            (
                Point::new(min.x.min(other_min.x), min.y.min(other_min.y)),
                Point::new(max.x.max(other_max.x), max.y.max(other_max.y)),
            )
        })
}

/// The box around every box of `boxes`; a point at the origin for none.
/// The leaves of a picture clone that draws a variable-width stroke; `None` for any other object.
pub(crate) fn profiled_picture(object: &ObjectSnapshot) -> Option<&[ObjectSnapshot]> {
    object
        .picture()
        .filter(|_| !crate::profiled_paths(object).is_empty())
}

/// The union of `bounds` over `leaves`; `None` when one leaf has none.
fn leaves_union(
    leaves: &[ObjectSnapshot],
    bounds: impl Fn(&ObjectSnapshot) -> Option<(Point, Point)>,
) -> Option<(Point, Point)> {
    let boxes = leaves.iter().map(bounds).collect::<Option<Vec<_>>>()?;
    Some(union_of(boxes.into_iter()))
}

fn union_of(boxes: impl Iterator<Item = (Point, Point)>) -> (Point, Point) {
    boxes
        .reduce(|(a, b), (c, d)| {
            (
                Point::new(a.x.min(c.x), a.y.min(c.y)),
                Point::new(b.x.max(d.x), b.y.max(d.y)),
            )
        })
        .unwrap_or((Point::new(0.0, 0.0), Point::new(0.0, 0.0)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use curvyo_document_core::{AnchorId, Document, Length, NewAnchor, RectBounds};

    #[test]
    fn guides_do_not_count_for_the_content_box() {
        let document = Document::new(1);
        let art = document.create_rect(RectBounds::from_corners(
            Point::new(10.0, 10.0),
            Point::new(20.0, 20.0),
        ));
        let guide = document.create_rect(RectBounds::from_corners(
            Point::new(-50.0, -50.0),
            Point::new(200.0, 200.0),
        ));
        document.set_guide(&[guide], true).unwrap();
        assert_eq!(
            content_bounds(&document),
            Some((Point::new(10.0, 10.0), Point::new(20.0, 20.0)))
        );
        document.delete_objects(&[art]).unwrap();
        assert_eq!(
            content_bounds(&document),
            None,
            "guides only: as no objects"
        );
    }

    #[test]
    fn a_straight_path_bounds_to_its_own_extent() {
        let document = Document::new(1);
        let id = document.create_path(
            &[
                NewAnchor::corner(AnchorId::new(1, 1), Point::new(0.0, 0.0)),
                NewAnchor::corner(AnchorId::new(1, 2), Point::new(10.0, 5.0)),
            ],
            false,
        );
        let object = document.object(id).expect("exists");
        let (min, max) = object_bounds(&object);
        assert_eq!(min, Point::new(0.0, 0.0));
        assert_eq!(max, Point::new(10.0, 5.0));
    }

    /// Tight bounds, not the (looser) control-point hull: a curve whose
    /// handles bulge well past its own two endpoints must bound to the
    /// curve's real extent.
    #[test]
    fn a_curved_path_bounds_tightly_to_its_curve_not_its_control_hull() {
        use curvyo_document_core::{AnchorKind, Vec2};

        let document = Document::new(1);
        let id = document.create_path(
            &[
                NewAnchor {
                    id: AnchorId::new(1, 1),
                    point: Point::new(0.0, 0.0),
                    handle_in: Vec2::ZERO,
                    handle_out: Vec2::new(0.0, 30.0),
                    kind: AnchorKind::Symmetric,
                },
                NewAnchor {
                    id: AnchorId::new(1, 2),
                    point: Point::new(10.0, 0.0),
                    handle_in: Vec2::new(0.0, 30.0),
                    handle_out: Vec2::ZERO,
                    kind: AnchorKind::Symmetric,
                },
            ],
            false,
        );
        let object = document.object(id).expect("exists");
        let (_, max) = object_bounds(&object);
        // Both endpoints sit at y=0; the handles pull the curve well
        // below that (Y-down), so the tight bound must reflect the
        // bulge, not just the endpoints.
        assert!(
            max.y > 5.0,
            "bounds must include the curve's bulge: {max:?}"
        );
    }

    #[test]
    fn a_primitive_bounds_to_its_frame() {
        let document = Document::new(1);
        let id = document.create_rect(RectBounds {
            origin: Point::new(1.0, 2.0),
            width: Length::from_mm(10.0),
            height: Length::from_mm(5.0),
        });
        let object = document.object(id).expect("exists");
        let (min, max) = object_bounds(&object);
        assert_eq!(min, Point::new(1.0, 2.0));
        assert_eq!(max, Point::new(11.0, 7.0));
    }

    /// Criterion 21: the outline bounds follow the drawn, rotated shape. A
    /// 20 x 10 rectangle turned by 90 degrees about its centre stands 10 wide
    /// and 20 high; the frame box would still say 20 x 10.
    #[test]
    fn a_rotated_rectangle_bounds_to_its_drawn_outline() {
        use curvyo_document_core::Angle;
        let document = Document::new(1);
        let id = document.create_rect(RectBounds {
            origin: Point::new(10.0, 20.0),
            width: Length::from_mm(20.0),
            height: Length::from_mm(10.0),
        });
        let turned = document.object(id).expect("exists").rotated(
            Point::new(20.0, 25.0),
            Angle::from_radians(std::f64::consts::FRAC_PI_2),
        );
        document.rotate_object(&turned).expect("rotates");
        let object = document.object(id).expect("exists");
        let (min, max) = object_outline_bounds(&object);
        for (got, want) in [(min.x, 15.0), (min.y, 15.0), (max.x, 25.0), (max.y, 35.0)] {
            assert!((got - want).abs() < 1e-9, "{got} vs {want}");
        }
        assert_eq!(
            object_bounds(&object).1.x - object_bounds(&object).0.x,
            20.0,
            "the frame box ignores the rotation"
        );
    }

    /// Criterion 21: a star's bounds are the box around its vertices, not its
    /// circumscribed square. A 5-point star with its first tip straight up
    /// (-90 degrees) has the tip at the top, y = centre - R, and the lowest
    /// points at the two bottom tips, below the centre by R cos 36 degrees.
    #[test]
    fn a_star_bounds_to_its_vertices_not_its_circumscribed_square() {
        use curvyo_document_core::{Angle, InnerRatio, PointCount, StarFrame};
        let document = Document::new(1);
        let id = document.create_star(
            StarFrame {
                center: Point::new(100.0, 50.0),
                radius: Length::from_mm(10.0),
                angle: Angle::from_radians(-std::f64::consts::FRAC_PI_2),
            },
            PointCount::new(5).expect("count"),
            InnerRatio::new(0.5).expect("ratio"),
        );
        let object = document.object(id).expect("exists");
        let (min, max) = object_outline_bounds(&object);
        let want_bottom = 50.0 + 10.0 * libm::cos(36.0_f64 * (core::f64::consts::PI / 180.0));
        assert!((min.y - 40.0).abs() < 1e-9, "tip at the top: {min:?}");
        assert!((max.y - want_bottom).abs() < 1e-9, "{max:?}");
        assert!(max.y < 60.0, "smaller than the circumscribed square");
        let half_width = 10.0 * libm::cos(18.0_f64 * (core::f64::consts::PI / 180.0));
        assert!((min.x - (100.0 - half_width)).abs() < 1e-9, "{min:?}");
        assert!((max.x - (100.0 + half_width)).abs() < 1e-9, "{max:?}");
    }

    /// A circle's outline bounds are curve-accurate (its Bezier extrema), so
    /// they equal its box to tolerance.
    #[test]
    fn an_ellipse_bounds_to_its_curve() {
        use curvyo_document_core::EllipseFrame;
        let document = Document::new(1);
        let id = document.create_ellipse(EllipseFrame {
            center: Point::new(30.0, 40.0),
            rx: Length::from_mm(10.0),
            ry: Length::from_mm(5.0),
        });
        let object = document.object(id).expect("exists");
        let (min, max) = object_outline_bounds(&object);
        for (got, want) in [(min.x, 20.0), (min.y, 35.0), (max.x, 40.0), (max.y, 45.0)] {
            assert!((got - want).abs() < 1e-6, "{got} vs {want}");
        }
    }

    /// A curved path measures its curve, as the box does.
    #[test]
    fn a_path_outline_bounds_equal_its_selection_bounds() {
        let document = Document::new(1);
        let id = document.create_path(
            &[
                NewAnchor::corner(AnchorId::new(1, 1), Point::new(3.0, 4.0)),
                NewAnchor::corner(AnchorId::new(1, 2), Point::new(13.0, 9.0)),
            ],
            false,
        );
        let object = document.object(id).expect("exists");
        assert_eq!(object_outline_bounds(&object), object_bounds(&object));
    }
}
