//! The walk of the SVG export over the node tree (`specs/0024-svg-import-export` criteria 53,
//! 59, 136, 138, 143 and 146): containers kept while they hold something written, guides moved
//! to the Guides layer, clones as `<use>` or paths, texts live or as outlines, Strokes as paths.

use std::collections::HashSet;

use curvyo_document_core::{
    Document, NodeKind, ObjectSnapshot, PathSnapshot, TextSnapshot, single_line_style,
};
use curvyo_svg_core::{ExportKind, ExportNode, ExportState, ExportStyle, PathId, Shadow};
use kurbo::{Affine, ParamCurveArclen};

use crate::stroke_to_path_plan::{draws_stroke, stroke_outline_anchors, stroked_outlines_of};
use crate::svg_export::{SvgExportOptions, Tree, leaf_node, shape_leaf, state_of};
use crate::svg_export_leaf::{export_style, offset_data, paint, path_data, path_kind};
use crate::svg_export_sketch::sketch_objects;
use crate::svg_export_text::{OnCarrier, export_image, live_text};
use crate::svg_text_layout::ImportFaces;

/// The accuracy of a carrier's length, mm.
const LENGTH_ACCURACY_MM: f64 = 1e-7;

/// The id of the `<clipPath>` of clip group `group`: `clip-<peer>-<counter>` (ADR 0109 §8).
fn clip_id(group: curvyo_document_core::NodeId) -> String {
    let wire = serde_json::to_value(group).unwrap_or_default();
    match (wire["peer"].as_str(), wire["counter"].as_i64()) {
        (Some(peer), Some(counter)) => format!("clip-{peer}-{counter}"),
        _ => format!("clip-{}", group.full_id()),
    }
}

/// How a leaf inside clip groups is written.
enum Clipped {
    /// As its clipped geometry.
    Geometry(ExportNode),
    /// Nothing of it shows.
    Hidden,
    /// Whole, for the group's `clip-path` to cut.
    Pixels,
}

/// `children` with each run of those that need the clip (`stencil`) in a group clipped by
/// `clip`, the others left outside it.
fn clip_runs(
    children: Vec<ExportNode>,
    stencil: &[bool],
    clip: &curvyo_svg_core::ExportClip,
) -> Vec<ExportNode> {
    let mut out = Vec::new();
    let mut run: Vec<ExportNode> = Vec::new();
    let close = |run: &mut Vec<ExportNode>, out: &mut Vec<ExportNode>| {
        if !run.is_empty() {
            out.push(ExportNode::Group {
                state: ExportState {
                    clip: Some(clip.clone()),
                    ..ExportState::default()
                },
                layer: false,
                children: std::mem::take(run),
            });
        }
    };
    for (child, &needs) in children.into_iter().zip(stencil) {
        if needs {
            run.push(child);
        } else {
            close(&mut run, &mut out);
            out.push(child);
        }
    }
    close(&mut run, &mut out);
    out
}

/// The state of one walk.
pub(crate) struct Parts<'t, 'a> {
    tree: &'t Tree<'a>,
    document: &'t Document,
    fonts: &'t ImportFaces<'t>,
    options: SvgExportOptions,
    artwork: &'t crate::VariableArtworkLookup<'t>,
    t: Affine,
    /// Per node: a leaf that is written.
    written: Vec<bool>,
    /// The nodes a `use` or a `textPath` names.
    keys: HashSet<usize>,
    /// The thread links in effect, as attribute values, by object: stroke, then fill.
    threads: std::collections::HashMap<curvyo_document_core::NodeId, [Option<String>; 2]>,
    /// The leaves of the Guides layer, in document order.
    pub(crate) guides: Vec<ExportNode>,
    /// The clip leaves of the clip groups the walk is inside, outermost first.
    clip_stack: Vec<curvyo_document_core::NodeId>,
    /// How many leaves inside a clip group are written whole, to be cut by its `clip-path`
    /// (pictures, gradients, patterns); the others are written as their clipped geometry.
    stenciled: usize,
    /// How many objects are written.
    pub(crate) objects: usize,
    /// Texts kept live for a missing face although outlines were asked for.
    pub(crate) texts_kept_live: usize,
}

/// The thread links in effect of the objects that are written, as attribute values by object:
/// stroke, then fill (criterion 82). A paint that is off has no colour in the file to carry the link.
fn thread_attributes(
    tree: &Tree<'_>,
    document: &Document,
    written: &[bool],
) -> std::collections::HashMap<curvyo_document_core::NodeId, [Option<String>; 2]> {
    let ids: Vec<curvyo_document_core::NodeId> = (0..written.len())
        .filter(|&i| written[i])
        .filter_map(|i| tree.object(i).map(ObjectSnapshot::id))
        .collect();
    let mut threads: std::collections::HashMap<_, [Option<String>; 2]> =
        std::collections::HashMap::new();
    for (slot, paint) in [
        curvyo_document_core::ThreadPaint::Stroke,
        curvyo_document_core::ThreadPaint::Fill,
    ]
    .into_iter()
    .enumerate()
    {
        for (id, link) in ids.iter().zip(document.thread_links(&ids, paint)) {
            // A paint that is off has no colour in the file to carry the link (criterion 82).
            let on = tree
                .index
                .get(id)
                .and_then(|at| tree.object(*at))
                .is_some_and(|object| match paint {
                    curvyo_document_core::ThreadPaint::Stroke => object.style().stroke.enabled,
                    curvyo_document_core::ThreadPaint::Fill => object.style().fill.paints_solid(),
                });
            if let (Some(link), true) = (link, on) {
                threads.entry(*id).or_default()[slot] = Some(crate::svg_thread::encode(&link));
            }
        }
    }
    threads
}

impl<'t, 'a> Parts<'t, 'a> {
    pub(crate) fn new(
        tree: &'t Tree<'a>,
        document: &'t Document,
        fonts: &'t ImportFaces<'t>,
        options: SvgExportOptions,
        t: Affine,
        in_scope: &[bool],
        artwork: &'t crate::VariableArtworkLookup<'t>,
    ) -> Self {
        let written: Vec<bool> = in_scope
            .iter()
            .enumerate()
            .map(|(i, keep)| *keep && tree.object(i).is_some())
            .collect();
        let mut keys = HashSet::new();
        for i in (0..written.len()).filter(|&i| written[i]) {
            if let Some((origin, _)) = tree.as_use(i, &written) {
                keys.insert(origin);
            }
            if let Some(ObjectSnapshot::Text(text)) = tree.object(i)
                && let Some(on) = &text.on_path
                && let Some(&carrier) = tree.index.get(&on.carrier.node)
            {
                keys.insert(carrier);
            }
        }
        let threads = thread_attributes(tree, document, &written);
        Self {
            tree,
            document,
            threads,
            fonts,
            options,
            artwork,
            t,
            written,
            keys,
            guides: Vec::new(),
            clip_stack: Vec::new(),
            stenciled: 0,
            objects: 0,
            texts_kept_live: 0,
        }
    }

    fn filtered(&self) -> bool {
        self.options.selection_only || self.options.active_page_only
    }

    /// Writes node `i` into `out` (or a guide into the Guides layer).
    pub(crate) fn node(&mut self, i: usize, out: &mut Vec<ExportNode>) {
        let node = &self.tree.nodes[i];
        if node.is_container() {
            // A clip group: its clip is the group's `clipPath`, never an object of the file
            // (`specs/0067-clipping` criteria 21, 3e).
            let clip = self.document.clip_of(node.id);
            self.clip_stack.extend(clip);
            let mut inner = Vec::new();
            // Per written child: whether it holds a leaf the `clip-path` has to cut.
            let mut stencil = Vec::new();
            for &child in &self.tree.children[i] {
                if Some(self.tree.nodes[child].id) != clip {
                    let (written, before) = (inner.len(), self.stenciled);
                    self.node(child, &mut inner);
                    if inner.len() > written {
                        stencil.push(self.stenciled > before);
                    }
                }
            }
            if clip.is_some() {
                self.clip_stack.pop();
            }
            let empty_in_model = self.tree.children[i].is_empty();
            if !inner.is_empty() || (empty_in_model && !self.filtered()) {
                let mut state = state_of(node);
                let layer = matches!(node.kind, NodeKind::Layer);
                let clip = clip.map(|clip| curvyo_svg_core::ExportClip {
                    id: clip_id(node.id),
                    path: self.clip_path(clip),
                });
                let children = match clip {
                    // Content written as its clipped geometry is not cut by the `clip-path`
                    // again (the stroke follows the cut, criterion 8): only the runs of
                    // leaves that need it go into a clipped group of their own.
                    Some(clip) if stencil.contains(&false) && stencil.contains(&true) => {
                        inner = clip_runs(inner, &stencil, &clip);
                        inner
                    }
                    Some(clip) if !stencil.contains(&false) => {
                        state.clip = Some(clip);
                        inner
                    }
                    _ => inner,
                };
                out.push(ExportNode::Group {
                    state,
                    layer,
                    children,
                });
            }
            return;
        }
        if !self.written[i] {
            return;
        }
        let mut state = state_of(node);
        if self.keys.contains(&i) {
            state.key = Some(i);
        }
        let made = match self.clipped_leaf(i, &state) {
            Clipped::Geometry(made) => made,
            // Nothing of it shows inside its clips.
            Clipped::Hidden => return,
            Clipped::Pixels => {
                let Some(made) = self.leaf(i, state) else {
                    return;
                };
                if !self.clip_stack.is_empty() && !node.guide {
                    self.stenciled += 1;
                }
                made
            }
        };
        self.objects += 1;
        if node.guide {
            self.guides.push(made);
        } else {
            out.push(made);
        }
    }

    /// Leaf `i` inside clip groups as its clipped geometry in its own style (criterion 8, ADR 0109
    /// §8): hidden when nothing of it shows, pixels when it is not clipped by geometry (no
    /// clip group, a picture, a gradient, a clone written as `use`, a guide) and the group's
    /// `clip-path` cuts it.
    fn clipped_leaf(&self, i: usize, state: &ExportState) -> Clipped {
        if self.clip_stack.is_empty() || self.keys.contains(&i) || self.tree.nodes[i].guide {
            return Clipped::Pixels;
        }
        let Some(object) = self.tree.object(i) else {
            return Clipped::Pixels;
        };
        if !crate::clip::clip_follows_geometry(object)
            || (matches!(object, ObjectSnapshot::Clone(_))
                && self.tree.as_use(i, &self.written).is_some())
        {
            return Clipped::Pixels;
        }
        let chain: Vec<&ObjectSnapshot> = self
            .clip_stack
            .iter()
            .filter_map(|clip| {
                self.tree
                    .index
                    .get(clip)
                    .and_then(|&at| self.tree.object(at))
            })
            .collect();
        if chain.len() != self.clip_stack.len() {
            return Clipped::Pixels;
        }
        let (pieces, closed) =
            crate::clip::visible_pieces_of(object, &crate::clip::clip_area_of(&chain));
        let outlines: Vec<_> = pieces
            .into_iter()
            .enumerate()
            .filter(|(_, piece)| !piece.is_empty())
            .map(|(at, piece)| (piece, at < closed))
            .collect();
        let Some(path) = crate::clip::pieces_path(object.id(), object.style().clone(), outlines)
        else {
            return Clipped::Hidden;
        };
        let mut state = state.clone();
        if let ObjectSnapshot::Clone(clone) = object
            && !clone.chain.own_style
            && let Some(&source) = self.tree.index.get(&clone.chain.style_source)
        {
            state.opacity = self.tree.nodes[source].registers.opacity.get();
        }
        self.shape(&path, state)
            .map_or(Clipped::Hidden, Clipped::Geometry)
    }

    /// The outline of the clip leaf `clip` in the file's user units: its laid-out outlines (a
    /// text's glyphs, never a `<text>`), each closed.
    fn clip_path(&self, clip: curvyo_document_core::NodeId) -> kurbo::BezPath {
        let mut path = kurbo::BezPath::new();
        let Some(object) = self
            .tree
            .index
            .get(&clip)
            .and_then(|&at| self.tree.object(at))
        else {
            return path;
        };
        let point = |p: curvyo_document_core::Point| kurbo::Point::new(p.x, p.y);
        for outline in crate::clip::clip_outlines(object) {
            let Some(first) = outline.first() else {
                continue;
            };
            path.move_to(point(first.0));
            let closing = outline
                .iter()
                .zip(outline.iter().skip(1).chain(std::iter::once(first)));
            let count = outline.len();
            for (at, (from, to)) in closing.enumerate() {
                if from.2 == curvyo_document_core::Vec2::ZERO
                    && to.1 == curvyo_document_core::Vec2::ZERO
                {
                    // The straight closing segment is the `Z` itself (a stable round trip).
                    if at + 1 < count {
                        path.line_to(point(to.0));
                    }
                } else {
                    let (a, b) = (from.0.translated(from.2), to.0.translated(to.1));
                    path.curve_to(point(a), point(b), point(to.0));
                }
            }
            path.close_path();
        }
        self.t * path
    }

    fn leaf(&mut self, i: usize, mut state: ExportState) -> Option<ExportNode> {
        let object = self.tree.object(i)?;
        let t = self.t;
        match object {
            // A clone of a group, text or image: one group of its drawn leaves (ADR 0045 §8).
            ObjectSnapshot::Clone(clone) if clone.is_picture() => {
                let children = clone
                    .chain
                    .picture
                    .iter()
                    .flat_map(|p| p.iter())
                    .filter_map(|leaf| self.drawn_leaf(leaf))
                    .collect();
                Some(ExportNode::Group {
                    state,
                    layer: false,
                    children,
                })
            }
            ObjectSnapshot::Clone(clone) => {
                if let Some((origin, m)) = self.tree.as_use(i, &self.written) {
                    let kind = ExportKind::Use {
                        target: origin,
                        matrix: t * m * t.inverse(),
                    };
                    return Some(leaf_node(
                        state,
                        kind,
                        ExportStyle::default(),
                        Shadow::default(),
                    ));
                }
                if !clone.chain.own_style
                    && let Some(&source) = self.tree.index.get(&clone.chain.style_source)
                {
                    state.opacity = self.tree.nodes[source].registers.opacity.get();
                }
                self.shape(object, state)
            }
            ObjectSnapshot::Path(_) | ObjectSnapshot::Primitive(_) => self.shape(object, state),
            ObjectSnapshot::Sketch(sketch) => {
                let children = sketch_objects(sketch)
                    .iter()
                    .filter_map(|one| self.shape(one, ExportState::default()))
                    .collect();
                Some(ExportNode::Group {
                    state,
                    layer: false,
                    children,
                })
            }
            ObjectSnapshot::Text(text) => self.text(text, state),
            ObjectSnapshot::Image(image) => Some(ExportNode::Image {
                state,
                image: Box::new(export_image(image, self.document, t)?),
            }),
            // A dimension is never output (ADR 0027).
            ObjectSnapshot::Dimension(_) => None,
            // A registration mark is printed (ADR 0081 §3).
            ObjectSnapshot::RegistrationMark(mark) => {
                Some(crate::svg_export_marks::mark_node(mark, t, state))
            }
        }
    }

    /// One leaf a picture clone or a placed page draws, already in place: a path or primitive as
    /// its shape, a text, an image, a clone as what it draws.
    fn drawn_leaf(&mut self, leaf: &ObjectSnapshot) -> Option<ExportNode> {
        match leaf {
            ObjectSnapshot::Text(text) => self.text(text, ExportState::default()),
            ObjectSnapshot::Image(image) => Some(ExportNode::Image {
                state: ExportState::default(),
                image: Box::new(export_image(image, self.document, self.t)?),
            }),
            ObjectSnapshot::Clone(clone) if clone.is_picture() => {
                let children = clone
                    .chain
                    .picture
                    .iter()
                    .flat_map(|p| p.iter())
                    .filter_map(|inner| self.drawn_leaf(inner))
                    .collect();
                Some(ExportNode::Group {
                    state: ExportState::default(),
                    layer: false,
                    children,
                })
            }
            ObjectSnapshot::Dimension(_) => None,
            ObjectSnapshot::RegistrationMark(mark) => Some(crate::svg_export_marks::mark_node(
                mark,
                self.t,
                ExportState::default(),
            )),
            ObjectSnapshot::Sketch(sketch) => self.shape(
                &ObjectSnapshot::Path(sketch.resolved.clone()),
                ExportState::default(),
            ),
            other => self.shape(other, ExportState::default()),
        }
    }

    /// Every placed page as one group of its source page's members under its global matrix
    /// (ADR 0045 §8): on `laser` only when given (Active page only), else on every laser page.
    /// Fixtures, the origin marker, the placement box and the work-area text are never written.
    pub(crate) fn placed_pages(
        &mut self,
        laid: &curvyo_document_core::ObjectRead,
        pages: &[curvyo_document_core::Page],
        membership: &crate::PageMembership,
        laser: Option<&curvyo_document_core::Page>,
        out: &mut Vec<ExportNode>,
    ) {
        let guides: HashSet<curvyo_document_core::NodeId> = self
            .tree
            .nodes
            .iter()
            .filter(|n| n.guide || !n.visible)
            .map(|n| n.id)
            .collect();
        for placed in self.document.placed_pages() {
            if laser.is_some_and(|page| page.id != placed.output.id) {
                continue;
            }
            let (Some(source), Some(map)) = (placed.source.as_ref(), placed.global_map()) else {
                continue;
            };
            let Some(source) = pages.iter().find(|p| p.id == source.id) else {
                continue;
            };
            let members = crate::placement_members(&laid.objects, source, &guides, membership);
            let children: Vec<ExportNode> = members
                .iter()
                .filter_map(|&at| {
                    let mapped = curvyo_document_core::map_leaf(&laid.objects[at], map);
                    self.drawn_leaf(&mapped)
                })
                .collect();
            if children.is_empty() {
                continue;
            }
            self.objects += 1;
            out.push(ExportNode::Group {
                state: ExportState {
                    name: Some(format!("Placed page of {}", source.name)),
                    ..ExportState::default()
                },
                layer: false,
                children,
            });
        }
    }

    /// A path, primitive or clone, split into its fill and its stroke outline under Strokes as
    /// paths (criterion 146).
    fn shape(&self, object: &ObjectSnapshot, state: ExportState) -> Option<ExportNode> {
        if let Some(path) = object
            .drawn_path()
            .filter(|path| !path.width_points.is_empty())
        {
            let artwork = (self.artwork)(path)?;
            let (fill, outline) = artwork.as_ref();
            let mut children = Vec::new();
            if let Some(node) =
                self.shape(&ObjectSnapshot::Path(fill.clone()), ExportState::default())
            {
                children.push(node);
            }
            if let Some(outline) = outline
                && let Some(node) = self.shape(
                    &ObjectSnapshot::Path(outline.clone()),
                    ExportState::default(),
                )
            {
                children.push(node);
            }
            return Some(ExportNode::Group {
                state,
                layer: false,
                children,
            });
        }
        if object
            .drawn_path()
            .is_some_and(|path| path.curve_kind != curvyo_document_core::CurveKind::Bezier)
        {
            let evaluated = crate::evaluate_object(object).ok()?;
            return self.shape(&evaluated, state);
        }
        if let Some(pieces) = crate::svg_export_pattern::pattern_pieces_node(object, self.t) {
            let region = self.plain_shape(object, ExportState::default())?;
            return Some(ExportNode::Group {
                state,
                layer: false,
                // The pieces first, below the outline, as the canvas draws them; on a laser or plotter
                // document order is job order: the engraving before the outline is cut (ADR 0029 §7).
                children: vec![pieces, region],
            });
        }
        if let Some(path) = object
            .drawn_path()
            .filter(|path| !path.paint_runs.is_empty())
        {
            return Some(self.painted_shape(path, object, state));
        }
        self.plain_shape(object, state)
    }

    /// A generated path whose parts have their own colours: a group of one path per paint, in part
    /// order, each in its own fill (ADR 0091 P5). The gradient box is the whole object's.
    fn painted_shape(
        &self,
        path: &curvyo_document_core::PathSnapshot,
        object: &ObjectSnapshot,
        state: ExportState,
    ) -> ExportNode {
        let children = path
            .paint_groups()
            .iter()
            .map(|group| {
                let part = path.painted_part(group);
                let (style, shadow) = crate::svg_export_leaf::export_style(
                    &part.style,
                    crate::svg_export_leaf::svg_draws_markers(&part),
                );
                let style = crate::svg_export_gradient::with_gradient(
                    style,
                    &part.style.fill,
                    object.gradient_box(),
                    self.t,
                );
                let kind = crate::svg_export_leaf::path_kind(&part, self.t);
                // Under Strokes as paths a part's stroke is outlined as for any path (criterion 146).
                if self.options.strokes_as_paths && draws_stroke(&part.style) {
                    let model = part.style.clone();
                    let (outlines, markers) = stroked_outlines_of(&ObjectSnapshot::Path(part));
                    let stroke = stroke_outline_anchors(&outlines, &model, markers)
                        .map(|outline| offset_data(&outline, self.t));
                    return Self::split(
                        ExportState::default(),
                        (kind, style, shadow),
                        stroke,
                        &model,
                    );
                }
                leaf_node(ExportState::default(), kind, style, shadow)
            })
            .collect();
        ExportNode::Group {
            state,
            layer: false,
            children,
        }
    }

    /// [`Parts::shape`] without its pattern.
    fn plain_shape(&self, object: &ObjectSnapshot, state: ExportState) -> Option<ExportNode> {
        let (kind, style, mut shadow) = shape_leaf(object, self.t)?;
        if let Some([stroke, fill]) = self.threads.get(&object.id()) {
            shadow.stroke_thread.clone_from(stroke);
            shadow.fill_thread.clone_from(fill);
        }
        if !(self.options.strokes_as_paths && draws_stroke(object.style())) {
            return Some(leaf_node(state, kind, style, shadow));
        }
        let (outlines, markers) = stroked_outlines_of(object);
        let stroke = stroke_outline_anchors(&outlines, object.style(), markers)
            .map(|outline| offset_data(&outline, self.t));
        Some(Self::split(
            state,
            (kind, style, shadow),
            stroke,
            object.style(),
        ))
    }

    /// The group of a fill part and a stroke outline (criterion 146).
    fn split(
        state: ExportState,
        (kind, style, shadow): (ExportKind, ExportStyle, Shadow),
        stroke: Option<(kurbo::BezPath, String)>,
        model: &curvyo_document_core::Style,
    ) -> ExportNode {
        let mut children = Vec::new();
        if style.fill.is_some() {
            let fill_shadow = Shadow {
                dash: None,
                dash_fit: false,
                stroke_width: None,
                markers: None,
                stroke_thread: None,
                ..shadow
            };
            let fill_only = ExportStyle {
                fill: style.fill,
                fill_gradient: style.fill_gradient.clone(),
                stroke: None,
            };
            children.push(leaf_node(
                ExportState::default(),
                kind,
                fill_only,
                fill_shadow,
            ));
        }
        if let Some((path, node_types)) = stroke {
            let compound = path
                .elements()
                .iter()
                .filter(|e| matches!(e, kurbo::PathEl::MoveTo(_)))
                .count()
                > 1;
            let s = &model.stroke;
            children.push(leaf_node(
                ExportState::default(),
                ExportKind::Path {
                    path,
                    node_types,
                    id: if compound {
                        PathId::Compound
                    } else {
                        PathId::Path
                    },
                },
                ExportStyle {
                    fill: Some(paint(s.color, s.opacity.get())),
                    fill_gradient: None,
                    stroke: None,
                },
                Shadow::default(),
            ));
        }
        ExportNode::Group {
            state,
            layer: false,
            children,
        }
    }

    /// A text: live, or its glyph outlines (criteria 132 to 136); `None` for outlines without a
    /// node (a text of spaces).
    fn text(&mut self, text: &TextSnapshot, state: ExportState) -> Option<ExportNode> {
        let single_line = text.font.kind.is_single_line();
        let stroked = self.options.strokes_as_paths && draws_stroke(&text.style);
        let want_paths = single_line || self.options.text_as_paths || stroked;
        let glyphs = text
            .outline
            .as_deref()
            .filter(|outline| !outline.substitute)
            .map(|outline| &outline.glyphs);
        let Some(glyphs) = glyphs.filter(|_| want_paths) else {
            if want_paths && !single_line {
                self.texts_kept_live += 1;
            }
            let carrier = self.carrier_of(text);
            return Some(ExportNode::Text {
                state,
                text: Box::new(live_text(text, self.fonts, self.t, carrier)),
            });
        };
        if glyphs.subpaths().all(|s| s.anchors.is_empty()) {
            return None;
        }
        let mut style = text.style.clone();
        if single_line {
            style = single_line_style(&style).unwrap_or(style);
            style.fill.enabled = false;
        }
        let mut path = glyphs.clone();
        path.style = style.clone();
        let (export, shadow) = export_style(&style, false);
        // The glyphs share the text's one shade (`specs/0124-gradient-fill` criterion 21).
        let export = crate::svg_export_gradient::with_gradient(
            export,
            &style.fill,
            text.gradient_box(),
            self.t,
        );
        // One outline is a `path`, more a `compound`, as the import gives them back (criterion 152).
        let kind = path_kind(&path, self.t);
        if !(self.options.strokes_as_paths && draws_stroke(&style)) {
            return Some(leaf_node(state, kind, export, shadow));
        }
        let outlines: Vec<_> = path
            .subpaths()
            .map(|s| {
                let triples = s
                    .anchors
                    .iter()
                    .map(|a| (a.point, a.handle_in, a.handle_out))
                    .collect();
                (triples, s.closed)
            })
            .collect();
        let stroke = stroke_outline_anchors(&outlines, &style, false)
            .map(|outline| offset_data(&outline, self.t));
        Some(Self::split(state, (kind, export, shadow), stroke, &style))
    }

    /// The carrier of a text on path: its key and its outline's length.
    fn carrier_of(&self, text: &TextSnapshot) -> Option<OnCarrier> {
        let on = text.on_path.as_ref()?;
        let key = *self.tree.index.get(&on.carrier.node)?;
        let path = match self.tree.object(key)? {
            ObjectSnapshot::Primitive(p) => {
                let outline =
                    curvyo_document_core::drawing_outline_of_rotated(&p.shape, p.rotation);
                let nodes: Vec<_> = outline
                    .anchors
                    .iter()
                    .map(|a| (a.point, a.handle_in, a.handle_out, a.kind))
                    .collect();
                let mut path = kurbo::BezPath::new();
                let mut letters = String::new();
                crate::svg_export_leaf::push_outline(
                    &nodes,
                    outline.closed,
                    Affine::IDENTITY,
                    &mut path,
                    &mut letters,
                );
                path
            }
            other => {
                let drawn = other.drawn_path()?;
                let subpath = drawn.subpaths().nth(on.carrier.outline as usize)?;
                let one = PathSnapshot {
                    closed: subpath.closed,
                    anchors: subpath.anchors.to_vec(),
                    extra_subpaths: Vec::new(),
                    ..drawn.clone()
                };
                path_data(&one, Affine::IDENTITY).0
            }
        };
        let length = path
            .segments()
            .map(|seg| seg.arclen(LENGTH_ACCURACY_MM))
            .sum();
        Some(OnCarrier { key, length })
    }
}
