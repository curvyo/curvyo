//! Places a dimension's extension lines, dimension line, arrows and text at screen-constant sizes (AC31).
//!
//! Input and output are document points; every size below is in screen pixels and is turned into
//! millimetres with the view scale, so the marks keep their size at every zoom (UX notes revision 2,
//! section 7, "Dimension anatomy").
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]
use curvyo_document_core::{Length, Point, Vec2, ViewTransform};

#[path = "dimension_layout_text.rs"]
mod text;
use text::{break_around_text, free_text, text_clear, text_half_px};
#[path = "dimension_layout_projected.rs"]
mod projected;
use projected::projected;

/// Gap between the measured geometry and the start of an extension line.
const EXTENSION_GAP_PX: f64 = 4.0;
/// How far an extension line runs past the dimension line.
const EXTENSION_OVERRUN_PX: f64 = 4.0;
/// The offset of a new linear dimension from its geometry.
const FIRST_RANK_PX: f64 = 24.0;
/// The distance between two stacked ranks.
const RANK_STEP_PX: f64 = 20.0;
/// Below this span the arrows flip outside and the text moves beside the line end; a longer
/// span also needs room for the text between the arrowheads.
const INSIDE_ARROWS_MIN_PX: f64 = 56.0;
/// Below this span the arrows become ticks.
const ARROWS_MIN_PX: f64 = 24.0;
/// Length of the outside part of a flipped dimension line.
const FLIPPED_TAIL_PX: f64 = 12.0;
/// Room an arrowhead takes at each end of the dimension line, kept free of the text.
const ARROW_ROOM_PX: f64 = 8.0;
/// Half length of a tick on a very small span.
const TICK_HALF_PX: f64 = 3.0;
/// Clearance between the circle and the nearest edge of a radius or diameter text box.
const LEADER_GAP_PX: f64 = 6.0;
/// Default radius of an angle arc.
const ANGLE_RADIUS_PX: f64 = 40.0;
/// Distance of angle text beyond its arc.
const ANGLE_TEXT_PX: f64 = 14.0;
/// Below this length in millimetres a direction is undefined.
const DIRECTION_TOLERANCE_MM: f64 = 1e-9;

/// The measured geometry of one dimension, in document coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DimensionGeometry {
    /// A length or distance between two points, measured along the line through them.
    Linear {
        /// First measured point.
        from: Point,
        /// Second measured point.
        to: Point,
    },
    /// A horizontal or vertical distance between two points, measured along a fixed direction:
    /// the dimension line runs along it, the extension lines stand perpendicular to it.
    Projected {
        /// First measured point.
        from: Point,
        /// Second measured point.
        to: Point,
        /// The measured direction (the sketch's X or Y axis in document coordinates).
        along: Vec2,
    },
    /// A circle or arc radius, with the default leader direction.
    Radius {
        /// Circle centre.
        center: Point,
        /// Radius in document millimetres.
        radius: Length,
        /// Leader direction when no label position is stored.
        toward: Vec2,
    },
    /// A circle or arc diameter, with the default line direction.
    Diameter {
        /// Circle centre.
        center: Point,
        /// Radius in document millimetres.
        radius: Length,
        /// Line direction when no label position is stored.
        toward: Vec2,
    },
    /// An angle between two rays from a vertex.
    Angle {
        /// Where the two lines meet.
        vertex: Point,
        /// Direction of the first ray.
        first: Vec2,
        /// Direction of the second ray.
        second: Vec2,
    },
}

/// One dimension to lay out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DimensionItem {
    /// What is measured.
    pub geometry: DimensionGeometry,
    /// The stored text position, if the maker placed or dragged it.
    pub label: Option<Point>,
    /// The number of characters of the text, for the overlap estimate.
    pub text_chars: usize,
}

/// A filled arrowhead: its tip and the unit direction from the tip toward its tail.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DimensionArrow {
    /// Where the arrow points to.
    pub tip: Point,
    /// Unit direction from the tip back to the tail.
    pub back: Vec2,
}

/// The marks of one laid-out dimension, in document coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct DimensionMarks {
    /// Extension lines, dimension line, leaders and ticks.
    pub lines: Vec<(Point, Point)>,
    /// Arrowheads; empty when the span is drawn with ticks.
    pub arrows: Vec<DimensionArrow>,
    /// The centre of the value text.
    pub text: Point,
    /// The stacking rank a linear dimension without stored label got.
    pub rank: usize,
}

/// Lays out every dimension, stacking unlabelled linear ones on the same line into ranks and
/// sliding a text that would overlap an earlier one along its own line.
#[must_use]
pub fn layout_dimensions(items: &[DimensionItem], view: ViewTransform) -> Vec<DimensionMarks> {
    let px = 1.0 / view.scale();
    let mut out: Vec<DimensionMarks> = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let mut rank = shared_line_rank(items, index, px);
        let mut marks = layout_dimension(item, item.label, rank, px);
        if item.label.is_none() {
            for _ in 0..4 {
                if let Some(free) = free_text(item, &marks, &out[..index], items, px) {
                    if free != marks.text {
                        // Laid out again at the free place: kept between the extension lines.
                        marks = layout_dimension(item, Some(free), rank, px);
                        marks.rank = rank;
                    }
                    break;
                }
                if !matches!(
                    item.geometry,
                    DimensionGeometry::Linear { .. } | DimensionGeometry::Projected { .. }
                ) {
                    break;
                }
                rank += 1;
                marks = layout_dimension(item, None, rank, px);
            }
        }
        break_around_text(&mut marks, item.text_chars, px);
        out.push(marks);
    }
    out
}

/// Lays out one dimension; `px` is document millimetres per screen pixel.
#[must_use]
fn layout_dimension(
    item: &DimensionItem,
    label: Option<Point>,
    rank: usize,
    px: f64,
) -> DimensionMarks {
    let text = text_half_px(item.text_chars);
    match item.geometry {
        DimensionGeometry::Linear { from, to } => {
            linear((from, to), label, (rank, item.text_chars), px)
        }
        DimensionGeometry::Projected { from, to, along } => {
            projected((from, to), along, label, (rank, item.text_chars), px)
        }
        DimensionGeometry::Radius {
            center,
            radius,
            toward,
        } => radius_marks(center, (radius.as_mm(), toward), text, label, px),
        DimensionGeometry::Diameter {
            center,
            radius,
            toward,
        } => diameter_marks(center, (radius.as_mm(), toward), text, label, px),
        DimensionGeometry::Angle {
            vertex,
            first,
            second,
        } => angle_marks(vertex, first, second, label, px),
    }
}

fn unit(v: Vec2, fallback: Vec2) -> Vec2 {
    if v.length() <= DIRECTION_TOLERANCE_MM {
        fallback
    } else {
        v.normalized_to(1.0)
    }
}
fn dot(a: Vec2, b: Vec2) -> f64 {
    a.x * b.x + a.y * b.y
}
fn at(origin: Point, direction: Vec2, distance: f64) -> Point {
    origin.translated(direction.scaled(distance))
}

/// The side a linear dimension stands on: above a horizontal line, left of a vertical one.
fn linear_frame(from: Point, to: Point) -> (Vec2, Vec2, f64) {
    let along = unit(from.vector_to(to), Vec2::new(1.0, 0.0));
    let mut normal = Vec2::new(along.y, -along.x);
    if normal.y > DIRECTION_TOLERANCE_MM
        || (normal.y.abs() <= DIRECTION_TOLERANCE_MM && normal.x > 0.0)
    {
        normal = normal.negated();
    }
    (along, normal, from.vector_to(to).length())
}

fn linear(
    (from, to): (Point, Point),
    label: Option<Point>,
    (rank, chars): (usize, usize),
    px: f64,
) -> DimensionMarks {
    let (along, normal, length) = linear_frame(from, to);
    #[allow(clippy::cast_precision_loss)] // a rank is a small count
    let offset = label.map_or((FIRST_RANK_PX + RANK_STEP_PX * rank as f64) * px, |l| {
        dot(from.vector_to(l), normal)
    });
    let side = if offset < 0.0 { -1.0 } else { 1.0 };
    let a = at(from, normal, offset);
    let b = at(to, normal, offset);
    let mut lines = Vec::new();
    if offset.abs() > EXTENSION_GAP_PX * px {
        for base in [from, to] {
            lines.push((
                at(base, normal, side * EXTENSION_GAP_PX * px),
                at(base, normal, offset + side * EXTENSION_OVERRUN_PX * px),
            ));
        }
    }
    let stored = label.map(|l| dot(from.vector_to(l), along));
    let t = text_along(length, stored, text_clear(chars, along, px), px);
    let mut text = at(a, along, t);
    let arrows = span_marks(&mut lines, (a, b), (along, normal), (length, t), px);
    if !text.x.is_finite() || !text.y.is_finite() {
        text = a;
    }
    DimensionMarks {
        lines,
        arrows,
        text,
        rank,
    }
}

/// Where the text centre sits along a dimension line of `length` from its first end: between
/// the extension lines, at the `stored` place kept clear of them and of the arrowheads, when the
/// span holds the arrows and the text; else beside the end nearer the stored place (the second
/// by default) one tail out, so the line's own continuation is its leader (0066 AC49). `clear`
/// is how far the text box reaches along the line.
fn text_along(length: f64, stored: Option<f64>, clear: f64, px: f64) -> f64 {
    let room = clear + ARROW_ROOM_PX * px;
    if length / px >= INSIDE_ARROWS_MIN_PX && length >= 2.0 * room {
        return stored.map_or(length / 2.0, |t| t.clamp(room, length - room));
    }
    let beside = FLIPPED_TAIL_PX * px + clear;
    if stored.is_some_and(|t| t < length / 2.0) {
        -beside
    } else {
        length + beside
    }
}

/// Adds the dimension line from `a` to `b` (reaching the text at `t` along it) and returns its
/// arrowheads: inside on a wide span, flipped outside on a small one, ticks on a tiny one.
fn span_marks(
    lines: &mut Vec<(Point, Point)>,
    (a, b): (Point, Point),
    (along, normal): (Vec2, Vec2),
    (length, t): (f64, f64),
    px: f64,
) -> Vec<DimensionArrow> {
    let span = length / px;
    let mut arrows = Vec::new();
    if span >= INSIDE_ARROWS_MIN_PX {
        lines.push((at(a, along, t.min(0.0)), at(a, along, t.max(length))));
        arrows.push(DimensionArrow {
            tip: a,
            back: along,
        });
        arrows.push(DimensionArrow {
            tip: b,
            back: along.negated(),
        });
    } else if span >= ARROWS_MIN_PX {
        let tail = FLIPPED_TAIL_PX * px;
        lines.push((
            at(a, along, (-tail).min(t)),
            at(a, along, (length + tail).max(t)),
        ));
        arrows.push(DimensionArrow {
            tip: a,
            back: along.negated(),
        });
        arrows.push(DimensionArrow {
            tip: b,
            back: along,
        });
    } else {
        lines.push((at(a, along, t.min(0.0)), at(a, along, t.max(length))));
        let slant = unit(Vec2::new(along.x + normal.x, along.y + normal.y), along);
        for end in [a, b] {
            lines.push((
                at(end, slant, -TICK_HALF_PX * px),
                at(end, slant, TICK_HALF_PX * px),
            ));
        }
    }
    arrows
}

/// How far past the circle a text centre sits so its box, of half size `text` in screen pixels,
/// keeps `LEADER_GAP_PX` clear of the circle along `direction` (UX notes revision 2 review,
/// change 1: an "R 3.44 mm" never lies on the outline).
fn leader_text_px(direction: Vec2, text: (f64, f64)) -> f64 {
    LEADER_GAP_PX + direction.x.abs() * text.0 + direction.y.abs() * text.1
}

fn radius_marks(
    center: Point,
    (radius, toward): (f64, Vec2),
    text_px: (f64, f64),
    label: Option<Point>,
    px: f64,
) -> DimensionMarks {
    let direction = label.map_or_else(
        || unit(toward, Vec2::new(1.0, -1.0).normalized_to(1.0)),
        |l| unit(center.vector_to(l), toward),
    );
    let rim = at(center, direction, radius);
    let text = label.unwrap_or_else(|| at(rim, direction, leader_text_px(direction, text_px) * px));
    let outside = center.vector_to(text).length() >= radius;
    let (line, back) = if outside {
        ((rim, text), direction)
    } else {
        ((center, rim), direction.negated())
    };
    DimensionMarks {
        lines: vec![line],
        arrows: vec![DimensionArrow { tip: rim, back }],
        text,
        rank: 0,
    }
}

fn diameter_marks(
    center: Point,
    (radius, toward): (f64, Vec2),
    text_px: (f64, f64),
    label: Option<Point>,
    px: f64,
) -> DimensionMarks {
    let direction = label.map_or_else(
        || unit(toward, Vec2::new(1.0, -1.0).normalized_to(1.0)),
        |l| unit(center.vector_to(l), toward),
    );
    let near = at(center, direction, -radius);
    let far = at(center, direction, radius);
    let text = label.unwrap_or_else(|| at(far, direction, leader_text_px(direction, text_px) * px));
    let reach = dot(center.vector_to(text), direction).max(radius);
    DimensionMarks {
        lines: vec![(near, at(center, direction, reach))],
        arrows: vec![
            DimensionArrow {
                tip: near,
                back: direction,
            },
            DimensionArrow {
                tip: far,
                back: direction.negated(),
            },
        ],
        text,
        rank: 0,
    }
}

fn angle_marks(
    vertex: Point,
    first: Vec2,
    second: Vec2,
    label: Option<Point>,
    px: f64,
) -> DimensionMarks {
    let mut e1 = unit(first, Vec2::new(1.0, 0.0));
    let mut e2 = unit(second, Vec2::new(0.0, -1.0));
    let mut sweep = libm::atan2(e1.x * e2.y - e1.y * e2.x, dot(e1, e2));
    if sweep < 0.0 {
        std::mem::swap(&mut e1, &mut e2);
        sweep = -sweep;
    }
    let radius = label.map_or(ANGLE_RADIUS_PX * px, |l| {
        vertex.vector_to(l).length().max(ANGLE_RADIUS_PX * px / 2.0)
    });
    let start = libm::atan2(e1.y, e1.x);
    let point_at = |angle: f64| {
        at(
            vertex,
            Vec2::new(libm::cos(angle), libm::sin(angle)),
            radius,
        )
    };
    // invariant: a sweep in [0, PI] gives at most 32 segments of at most 0.1 rad.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let steps = ((sweep / 0.1).ceil() as usize).clamp(2, 32);
    #[allow(clippy::cast_precision_loss)] // at most 32 steps
    let lines = (0..steps)
        .map(|i| {
            let a = start + sweep * i as f64 / steps as f64;
            let b = start + sweep * (i + 1) as f64 / steps as f64;
            (point_at(a), point_at(b))
        })
        .collect();
    let end = start + sweep;
    let tangent_start = Vec2::new(-libm::sin(start), libm::cos(start));
    let tangent_end = Vec2::new(libm::sin(end), -libm::cos(end));
    let middle = start + sweep / 2.0;
    let text = label.unwrap_or_else(|| {
        at(
            vertex,
            Vec2::new(libm::cos(middle), libm::sin(middle)),
            radius + ANGLE_TEXT_PX * px,
        )
    });
    DimensionMarks {
        lines,
        arrows: vec![
            DimensionArrow {
                tip: point_at(start),
                back: tangent_start,
            },
            DimensionArrow {
                tip: point_at(end),
                back: tangent_end,
            },
        ],
        text,
        rank: 0,
    }
}

/// The rank of an unlabelled linear dimension: one more than the earlier unlabelled linear
/// dimensions measured along the same line with overlapping spans.
fn shared_line_rank(items: &[DimensionItem], index: usize, px: f64) -> usize {
    let DimensionGeometry::Linear { from, to } = items[index].geometry else {
        return 0;
    };
    if items[index].label.is_some() {
        return 0;
    }
    let (along, normal, length) = linear_frame(from, to);
    items[..index]
        .iter()
        .filter(|other| other.label.is_none())
        .filter(|other| {
            let DimensionGeometry::Linear { from: f, to: t } = other.geometry else {
                return false;
            };
            let on_line = |p: Point| dot(from.vector_to(p), normal).abs() <= px;
            let (s0, s1) = (dot(from.vector_to(f), along), dot(from.vector_to(t), along));
            on_line(f) && on_line(t) && s0.max(s1) > 0.0 && s0.min(s1) < length
        })
        .count()
}

#[cfg(test)]
#[path = "dimension_layout_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "dimension_layout_glitch_tests.rs"]
mod glitch_tests;
