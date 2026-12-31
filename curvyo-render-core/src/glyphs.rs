//! Flat-colored triangle geometry for decoration glyphs — squares,
//! diamonds, circles, thin rectangles — built directly rather than
//! through `lyon`'s fill tessellator: these are small, constant-shape UI
//! glyphs, not document geometry, so there is no curve to tessellate and
//! no [`curvyo_document_core::Tolerance`] that could apply to them.
//!
//! Renamed from `primitives.rs` in `primitive-shapes`
//! (`specs/0003-primitive-shapes/adrs.md`: "after this slice, 'primitive'
//! means a document shape, and a module of that name holding UI glyphs
//! would mislead"). This module still means exactly what it always
//! did — UI glyph geometry — never a document primitive
//! ([`curvyo_document_core::Shape`]); [`crate::shape_preview`] is where
//! a document primitive's own stroke and handles are built, reusing
//! these glyphs as its drawing primitives.

use curvyo_document_core::{Angle, Point, Vec2};

use crate::color::RgbaColor;

/// One draw-list vertex: a document-space position plus a flat color.
/// No texture coordinate and no normal — every shape this crate produces
/// is a solid fill.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vertex {
    /// The vertex's document-space position (ADR 0001 §5: the view
    /// transform is applied once, uniformly, by whoever owns the GPU —
    /// never baked in here).
    pub position: Point,
    /// The vertex's flat color.
    pub color: RgbaColor,
}

/// A flat list of triangles: every three consecutive [`Vertex`]es form
/// one triangle. Ready for the host to upload as a single vertex buffer
/// (ADR 0001 §5: typed arrays, never JSON, cross the wasm boundary).
///
/// The list is artwork followed by an overlay. The artwork is a prefix cut
/// into **layers** (see [`DrawList::layers`]): every layer is painted at most
/// once per pixel, and a later layer paints over an earlier one. The rest is
/// the overlay, editor decorations that blend in list order as they always
/// did.
///
/// The document area may start with a **checkerboard prefix**
/// ([`DrawList::checker_end`]): its first vertices are a quad the host paints
/// with the checkerboard shader instead of the vertex colour
/// (`specs/0040-document-background`). The prefix is also artwork layer 0.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DrawList {
    /// The triangle list. `triangles.len()` is always a multiple of 3.
    pub triangles: Vec<Vertex>,
    /// The vertex index at which each artwork layer ends, ascending. The
    /// layers cover `triangles[..layers.last()]`; what follows is the overlay.
    layers: Vec<usize>,
    /// The number of leading vertices the host paints as a checkerboard; `0`
    /// when there is none. Always the end of artwork layer 0 when not 0.
    checker_end: usize,
    /// The images of the artwork, each naming its own (empty) artwork layer
    /// (`crate::image_layer`).
    pub images: Vec<crate::image_layer::ImageQuad>,
    /// The gradient-filled tessellations of the artwork (`crate::gradient_fill`).
    pub(crate) gradients: Vec<crate::gradient_fill::GradientSpan>,
    /// The stop table the gradient spans read.
    pub(crate) gradient_stops: Vec<crate::gradient_fill::StopTexel>,
    /// Where clip groups begin and end in the artwork (`crate::clip_span`), in list order.
    pub(crate) clip_marks: Vec<crate::clip_span::ClipMark>,
}

impl DrawList {
    /// The number of triangles.
    #[must_use]
    pub fn triangle_count(&self) -> usize {
        self.triangles.len() / 3
    }

    /// The vertex index at which each artwork layer ends, ascending. Layer
    /// `i` covers the vertices from the end of layer `i - 1` (or 0) to
    /// `layers()[i]`. A host that paints each layer at most once per pixel
    /// (a depth test with one depth value per layer) gets the single coverage
    /// that a translucent stroke needs: `lyon`'s stroke tessellator emits
    /// overlapping triangles at joins and self-crossings, which would blend
    /// twice.
    #[must_use]
    pub fn layers(&self) -> &[usize] {
        &self.layers
    }

    /// The number of leading vertices (the document area's quad) the host paints
    /// with the checkerboard shader; `0` when the document area is a plain colour.
    /// These vertices are artwork layer 0 and carry a placeholder colour.
    #[must_use]
    pub const fn checker_end(&self) -> usize {
        self.checker_end
    }

    /// The vertex index at which the overlay starts: the end of the last
    /// artwork layer, or 0 when there is no artwork.
    #[must_use]
    pub fn overlay_start(&self) -> usize {
        self.layers.last().copied().unwrap_or(0)
    }

    /// One depth value per vertex for a host that paints with a depth test of
    /// "less" and a clear value of 1: artwork layer `k` of `n` gets
    /// `1 - (k + 1) / (n + 1)`, so every later layer is nearer than every
    /// earlier one and a pixel is written at most once per layer. Overlay
    /// vertices get 0; a host draws them with the depth test off.
    #[must_use]
    pub fn vertex_depths(&self) -> Vec<f32> {
        let count = self.layers.len();
        let mut depths = Vec::with_capacity(self.triangles.len());
        let mut start = 0;
        for (index, &end) in self.layers.iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let depth = 1.0 - (index + 1) as f32 / (count + 1) as f32;
            depths.resize(depths.len() + (end - start), depth);
            start = end;
        }
        depths.resize(self.triangles.len(), 0.0);
        depths
    }

    /// Closes the triangles pushed since the last boundary as one artwork
    /// layer. Only the artwork builder calls this, on a list it is still
    /// building (so there is no overlay yet); it does nothing when nothing
    /// was pushed.
    pub(crate) fn close_layer(&mut self) {
        let end = self.triangles.len();
        if end > self.overlay_start() {
            self.layers.push(end);
        }
    }

    /// Closes an artwork layer with no triangles and returns its index: the layer of an image.
    pub(crate) fn push_empty_layer(&mut self) -> usize {
        self.close_layer();
        self.layers.push(self.triangles.len());
        self.layers.len() - 1
    }

    /// Closes the triangles pushed so far as the checkerboard prefix, which is
    /// also artwork layer 0. Only the document-area builder calls this, on an
    /// empty list.
    pub(crate) fn close_checker_prefix(&mut self) {
        debug_assert!(self.layers.is_empty() && self.checker_end == 0);
        self.close_layer();
        self.checker_end = self.triangles.len();
    }

    /// Appends `layer` (one tessellation) as a new artwork layer. Only the
    /// artwork builder calls this, before any overlay exists.
    pub(crate) fn extend_artwork(&mut self, layer: Self) {
        self.triangles.extend(layer.triangles);
        self.close_layer();
    }

    /// Appends the artwork layers of `other`, a list of layers of triangles alone (no overlay,
    /// image, gradient or clip mark), as [`DrawList::extend`] would; `other` is kept. Only the
    /// artwork builder calls this, before any overlay exists.
    pub(crate) fn extend_artwork_layers(&mut self, other: &Self) {
        debug_assert!(
            other.overlay_start() == other.triangles.len()
                && other.checker_end == 0
                && other.images.is_empty()
                && other.gradients.is_empty()
                && other.clip_marks.is_empty(),
            "layers of triangles alone"
        );
        let base = self.triangles.len();
        self.triangles.extend_from_slice(&other.triangles);
        self.layers
            .extend(other.layers.iter().map(|end| end + base));
    }

    /// [`DrawList::extend_artwork_layers`] with every vertex moved by `offset`.
    pub(crate) fn extend_artwork_layers_moved(
        &mut self,
        other: &Self,
        offset: curvyo_document_core::Vec2,
    ) {
        let base = self.triangles.len();
        self.extend_artwork_layers(other);
        for vertex in &mut self.triangles[base..] {
            vertex.position = vertex.position.translated(offset);
        }
    }

    /// Appends `layer`'s triangles mapped by `m`, every vertex in `color`, as a new artwork layer:
    /// the shared tessellation of a linked clone's root (`crate::shared_outline`).
    pub(crate) fn extend_artwork_mapped(
        &mut self,
        layer: &Self,
        m: curvyo_document_core::Affine,
        color: RgbaColor,
    ) {
        self.triangles.reserve(layer.triangles.len());
        self.triangles
            .extend(layer.triangles.iter().map(|vertex| Vertex {
                position: m.apply_point(vertex.position),
                color,
            }));
        self.close_layer();
    }

    /// A list of overlay triangles from a flat vertex list (tests).
    #[cfg(test)]
    pub(crate) fn from_triangles(triangles: Vec<Vertex>) -> Self {
        Self {
            triangles,
            ..Self::default()
        }
    }

    pub(crate) fn push_vertex(&mut self, vertex: Vertex) {
        self.triangles.push(vertex);
    }

    /// Moves every vertex and image corner through `map`: a placement draws the artwork of its
    /// drawing page on an output page through one composed matrix, the outlines reused
    /// (`specs/0093-laser-workbench-shell`, ADR 0032 §6).
    pub fn map_positions(&mut self, map: impl Fn(Point) -> Point) {
        for vertex in &mut self.triangles {
            vertex.position = map(vertex.position);
        }
        for image in &mut self.images {
            image.corners = image.corners.map(&map);
        }
    }

    /// Appends another draw list to this one. Its artwork layers stay layers
    /// when this list has no overlay yet (artwork is extended before
    /// decorations); otherwise its triangles join this list's overlay. This
    /// list keeps its checkerboard prefix; `other` has none (only the document
    /// area has one, and it comes first).
    pub fn extend(&mut self, other: Self) {
        debug_assert_eq!(
            other.checker_end, 0,
            "only the first list has a checkerboard"
        );
        let base = self.triangles.len();
        let keeps_layers = self.overlay_start() == base;
        // invariant: a table of more than `u32::MAX` stops cannot be allocated.
        let stop_base = u32::try_from(self.gradient_stops.len()).unwrap_or(u32::MAX);
        self.gradient_stops.extend(other.gradient_stops);
        self.gradients.extend(
            other
                .gradients
                .into_iter()
                .map(|span| span.shifted(base, stop_base)),
        );
        self.triangles.extend(other.triangles);
        if keeps_layers {
            let layer_base = self.layers.len();
            self.images.extend(other.images.into_iter().map(|mut quad| {
                quad.layer += layer_base;
                quad
            }));
            self.clip_marks.extend(
                other
                    .clip_marks
                    .into_iter()
                    .map(|mark| mark.shifted(base, layer_base)),
            );
            self.layers
                .extend(other.layers.into_iter().map(|end| end + base));
        }
    }

    /// Where clip groups begin and end in the artwork, in list order (ADR 0109 §4): a host with a
    /// stencil buffer draws each mark's clip triangles into it before the layers that follow.
    #[must_use]
    pub fn clip_marks(&self) -> &[crate::clip_span::ClipMark] {
        &self.clip_marks
    }

    /// Appends `clip` (a fill tessellation) as an artwork layer of its own that the host never
    /// paints, and marks it as the start (`open`) or the end of a clip group at nesting `depth`
    /// (1 for the outermost). An end mark names the triangles of its start and adds none.
    pub(crate) fn mark_clip(
        &mut self,
        clip: Option<Self>,
        depth: u32,
        open: Option<std::ops::Range<usize>>,
    ) -> std::ops::Range<usize> {
        self.close_layer();
        let opens = open.is_none();
        let range = match (clip, open) {
            (Some(clip), _) => {
                let start = self.triangles.len();
                self.triangles.extend(clip.triangles);
                let end = self.triangles.len();
                self.close_layer();
                start..end
            }
            (None, Some(range)) => range,
            (None, None) => self.triangles.len()..self.triangles.len(),
        };
        self.clip_marks.push(crate::clip_span::ClipMark {
            clip: range.clone(),
            depth,
            open: opens,
            layers_before: self.layers.len(),
        });
        range
    }

    fn push_triangle(&mut self, a: Point, b: Point, c: Point, color: RgbaColor) {
        self.triangles.push(Vertex { position: a, color });
        self.triangles.push(Vertex { position: b, color });
        self.triangles.push(Vertex { position: c, color });
    }

    /// Appends a quad given its four corners in order around its
    /// perimeter (either winding — this crate's glyphs are never culled
    /// by face direction).
    fn push_quad(&mut self, a: Point, b: Point, c: Point, d: Point, color: RgbaColor) {
        self.push_triangle(a, b, c, color);
        self.push_triangle(a, c, d, color);
    }
}

/// A line-like shape drawn over its white casing (`0007` criterion 40): `draw`
/// is called twice, first with `width_mm` times [`crate::theme::CASING_WIDTH_FACTOR`]
/// and the casing colour, then with `width_mm` and `color`, and the two results
/// are concatenated, casing first. The one place the rule "casing one line
/// width wider on each side, under the line" lives for everything that is a
/// line of one width.
pub(crate) fn cased(
    width_mm: f64,
    color: RgbaColor,
    casing: RgbaColor,
    mut draw: impl FnMut(f64, RgbaColor) -> DrawList,
) -> DrawList {
    let mut list = draw(width_mm * crate::theme::CASING_WIDTH_FACTOR, casing);
    list.extend(draw(width_mm, color));
    list
}

/// The axis-aligned rectangle between the corners `a` and `b`, filled.
#[must_use]
pub(crate) fn filled_rect(a: Point, b: Point, color: RgbaColor) -> DrawList {
    let mut list = DrawList::default();
    list.push_quad(a, Point::new(b.x, a.y), b, Point::new(a.x, b.y), color);
    list
}

/// An axis-aligned square centered at `center`, `size_mm` wide — a
/// corner node glyph (`docs/design-system.md`).
#[must_use]
pub fn square(center: Point, size_mm: f64, color: RgbaColor) -> DrawList {
    let half = size_mm / 2.0;
    let mut list = DrawList::default();
    list.push_quad(
        center.translated(Vec2::new(-half, -half)),
        center.translated(Vec2::new(half, -half)),
        center.translated(Vec2::new(half, half)),
        center.translated(Vec2::new(-half, half)),
        color,
    );
    list
}

/// An axis-aligned square with rounded corners ("squircle"),
/// `size_mm` wide and corner radius `radius_mm`, centered at `center` —
/// `object-transform`'s resize-handle glyph (`docs/design-system.md`:
/// "8×8px... 2px corner radius"). `radius_mm` is clamped to half the
/// side; `0` degenerates to [`square`].
#[must_use]
pub fn rounded_square(center: Point, size_mm: f64, radius_mm: f64, color: RgbaColor) -> DrawList {
    rounded_rect(
        center,
        (size_mm, size_mm),
        radius_mm,
        Angle::from_radians(0.0),
        color,
    )
}

/// A rectangle `size_mm` = (along, across) with rounded corners, turned by
/// `angle` (clockwise in Y-down) about `center` — the skew handle's
/// hover and dragging ground. `radius_mm` is clamped to half the shorter
/// side.
#[must_use]
pub fn rounded_rect(
    center: Point,
    size_mm: (f64, f64),
    radius_mm: f64,
    angle: Angle,
    color: RgbaColor,
) -> DrawList {
    const ARC_SEGMENTS: usize = 4;
    let (half_w, half_h) = (size_mm.0 / 2.0, size_mm.1 / 2.0);
    let radius = radius_mm.clamp(0.0, half_w.min(half_h));
    // Corner arc centers and the angle (in Y-down radians) each arc
    // starts at, clockwise on screen: top-right, bottom-right,
    // bottom-left, top-left.
    let corners = [
        (
            Point::new(half_w - radius, -(half_h - radius)),
            -std::f64::consts::FRAC_PI_2,
        ),
        (Point::new(half_w - radius, half_h - radius), 0.0),
        (
            Point::new(-(half_w - radius), half_h - radius),
            std::f64::consts::FRAC_PI_2,
        ),
        (
            Point::new(-(half_w - radius), -(half_h - radius)),
            std::f64::consts::PI,
        ),
    ];
    let turn = Vec2::new(1.0, 0.0).rotated(angle);
    let place = |x: f64, y: f64| {
        // `turn` is the unit x axis, its perpendicular the unit y axis.
        center.translated(Vec2::new(x * turn.x - y * turn.y, x * turn.y + y * turn.x))
    };
    let mut outline: Vec<Point> = Vec::with_capacity(4 * (ARC_SEGMENTS + 1));
    for (arc_center, start) in corners {
        for i in 0..=ARC_SEGMENTS {
            #[allow(clippy::cast_precision_loss)] // tiny compile-time constant
            let t = i as f64 / ARC_SEGMENTS as f64;
            let angle = start + t * std::f64::consts::FRAC_PI_2;
            outline.push(place(
                arc_center.x + radius * libm::cos(angle),
                arc_center.y + radius * libm::sin(angle),
            ));
        }
    }
    let mut list = DrawList::default();
    for i in 0..outline.len() {
        let next = (i + 1) % outline.len();
        list.push_triangle(center, outline[i], outline[next], color);
    }
    list
}

/// An arrow from `from` to `to`: a `width_mm` shaft ending in a triangular
/// head `head_mm` long and `2 * head_mm` wide (a 3 px head is 6 px across).
/// Empty when the two points coincide.
#[must_use]
pub fn arrow(from: Point, to: Point, width_mm: f64, head_mm: f64, color: RgbaColor) -> DrawList {
    let direction = from.vector_to(to);
    let mut list = DrawList::default();
    if direction.length() <= f64::EPSILON {
        return list;
    }
    let unit = direction.normalized_to(1.0);
    let head_len = head_mm.min(direction.length());
    let base = to.translated(unit.scaled(-head_len));
    list.extend(thick_line(from, base, width_mm, color));
    let side = Vec2::new(-unit.y, unit.x).scaled(head_mm);
    list.push_triangle(
        to,
        base.translated(side),
        base.translated(side.negated()),
        color,
    );
    list
}

/// A circular-arrow icon: a `thickness_mm`-wide arc sweeping 270° around
/// `center` at `diameter_mm` outer diameter, ending in a triangular
/// arrowhead pointing clockwise — `object-transform`'s rotate-handle
/// glyph (`docs/design-system.md`: "circular-arrow icon glyph (not a
/// dot)").
#[must_use]
pub fn arc_arrow(center: Point, diameter_mm: f64, thickness_mm: f64, color: RgbaColor) -> DrawList {
    const SEGMENTS: usize = 12;
    let outer = diameter_mm / 2.0;
    let mid = (outer - thickness_mm / 2.0).max(0.0);
    let inner = (outer - thickness_mm).max(0.0);
    // Starts at the top-right (-60° from +x, Y-down), sweeps clockwise
    // 270° so the opening sits at the top-right, where the arrowhead
    // points back into it.
    let start = -std::f64::consts::FRAC_PI_3;
    let sweep = 1.5 * std::f64::consts::PI;
    let at = |radius: f64, t: f64| {
        let angle = start + t * sweep;
        center.translated(Vec2::new(
            radius * libm::cos(angle),
            radius * libm::sin(angle),
        ))
    };
    let mut list = DrawList::default();
    for i in 0..SEGMENTS {
        #[allow(clippy::cast_precision_loss)] // tiny compile-time constant
        let (t0, t1) = (i as f64 / SEGMENTS as f64, (i + 1) as f64 / SEGMENTS as f64);
        list.push_quad(
            at(outer, t0),
            at(outer, t1),
            at(inner, t1),
            at(inner, t0),
            color,
        );
    }
    // Arrowhead at the sweep's end, pointing along the clockwise tangent.
    let end_angle = start + sweep;
    let tangent = Vec2::new(-libm::sin(end_angle), libm::cos(end_angle));
    let tip = at(mid, 1.0).translated(tangent.scaled(thickness_mm * 1.6));
    let base_half = thickness_mm;
    list.push_triangle(
        tip,
        at(mid + base_half, 1.0),
        at((mid - base_half).max(0.0), 1.0),
        color,
    );
    list
}

/// A square rotated 45°, `size_mm` corner-to-corner, centered at
/// `center` — a smooth node glyph (`docs/design-system.md`).
#[must_use]
pub fn diamond(center: Point, size_mm: f64, color: RgbaColor) -> DrawList {
    let half = size_mm / 2.0;
    let mut list = DrawList::default();
    list.push_quad(
        center.translated(Vec2::new(0.0, -half)),
        center.translated(Vec2::new(half, 0.0)),
        center.translated(Vec2::new(0.0, half)),
        center.translated(Vec2::new(-half, 0.0)),
        color,
    );
    list
}

/// An equilateral triangle, point-up, centered at `center`, with its
/// three corners inscribed on a circle of radius `size_mm / 2` — the
/// same circumradius `diamond`'s own four corners sit on, so the two
/// glyphs read as comparably sized — an asymmetric node glyph
/// (`docs/design-system.md`). Three corners vs. `square`/`diamond`'s
/// four is a genuine silhouette difference, not a third rotation of the
/// same polygon (`specs/0006-path-merge-split-and-node-types/
/// specification.md`'s UX notes).
#[must_use]
pub fn triangle(center: Point, size_mm: f64, color: RgbaColor) -> DrawList {
    let radius = size_mm / 2.0;
    // The other two corners sit 120°/240° around from the top one;
    // `cos(30°) = √3/2` is this triangle's own half-width at that radius.
    let half_width = radius * 3.0_f64.sqrt() / 2.0;
    let mut list = DrawList::default();
    list.push_triangle(
        center.translated(Vec2::new(0.0, -radius)),
        center.translated(Vec2::new(half_width, radius * 0.5)),
        center.translated(Vec2::new(-half_width, radius * 0.5)),
        color,
    );
    list
}

/// One filled triangle with the corners `a`, `b` and `c`.
#[must_use]
pub(crate) fn filled_triangle(a: Point, b: Point, c: Point, color: RgbaColor) -> DrawList {
    let mut list = DrawList::default();
    list.push_triangle(a, b, c, color);
    list
}

/// A thin rectangle running from `a` to `b`, `width_mm` wide — a handle
/// line. Empty when `a` and `b` coincide (nothing to draw, not a
/// division by zero).
#[must_use]
pub fn thick_line(a: Point, b: Point, width_mm: f64, color: RgbaColor) -> DrawList {
    let mut list = DrawList::default();
    push_thick_line(&mut list, a, b, width_mm, color);
    list
}

/// [`thick_line`] appended to `list` in place: the same triangles without a list of its own
/// (the fixture layer draws tens of thousands of them per frame, `0113` criterion 42a; a
/// family page's Operations view, `0159` criterion 30).
pub fn push_thick_line(list: &mut DrawList, a: Point, b: Point, width_mm: f64, color: RgbaColor) {
    let direction = a.vector_to(b);
    if direction.length() <= f64::EPSILON {
        return;
    }
    let normal = Vec2::new(-direction.y, direction.x).normalized_to(width_mm / 2.0);
    list.push_quad(
        a.translated(normal),
        b.translated(normal),
        b.translated(normal.negated()),
        a.translated(normal.negated()),
        color,
    );
}

/// A dashed line from `from` to `to`: dashes `on_mm` long with `off_mm` gaps, `width_mm` wide.
/// Empty when the two ends coincide.
#[must_use]
pub(crate) fn dashed_line(
    from: Point,
    to: Point,
    width_mm: f64,
    (on_mm, off_mm): (f64, f64),
    color: RgbaColor,
) -> DrawList {
    let mut list = DrawList::default();
    let length = from.vector_to(to).length();
    if !length.is_finite() || length <= 0.0 || on_mm + off_mm <= 0.0 {
        return list;
    }
    let step = from.vector_to(to).scaled(1.0 / length);
    let mut at = 0.0;
    while at < length {
        let end = (at + on_mm).min(length);
        push_thick_line(
            &mut list,
            from.translated(step.scaled(at)),
            from.translated(step.scaled(end)),
            width_mm,
            color,
        );
        at += on_mm + off_mm;
    }
    list
}

/// A closed four-corner outline, `width_mm` thick on every edge — the
/// selection/hover bounding-box decoration (`select_decoration.rs`,
/// `shape_preview.rs`). Takes corners rather than `(min, max)` so a
/// rotated object's box follows its own orientation (`object-transform`
/// acceptance criterion 18).
#[must_use]
pub fn quad_outline(corners: [Point; 4], width_mm: f64, color: RgbaColor) -> DrawList {
    let mut list = DrawList::default();
    for i in 0..4 {
        list.extend(thick_line(
            corners[i],
            corners[(i + 1) % 4],
            width_mm,
            color,
        ));
    }
    list
}

/// The glyph of a node of `kind` on a curve of `curve`: on a Bézier path a square (corner),
/// diamond (smooth) or triangle (asymmetric); on a Spiro or B-spline a square for a corner and a
/// circle for a smooth point, which has no handles (`specs/0110` UX notes, review U10).
pub(crate) fn node_glyph(
    curve: curvyo_document_core::CurveKind,
    kind: curvyo_document_core::AnchorKind,
) -> fn(Point, f64, RgbaColor) -> DrawList {
    use curvyo_document_core::AnchorKind;
    match (curve.is_bezier(), kind) {
        (_, AnchorKind::Corner) => square,
        (true, AnchorKind::Symmetric) => diamond,
        (true, AnchorKind::Asymmetric) => triangle,
        (false, _) => circle,
    }
}

/// A filled circle centered at `center`, `diameter_mm` across — a handle
/// endpoint glyph.
#[must_use]
pub fn circle(center: Point, diameter_mm: f64, color: RgbaColor) -> DrawList {
    ring_or_disc(center, diameter_mm, None, color)
}

/// A ring (annulus), `diameter_mm` outer diameter and `thickness_mm`
/// thick, centered at `center` — the hover ring.
#[must_use]
pub fn ring(center: Point, diameter_mm: f64, thickness_mm: f64, color: RgbaColor) -> DrawList {
    ring_or_disc(center, diameter_mm, Some(thickness_mm), color)
}

/// Many rings of one size and colour appended to `list` at once: the unit circle is computed
/// once and the list grows once, so thousands of rings (a node marquee's pre-selection rings,
/// `specs/0053-node-marquee-selection/` criterion 25) cost no trigonometry per ring. The same
/// shape as [`ring`].
pub fn rings(
    list: &mut DrawList,
    centers: &[Point],
    diameter_mm: f64,
    thickness_mm: f64,
    color: RgbaColor,
) {
    const SEGMENTS: usize = crate::theme::CIRCLE_SEGMENTS;
    let outer = diameter_mm / 2.0;
    let inner = (outer - thickness_mm).max(0.0);
    // `SEGMENTS` is a small compile-time constant, nowhere near `f64`'s mantissa limit.
    #[allow(clippy::cast_precision_loss)]
    let unit: Vec<(f64, f64)> = (0..=SEGMENTS)
        .map(|i| {
            let angle = (i as f64) / (SEGMENTS as f64) * std::f64::consts::TAU;
            (libm::cos(angle), libm::sin(angle))
        })
        .collect();
    list.triangles.reserve(centers.len() * SEGMENTS * 6);
    for &center in centers {
        let at = |radius: f64, (cos, sin): (f64, f64)| {
            Point::new(center.x + cos * radius, center.y + sin * radius)
        };
        for pair in unit.windows(2) {
            list.push_quad(
                at(outer, pair[0]),
                at(outer, pair[1]),
                at(inner, pair[1]),
                at(inner, pair[0]),
                color,
            );
        }
    }
}

fn ring_or_disc(
    center: Point,
    diameter_mm: f64,
    thickness_mm: Option<f64>,
    color: RgbaColor,
) -> DrawList {
    const SEGMENTS: usize = crate::theme::CIRCLE_SEGMENTS;
    let outer = diameter_mm / 2.0;
    let inner = thickness_mm.map(|t| (outer - t).max(0.0));
    // `SEGMENTS` is a small compile-time constant (`crate::theme::
    // CIRCLE_SEGMENTS`), nowhere near `f64`'s 52-bit mantissa limit.
    #[allow(clippy::cast_precision_loss)]
    let on_circle = |radius: f64, i: usize| {
        let angle = (i as f64) / (SEGMENTS as f64) * std::f64::consts::TAU;
        center.translated(Vec2::new(
            libm::cos(angle) * radius,
            libm::sin(angle) * radius,
        ))
    };

    let mut list = DrawList::default();
    for i in 0..SEGMENTS {
        let next = (i + 1) % SEGMENTS;
        match inner {
            None => list.push_triangle(center, on_circle(outer, i), on_circle(outer, next), color),
            Some(inner) => list.push_quad(
                on_circle(outer, i),
                on_circle(outer, next),
                on_circle(inner, next),
                on_circle(inner, i),
                color,
            ),
        }
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn square_has_two_triangles_at_the_right_bounds() {
        let list = square(Point::new(0.0, 0.0), 2.0, RgbaColor::BLACK);
        assert_eq!(list.triangle_count(), 2);
        for vertex in &list.triangles {
            assert!(vertex.position.x.abs() <= 1.0 + 1e-9);
            assert!(vertex.position.y.abs() <= 1.0 + 1e-9);
        }
    }

    #[test]
    fn rounded_square_stays_inside_its_square_and_cuts_the_corners() {
        let list = rounded_square(Point::new(0.0, 0.0), 8.0, 2.0, RgbaColor::BLACK);
        assert!(
            list.triangle_count() > 2,
            "more than a plain square's two triangles"
        );
        for vertex in &list.triangles {
            assert!(vertex.position.x.abs() <= 4.0 + 1e-9);
            assert!(vertex.position.y.abs() <= 4.0 + 1e-9);
            // No vertex sits on the sharp corner (4, 4).
            let near_corner = (vertex.position.x.abs() - 4.0).abs() < 1e-9
                && (vertex.position.y.abs() - 4.0).abs() < 1e-9;
            assert!(
                !near_corner,
                "corner must be rounded: {:?}",
                vertex.position
            );
        }
    }

    #[test]
    fn arc_arrow_is_an_open_arc_with_an_arrowhead_inside_its_diameter_budget() {
        let list = arc_arrow(Point::new(0.0, 0.0), 12.0, 1.5, RgbaColor::BLACK);
        assert!(list.triangle_count() > 12, "arc strip plus arrowhead");
        // A 270° arc: fewer arc triangles than a full ring's own.
        let full_ring = ring(Point::new(0.0, 0.0), 12.0, 1.5, RgbaColor::BLACK);
        assert!(list.triangle_count() < full_ring.triangle_count() * 2);
        for vertex in &list.triangles {
            let r = vertex.position.vector_to(Point::new(0.0, 0.0)).length();
            assert!(
                r <= 6.0 + 2.5,
                "arrowhead may flare outside the arc, but only slightly"
            );
        }
    }

    #[test]
    fn triangle_is_one_triangle_point_up_inscribed_in_the_box() {
        let list = triangle(Point::new(0.0, 0.0), 14.0, RgbaColor::BLACK);
        assert_eq!(list.triangle_count(), 1);
        for vertex in &list.triangles {
            assert!(vertex.position.x.abs() <= 7.0 + 1e-9);
            assert!(vertex.position.y.abs() <= 7.0 + 1e-9);
        }
        // Exactly one vertex sits at the top point (0, -radius); the
        // other two sit lower (point-up, not point-down or sideways).
        let top_count = list
            .triangles
            .iter()
            .filter(|v| v.position.y < -6.9)
            .count();
        assert_eq!(top_count, 1);
    }

    #[test]
    fn thick_line_between_coincident_points_is_empty() {
        let list = thick_line(
            Point::new(1.0, 1.0),
            Point::new(1.0, 1.0),
            1.0,
            RgbaColor::BLACK,
        );
        assert_eq!(list.triangles.len(), 0);
    }

    #[test]
    fn thick_line_is_perpendicular_to_its_direction() {
        let list = thick_line(
            Point::new(0.0, 0.0),
            Point::new(10.0, 0.0),
            2.0,
            RgbaColor::BLACK,
        );
        assert_eq!(list.triangle_count(), 2);
        // A horizontal line's thickness is vertical: some vertex must sit
        // away from y=0.
        assert!(list.triangles.iter().any(|v| v.position.y.abs() > 0.5));
    }

    #[test]
    fn circle_approximates_the_requested_radius() {
        let list = circle(Point::new(0.0, 0.0), 10.0, RgbaColor::BLACK);
        assert_eq!(list.triangle_count(), crate::theme::CIRCLE_SEGMENTS);
        for vertex in &list.triangles {
            let r = vertex.position.vector_to(Point::new(0.0, 0.0)).length();
            assert!(r <= 5.0 + 1e-9);
        }
    }

    #[test]
    fn ring_has_an_outer_and_inner_radius() {
        let list = ring(Point::new(0.0, 0.0), 10.0, 2.0, RgbaColor::BLACK);
        let radii: Vec<f64> = list
            .triangles
            .iter()
            .map(|v| v.position.vector_to(Point::new(0.0, 0.0)).length())
            .collect();
        let max = radii.iter().copied().fold(0.0, f64::max);
        let min = radii.iter().copied().fold(f64::MAX, f64::min);
        assert!((max - 5.0).abs() < 1e-9);
        assert!((min - 3.0).abs() < 1e-9);
    }
}

#[cfg(test)]
mod layer_tests {
    use super::*;

    fn vertex() -> Vertex {
        Vertex {
            position: Point::new(0.0, 0.0),
            color: RgbaColor::BLACK,
        }
    }

    fn layered(layer_count: usize) -> DrawList {
        let mut list = DrawList::default();
        for _ in 0..layer_count {
            let mut one = DrawList::default();
            one.push_triangle(
                Point::new(0.0, 0.0),
                Point::new(1.0, 0.0),
                Point::new(0.0, 1.0),
                RgbaColor::BLACK,
            );
            list.extend_artwork(one);
        }
        list
    }

    #[test]
    fn layers_are_vertex_boundaries_in_order() {
        assert_eq!(layered(3).layers(), [3, 6, 9]);
        assert_eq!(layered(0).layers().len(), 0);
        assert_eq!(layered(2).overlay_start(), 6);
    }

    #[test]
    fn extending_keeps_artwork_layers_until_an_overlay_exists() {
        let mut frame = DrawList::default();
        frame.extend(layered(2));
        frame.extend(layered(1));
        assert_eq!(
            frame.layers(),
            [3, 6, 9],
            "artwork after artwork stays layered"
        );
        let overlay = DrawList {
            triangles: vec![vertex(); 3],
            ..DrawList::default()
        };
        frame.extend(overlay);
        assert_eq!(frame.overlay_start(), 9);
        frame.extend(layered(2));
        assert_eq!(
            frame.layers(),
            [3, 6, 9],
            "after an overlay, more artwork is overlay too"
        );
        assert_eq!(frame.triangles.len(), 9 + 3 + 6);
    }

    #[test]
    fn vertex_depths_put_later_layers_nearer_and_the_overlay_at_zero() {
        let mut frame = DrawList::default();
        frame.extend(layered(3));
        frame.extend(DrawList {
            triangles: vec![vertex(); 3],
            ..DrawList::default()
        });
        let depths = frame.vertex_depths();
        assert_eq!(depths.len(), frame.triangles.len());
        assert_eq!(depths[..3], [0.75; 3]);
        assert_eq!(depths[3..6], [0.5; 3]);
        assert_eq!(depths[6..9], [0.25; 3]);
        assert_eq!(depths[9..], [0.0; 3]);
        assert!(depths.iter().all(|d| (0.0..1.0).contains(d)));
    }

    #[test]
    fn a_hundred_thousand_layers_keep_distinct_depths() {
        let mut list = DrawList::default();
        for _ in 0..100_000 {
            let mut one = DrawList::default();
            one.triangles.push(vertex());
            list.extend_artwork(one);
        }
        let depths = list.vertex_depths();
        assert!(
            depths.windows(2).all(|w| w[1] < w[0]),
            "strictly nearer, layer by layer"
        );
    }

    #[test]
    fn an_empty_layer_is_not_recorded() {
        let mut list = DrawList::default();
        list.extend_artwork(DrawList::default());
        assert_eq!(list.layers().len(), 0);
    }
}
