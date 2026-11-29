//! The document object a recognised stroke becomes (`specs/0158-pen-display` slice 5 criteria 3,
//! 5, 10; ADR 0095 amendment H2).

use curvyo_document_core::{
    Angle, ArcKind, CornerRadii, Curve, EllipseArc, EllipseFrame, InnerRatio, Length, Point,
    PointCount, Randomized, RectBounds, Rounded, Shape, StarFrame,
};
use curvyo_geometry_core::DrawnShape;

/// What a recognised stroke is written as.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BuiltShape {
    /// A primitive turned by `rotation` about its frame's centre.
    Primitive {
        /// The kind and its parameters.
        shape: Shape,
        /// The rotation register.
        rotation: Angle,
    },
    /// A two-node straight path (there is no line primitive).
    Line {
        /// The first node.
        from: Point,
        /// The second node.
        to: Point,
    },
}

/// The object `drawn` becomes: a rectangle with zero radii, an ellipse without arc, an open arc
/// on a circle, a regular polygon, a five-point star, or a line; `None` when a parameter is out
/// of the document's range.
#[must_use]
pub fn build_shape(drawn: &DrawnShape) -> Option<BuiltShape> {
    let zero = Angle::from_radians(0.0);
    let (shape, rotation) = match *drawn {
        DrawnShape::Line { from, to } => return Some(BuiltShape::Line { from, to }),
        DrawnShape::Rect {
            centre,
            width,
            height,
            rotation,
        } => (rectangle(centre, width, height), rotation),
        DrawnShape::Ellipse {
            centre,
            rx,
            ry,
            rotation,
        } => (ellipse(centre, (rx, ry), None), rotation),
        DrawnShape::Arc {
            centre,
            radius,
            start,
            sweep,
        } => {
            let end = Angle::from_radians(start.as_radians() + sweep.as_radians());
            let arc = EllipseArc::new(start, end, ArcKind::Arc)?;
            (ellipse(centre, (radius, radius), Some(arc)), zero)
        }
        DrawnShape::Polygon {
            centre,
            radius,
            angle,
            points,
        } => (polygon(star_frame(centre, radius, angle), points)?, zero),
        DrawnShape::Star {
            centre,
            radius,
            angle,
            ratio,
        } => (star(star_frame(centre, radius, angle), ratio)?, zero),
    };
    Some(BuiltShape::Primitive { shape, rotation })
}

/// The rectangle of `width` × `height` about `centre` with zero radii.
fn rectangle(centre: Point, width: Length, height: Length) -> Shape {
    let half = (width.as_mm() / 2.0, height.as_mm() / 2.0);
    Shape::Rect {
        bounds: RectBounds::from_corners(
            Point::new(centre.x - half.0, centre.y - half.1),
            Point::new(centre.x + half.0, centre.y + half.1),
        ),
        corner_radii: CornerRadii::uniform(Length::from_mm(0.0)),
    }
}

/// The ellipse of radii `(rx, ry)` about `centre`, whole or the open `arc`.
fn ellipse(centre: Point, (rx, ry): (Length, Length), arc: Option<EllipseArc>) -> Shape {
    Shape::Ellipse {
        frame: EllipseFrame {
            center: centre,
            rx,
            ry,
        },
        arc,
        curve: Curve::ELLIPSE_DEFAULT,
        rounded: Rounded::ZERO,
    }
}

const fn star_frame(center: Point, radius: Length, angle: Angle) -> StarFrame {
    StarFrame {
        center,
        radius,
        angle,
    }
}

/// The regular polygon of `points` vertices in `frame`; `None` for a count out of range.
fn polygon(frame: StarFrame, points: u32) -> Option<Shape> {
    Some(Shape::Polygon {
        frame,
        point_count: PointCount::new(points).ok()?,
        curve: Curve::POLYGON_DEFAULT,
        rounded: Rounded::ZERO,
        randomized: Randomized::ZERO,
    })
}

/// The five-point star in `frame` of inner radius `ratio`; `None` for a ratio out of range.
fn star(frame: StarFrame, ratio: f64) -> Option<Shape> {
    Some(Shape::Star {
        frame,
        point_count: PointCount::new(5).ok()?,
        inner_ratio: InnerRatio::new(ratio).ok()?,
        curve: Curve::POLYGON_DEFAULT,
        rounded: Rounded::ZERO,
        randomized: Randomized::ZERO,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turned_rectangle_keeps_its_centre_size_and_turn() {
        let drawn = DrawnShape::Rect {
            centre: Point::new(50.0, 40.0),
            width: Length::from_mm(30.0),
            height: Length::from_mm(10.0),
            rotation: Angle::from_radians(0.25),
        };
        let Some(BuiltShape::Primitive {
            shape: Shape::Rect { bounds, .. },
            rotation,
        }) = build_shape(&drawn)
        else {
            panic!();
        };
        assert_eq!(bounds.origin, Point::new(35.0, 35.0));
        assert!((bounds.width.as_mm() - 30.0).abs() < 1e-12);
        assert!((rotation.as_radians() - 0.25).abs() < 1e-12);
    }

    #[test]
    fn an_arc_is_an_open_arc_on_a_circle() {
        let drawn = DrawnShape::Arc {
            centre: Point::new(0.0, 0.0),
            radius: Length::from_mm(20.0),
            start: Angle::from_radians(0.5),
            sweep: Angle::from_radians(1.5),
        };
        let Some(BuiltShape::Primitive {
            shape:
                Shape::Ellipse {
                    frame,
                    arc: Some(arc),
                    ..
                },
            ..
        }) = build_shape(&drawn)
        else {
            panic!();
        };
        assert_eq!(frame.rx, frame.ry);
        assert_eq!(arc.kind, ArcKind::Arc);
        assert!((arc.sweep().as_radians() - 1.5).abs() < 1e-9);
    }

    #[test]
    fn a_star_has_five_points_and_its_ratio() {
        let drawn = DrawnShape::Star {
            centre: Point::new(0.0, 0.0),
            radius: Length::from_mm(20.0),
            angle: Angle::from_radians(-1.0),
            ratio: 0.4,
        };
        let Some(BuiltShape::Primitive {
            shape:
                Shape::Star {
                    point_count,
                    inner_ratio,
                    ..
                },
            ..
        }) = build_shape(&drawn)
        else {
            panic!();
        };
        assert_eq!(point_count.get(), 5);
        assert!((inner_ratio.get() - 0.4).abs() < 1e-12);
    }
}
