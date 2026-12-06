//! The document's own drawing: every object's fill and then its stroke, all
//! objects in tree (z) order, bottom to top, paths and primitives interleaved
//! (`specs/0007-stroke-and-fill-styling/specification.md`, criterion 26).
//! Editor decorations are not artwork; they are drawn after it.

use std::collections::HashSet;

use curvyo_document_core::{
    NodeId, ObjectSnapshot, Opacity, PathSnapshot, PlacedGradient, PrimitiveSnapshot, Stroke,
    Style, ViewTransform, drawing_outline_of_rotated,
};

use lyon::path::Path;

use crate::artwork_cache::{ArtworkCache, plain};
use crate::color::RgbaColor;
use crate::dash::{self, DashBudget};
use crate::fill;
use crate::glyphs::DrawList;
use crate::gradient_fill::{StopRanges, placed_gradient};
use crate::marker_place::marker_placements;
use crate::markers::{MarkerBudget, marker_triangles};
use crate::shape_preview::outline_to_anchors;
use crate::shared_outline::SharedOutlines;
use crate::stroke::{self, OutlineRef, StrokeParams};
use crate::theme;

/// The widest stroke ever tessellated, in millimetres. A stored width has no
/// upper bound; this keeps a crafted one from producing absurd geometry (and
/// `f32` overflow in the tessellator). Display only: the stored width is
/// never touched.
pub(crate) const MAX_DISPLAY_STROKE_WIDTH_MM: f64 = 100_000.0;

fn screen_px_to_mm(view: ViewTransform, px: f64) -> f64 {
    px / view.scale()
}

/// `color` at `opacity`, as a draw-list colour.
pub(crate) fn paint(color: curvyo_document_core::Color, opacity: Opacity) -> RgbaColor {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let alpha = (opacity.get() * 255.0).round() as u8;
    RgbaColor::from(color).with_alpha(alpha)
}

/// Builds the artwork of `objects`, in the order given (tree order).
///
/// Each object contributes its fill layer and then its stroke layer, each a
/// layer of the returned list (see [`DrawList::layers`]): a host that paints a
/// layer at most once per pixel shows a translucent stroke without dark spots
/// where `lyon`'s tessellation overlaps itself, and later objects cover
/// earlier ones.
///
/// A path and a primitive are drawn through the same code: a primitive's
/// outline is the one "object to path" would convert, so the conversion is
/// visually identical.
#[must_use]
pub fn build_artwork(objects: &[ObjectSnapshot], view: ViewTransform) -> DrawList {
    build_artwork_with_guides(objects, &HashSet::new(), view)
}

/// [`build_artwork`] where the objects whose ids are in `guides` are drawn in the marking style
/// (`specs/0046-document-shapes` criterion 5): their outlines only, one layer each, at their
/// place in the order; their own fill and stroke are not drawn.
#[must_use]
// One hasher is used (`CLAUDE.md` §5: no generic parameter for a single type).
#[allow(clippy::implicit_hasher)]
pub fn build_artwork_with_guides(
    objects: &[ObjectSnapshot],
    guides: &HashSet<NodeId>,
    view: ViewTransform,
) -> DrawList {
    build_artwork_greyed(objects, guides, &|_| false, view)
}

/// [`build_artwork_with_guides`] where the gradient of every leaf whose id `grey` accepts is
/// drawn as its grey over white (a leaf on a laser page, `specs/0124-gradient-fill`
/// criterion 10, ADR 0067 §3). Colours, patterns and strokes are drawn as they are.
#[must_use]
#[allow(clippy::implicit_hasher)]
pub fn build_artwork_greyed(
    objects: &[ObjectSnapshot],
    guides: &HashSet<NodeId>,
    grey: &dyn Fn(NodeId) -> bool,
    view: ViewTransform,
) -> DrawList {
    build_artwork_clipped(
        objects,
        guides,
        grey,
        view,
        &crate::clip_span::ClipPlan::default(),
    )
}

/// [`build_artwork_greyed`] with the clip groups of `plan` (ADR 0109 §4): each clip group's
/// content is drawn inside a clip span of the list ([`DrawList::clip_marks`]) and its clip leaf
/// is not drawn (`specs/0067-clipping` criteria 6, 8); an entered clip group's content is drawn
/// whole at the context dim first and then inside its clip (criterion 10).
#[must_use]
#[allow(clippy::implicit_hasher)]
pub fn build_artwork_clipped(
    objects: &[ObjectSnapshot],
    guides: &HashSet<NodeId>,
    grey: &dyn Fn(NodeId) -> bool,
    view: ViewTransform,
    plan: &crate::clip_span::ClipPlan,
) -> DrawList {
    build(objects, guides, grey, view, plan, None)
}

/// The artwork of `objects`, the plain ones through `cache` when there is one.
pub(crate) fn build(
    objects: &[ObjectSnapshot],
    guides: &HashSet<NodeId>,
    grey: &dyn Fn(NodeId) -> bool,
    view: ViewTransform,
    plan: &crate::clip_span::ClipPlan,
    mut cache: Option<&mut ArtworkCache>,
) -> DrawList {
    if let Some(cache) = cache.as_deref_mut() {
        cache.begin(view);
    }
    let marking = (!guides.is_empty()).then(|| crate::guide_style::marking_style(view));
    let mut budgets = FrameBudgets {
        dashes: DashBudget::per_frame(),
        markers: MarkerBudget::per_frame(),
        stops: StopRanges::default(),
    };
    let mut list = DrawList::default();
    let mut shared = SharedOutlines::default();
    let mut spans = crate::clip_span::OpenSpans::default();
    for step in crate::clip_span::steps(objects, plan) {
        let object = step.object.as_ref();
        if !plan.is_empty() {
            spans.enter(&mut list, &step.chain, plan, view);
        }
        if let Some(style) = marking.as_ref().filter(|_| guides.contains(&object.id())) {
            draw_guide(&mut list, object, style, view, &mut budgets);
            continue;
        }
        match cache.as_deref_mut().filter(|_| plain(object)) {
            Some(cache) => cache.draw(&mut list, object, |own| {
                draw_one(own, &mut shared, object, grey, view, &mut budgets);
            }),
            None => draw_one(&mut list, &mut shared, object, grey, view, &mut budgets),
        }
    }
    spans.close_to(&mut list, 0);
    if let Some(cache) = cache {
        cache.end();
    }
    list
}

/// One object of the artwork, a clone of a group, text or image as each of its leaves.
fn draw_one(
    list: &mut DrawList,
    shared: &mut SharedOutlines,
    object: &ObjectSnapshot,
    grey: &dyn Fn(NodeId) -> bool,
    view: ViewTransform,
    budgets: &mut FrameBudgets,
) {
    // The gradient is placed in the leaf's own box (a clone's: its root's box under its matrix,
    // a text's: its line box), never in the box of the outline it is drawn through.
    let placed = placed_gradient(object);
    let gradient = placed.as_ref().map(|p| Shade {
        placed: p,
        grey: grey(object.id()),
    });
    match object {
        // A clone of a group, text or image draws its original's leaves (ADR 0045 §3).
        ObjectSnapshot::Clone(clone) if clone.is_picture() => {
            for leaf in clone.chain.picture.iter().flat_map(|p| p.iter()) {
                draw_one(list, shared, leaf, &|_| grey(object.id()), view, budgets);
            }
        }
        // A clone with a rigid map of a plain root reuses the root's tessellation
        // (`specs/0049-linked-clone` criterion 44).
        ObjectSnapshot::Clone(clone)
            if shared.draw(list, clone, view, gradient, &mut budgets.stops) => {}
        ObjectSnapshot::Path(path) => draw_path(list, path, gradient, view, budgets),
        ObjectSnapshot::Clone(clone) => draw_path(list, &clone.resolved, gradient, view, budgets),
        ObjectSnapshot::Sketch(sketch) => {
            draw_path(list, &sketch.resolved, None, view, budgets);
        }
        ObjectSnapshot::Primitive(primitive) => {
            draw_primitive(list, primitive, gradient, view, budgets);
        }
        // A text is drawn through the outlines the session laid out (ADR 0020 §2: what
        // you see is what is cut); a text not laid out yet draws nothing.
        ObjectSnapshot::Text(text) => {
            if let Some(outline) = &text.outline {
                draw_path(list, &outline.glyphs, gradient, view, budgets);
            }
        }
        // An image is a layer of its own that the host fills with its texture
        // (`specs/0058-bitmap-import` criterion 27).
        ObjectSnapshot::Image(image) => list.push_image(image),
        // A dimension is drawn by its marks over the artwork, laid out for the view by the
        // session (`specs/0070-measure-and-dimension`, ADR 0027); it is never artwork.
        ObjectSnapshot::Dimension(_) => {}
        // A registration mark is artwork: its circle, cross and digit (ADR 0081 §1).
        ObjectSnapshot::RegistrationMark(mark) => {
            draw_path(
                list,
                &curvyo_document_core::mark_path(mark),
                gradient,
                view,
                budgets,
            );
        }
    }
}

/// One guide: the outlines of `object` stroked with the marking `style`, no markers.
fn draw_guide(
    list: &mut DrawList,
    object: &ObjectSnapshot,
    style: &Style,
    view: ViewTransform,
    budgets: &mut FrameBudgets,
) {
    match object {
        ObjectSnapshot::Path(_) | ObjectSnapshot::Clone(_) => {
            let Some(path) = object.drawn_path() else {
                return;
            };
            let outlines: Vec<OutlineRef<'_>> = path
                .subpaths()
                .map(|subpath| OutlineRef {
                    anchors: subpath.anchors,
                    closed: subpath.closed,
                })
                .collect();
            draw_object(list, &outlines, style, None, false, view, budgets);
        }
        ObjectSnapshot::Primitive(primitive) => {
            let marked = PrimitiveSnapshot {
                style: style.clone(),
                ..primitive.clone()
            };
            draw_primitive(list, &marked, None, view, budgets);
        }
        // An image is never a guide (ADR 0019); it draws as itself.
        ObjectSnapshot::Image(image) => list.push_image(image),
        // A dimension's marks are drawn by the session, over the artwork.
        ObjectSnapshot::Dimension(_) | ObjectSnapshot::RegistrationMark(_) => {}
        ObjectSnapshot::Text(_) | ObjectSnapshot::Sketch(_) => {
            if let Some(path) = object.drawn_path() {
                let outlines: Vec<OutlineRef<'_>> = path
                    .subpaths()
                    .map(|subpath| OutlineRef {
                        anchors: subpath.anchors,
                        closed: subpath.closed,
                    })
                    .collect();
                draw_object(list, &outlines, style, None, false, view, budgets);
            }
        }
    }
}

/// How a leaf's gradient fill is drawn: placed in its box, in colour or as grey.
#[derive(Clone, Copy)]
pub(crate) struct Shade<'a> {
    pub(crate) placed: &'a PlacedGradient,
    pub(crate) grey: bool,
}

fn draw_path(
    list: &mut DrawList,
    path: &PathSnapshot,
    gradient: Option<Shade<'_>>,
    view: ViewTransform,
    budgets: &mut FrameBudgets,
) {
    // A generated part painted in its own colour is one fill of its own, in part order (ADR 0091
    // P5); the one place every view, the export preview and the laser gradient preview pass.
    if !path.paint_runs.is_empty() {
        for group in path.paint_groups() {
            let outlines: Vec<OutlineRef<'_>> = path
                .subpaths()
                .skip(group.first)
                .take(group.count)
                .map(|subpath| OutlineRef {
                    anchors: subpath.anchors,
                    closed: subpath.closed,
                })
                .collect();
            let shade = if group.own_style { gradient } else { None };
            draw_object(list, &outlines, &group.style, shade, true, view, budgets);
        }
        return;
    }
    let outlines: Vec<OutlineRef<'_>> = path
        .subpaths()
        .map(|subpath| OutlineRef {
            anchors: subpath.anchors,
            closed: subpath.closed,
        })
        .collect();
    draw_object(list, &outlines, &path.style, gradient, true, view, budgets);
}

fn draw_primitive(
    list: &mut DrawList,
    primitive: &PrimitiveSnapshot,
    gradient: Option<Shade<'_>>,
    view: ViewTransform,
    budgets: &mut FrameBudgets,
) {
    // The fine outline (`specs/0021-ellipse-arcs-and-shaping/` criterion 67); an open Arc
    // is stroked open and filled as if closed by its chord (criterion 4).
    let drawn = drawing_outline_of_rotated(&primitive.shape, primitive.rotation);
    let anchors = outline_to_anchors(&drawn);
    let outline = [OutlineRef {
        anchors: &anchors,
        closed: drawn.closed,
    }];
    // A primitive has no markers and draws none (`0018` criterion 21).
    draw_object(
        list,
        &outline,
        &primitive.style,
        gradient,
        false,
        view,
        budgets,
    );
}

/// The limits and tables shared by every object of one frame.
struct FrameBudgets {
    dashes: DashBudget,
    markers: MarkerBudget,
    /// The stop lists already in the frame's table.
    stops: StopRanges,
}

/// An object's outlines as the fill and the stroke read them: one for an
/// ordinary path or a primitive, several for a compound path. `markers` says
/// whether the object may draw its stroke markers (paths only).
fn draw_object(
    list: &mut DrawList,
    outlines: &[OutlineRef<'_>],
    style: &Style,
    gradient: Option<Shade<'_>>,
    markers: bool,
    view: ViewTransform,
    budgets: &mut FrameBudgets,
) {
    // The fill is painted first, with the outline closed by a chord when the
    // path is open; the stroke below keeps the real open path.
    // A pattern fill is drawn by the session as its pieces (ADR 0029 §7), never as a colour.
    if style.fill.paints_solid() {
        draw_fill(list, outlines, style, view);
    } else if let Some(shade) = gradient {
        // The same tessellation as a Colour fill, in white; the host shades it per pixel
        // (ADR 0067 §1).
        if let Some(layer) = fill_layer(outlines, RgbaColor::WHITE, view) {
            list.extend_gradient_artwork(layer, shade.placed, shade.grey, &mut budgets.stops);
        }
    }
    if style.stroke.enabled {
        draw_stroke(list, outlines, style, markers, view, budgets);
    }
}

/// The fill layer of an object whose fill paints: one flat colour.
fn draw_fill(list: &mut DrawList, outlines: &[OutlineRef<'_>], style: &Style, view: ViewTransform) {
    let color = paint(style.fill.color, style.fill.opacity);
    if color.a == 0 {
        return;
    }
    if let Some(layer) = fill_layer(outlines, color, view) {
        list.extend_artwork(layer);
    }
}

/// The triangles of the fill of `outlines` in `color`.
pub(crate) fn fill_layer(
    outlines: &[OutlineRef<'_>],
    color: RgbaColor,
    view: ViewTransform,
) -> Option<DrawList> {
    let path = stroke::build_fill_path(outlines)?;
    let tolerance_mm = screen_px_to_mm(view, theme::DISPLAY_TOLERANCE_PX);
    Some(fill::fill(&path, color, tolerance_mm))
}

/// The parameters of an object's stroke at this view, `None` when it draws nothing.
pub(crate) fn stroke_params(
    stroke_style: &Stroke,
    color: RgbaColor,
    view: ViewTransform,
) -> Option<StrokeParams> {
    let document_width_mm = stroke_style.width.as_mm();
    if color.a == 0 || !document_width_mm.is_finite() || document_width_mm <= 0.0 {
        return None;
    }
    let tolerance_mm = screen_px_to_mm(view, theme::DISPLAY_TOLERANCE_PX);
    let min_width_mm = screen_px_to_mm(view, theme::MIN_DISPLAY_STROKE_WIDTH_PX);
    Some(StrokeParams {
        width_mm: document_width_mm
            .max(min_width_mm)
            .min(MAX_DISPLAY_STROKE_WIDTH_MM),
        color,
        tolerance_mm,
        join: stroke_style.join,
        cap: stroke_style.cap,
    })
}

/// The triangles of the solid stroke of `outlines`, all outlines in one layer.
pub(crate) fn solid_stroke_layer(
    outlines: &[OutlineRef<'_>],
    params: &StrokeParams,
) -> Option<DrawList> {
    let mut parts: Vec<Path> = outlines
        .iter()
        .filter_map(|outline| stroke::build_path(outline.anchors, outline.closed))
        .collect();
    let combined = match parts.len() {
        0 => return None,
        1 => parts.remove(0),
        _ => {
            let mut builder = Path::builder();
            builder.extend_from_paths(&parts.iter().map(Path::as_slice).collect::<Vec<_>>());
            builder.build()
        }
    };
    Some(stroke::stroke(&combined, params))
}

/// The stroke layer of an object. Every outline is dashed on its own, so a
/// dash pattern starts afresh at the first node of each (criterion 31a), and
/// all of them are tessellated together as one layer, so a translucent stroke
/// shows no dark spot where two outlines' strokes meet. The stroke's markers
/// join the same layer (`0018` decision 3): a pixel where a marker and its
/// stroke overlap is written once, so a translucent stroke does not darken
/// there.
fn draw_stroke(
    list: &mut DrawList,
    outlines: &[OutlineRef<'_>],
    style: &Style,
    markers: bool,
    view: ViewTransform,
    budgets: &mut FrameBudgets,
) {
    let stroke_style = &style.stroke;
    let color = paint(stroke_style.color, stroke_style.opacity);
    let document_width_mm = stroke_style.width.as_mm();
    let Some(params) = stroke_params(stroke_style, color, view) else {
        return;
    };
    let tolerance_mm = params.tolerance_mm;
    let solid: Vec<Path> = outlines
        .iter()
        .filter_map(|outline| stroke::build_path(outline.anchors, outline.closed))
        .collect();
    // The dash limits are the object's: either every outline is dashed or the
    // whole object is solid.
    let mut parts = dash::dashed_object(
        &solid,
        &stroke_style.dash,
        stroke_style.cap,
        document_width_mm,
        view.scale(),
        tolerance_mm,
        &mut budgets.dashes,
    )
    .unwrap_or(solid);
    let combined = match parts.len() {
        0 => return,
        1 => parts.remove(0),
        _ => {
            let mut builder = Path::builder();
            builder.extend_from_paths(&parts.iter().map(Path::as_slice).collect::<Vec<_>>());
            builder.build()
        }
    };
    let mut layer = stroke::stroke(&combined, &params);
    if markers {
        layer.triangles.extend(marker_vertices(
            outlines,
            stroke_style,
            &params,
            &mut budgets.markers,
        ));
    }
    list.extend_artwork(layer);
}

/// The triangles of every marker of an object's outlines, in the stroke's
/// colour. Placement reads the undashed outline, so dashes, caps and joins
/// never move or hide a marker (criterion 12).
fn marker_vertices(
    outlines: &[OutlineRef<'_>],
    stroke_style: &Stroke,
    params: &StrokeParams,
    budget: &mut MarkerBudget,
) -> Vec<crate::glyphs::Vertex> {
    let mut vertices = Vec::new();
    for outline in outlines {
        let mut placements = marker_placements(
            outline.anchors,
            outline.closed,
            stroke_style.markers,
            params.tolerance_mm,
        );
        placements.truncate(budget.take(placements.len()));
        vertices.extend(marker_triangles(
            &placements,
            params.width_mm,
            params.color,
            params.tolerance_mm,
        ));
    }
    vertices
}
