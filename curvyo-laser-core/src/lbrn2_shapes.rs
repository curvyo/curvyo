//! The shapes of a `.lbrn2` file (criteria 3 to 8 and 12, `plan.md` R4, R7 to R11): rectangles,
//! ellipses, paths, texts and groups with their own matrices, the rest skipped and counted.

use curvyo_document_core::{Affine, Length, MATRIX_ENTRY_LIMIT, Point};
use roxmltree::Node;

use super::paths::read_contours;
use super::xml::{Reader, child, number};
use super::{FieldName, LbrnError, LbrnFault, MAX_GROUP_LEVELS, MAX_XML_DEPTH, ShapeName, Skipped};

/// One shape, its matrix mapping its own millimetres into its parent's (the file's for a
/// top-level shape).
#[derive(Debug, Clone, PartialEq)]
pub enum LbrnShape {
    /// A group with its children in z-order.
    Group {
        /// Its matrix.
        matrix: Affine,
        /// Its children.
        children: Vec<LbrnShape>,
    },
    /// A rectangle centred on its origin.
    Rect {
        /// Its matrix.
        matrix: Affine,
        /// Its layer index.
        layer: u8,
        /// Its width.
        width: Length,
        /// Its height.
        height: Length,
        /// Its corner radius, at most half the shorter side.
        radius: Length,
    },
    /// An ellipse centred on its origin.
    Ellipse {
        /// Its matrix.
        matrix: Affine,
        /// Its layer index.
        layer: u8,
        /// Its radius along x.
        rx: Length,
        /// Its radius along y.
        ry: Length,
    },
    /// A path of one or more contours.
    Path {
        /// Its matrix.
        matrix: Affine,
        /// Its layer index.
        layer: u8,
        /// Its contours, at least one.
        contours: Vec<LbrnContour>,
    },
    /// A text.
    Text {
        /// Its matrix; its origin is the left end of the first baseline, y up.
        matrix: Affine,
        /// Its layer index.
        layer: u8,
        /// Its values.
        text: LbrnText,
    },
}

/// One contour of a path in the shape's own millimetres (y up).
#[derive(Debug, Clone, PartialEq)]
pub struct LbrnContour {
    /// Where it starts.
    pub start: Point,
    /// Its pieces in order; a closed contour's last piece ends on `start`.
    pub segments: Vec<LbrnSegment>,
    /// Whether it is closed.
    pub closed: bool,
}

/// One piece of a contour.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LbrnSegment {
    /// A straight line to the point.
    Line(Point),
    /// A cubic with two control points to the point.
    Cubic(Point, Point, Point),
}

/// The values of a text (`plan.md` R9).
#[derive(Debug, Clone, PartialEq)]
pub struct LbrnText {
    /// The font family.
    pub family: String,
    /// The weight, 100 to 900.
    pub weight: u16,
    /// Whether it is italic.
    pub italic: bool,
    /// The cap height.
    pub height: Length,
    /// The string, lines separated by `\n`.
    pub string: String,
    /// The horizontal alignment about the origin.
    pub align: LbrnTextAlign,
    /// The glyph outlines the file keeps, in the text's own millimetres; empty when none.
    pub backup: Vec<LbrnContour>,
}

/// A text's horizontal alignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LbrnTextAlign {
    /// Lines start at the origin.
    Left,
    /// Lines are centred on the origin.
    Centre,
    /// Lines end at the origin.
    Right,
}

impl LbrnShape {
    /// The shape with `outer` applied after its own matrix.
    fn under(mut self, outer: Affine) -> Self {
        let (Self::Group { matrix, .. }
        | Self::Rect { matrix, .. }
        | Self::Ellipse { matrix, .. }
        | Self::Path { matrix, .. }
        | Self::Text { matrix, .. }) = &mut self;
        *matrix = outer.compose(*matrix);
        self
    }
}

/// The shapes of the `Shape` elements `nodes` at XML depth `depth` inside `levels` groups.
pub(super) fn read_shapes(
    reader: &mut Reader<'_, '_>,
    nodes: &[Node<'_, '_>],
    depth: usize,
    levels: usize,
) -> Result<Vec<LbrnShape>, LbrnError> {
    let mut out = Vec::new();
    for &node in nodes {
        if depth > MAX_XML_DEPTH {
            return Err(reader.fault(node, LbrnFault::TooDeep));
        }
        if node.tag_name().name() != "Shape" {
            reader.skip(Skipped::UnknownElement);
            continue;
        }
        if child(node, "Tabs").is_some() {
            reader.skip(Skipped::TabSet);
        }
        match node.attribute("Type").unwrap_or_default() {
            "Group" => read_group(reader, node, (depth, levels), &mut out)?,
            "Rect" => out.push(read_rect(reader, node)?),
            "Ellipse" => out.push(read_ellipse(reader, node)?),
            "Path" => out.push(read_path(reader, node)?),
            "Text" => out.push(read_text(reader, node)?),
            "Bitmap" => reader.skip(Skipped::Image),
            "Barcode" => reader.skip(Skipped::Barcode),
            "VirtualArray" => reader.skip(Skipped::Array),
            _ => reader.skip(Skipped::UnknownElement),
        }
    }
    Ok(out)
}

/// A group into `out`: as a group, or beyond [`MAX_GROUP_LEVELS`] its children merged into the
/// parent under its matrix (`plan.md` R11). An empty group is dropped.
fn read_group(
    reader: &mut Reader<'_, '_>,
    node: Node<'_, '_>,
    (depth, levels): (usize, usize),
    out: &mut Vec<LbrnShape>,
) -> Result<(), LbrnError> {
    let matrix = matrix_of(reader, node, ShapeName::Group)?;
    let nodes: Vec<Node<'_, '_>> = child(node, "Children")
        .map(|c| c.children().filter(Node::is_element).collect())
        .unwrap_or_default();
    let children = read_shapes(reader, &nodes, depth + 2, levels + 1)?;
    if children.is_empty() {
        return Ok(());
    }
    if levels >= MAX_GROUP_LEVELS {
        out.extend(children.into_iter().map(|c| c.under(matrix)));
    } else {
        out.push(LbrnShape::Group { matrix, children });
    }
    Ok(())
}

fn read_rect(reader: &Reader<'_, '_>, node: Node<'_, '_>) -> Result<LbrnShape, LbrnError> {
    let name = ShapeName::Rectangle;
    let (matrix, layer) = (
        matrix_of(reader, node, name)?,
        layer_of(reader, node, name)?,
    );
    let width = positive(reader, node, (name, "W", FieldName::Width))?;
    let height = positive(reader, node, (name, "H", FieldName::Height))?;
    let radius = node
        .attribute("Cr")
        .and_then(number)
        .unwrap_or(0.0)
        .clamp(0.0, width.min(height) / 2.0);
    Ok(LbrnShape::Rect {
        matrix,
        layer,
        width: Length::from_mm(width),
        height: Length::from_mm(height),
        radius: Length::from_mm(radius),
    })
}

fn read_ellipse(reader: &Reader<'_, '_>, node: Node<'_, '_>) -> Result<LbrnShape, LbrnError> {
    let name = ShapeName::Ellipse;
    let (matrix, layer) = (
        matrix_of(reader, node, name)?,
        layer_of(reader, node, name)?,
    );
    let rx = positive(reader, node, (name, "Rx", FieldName::Radius))?;
    let ry = positive(reader, node, (name, "Ry", FieldName::Radius))?;
    Ok(LbrnShape::Ellipse {
        matrix,
        layer,
        rx: Length::from_mm(rx),
        ry: Length::from_mm(ry),
    })
}

fn read_path(reader: &Reader<'_, '_>, node: Node<'_, '_>) -> Result<LbrnShape, LbrnError> {
    let name = ShapeName::Path;
    let (matrix, layer) = (
        matrix_of(reader, node, name)?,
        layer_of(reader, node, name)?,
    );
    let no_points = || {
        reader.fault(
            node,
            LbrnFault::Missing {
                shape: name,
                field: FieldName::Points,
            },
        )
    };
    let contours = read_contours(node).ok_or_else(no_points)?;
    if contours.is_empty() {
        return Err(no_points());
    }
    Ok(LbrnShape::Path {
        matrix,
        layer,
        contours,
    })
}

fn read_text(reader: &Reader<'_, '_>, node: Node<'_, '_>) -> Result<LbrnShape, LbrnError> {
    let name = ShapeName::Text;
    let (matrix, layer) = (
        matrix_of(reader, node, name)?,
        layer_of(reader, node, name)?,
    );
    let height = positive(reader, node, (name, "H", FieldName::Height))?;
    let string = node
        .attribute("Str")
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| {
            let field = FieldName::Text;
            reader.fault(node, LbrnFault::Missing { shape: name, field })
        })?;
    let font = node.attribute("Font").unwrap_or_default();
    let mut fields = font.split(',').map(str::trim);
    let family = fields.next().unwrap_or_default().to_owned();
    let qt_weight = fields.nth(3).and_then(|w| w.parse::<u16>().ok());
    let qt_italic = fields.next().is_some_and(|i| i == "1");
    let flag = |key| {
        node.attribute(key)
            .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
    };
    let weight = match (flag("Bold"), qt_weight) {
        (Some(true), _) => 700,
        (None, Some(w)) => css_weight(w),
        (Some(false), _) | (None, None) => 400,
    };
    let align = match node.attribute("HAlign").unwrap_or("0").trim() {
        "1" => LbrnTextAlign::Centre,
        "2" => LbrnTextAlign::Right,
        _ => LbrnTextAlign::Left,
    };
    let backup = child(node, "BackupPath")
        .and_then(read_contours)
        .unwrap_or_default();
    Ok(LbrnShape::Text {
        matrix,
        layer,
        text: LbrnText {
            family,
            weight,
            italic: flag("Italic").unwrap_or(qt_italic),
            height: Length::from_mm(height),
            string: string.replace("\r\n", "\n"),
            align,
            backup,
        },
    })
}

/// A Qt font weight as a CSS weight: Qt 5's 0 to 99 scale (50 normal, 75 bold) or Qt 6's 100
/// to 900.
fn css_weight(qt: u16) -> u16 {
    let css = if qt < 100 {
        match qt {
            0..=12 => 100,
            13..=25 => 200,
            26..=37 => 300,
            38..=56 => 400,
            57..=62 => 500,
            63..=69 => 600,
            70..=80 => 700,
            81..=86 => 800,
            _ => 900,
        }
    } else {
        qt
    };
    css.clamp(100, 900)
}

/// The `XForm` of `node` (`plan.md` R4).
fn matrix_of(
    reader: &Reader<'_, '_>,
    node: Node<'_, '_>,
    shape: ShapeName,
) -> Result<Affine, LbrnError> {
    let Some(xform) = child(node, "XForm") else {
        let field = FieldName::Transform;
        return Err(reader.fault(node, LbrnFault::Missing { shape, field }));
    };
    let entries: Vec<f64> = xform
        .text()
        .unwrap_or_default()
        .split_whitespace()
        .take(7)
        .map(|t| t.parse::<f64>().unwrap_or(f64::NAN))
        .collect();
    match <[f64; 6]>::try_from(entries) {
        Ok(m)
            if m.iter()
                .all(|v| v.is_finite() && v.abs() <= MATRIX_ENTRY_LIMIT) =>
        {
            Ok(Affine::from_array(m))
        }
        _ => Err(reader.fault(xform, LbrnFault::NotANumber)),
    }
}

/// The `CutIndex` of `node`, 0 to 255.
fn layer_of(
    reader: &Reader<'_, '_>,
    node: Node<'_, '_>,
    shape: ShapeName,
) -> Result<u8, LbrnError> {
    node.attribute("CutIndex")
        .and_then(|v| v.trim().parse::<u8>().ok())
        .ok_or_else(|| {
            let field = FieldName::Layer;
            reader.fault(node, LbrnFault::Missing { shape, field })
        })
}

/// The positive number in attribute `key` of `node`.
fn positive(
    reader: &Reader<'_, '_>,
    node: Node<'_, '_>,
    (shape, key, field): (ShapeName, &str, FieldName),
) -> Result<f64, LbrnError> {
    node.attribute(key)
        .and_then(number)
        .filter(|v| *v > 0.0)
        .ok_or_else(|| reader.fault(node, LbrnFault::Missing { shape, field }))
}

/// The right and top edge of `shapes` in file millimetres (the control points of paths, the
/// corners of rectangles' and ellipses' frames, a text's backup outline or its origin);
/// `(0, 0)` for none.
pub(super) fn extent(shapes: &[LbrnShape]) -> (f64, f64) {
    let mut edge = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    visit_points(shapes, Affine::IDENTITY, &mut |p| {
        edge = (edge.0.max(p.x), edge.1.max(p.y));
    });
    let finite = |v: f64| if v.is_finite() { v } else { 0.0 };
    (finite(edge.0), finite(edge.1))
}

fn visit_points(shapes: &[LbrnShape], outer: Affine, f: &mut impl FnMut(Point)) {
    let corners = |m: Affine, w: f64, h: f64, f: &mut dyn FnMut(Point)| {
        for (x, y) in [(-w, -h), (w, -h), (w, h), (-w, h)] {
            f(m.apply_point(Point::new(x, y)));
        }
    };
    let contours = |m: Affine, contours: &[LbrnContour], f: &mut dyn FnMut(Point)| {
        for contour in contours {
            f(m.apply_point(contour.start));
            for segment in &contour.segments {
                match *segment {
                    LbrnSegment::Line(p) => f(m.apply_point(p)),
                    LbrnSegment::Cubic(a, b, p) => {
                        for q in [a, b, p] {
                            f(m.apply_point(q));
                        }
                    }
                }
            }
        }
    };
    for shape in shapes {
        match shape {
            LbrnShape::Group { matrix, children } => {
                visit_points(children, outer.compose(*matrix), f);
            }
            LbrnShape::Rect {
                matrix,
                width,
                height,
                ..
            } => corners(
                outer.compose(*matrix),
                width.as_mm() / 2.0,
                height.as_mm() / 2.0,
                f,
            ),
            LbrnShape::Ellipse { matrix, rx, ry, .. } => {
                corners(outer.compose(*matrix), rx.as_mm(), ry.as_mm(), f);
            }
            LbrnShape::Path {
                matrix,
                contours: c,
                ..
            } => contours(outer.compose(*matrix), c, f),
            LbrnShape::Text { matrix, text, .. } => {
                let m = outer.compose(*matrix);
                f(m.apply_point(Point::new(0.0, 0.0)));
                contours(m, &text.backup, f);
            }
        }
    }
}
