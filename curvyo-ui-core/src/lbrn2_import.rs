//! A `LightBurn` project as document content (`specs/0179-lbrn2-import` criteria 2 to 9, 11, 12,
//! 14 to 16, 19, `adrs.md` decision 4): the shapes as groups, primitives, paths and texts on a
//! page of the file's work area, each leaf in its layer's colour, one operation per used layer and
//! the report lines. Pure; the session writes the result.

use std::collections::BTreeMap;

use curvyo_document_core::{
    DrawingNode, DrawingRegisters, Fill, Length, MATRIX_ENTRY_LIMIT, Shape, Stroke, Style, Vec2,
};
use curvyo_laser_core::FeedRate;
use curvyo_laser_core::lbrn2::{
    LayerOperation, LbrnContour, LbrnError, LbrnLayer, LbrnMode, LbrnProject, LbrnSegment,
    LbrnShape, MAX_COORDINATE_MM, Skipped, clamped_line, file_to_page, font_lines, layer_colour,
    layer_operation, min_power_dropped_line, offset_fill_line, page_size, skipped_line,
    work_area_line,
};
use curvyo_svg_core::LeafKind;
use kurbo::{Affine, BezPath};

use crate::svg_font_match::FaceMemo;
use crate::svg_import_pages::merge_closing_nodes;
use crate::svg_import_shapes::{LeafGeometry, leaf_geometry};
use crate::svg_text_layout::ImportFaces;

/// The machine the imported page gets (criterion 19).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lbrn2Machine {
    /// Its maximum feed; speeds above are clamped.
    pub max_feed: FeedRate,
    /// Its work area, compared with the file's.
    pub work_area: [Length; 2],
}

/// One operation of the import, in layer index order (criterion 14).
#[derive(Debug, Clone, PartialEq)]
pub struct Lbrn2Operation {
    /// Its kind, name, numbers, options and Output.
    pub operation: LayerOperation,
    /// Its members: the numbers of the leaves (paths, primitives and texts in document order,
    /// groups not counted) on its layer.
    pub leaves: Vec<usize>,
}

/// A project ready to write.
#[derive(Debug, Clone, PartialEq)]
pub struct Lbrn2Import {
    /// The page's width and height (criterion 2).
    pub page: [Length; 2],
    /// The content in z-order, in page millimetres from the page's top left corner.
    pub nodes: Vec<DrawingNode>,
    /// The operations of the used layers that make one.
    pub operations: Vec<Lbrn2Operation>,
    /// The report lines, empty after a clean import (`ux-notes.md` section 3).
    pub report: Vec<String>,
    /// How many leaves came in.
    pub leaves: usize,
}

/// The error dialog's sentence for a file that gives no project (`ux-notes.md` section 2), the
/// file name cut as `0024`'s notices cut it.
#[must_use]
pub fn lbrn2_refusal_text(file_name: &str, error: &LbrnError) -> String {
    let name = crate::notice_file_name(file_name);
    match error {
        LbrnError::NotLightBurn => {
            format!("{name} is not a LightBurn project. Nothing was changed.")
        }
        LbrnError::Damaged { line, fault } => {
            format!("{name} is damaged at line {line}: {fault}. Nothing was changed.")
        }
    }
}

/// Phase two (phase one is [`crate::lbrn2_faces_needed`]): the content of `project` with its texts
/// in `fonts`, for a page of `machine`.
#[must_use]
pub fn lbrn2_import(
    project: &LbrnProject,
    fonts: &ImportFaces<'_>,
    machine: Lbrn2Machine,
) -> Lbrn2Import {
    let mut mapper = Mapper {
        modes: project
            .layers
            .iter()
            .rev()
            .map(|l| (l.index, l.mode))
            .collect(),
        fonts,
        memo: FaceMemo::new(fonts.faces),
        leaf_layers: Vec::new(),
        missing_fonts: Vec::new(),
        dropped: 0,
    };
    let page_map = Affine::new(file_to_page(project).to_array());
    let mut nodes = Vec::new();
    mapper.map(&project.shapes, page_map, &mut nodes);
    let mut skipped: BTreeMap<Skipped, u32> = project.skipped.iter().copied().collect();
    if mapper.dropped > 0 {
        *skipped.entry(Skipped::UnknownElement).or_insert(0) += mapper.dropped;
    }
    let operations = operations(project, &mapper.leaf_layers, machine.max_feed, &mut skipped);
    let mut report = font_lines(&mapper.missing_fonts);
    report.extend(skipped_line(&skipped.into_iter().collect::<Vec<_>>()));
    report.extend(operation_lines(&operations));
    if let Some(file) = project.work_area {
        report.extend(work_area_line(file, machine.work_area));
    }
    Lbrn2Import {
        page: page_size(project),
        leaves: mapper.leaf_layers.len(),
        nodes,
        operations,
        report,
    }
}

/// One operation per used layer in index order; an Image layer makes none and is counted.
fn operations(
    project: &LbrnProject,
    leaf_layers: &[u8],
    max_feed: FeedRate,
    skipped: &mut BTreeMap<Skipped, u32>,
) -> Vec<Lbrn2Operation> {
    let mut used: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
    for (leaf, layer) in leaf_layers.iter().enumerate() {
        used.entry(*layer).or_default().push(leaf);
    }
    let mut out = Vec::new();
    for (index, leaves) in used {
        let layer = project
            .layers
            .iter()
            .find(|l| l.index == index)
            .cloned()
            .unwrap_or_else(|| LbrnLayer::unnamed(index));
        let operation = layer_operation(&layer, max_feed);
        if operation.kind.is_none() {
            *skipped.entry(Skipped::ImageLayer).or_insert(0) += 1;
            continue;
        }
        out.push(Lbrn2Operation { operation, leaves });
    }
    out
}

/// The report lines of the operations: Offset Fill, min power, clamps (criteria 15, 16).
fn operation_lines(operations: &[Lbrn2Operation]) -> Vec<String> {
    let notes = operations
        .iter()
        .map(|o| (&o.operation.name, o.operation.notes));
    let offset: Vec<String> = notes
        .clone()
        .filter(|(_, n)| n.offset_fill)
        .map(|(name, _)| name.clone())
        .collect();
    let min_power = notes.clone().filter(|(_, n)| n.min_power_dropped).count();
    let clamped = notes.filter(|(_, n)| n.clamped).count();
    offset_fill_line(&offset)
        .into_iter()
        .chain(min_power_dropped_line(min_power))
        .chain(clamped_line(clamped))
        .collect()
}

/// The walk of one import.
struct Mapper<'a> {
    /// The mode of each layer the file defines (the first definition wins).
    modes: BTreeMap<u8, LbrnMode>,
    fonts: &'a ImportFaces<'a>,
    memo: FaceMemo<'a>,
    /// The layer of each leaf written, in order.
    leaf_layers: Vec<u8>,
    /// The families not found, each once, with the face used instead (`None`: kept as paths).
    missing_fonts: Vec<(String, Option<String>)>,
    /// Leaves left out because their coordinates leave the document's range.
    dropped: u32,
}

impl Mapper<'_> {
    fn map(&mut self, shapes: &[LbrnShape], outer: Affine, out: &mut Vec<DrawingNode>) {
        for shape in shapes {
            match shape {
                LbrnShape::Group { matrix, children } => {
                    let mut inner = Vec::new();
                    self.map(children, outer * kurbo_affine(*matrix), &mut inner);
                    if !inner.is_empty() {
                        out.push(DrawingNode::Group {
                            registers: DrawingRegisters::default(),
                            layer: false,
                            clip: false,
                            children: inner,
                        });
                    }
                }
                LbrnShape::Text {
                    matrix,
                    layer,
                    text,
                } => {
                    let m = outer * kurbo_affine(*matrix);
                    let style = self.style(*layer);
                    let (node, missing) =
                        crate::lbrn2_text::text_node(text, m, style, self.fonts, &self.memo);
                    if let Some(missing) = missing
                        && !self.missing_fonts.iter().any(|(f, _)| *f == missing.0)
                    {
                        self.missing_fonts.push(missing);
                    }
                    self.push_leaf(node, *layer, out);
                }
                leaf => {
                    let node = self.leaf(leaf, outer);
                    self.push_leaf(node, leaf_layer(leaf), out);
                }
            }
        }
    }

    /// Writes `node` as a leaf of `layer` when it lies within the document's range.
    fn push_leaf(&mut self, node: Option<DrawingNode>, layer: u8, out: &mut Vec<DrawingNode>) {
        match node.filter(within_range) {
            Some(node) => {
                self.leaf_layers.push(layer);
                out.push(node);
            }
            None => self.dropped += 1,
        }
    }

    /// A rectangle, ellipse or path under `outer` (criteria 3 to 6, `plan.md` R12).
    fn leaf(&self, shape: &LbrnShape, outer: Affine) -> Option<DrawingNode> {
        let (kind, matrix, layer) = match shape {
            LbrnShape::Rect {
                matrix,
                layer,
                width,
                height,
                radius,
            } => {
                let (w, h) = (width.as_mm() / 2.0, height.as_mm() / 2.0);
                let r = radius.as_mm();
                let rect = kurbo::Rect::new(-w, -h, w, h);
                let m = outer * kurbo_affine(*matrix);
                (
                    LeafKind::Rect {
                        rect,
                        rx: r,
                        ry: r,
                        matrix: m,
                    },
                    Affine::IDENTITY,
                    layer,
                )
            }
            LbrnShape::Ellipse {
                matrix,
                layer,
                rx,
                ry,
            } => {
                let (center, rx, ry) = (kurbo::Point::ZERO, rx.as_mm(), ry.as_mm());
                let m = outer * kurbo_affine(*matrix);
                (
                    LeafKind::Ellipse {
                        center,
                        rx,
                        ry,
                        matrix: m,
                    },
                    Affine::IDENTITY,
                    layer,
                )
            }
            LbrnShape::Path {
                matrix,
                layer,
                contours,
            } => {
                let path = bez_path(contours);
                let m = outer * kurbo_affine(*matrix);
                (
                    LeafKind::Path {
                        path,
                        node_types: None,
                    },
                    m,
                    layer,
                )
            }
            LbrnShape::Group { .. } | LbrnShape::Text { .. } => return None,
        };
        if !matrix_fits(matrix) {
            return None;
        }
        let style = self.style(*layer);
        Some(match leaf_geometry(&kind, matrix)? {
            LeafGeometry::Path(outlines) => path_node(outlines, style),
            LeafGeometry::Primitive(shape, rotation) => DrawingNode::Primitive {
                registers: DrawingRegisters::default(),
                shape,
                rotation,
                style,
            },
        })
    }

    /// The look of a leaf on `layer` (criterion 9): the layer's colour as stroke, no fill; a Fill
    /// layer's objects filled in it too.
    fn style(&self, layer: u8) -> Style {
        let color = layer_colour(layer);
        let filled = matches!(
            self.modes.get(&layer),
            Some(LbrnMode::Fill | LbrnMode::OffsetFill)
        );
        Style {
            stroke: Stroke {
                color,
                ..Stroke::default()
            },
            fill: Fill {
                enabled: filled,
                color,
                ..Fill::default()
            },
        }
    }
}

/// A path node of `outlines`, a closing node on the first merged into it.
pub(crate) fn path_node(
    mut outlines: Vec<curvyo_document_core::DrawingOutline>,
    style: Style,
) -> DrawingNode {
    merge_closing_nodes(&mut outlines);
    DrawingNode::Path {
        registers: DrawingRegisters::default(),
        outlines,
        style,
    }
}

fn leaf_layer(shape: &LbrnShape) -> u8 {
    match shape {
        LbrnShape::Rect { layer, .. }
        | LbrnShape::Ellipse { layer, .. }
        | LbrnShape::Path { layer, .. }
        | LbrnShape::Text { layer, .. } => *layer,
        LbrnShape::Group { .. } => 0,
    }
}

/// The document's matrix as `kurbo`'s.
pub(crate) fn kurbo_affine(m: curvyo_document_core::Affine) -> Affine {
    Affine::new(m.to_array())
}

/// Whether every entry of `m` is finite and within the document's matrix limit.
pub(crate) fn matrix_fits(m: Affine) -> bool {
    m.as_coeffs()
        .iter()
        .all(|v| v.is_finite() && v.abs() <= MATRIX_ENTRY_LIMIT)
}

/// The contours as one path in their own millimetres.
pub(crate) fn bez_path(contours: &[LbrnContour]) -> BezPath {
    let point = |p: curvyo_document_core::Point| kurbo::Point::new(p.x, p.y);
    let mut path = BezPath::new();
    for contour in contours {
        path.move_to(point(contour.start));
        for segment in &contour.segments {
            match *segment {
                LbrnSegment::Line(p) => path.line_to(point(p)),
                LbrnSegment::Cubic(a, b, p) => path.curve_to(point(a), point(b), point(p)),
            }
        }
        if contour.closed {
            path.close_path();
        }
    }
    path
}

/// Whether every point of `node` is finite and within the import's coordinate range.
fn within_range(node: &DrawingNode) -> bool {
    let ok = |v: f64| v.is_finite() && v.abs() <= MAX_COORDINATE_MM;
    let vec_ok = |v: Vec2| ok(v.x) && ok(v.y);
    match node {
        DrawingNode::Path { outlines, .. } => outlines
            .iter()
            .flat_map(|o| &o.anchors)
            .all(|a| ok(a.point.x) && ok(a.point.y) && vec_ok(a.handle_in) && vec_ok(a.handle_out)),
        DrawingNode::Primitive { shape, .. } => match shape {
            Shape::Rect { bounds, .. } => {
                ok(bounds.origin.x) && ok(bounds.origin.y) && ok(bounds.width.as_mm())
            }
            Shape::Ellipse { frame, .. } => {
                ok(frame.center.x) && ok(frame.center.y) && ok(frame.rx.as_mm())
            }
            _ => true,
        },
        _ => true,
    }
}

/// `nodes` moved by `by` (the page's top left corner in the document).
pub fn shift_nodes(nodes: &mut [DrawingNode], by: Vec2) {
    for node in nodes {
        match node {
            DrawingNode::Group { children, .. } => shift_nodes(children, by),
            DrawingNode::Path { outlines, .. } => {
                for anchor in outlines.iter_mut().flat_map(|o| o.anchors.iter_mut()) {
                    anchor.point = anchor.point.translated(by);
                }
            }
            DrawingNode::Primitive { shape, .. } => match shape {
                Shape::Rect { bounds, .. } => bounds.origin = bounds.origin.translated(by),
                Shape::Ellipse { frame, .. } => frame.center = frame.center.translated(by),
                _ => {}
            },
            DrawingNode::Text { text, .. } | DrawingNode::TextOnPath { text, .. } => {
                text.placement.e += by.x;
                text.placement.f += by.y;
            }
            DrawingNode::Image { placement, .. } => {
                placement.e += by.x;
                placement.f += by.y;
            }
            DrawingNode::Clone { .. } => {}
        }
    }
}
