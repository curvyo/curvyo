//! The `curvyo:` shadow data of an imported leaf, kept only where the standard SVG next to it
//! still agrees (`specs/0024-svg-import-export` criteria 57, 66, 140, 142 and 149): exact stroke
//! width and dash list, the stored markers, and the primitive a `<path>` or Inkscape star stands
//! for. Otherwise the standard SVG wins and the shadow value is dropped.
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

use curvyo_document_core::{
    Angle, CornerRadii, Curve, DashPattern, EllipseFrame, InnerRatio, Length, MarkerCount,
    MarkerPlace, Markers, Point, PointCount, Randomized, RectBounds, Rounded, Seed, Shape,
    StarFrame, Style,
};
use curvyo_svg_core::{LeafKind, MarkerShape, ShadowKind, ShadowMarkers, SvgLeaf};
use kurbo::{Affine, BezPath};

use crate::svg_import_match::draws;

/// How far an exact length may be from the standard one and still be kept (criterion 57).
pub(crate) const LENGTH_AGREEMENT_MM: f64 = 1e-6;

/// Applies the agreeing shadow values of `leaf` to `style` (criteria 57, 142).
pub(crate) fn apply_shadow_style(leaf: &SvgLeaf, style: &mut Style) {
    let shadow = &leaf.shadow;
    let standard_width = leaf.style.stroke_width_mm;
    if let (Some(exact), Some(standard)) = (shadow.stroke_width, standard_width)
        && exact > 0.0
        && (exact - standard).abs() <= LENGTH_AGREEMENT_MM
    {
        style.stroke.width = Length::from_mm(exact);
    }
    let width = style.stroke.width.as_mm();
    let standard = standard_width.unwrap_or(width);
    if let Some(exact) = &shadow.dash
        && exact.len() == leaf.style.dash.len()
        && exact
            .iter()
            .zip(&leaf.style.dash)
            .all(|(a, b)| (a * width - b * standard).abs() <= LENGTH_AGREEMENT_MM)
        && let Ok(dash) = DashPattern::new(exact.clone())
    {
        style.stroke.dash = dash;
    }
    // The attribute fits a pattern the file has, on a stroke the file draws (`0180` criterion 16).
    if shadow.dash_fit && leaf.style.stroke.is_some() && !leaf.style.dash.is_empty() {
        style.stroke.dash_fit = true;
    }
    if let Some(markers) = shadow.markers
        && leaf.style.stroke.is_some()
    {
        style.stroke.markers = agreeing_markers(markers, leaf);
    }
}

fn shape_of(shape: Option<MarkerShape>) -> curvyo_document_core::MarkerShape {
    match shape {
        None => curvyo_document_core::MarkerShape::None,
        Some(MarkerShape::Arrow) => curvyo_document_core::MarkerShape::Arrow,
        Some(MarkerShape::Dot) => curvyo_document_core::MarkerShape::Dot,
    }
}

/// The stored markers with every slot that SVG draws (criterion 141 (b)) and whose `marker-*`
/// reference is gone set to none (criterion 142).
fn agreeing_markers(markers: ShadowMarkers, leaf: &SvgLeaf) -> Markers {
    let representable = match &leaf.kind {
        LeafKind::Path { path, .. } => single_open_outline(path),
        _ => false,
    };
    let [start_ref, mid_ref, end_ref] = leaf.marker_refs;
    let keep = |shape: Option<MarkerShape>, present: bool| {
        if representable && !present {
            None
        } else {
            shape
        }
    };
    let mid_drawn_by_svg = markers.at_nodes;
    Markers {
        start: shape_of(keep(markers.start, start_ref)),
        mid: shape_of(if mid_drawn_by_svg {
            keep(markers.middle, mid_ref)
        } else {
            markers.middle
        }),
        end: shape_of(keep(markers.end, end_ref)),
        mid_place: if markers.at_nodes {
            MarkerPlace::AtNodes
        } else {
            MarkerPlace::Spaced
        },
        mid_count: MarkerCount::new(markers.count).unwrap_or_default(),
    }
}

/// Whether `path` is one open outline of two or more nodes (criterion 141 (b)).
pub(crate) fn single_open_outline(path: &BezPath) -> bool {
    let elements = path.elements();
    let moves = elements
        .iter()
        .filter(|e| matches!(e, kurbo::PathEl::MoveTo(_)))
        .count();
    let closed = elements
        .iter()
        .any(|e| matches!(e, kurbo::PathEl::ClosePath));
    moves == 1 && !closed && elements.len() >= 2
}

/// The primitive the shadow data of `leaf` names, after `placement`, when its outline draws the
/// leaf's `d` within 0.001 mm (criteria 57, 140); `None` otherwise.
pub(crate) fn shadow_primitive(leaf: &SvgLeaf, placement: Affine) -> Option<(Shape, Angle)> {
    let drawn = match &leaf.kind {
        LeafKind::Path { path, .. } | LeafKind::Star { path, .. } => placement * path.clone(),
        LeafKind::Arc { fine, .. } => placement * fine.clone()?,
        other => placement * other.outline_mm()?,
    };
    let kind = match (&leaf.kind, leaf.shadow.kind) {
        (_, Some(kind)) => kind,
        (LeafKind::Star { star, .. }, None) if star.flat => ShadowKind::Polygon,
        (LeafKind::Star { .. }, None) => ShadowKind::Star,
        (LeafKind::Rect { .. }, None) => ShadowKind::Rectangle,
        (LeafKind::Ellipse { .. }, None) => ShadowKind::Ellipse,
        (LeafKind::Arc { arc, .. }, None) => {
            let frame = leaf.shadow.frame.as_deref()?;
            return arc_by_frame(arc, frame, placement, &drawn);
        }
        (_, None) => return None,
    };
    let frame = leaf.shadow.frame.as_deref()?;
    let shift = placement.translation();
    let center = |x: f64, y: f64| Point::new(x + shift.x, y + shift.y);
    let curve = |value: f64| Curve::new(value);
    let (shape, rotation) = match (kind, frame) {
        (ShadowKind::Rectangle, &[cx, cy, w, h, rotation]) => {
            let [tl, tr, br, bl] = match (&leaf.kind, leaf.shadow.radii) {
                // A `<rect>` draws one radius: the exact radii only when all four are that one
                // (ADR 0018 point 9).
                (LeafKind::Rect { rx, matrix, .. }, radii) => {
                    let drawn = rx * matrix.determinant().abs().sqrt();
                    match radii {
                        Some(exact)
                            if exact.iter().all(|r| {
                                (r - drawn).abs() <= crate::svg_import_match::MATCH_MM
                            }) =>
                        {
                            exact
                        }
                        _ => [drawn; 4],
                    }
                }
                (_, Some(radii)) => radii,
                _ => return None,
            };
            let corner_radii = CornerRadii {
                tl: Length::from_mm(tl),
                tr: Length::from_mm(tr),
                br: Length::from_mm(br),
                bl: Length::from_mm(bl),
            };
            let c = center(cx, cy);
            let bounds = RectBounds {
                origin: Point::new(c.x - w / 2.0, c.y - h / 2.0),
                width: Length::from_mm(w),
                height: Length::from_mm(h),
            };
            (
                Shape::Rect {
                    bounds,
                    corner_radii,
                },
                rotation,
            )
        }
        (
            ShadowKind::Ellipse,
            &[cx, cy, rx, ry, rotation, k] | &[cx, cy, rx, ry, rotation, k, _],
        ) => (
            Shape::Ellipse {
                frame: EllipseFrame {
                    center: center(cx, cy),
                    rx: Length::from_mm(rx),
                    ry: Length::from_mm(ry),
                },
                arc: None,
                curve: curve(k)?,
                // The seventh number is Rounded (absent in the older six-number form: 0).
                rounded: frame
                    .get(6)
                    .and_then(|&q| curvyo_document_core::Rounded::new(q))
                    .unwrap_or(curvyo_document_core::Rounded::ZERO),
            },
            rotation,
        ),
        (ShadowKind::Polygon | ShadowKind::Star, numbers) => {
            ring_by_numbers(kind, numbers, &center, &curve)?
        }
        _ => return None,
    };
    let finite = numbers_are_sane(kind, frame);
    let rotation = Angle::from_radians(rotation);
    let agrees = match &leaf.kind {
        // A `<rect>` draws true circular corners, the model's outline cubic ones: its numbers are
        // compared instead (criterion 57: geometry within 1e-3 mm).
        LeafKind::Rect { rect, matrix, .. } => {
            rect_agrees(&shape, rotation, *rect, placement * *matrix)
        }
        _ => draws(&shape, rotation, &drawn),
    };
    (finite && agrees).then_some((shape, rotation))
}

/// Whether every shadow number is finite and every length or angle within 1e7. The seed that ends
/// a randomized polygon's (10 numbers) or star's (11) shadow is a 32-bit number, not a length:
/// `ring_by_numbers` checked it, the bound is for the others.
fn numbers_are_sane(kind: ShadowKind, frame: &[f64]) -> bool {
    let seeded = matches!(
        (kind, frame.len()),
        (ShadowKind::Polygon, 10) | (ShadowKind::Star, 11)
    );
    let measured = if seeded {
        &frame[..frame.len() - 1]
    } else {
        frame
    };
    frame.iter().all(|v| v.is_finite()) && measured.iter().all(|v| v.abs() <= 1e7)
}

/// Whether the rectangle `shape` turned by `rotation` is the `<rect>` `rect` under `m` within
/// 0.001 mm and 1e-6 rad.
fn rect_agrees(shape: &Shape, rotation: Angle, rect: kurbo::Rect, m: Affine) -> bool {
    let Shape::Rect { bounds, .. } = shape else {
        return false;
    };
    let [a, b, _, _, _, _] = m.as_coeffs();
    let scale = m.determinant().abs().sqrt();
    let c = m * rect.center();
    let near = |x: f64, y: f64| (x - y).abs() <= crate::svg_import_match::MATCH_MM;
    let turn = (libm::atan2(b, a) - rotation.as_radians()).rem_euclid(std::f64::consts::TAU);
    let turn_ok = turn.min(std::f64::consts::TAU - turn) <= 1e-6;
    near(c.x, bounds.origin.x + bounds.width.as_mm() / 2.0)
        && near(c.y, bounds.origin.y + bounds.height.as_mm() / 2.0)
        && near(rect.width() * scale, bounds.width.as_mm())
        && near(rect.height() * scale, bounds.height.as_mm())
        && turn_ok
        && m.determinant() > 0.0
}

/// An arc by its frame `cx cy rx ry rotation start end` (radians), its kind from the Inkscape
/// data, when it draws `drawn` within 0.001 mm.
fn arc_by_frame(
    arc: &curvyo_svg_core::ArcData,
    frame: &[f64],
    placement: Affine,
    drawn: &BezPath,
) -> Option<(Shape, Angle)> {
    let &[cx, cy, rx, ry, rotation, start, end] = frame else {
        return None;
    };
    let kind = match (arc.arc_type.as_deref(), arc.open) {
        (Some("slice"), _) | (None, false) => curvyo_document_core::ArcKind::Pie,
        (Some("arc"), _) | (None, true) => curvyo_document_core::ArcKind::Arc,
        (Some("chord"), _) => curvyo_document_core::ArcKind::Chord,
        _ => return None,
    };
    if !frame.iter().all(|v| v.is_finite() && v.abs() <= 1e7) {
        return None;
    }
    let shift = placement.translation();
    let shape = Shape::Ellipse {
        frame: EllipseFrame {
            center: Point::new(cx + shift.x, cy + shift.y),
            rx: Length::from_mm(rx),
            ry: Length::from_mm(ry),
        },
        arc: Some(curvyo_document_core::EllipseArc::new(
            Angle::from_radians(start),
            Angle::from_radians(end),
            kind,
        )?),
        curve: Curve::ELLIPSE_DEFAULT,
        rounded: curvyo_document_core::Rounded::ZERO,
    };
    let rotation = Angle::from_radians(rotation);
    draws(&shape, rotation, drawn).then_some((shape, rotation))
}

/// A polygon or star by its shadow numbers: `cx cy radius count angle rotation curve [ratio]` with
/// `Rounded` appended since `specs/0145-shape-spiro-handles` and, for a randomized shape only,
/// `Randomized` and its seed (the forms without them read as 0), and the rotation.
fn ring_by_numbers(
    kind: ShadowKind,
    numbers: &[f64],
    center: &dyn Fn(f64, f64) -> Point,
    curve: &dyn Fn(f64) -> Option<Curve>,
) -> Option<(Shape, f64)> {
    let polygon = kind == ShadowKind::Polygon;
    let (head, rest) = numbers.split_first_chunk::<7>()?;
    let &[cx, cy, radius, count_value, angle, rotation, k] = head;
    // After Curve (and the ratio of a star): Rounded, then Randomized and its seed (slice 3).
    let (ratio, rounded, random) = match (polygon, rest) {
        (true, []) => (None, 0.0, None),
        (true, &[q]) => (None, q, None),
        (true, &[q, r, seed]) => (None, q, Some((r, seed))),
        (false, &[ratio]) => (Some(ratio), 0.0, None),
        (false, &[ratio, q]) => (Some(ratio), q, None),
        (false, &[ratio, q, r, seed]) => (Some(ratio), q, Some((r, seed))),
        _ => return None,
    };
    let randomized = match random {
        None => Randomized::ZERO,
        Some((r, seed)) => Randomized::new(r, Seed::new(whole_u32(seed)?))?,
    };
    let (frame, point_count) = (
        star_frame(center(cx, cy), radius, angle),
        count(count_value)?,
    );
    let (curve, rounded) = (curve(k)?, Rounded::new(rounded)?);
    let shape = match ratio {
        None => Shape::Polygon {
            randomized,
            frame,
            point_count,
            curve,
            rounded,
        },
        Some(ratio) => Shape::Star {
            randomized,
            frame,
            point_count,
            inner_ratio: InnerRatio::new(ratio).ok()?,
            curve,
            rounded,
        },
    };
    Some((shape, rotation))
}

fn star_frame(center: Point, radius: f64, angle: f64) -> StarFrame {
    StarFrame {
        center,
        radius: Length::from_mm(radius),
        angle: Angle::from_radians(angle),
    }
}

/// A seed written as a number: a whole number of 32 bits.
fn whole_u32(value: f64) -> Option<u32> {
    if value.fract() != 0.0 || !(0.0..=f64::from(u32::MAX)).contains(&value) {
        return None;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // checked just above
    Some(value as u32)
}

/// A point count written as a number.
fn count(value: f64) -> Option<PointCount> {
    if value.fract() != 0.0 || !(0.0..=f64::from(u32::MAX)).contains(&value) {
        return None;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // checked just above
    PointCount::new(value as u32).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use curvyo_svg_core::{LeafStyle, Paint, Shadow};

    fn leaf(stroke: bool, dash: &[f64], dash_fit: bool) -> SvgLeaf {
        let paint = Paint {
            rgb: [0, 0, 0],
            opacity: 1.0,
        };
        SvgLeaf {
            kind: LeafKind::Path {
                path: BezPath::new(),
                node_types: None,
            },
            style: LeafStyle {
                fill: None,
                fill_gradient: None,
                even_odd: false,
                stroke: stroke.then_some(paint),
                stroke_width_mm: Some(1.0),
                dash: dash.to_vec(),
                cap: None,
                join: None,
            },
            shadow: Shadow {
                dash_fit,
                ..Shadow::default()
            },
            marker_refs: [false; 3],
        }
    }

    fn fit_after(leaf: &SvgLeaf) -> bool {
        let mut style = Style::default();
        style.stroke.dash_fit = false;
        apply_shadow_style(leaf, &mut style);
        style.stroke.dash_fit
    }

    #[test]
    fn ac16_attribute_turns_the_fit_on_for_a_dashed_stroke() {
        assert!(fit_after(&leaf(true, &[6.0, 4.0], true)));
        assert!(!fit_after(&leaf(true, &[6.0, 4.0], false)));
    }

    #[test]
    fn ac16_attribute_without_a_pattern_or_a_stroke_changes_nothing() {
        assert!(!fit_after(&leaf(true, &[], true)));
        assert!(!fit_after(&leaf(false, &[6.0, 4.0], true)));
    }
}
