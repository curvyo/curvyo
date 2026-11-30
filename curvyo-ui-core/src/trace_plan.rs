//! What Create paths writes (`specs/0025-raster-trace` criteria 13, 14 and 46; `specs/0089`
//! criterion 29): per traced image one group "Trace of" and the image name holding one compound
//! path, filled black, no stroke, or one filled compound path per colour of a multicolour trace,
//! and after each the primitives of its recognised shapes (`specs/0088` Part B), ready for
//! `Document::insert_drawing_above`.

use curvyo_document_core::{
    AnchorId, Color, DrawingAnchor, DrawingNode, DrawingOutline, DrawingRegisters, Fill, Length,
    NodeId, Opacity, Stroke, Style, clean_name,
};
use kurbo::BezPath;

use crate::AnchorIdMinter;
use crate::svg_import_shapes::{kind_from_handles, outlines};
use crate::trace_adapter::{line_join, shape_of};
use vectrace::shapes::{Band, ShapeRegion};

/// The name of an image that has none (the Layers panel's default).
const IMAGE_DEFAULT_NAME: &str = "Image";

/// One image's result: the image, its name, its outlines in document millimetres.
#[derive(Debug, Clone, PartialEq)]
pub struct TraceTarget {
    /// The traced image.
    pub image: NodeId,
    /// The image's own name, if it has one.
    pub name: Option<String>,
    /// The outlines in document millimetres.
    pub outlines: Vec<BezPath>,
    /// A multicolour result's layers, largest area first: each fill and how many of `outlines`
    /// (in order) are its; empty for one black path.
    pub colours: Vec<TraceColour>,
    /// The recognised shapes (`specs/0088` Part B), their indices into `outlines`; each
    /// recognised outline in `outlines` is already its primitive's outline.
    pub shapes: Vec<ShapeRegion>,
}

/// One colour of a multicolour result as Create paths writes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TraceColour {
    /// The fill (the palette colour).
    pub fill: Color,
    /// How many of the target's outlines are this colour's.
    pub outlines: usize,
}

/// The write of one Create paths.
#[derive(Debug, Clone, PartialEq)]
pub struct TracePlan {
    /// Per image with outlines: the image and the group to put directly above it.
    pub items: Vec<(NodeId, DrawingNode)>,
    /// The anchor ids of all paths, in item order.
    pub anchor_ids: Vec<AnchorId>,
    /// Outlines written.
    pub paths: usize,
    /// Anchors written.
    pub nodes: usize,
    /// Colour paths written by multicolour results (0 for black ones).
    pub colours: usize,
}

/// The group name of a trace of `image_name` (criterion 13): "Trace of" and the image name, cleaned and cut
/// to the name limit.
#[must_use]
pub fn trace_group_name(image_name: Option<&str>) -> String {
    let base = image_name
        .and_then(clean_name)
        .unwrap_or_else(|| IMAGE_DEFAULT_NAME.to_string());
    clean_name(&format!("Trace of {base}")).unwrap_or_else(|| "Trace".to_string())
}

/// The style of a black and white result (criterion 13, D6): black fill, opaque, no stroke.
#[must_use]
pub fn trace_style() -> Style {
    Style {
        stroke: Stroke {
            enabled: false,
            ..Stroke::default()
        },
        fill: Fill {
            enabled: true,
            color: Color::BLACK,
            opacity: Opacity::OPAQUE,
            ..Fill::default()
        },
    }
}

/// The style of one colour of a multicolour result (criterion 29): that fill, opaque, no stroke.
#[must_use]
pub fn trace_colour_style(fill: Color) -> Style {
    let mut style = trace_style();
    style.fill.color = fill;
    style
}

/// The name of one colour's compound path: its hex value (`#RRGGBB`).
#[must_use]
pub fn trace_colour_name(fill: Color) -> String {
    format!("#{:02X}{:02X}{:02X}", fill.r, fill.g, fill.b)
}

/// `path`'s closed outlines with the anchor a closing segment ends on merged into the first.
fn trace_outlines(path: &BezPath) -> Vec<DrawingOutline> {
    let mut out = outlines(path, None);
    for outline in &mut out {
        let n = outline.anchors.len();
        if outline.closed && n > 2 {
            let (first, last) = (outline.anchors[0], outline.anchors[n - 1]);
            let close = (first.point.x - last.point.x).abs() < 1e-9
                && (first.point.y - last.point.y).abs() < 1e-9;
            if close {
                outline.anchors.pop();
                let start: &mut DrawingAnchor = &mut outline.anchors[0];
                start.handle_in = last.handle_in;
                start.kind = kind_from_handles(start.handle_in, start.handle_out);
            }
        }
    }
    out.retain(|outline| outline.anchors.len() >= 2);
    out
}

/// Adds a path of `outlines` (none: nothing) with `registers` and `style` to `children`, its
/// anchor ids minted in order.
fn push_path(
    plan: &mut TracePlan,
    children: &mut Vec<DrawingNode>,
    minter: &mut AnchorIdMinter,
    outlines: &[&BezPath],
    registers: DrawingRegisters,
    style: &Style,
) {
    let drawn: Vec<DrawingOutline> = outlines.iter().flat_map(|o| trace_outlines(o)).collect();
    if drawn.is_empty() {
        return;
    }
    let nodes: usize = drawn.iter().map(|o| o.anchors.len()).sum();
    plan.anchor_ids.extend((0..nodes).map(|_| minter.mint()));
    plan.paths += drawn.len();
    plan.nodes += nodes;
    children.push(DrawingNode::Path {
        registers,
        outlines: drawn,
        style: style.clone(),
    });
}

/// The style of `band` in a colour whose filled style is `filled`: no fill, a stroke of its width
/// and join in the fill's colour (butt, solid: the stroke's defaults).
fn band_style(filled: &Style, band: &Band) -> Style {
    Style {
        stroke: Stroke {
            enabled: true,
            width: Length::from_mm(band.width.as_mm()),
            join: line_join(band.join),
            color: filled.fill.color,
            opacity: Opacity::OPAQUE,
            ..Stroke::default()
        },
        fill: Fill {
            enabled: false,
            ..filled.fill.clone()
        },
    }
}

/// The children of one colour (`fill`, `None` for black) of `target`, its outlines `range`: the
/// path of the outlines no recognised shape `taken`, then the colour's recognised regions
/// (`specs/0088` Part B), a primitive each, or a compound path of a region with holes.
fn plan_colour(
    plan: &mut TracePlan,
    children: &mut Vec<DrawingNode>,
    minter: &mut AnchorIdMinter,
    target: &TraceTarget,
    fill: Option<Color>,
    range: std::ops::Range<usize>,
    taken: &[bool],
) {
    let style = fill.map_or_else(trace_style, trace_colour_style);
    let name = || DrawingRegisters {
        name: fill.map(trace_colour_name),
        ..DrawingRegisters::default()
    };
    let rest: Vec<&BezPath> = range
        .clone()
        .filter(|&i| !taken[i])
        .map(|i| &target.outlines[i])
        .collect();
    push_path(plan, children, minter, &rest, name(), &style);
    let regions = target
        .shapes
        .iter()
        .filter(|r| r.outlines.first().is_some_and(|i| range.contains(i)));
    for region in regions {
        let bands = region.band.iter().chain(&region.bands);
        if region.band.is_some() || !region.bands.is_empty() {
            // `specs/0088` Part B criterion 16: a band is its centre line, stroked in the fill
            // with the join the trace shows (decision 22); touching bands one each.
            for band in bands {
                let (shape, rotation) = shape_of(&band.primitive, band.rotation);
                children.push(DrawingNode::Primitive {
                    registers: DrawingRegisters::default(),
                    shape,
                    rotation,
                    style: band_style(&style, band),
                });
            }
        } else if let ([Some((shape, rotation))], [_]) = (&region.shapes[..], &region.outlines[..])
        {
            let (shape, rotation) = shape_of(shape, *rotation);
            children.push(DrawingNode::Primitive {
                registers: DrawingRegisters::default(),
                shape,
                rotation,
                style: style.clone(),
            });
        } else {
            let compound: Vec<&BezPath> = region
                .outlines
                .iter()
                .filter_map(|&i| target.outlines.get(i))
                .collect();
            push_path(plan, children, minter, &compound, name(), &style);
        }
    }
}

/// The groups of Create paths for `targets` with fresh anchor ids from `minter`; an image whose
/// result has no outline gets no group.
pub fn plan_trace(targets: &[TraceTarget], minter: &mut AnchorIdMinter) -> TracePlan {
    let mut plan = TracePlan {
        items: Vec::new(),
        anchor_ids: Vec::new(),
        paths: 0,
        nodes: 0,
        colours: 0,
    };
    for target in targets {
        // One black path, or one path per colour (its outlines in order).
        let layers: Vec<(Option<Color>, &[BezPath])> = if target.colours.is_empty() {
            vec![(None, &target.outlines[..])]
        } else {
            let mut at = 0;
            target
                .colours
                .iter()
                .map(|c| {
                    let to = (at + c.outlines).min(target.outlines.len());
                    let part = &target.outlines[at..to];
                    at = to;
                    (Some(c.fill), part)
                })
                .collect()
        };
        let mut children = Vec::with_capacity(layers.len());
        let mut taken = vec![false; target.outlines.len()];
        for i in target.shapes.iter().flat_map(|r| &r.outlines) {
            if let Some(t) = taken.get_mut(*i) {
                *t = true;
            }
        }
        let mut first = 0;
        for (fill, outlines) in layers {
            let range = first..first + outlines.len();
            first = range.end;
            let before = children.len();
            plan_colour(
                &mut plan,
                &mut children,
                minter,
                target,
                fill,
                range,
                &taken,
            );
            plan.colours += usize::from(fill.is_some() && children.len() > before);
        }
        if children.is_empty() {
            continue;
        }
        let group = DrawingNode::Group {
            registers: DrawingRegisters {
                name: Some(trace_group_name(target.name.as_deref())),
                ..DrawingRegisters::default()
            },
            layer: false,
            clip: false,
            children,
        };
        plan.items.push((target.image, group));
    }
    plan
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x: f64) -> BezPath {
        let mut p = BezPath::new();
        p.move_to((x, 0.0));
        p.line_to((x + 4.0, 0.0));
        p.line_to((x + 4.0, 4.0));
        p.line_to((x, 4.0));
        p.close_path();
        p
    }

    fn circle() -> BezPath {
        let mut p = kurbo::Shape::to_path(&kurbo::Circle::new((0.0, 0.0), 5.0), 0.1);
        // kurbo's circle ends its last curve on the start point.
        p.close_path();
        p
    }

    #[test]
    fn one_group_per_image_with_one_compound_path() {
        let mut minter = AnchorIdMinter::new(3);
        let doc = curvyo_document_core::Document::new(1);
        let rect = || {
            doc.create_rect(curvyo_document_core::RectBounds {
                origin: curvyo_document_core::Point::new(0.0, 0.0),
                width: curvyo_document_core::Length::from_mm(1.0),
                height: curvyo_document_core::Length::from_mm(1.0),
            })
        };
        let (first, second) = (rect(), rect());
        let targets = [
            TraceTarget {
                image: first,
                name: Some("logo.png".into()),
                outlines: vec![square(0.0), square(10.0)],
                colours: Vec::new(),
                shapes: Vec::new(),
            },
            TraceTarget {
                image: second,
                name: None,
                outlines: vec![],
                colours: Vec::new(),
                shapes: Vec::new(),
            },
        ];
        let plan = plan_trace(&targets, &mut minter);
        assert_eq!(plan.items.len(), 1);
        assert_eq!((plan.paths, plan.nodes, plan.anchor_ids.len()), (2, 8, 8));
        let DrawingNode::Group {
            registers,
            children,
            ..
        } = &plan.items[0].1
        else {
            panic!("a group");
        };
        assert_eq!(registers.name.as_deref(), Some("Trace of logo.png"));
        let DrawingNode::Path {
            outlines, style, ..
        } = &children[0]
        else {
            panic!("a path");
        };
        assert_eq!(outlines.len(), 2);
        assert!(outlines.iter().all(|o| o.closed && o.anchors.len() == 4));
        assert!(style.fill.enabled && !style.stroke.enabled);
        assert_eq!(style.fill.color, Color::BLACK);
    }

    /// `specs/0089` criterion 29: one group, one filled compound path per colour in the given
    /// order (largest area first), named by its hex, stroke off.
    #[test]
    fn a_multicolour_result_is_one_path_per_colour() {
        let mut minter = AnchorIdMinter::new(3);
        let doc = curvyo_document_core::Document::new(1);
        let image = doc.create_rect(curvyo_document_core::RectBounds {
            origin: curvyo_document_core::Point::new(0.0, 0.0),
            width: curvyo_document_core::Length::from_mm(1.0),
            height: curvyo_document_core::Length::from_mm(1.0),
        });
        let red = Color {
            r: 208,
            g: 34,
            b: 42,
        };
        let blue = Color {
            r: 35,
            g: 78,
            b: 184,
        };
        let target = TraceTarget {
            image,
            name: Some("logo".into()),
            outlines: vec![square(0.0), square(10.0), square(20.0)],
            colours: vec![
                TraceColour {
                    fill: red,
                    outlines: 2,
                },
                TraceColour {
                    fill: blue,
                    outlines: 1,
                },
            ],
            shapes: Vec::new(),
        };
        let plan = plan_trace(&[target], &mut minter);
        assert_eq!((plan.paths, plan.nodes, plan.colours), (3, 12, 2));
        let DrawingNode::Group { children, .. } = &plan.items[0].1 else {
            panic!("a group");
        };
        let fills: Vec<(Option<String>, Color, usize, bool)> = children
            .iter()
            .map(|c| match c {
                DrawingNode::Path {
                    registers,
                    outlines,
                    style,
                } => (
                    registers.name.clone(),
                    style.fill.color,
                    outlines.len(),
                    style.stroke.enabled,
                ),
                _ => panic!("a path"),
            })
            .collect();
        assert_eq!(
            fills,
            [
                (Some("#D0222A".into()), red, 2, false),
                (Some("#234EB8".into()), blue, 1, false)
            ]
        );
    }

    /// `specs/0088` Part B criteria 1, 8 and 10: a recognised outline without holes is a
    /// primitive after its colour's path, in that colour; a recognised region with a hole its own
    /// compound path; the rest stays in the colour's path.
    #[test]
    fn recognised_shapes_are_primitives_and_compounds_in_their_colour() {
        use curvyo_document_core::{Point, RectBounds};
        use vectrace::shapes::Primitive;
        use vectrace::{Angle, Mm};
        let mut minter = AnchorIdMinter::new(3);
        let doc = curvyo_document_core::Document::new(1);
        let image = doc.create_rect(RectBounds {
            origin: Point::new(0.0, 0.0),
            width: Length::from_mm(1.0),
            height: Length::from_mm(1.0),
        });
        let rect = |x: f64| Primitive::Rect {
            origin: kurbo::Point::new(x, 0.0),
            width: Mm::from_mm(4.0),
            height: Mm::from_mm(4.0),
            corner_radius: Mm::from_mm(0.0),
        };
        let turn = Angle::from_radians(0.0);
        let red = Color { r: 200, g: 0, b: 0 };
        let blue = Color { r: 0, g: 0, b: 200 };
        let target = TraceTarget {
            image,
            name: None,
            // Red: a path left, a square; blue: a framed square (outer, hole).
            outlines: vec![square(0.0), square(10.0), square(20.0), square(21.0)],
            colours: vec![
                TraceColour {
                    fill: red,
                    outlines: 2,
                },
                TraceColour {
                    fill: blue,
                    outlines: 2,
                },
            ],
            shapes: vec![
                ShapeRegion {
                    outlines: vec![1],
                    shapes: vec![Some((rect(10.0), turn))],
                    band: None,
                    bands: Vec::new(),
                },
                ShapeRegion {
                    outlines: vec![2, 3],
                    shapes: vec![Some((rect(20.0), turn)), None],
                    band: None,
                    bands: Vec::new(),
                },
            ],
        };
        let plan = plan_trace(&[target], &mut minter);
        let DrawingNode::Group { children, .. } = &plan.items[0].1 else {
            panic!("a group");
        };
        let kinds: Vec<(&str, Color, usize)> = children
            .iter()
            .map(|c| match c {
                DrawingNode::Path {
                    outlines, style, ..
                } => ("path", style.fill.color, outlines.len()),
                DrawingNode::Primitive { shape, style, .. } => {
                    assert_eq!(*shape, shape_of(&rect(10.0), turn).0);
                    ("primitive", style.fill.color, 1)
                }
                _ => panic!("{c:?}"),
            })
            .collect();
        assert_eq!(
            kinds,
            [("path", red, 1), ("primitive", red, 1), ("path", blue, 2)]
        );
        assert_eq!((plan.paths, plan.nodes, plan.colours), (3, 12, 2));
        assert_eq!(plan.anchor_ids.len(), 12);
    }

    #[test]
    fn a_closing_curve_does_not_repeat_its_first_anchor() {
        let drawn = trace_outlines(&circle());
        assert_eq!(drawn.len(), 1);
        assert_eq!(drawn[0].anchors.len(), 4);
        assert_ne!(
            drawn[0].anchors[0].handle_in,
            curvyo_document_core::Vec2::ZERO
        );
        assert!(matches!(
            drawn[0].anchors[0].kind,
            curvyo_document_core::AnchorKind::Symmetric
                | curvyo_document_core::AnchorKind::Asymmetric
        ));
    }

    #[test]
    fn names_are_cleaned_and_cut() {
        assert_eq!(trace_group_name(None), "Trace of Image");
        assert_eq!(trace_group_name(Some("  \u{202e}scan ")), "Trace of scan");
        let long = "x".repeat(300);
        assert_eq!(trace_group_name(Some(&long)).chars().count(), 128);
    }
}
