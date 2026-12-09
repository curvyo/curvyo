//! `Document`'s style command (`specs/0007-stroke-and-fill-styling/adrs.md`,
//! "register granularity" and "interaction commits"): one style-field edit over
//! several objects. It resolves all its ids before the first write, so one stale
//! id refuses the whole call, writes only where a value actually changes, and
//! ends in at most one commit.

use std::collections::HashSet;

use loro::LoroMap;

use crate::document::{Document, OBJECTS_TREE};
use crate::gradient_model::{GradientGeometry, GradientKind, GradientStops, StopOffset};
use crate::path_codec::leaf_exists;
use crate::path_model::{Color, NodeId};
use crate::paths::tree_id_of;
use crate::pattern_model::{
    FillPaint, GeneratorKind, PatternFill, PatternMode, PatternParam, PatternParamError,
};
use crate::seed::Seed;
use crate::shape_codec::{ShapeTag, read_shape_tag_checked};
use crate::style_codec::{read_style, write_changes};
use crate::style_model::{
    DashPattern, LineCap, LineJoin, MarkerCount, MarkerPlace, MarkerShape, Opacity, Style,
};
use crate::units::Length;

/// Why a style command refused to apply. Every variant describes a caller
/// error against a snapshot that is already stale (ADR 0009 §2), or an edit
/// outside the limits the editor enforces, not a defect in this crate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum StyleEditError {
    /// No object with this id exists any more.
    #[error("no such object")]
    NoSuchObject,
    /// A stroke width must be finite and not negative (zero turns the
    /// stroke off).
    #[error("stroke width must be zero or greater")]
    InvalidWidth,
    /// A marker edit names a primitive: markers belong to paths only
    /// (`specs/0018-stroke-markers` criteria 21 and 22). The whole call is
    /// refused.
    #[error("markers can only be set on paths")]
    NotAPath,
    /// A pattern parameter is not one of the generator's or out of its range
    /// (`specs/0071-pattern-fill`).
    #[error("invalid pattern parameter: {0}")]
    InvalidPattern(PatternParamError),
    /// A pattern margin must be finite and not negative.
    #[error("a pattern margin must be zero or greater")]
    InvalidMargin,
}

/// One style property change. Applied to each target object on its own, so
/// every other property of each object stays as it was (`0007` acceptance
/// criterion 24). Editing the stroke colour, opacity or width turns a stroke
/// that is off back on in the same commit; a fill is turned on only by
/// [`StyleEdit::FillEnabled`] (`0017` criteria 9 and 15).
#[derive(Debug, Clone, PartialEq)]
pub enum StyleEdit {
    /// The Paint switch of the stroke. Off keeps every other stroke value.
    StrokeEnabled(bool),
    /// The stroke width. Exactly zero switches the stroke off and leaves the
    /// stored width alone; a positive width is stored and switches it on.
    StrokeWidth(Length),
    /// The stroke colour; also switches the stroke on.
    StrokeColor(Color),
    /// The stroke colour and opacity in one write (an 8-digit hex, a pick from
    /// the drawing); also switches the stroke on.
    StrokeRgba(Color, Opacity),
    /// The stroke opacity; also switches the stroke on.
    StrokeOpacity(Opacity),
    /// The dash pattern, as multiples of the width.
    StrokeDash(DashPattern),
    /// The dash pattern fitted to the corners (`specs/0180-dash-corners`), or laid from the start.
    StrokeDashFit(bool),
    /// The join style.
    StrokeJoin(LineJoin),
    /// The cap style.
    StrokeCap(LineCap),
    /// The Paint switch of the fill. Off keeps the colour and opacity.
    FillEnabled(bool),
    /// The solid fill colour. Never turns the fill on.
    FillColor(Color),
    /// The solid fill colour and opacity in one write. Never turns the fill on.
    FillRgba(Color, Opacity),
    /// The solid fill opacity. Never turns the fill on.
    FillOpacity(Opacity),
    /// The shape of the Start marker (a path only).
    MarkerStart(MarkerShape),
    /// The shape of the Middle marker (a path only).
    MarkerMid(MarkerShape),
    /// The shape of the End marker (a path only).
    MarkerEnd(MarkerShape),
    /// Where the Middle marker goes (a path only).
    MarkerPlace(MarkerPlace),
    /// How many Middle markers a Spaced placement draws (a path only).
    MarkerCount(MarkerCount),
    /// The fill paints a colour or a pattern, and is on (`specs/0071-pattern-fill` criterion 1).
    /// A first Pattern gives the shape Hatch at its defaults and its fresh seed; a stored pattern
    /// is kept while the paint is a colour (criterion 3).
    FillPaint(FillPaint),
    /// The pattern's generator; Spacing and Angle carry over where the new one has them.
    PatternGenerator(GeneratorKind),
    /// One parameter of the current generator, in stored units (mm, degrees, share, count).
    PatternParam(PatternParam, f64),
    /// The pattern's margin.
    PatternMargin(Length),
    /// Lines or Shapes.
    PatternMode(PatternMode),
    /// The pattern's seed.
    PatternSeed(Seed),
    /// Re-roll: each shape's seed becomes the next of its own.
    PatternReroll,
    /// Whole pieces only (criterion 29).
    PatternWholePieces(bool),
    /// The Kind switch of a gradient (`specs/0124-gradient-fill` criterion 3): the stops stay and
    /// the geometry is the new kind's default.
    GradientKind(GradientKind),
    /// The whole geometry of a gradient (a handle drag, an entry box).
    GradientGeometry(GradientGeometry),
    /// The colour and alpha of the stop at this index.
    GradientStopColour(usize, Color, u8),
    /// The position of the inner stop at this index, clamped between its neighbours.
    GradientStopOffset(usize, f64),
    /// The whole stop list (an entry box commit).
    GradientStops(GradientStops),
    /// A stop at this position in the shade's colour there, or in the middle of the widest gap.
    AddGradientStop(Option<StopOffset>),
    /// Removes the inner stop at this index (the ends stay).
    RemoveGradientStop(usize),
    /// Mirrors the stops' order and positions; the handles stay, so the shade flips.
    ReverseGradient,
}

impl StyleEdit {
    /// Applies the change to `style` in memory, exactly as
    /// [`Document::edit_style`] would write it: the editor's ephemeral panel
    /// preview shows an edit through this, so the preview and the commit can
    /// never disagree (acceptance criterion 36).
    ///
    /// # Errors
    /// [`StyleEditError::InvalidWidth`] for a negative or non-finite width;
    /// `style` is then unchanged.
    pub fn apply_to(&self, style: &mut Style) -> Result<(), StyleEditError> {
        let stroke = &mut style.stroke;
        match self {
            Self::StrokeEnabled(on) => stroke.enabled = *on,
            Self::StrokeWidth(width) => {
                let mm = width.as_mm();
                if !mm.is_finite() || mm < 0.0 {
                    return Err(StyleEditError::InvalidWidth);
                }
                if mm == 0.0 {
                    stroke.enabled = false;
                } else {
                    stroke.width = *width;
                    stroke.enabled = true;
                }
            }
            Self::StrokeColor(color) => {
                stroke.color = *color;
                stroke.enabled = true;
            }
            Self::StrokeRgba(color, opacity) => {
                stroke.color = *color;
                stroke.opacity = *opacity;
                stroke.enabled = true;
            }
            Self::StrokeOpacity(opacity) => {
                stroke.opacity = *opacity;
                stroke.enabled = true;
            }
            Self::StrokeDash(dash) => stroke.dash = dash.clone(),
            Self::StrokeDashFit(on) => stroke.dash_fit = *on,
            Self::StrokeJoin(join) => stroke.join = *join,
            Self::StrokeCap(cap) => stroke.cap = *cap,
            Self::FillEnabled(on) => style.fill.enabled = *on,
            Self::FillColor(color) => style.fill.color = *color,
            Self::FillRgba(color, opacity) => {
                style.fill.color = *color;
                style.fill.opacity = *opacity;
            }
            Self::FillOpacity(opacity) => style.fill.opacity = *opacity,
            Self::MarkerStart(shape) => stroke.markers.start = *shape,
            Self::MarkerMid(shape) => stroke.markers.mid = *shape,
            Self::MarkerEnd(shape) => stroke.markers.end = *shape,
            Self::MarkerPlace(place) => stroke.markers.mid_place = *place,
            Self::MarkerCount(count) => stroke.markers.mid_count = *count,
            Self::FillPaint(paint) => {
                style.fill.enabled = true;
                style.fill.paint = *paint;
                if *paint == FillPaint::Pattern && style.fill.pattern.is_none() {
                    style.fill.pattern = Some(Box::default());
                }
                if *paint == FillPaint::Gradient && style.fill.gradient.is_none() {
                    style.fill.gradient =
                        Some(crate::gradient_commands::first_gradient(&style.fill));
                }
            }
            edit if edit.is_gradient_edit() => edit.apply_to_gradient(&mut style.fill),
            _ => self.apply_to_pattern(style.fill.pattern.get_or_insert_with(Box::default))?,
        }
        Ok(())
    }

    /// Applies a pattern edit to `pattern`.
    fn apply_to_pattern(&self, pattern: &mut PatternFill) -> Result<(), StyleEditError> {
        match self {
            Self::PatternGenerator(kind) => {
                pattern.generator = pattern.generator.switched_to(*kind);
            }
            Self::PatternParam(param, value) => {
                pattern.generator = pattern
                    .generator
                    .with(*param, *value)
                    .map_err(StyleEditError::InvalidPattern)?;
            }
            Self::PatternMargin(margin) => {
                let mm = margin.as_mm();
                if !mm.is_finite() || mm < 0.0 {
                    return Err(StyleEditError::InvalidMargin);
                }
                pattern.margin = *margin;
            }
            Self::PatternMode(mode) => pattern.mode = *mode,
            Self::PatternSeed(seed) => pattern.seed = *seed,
            Self::PatternReroll => pattern.seed = pattern.seed.next(),
            Self::PatternWholePieces(on) => pattern.whole_pieces = *on,
            _ => {}
        }
        Ok(())
    }

    /// [`StyleEdit::apply_to`] for the object `id`: a pattern edit on a shape without a stored
    /// pattern starts from Hatch with the shape's fresh seed (ADR 0029 §5).
    ///
    /// # Errors
    /// As [`StyleEdit::apply_to`].
    pub fn apply_to_object(&self, style: &mut Style, id: NodeId) -> Result<(), StyleEditError> {
        if self.is_pattern_edit() && style.fill.pattern.is_none() {
            style.fill.pattern = Some(Box::new(PatternFill::fresh(id)));
        }
        self.apply_to(style)
    }

    /// The commit label of this edit: its own for the pattern edits, so the History tab names
    /// them (`specs/0071-pattern-fill` UX notes §6); `edit_style` for every other.
    #[must_use]
    pub const fn commit_label(&self) -> &'static str {
        match self {
            Self::FillPaint(FillPaint::Pattern) => "fill_pattern",
            Self::PatternGenerator(kind) => kind.commit_label(),
            Self::PatternParam(param, _) => param.commit_label(),
            Self::PatternMargin(_) => "pattern_margin",
            Self::PatternMode(PatternMode::Lines) => "pattern_mode_lines",
            Self::PatternMode(PatternMode::Shapes) => "pattern_mode_shapes",
            Self::PatternSeed(_) | Self::PatternReroll => "pattern_seed",
            Self::PatternWholePieces(_) => "pattern_whole_pieces",
            Self::FillPaint(FillPaint::Gradient) => "fill_gradient",
            Self::GradientKind(GradientKind::Linear) => "gradient_linear",
            Self::GradientKind(GradientKind::Radial) => "gradient_radial",
            Self::GradientGeometry(_)
            | Self::GradientStopColour(..)
            | Self::GradientStopOffset(..)
            | Self::GradientStops(_) => crate::gradient_commands::EDIT_GRADIENT_LABEL,
            Self::AddGradientStop(_) => "add_gradient_stop",
            Self::RemoveGradientStop(_) => "remove_gradient_stop",
            Self::ReverseGradient => "reverse_gradient",
            _ => "edit_style",
        }
    }

    /// Whether the edit sets the pattern or the pattern paint.
    #[must_use]
    pub const fn is_pattern_edit(&self) -> bool {
        matches!(
            self,
            Self::FillPaint(FillPaint::Pattern)
                | Self::PatternGenerator(_)
                | Self::PatternParam(..)
                | Self::PatternMargin(_)
                | Self::PatternMode(_)
                | Self::PatternSeed(_)
                | Self::PatternReroll
                | Self::PatternWholePieces(_)
        )
    }

    /// Whether the edit changes the gradient (not the paint switch).
    #[must_use]
    pub const fn is_gradient_edit(&self) -> bool {
        matches!(
            self,
            Self::GradientKind(_)
                | Self::GradientGeometry(_)
                | Self::GradientStopColour(..)
                | Self::GradientStopOffset(..)
                | Self::GradientStops(_)
                | Self::AddGradientStop(_)
                | Self::RemoveGradientStop(_)
                | Self::ReverseGradient
        )
    }

    /// Whether this edit changes a marker setting, which only a path has.
    #[must_use]
    pub const fn is_marker_edit(&self) -> bool {
        matches!(
            self,
            Self::MarkerStart(_)
                | Self::MarkerMid(_)
                | Self::MarkerEnd(_)
                | Self::MarkerPlace(_)
                | Self::MarkerCount(_)
        )
    }

    /// Whether the edit changes the fill (a single-line text has none,
    /// `specs/0076-single-line-fonts` criterion 8).
    #[must_use]
    pub const fn is_fill_edit(&self) -> bool {
        matches!(
            self,
            Self::FillEnabled(_)
                | Self::FillColor(_)
                | Self::FillRgba(..)
                | Self::FillOpacity(_)
                | Self::FillPaint(_)
        ) || self.is_pattern_edit()
            || self.is_gradient_edit()
    }
}

impl Document {
    /// Applies one style property change to every named object, in **one
    /// commit** for the whole batch (acceptance criteria 24, 2 to 6, 9). An
    /// object whose stored value already equals the new one is not written,
    /// and a batch that changes nothing makes no commit. A linked clone is written only when it
    /// has its own style (it then takes marker edits like a path); the others are skipped.
    ///
    /// # Errors
    /// [`StyleEditError::NoSuchObject`] if any id is gone;
    /// [`StyleEditError::InvalidWidth`] for a negative or non-finite width;
    /// [`StyleEditError::NotAPath`] for a marker edit that names a primitive.
    /// Either refuses the whole call.
    pub fn edit_style(&self, ids: &[NodeId], edit: &StyleEdit) -> Result<(), StyleEditError> {
        self.edit_style_linked(ids, edit, None)
    }

    /// [`Document::edit_style`] that also writes a thread link on a paint of every edited object
    /// in the same commit (`specs/0022-color-management` criterion 77, ADR 92ty decision 3): the
    /// colour edit drops any older link, then `link` is written. `None` writes no link.
    ///
    /// # Errors
    /// As [`Document::edit_style`].
    pub fn edit_style_linked(
        &self,
        ids: &[NodeId],
        edit: &StyleEdit,
        link: Option<(crate::ThreadPaint, &crate::ThreadLink)>,
    ) -> Result<(), StyleEditError> {
        if link.is_some() {
            // A build that stops below this version cannot read the registers: raise it first.
            self.ensure_current_format();
        }
        // A linked clone owns a style only with own style; the others are left alone
        // (`specs/0057-clone-overrides` criterion 18).
        let metas = self.owned_style_metas(ids)?;
        if edit.is_marker_edit()
            && metas.iter().any(|(_, meta)| {
                !matches!(read_shape_tag_checked(meta), ShapeTag::Absent)
                    && !crate::clone_codec::is_clone_meta(meta)
            })
        {
            return Err(StyleEditError::NotAPath);
        }
        let planned: Vec<(LoroMap, Style, Style)> = metas
            .into_iter()
            .map(|(id, meta)| {
                let old = read_style(&meta);
                let mut new = old.clone();
                edit.apply_to_object(&mut new, id)?;
                Ok((meta, old, new))
            })
            .collect::<Result<_, StyleEditError>>()?;
        let mut wrote = false;
        for (meta, old, new) in &planned {
            wrote |= write_changes(meta, old, new);
            if let Some((paint, link)) = link {
                wrote |= crate::thread_link::write_link(meta, paint, link);
            }
        }
        if wrote {
            self.commit_with_label(edit.commit_label());
        }
        Ok(())
    }

    /// Resolves each distinct id to its meta map and keeps the objects that own their style: a
    /// linked clone only with own style (`specs/0057-clone-overrides` criterion 18).
    ///
    /// # Errors
    /// [`StyleEditError::NoSuchObject`] for the first stale id.
    pub(crate) fn owned_style_metas(
        &self,
        ids: &[NodeId],
    ) -> Result<Vec<(NodeId, LoroMap)>, StyleEditError> {
        Ok(self
            .style_metas(ids)?
            .into_iter()
            .filter(|(_, meta)| {
                (!crate::clone_codec::is_clone_meta(meta)
                    || crate::clone_codec::read_overrides(meta).own_style)
                    && crate::text_clone_commands::owns_style_keys(meta)
            })
            .collect())
    }

    /// Resolves one id to its meta map.
    fn style_meta(&self, id: NodeId) -> Result<LoroMap, StyleEditError> {
        let tree = self.loro().get_tree(OBJECTS_TREE);
        let tree_id = tree_id_of(id);
        if !leaf_exists(&tree, tree_id) {
            return Err(StyleEditError::NoSuchObject);
        }
        tree.get_meta(tree_id)
            .map_err(|_| StyleEditError::NoSuchObject)
    }

    /// Resolves each distinct id to its meta map, refusing on the first
    /// stale one.
    fn style_metas(&self, ids: &[NodeId]) -> Result<Vec<(NodeId, LoroMap)>, StyleEditError> {
        let mut seen = HashSet::with_capacity(ids.len());
        ids.iter()
            .filter(|id| seen.insert(**id))
            .map(|&id| Ok((id, self.style_meta(id)?)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::primitive_model::{EllipseFrame, RectBounds};
    use crate::units::Point;

    fn rect(document: &Document) -> NodeId {
        document.create_rect(RectBounds {
            origin: Point::new(0.0, 0.0),
            width: Length::from_mm(10.0),
            height: Length::from_mm(5.0),
        })
    }

    fn ellipse(document: &Document) -> NodeId {
        document.create_ellipse(EllipseFrame {
            center: Point::new(30.0, 30.0),
            rx: Length::from_mm(4.0),
            ry: Length::from_mm(4.0),
        })
    }

    fn style_of(document: &Document, id: NodeId) -> Style {
        document.object(id).unwrap().style().clone()
    }

    fn red() -> Color {
        Color { r: 255, g: 0, b: 0 }
    }

    /// Operations and changes recorded so far: a command that writes nothing
    /// must leave both alone; one that writes ends in a single change.
    fn counters(document: &Document) -> (usize, usize) {
        (document.loro().len_ops(), document.loro().len_changes())
    }

    #[test]
    fn a_batch_edit_is_one_commit_for_every_object() {
        let document = Document::new(1);
        let (a, b) = (rect(&document), ellipse(&document));
        let (ops, changes) = counters(&document);
        document
            .edit_style(&[a, b], &StyleEdit::StrokeColor(red()))
            .unwrap();
        let (new_ops, new_changes) = counters(&document);
        assert_eq!(new_ops - ops, 2, "one register per object");
        assert_eq!(new_changes - changes, 1, "one commit for the batch");
        assert_eq!(style_of(&document, a).stroke.color, red());
        assert_eq!(style_of(&document, b).stroke.color, red());
    }

    #[test]
    fn an_edit_that_changes_nothing_writes_and_commits_nothing() {
        let document = Document::new(1);
        let a = rect(&document);
        document
            .edit_style(&[a], &StyleEdit::StrokeJoin(LineJoin::Bevel))
            .unwrap();
        let before = counters(&document);
        for edit in [
            StyleEdit::StrokeJoin(LineJoin::Bevel),
            StyleEdit::StrokeCap(LineCap::Butt),
            StyleEdit::StrokeEnabled(true),
            StyleEdit::StrokeColor(Color::BLACK),
            StyleEdit::StrokeWidth(Length::from_mm(0.25)),
            StyleEdit::StrokeDash(DashPattern::solid()),
            StyleEdit::FillOpacity(Opacity::OPAQUE),
        ] {
            document.edit_style(&[a], &edit).unwrap();
        }
        assert_eq!(counters(&document), before);
    }

    #[test]
    fn a_stale_id_refuses_the_whole_batch_and_writes_nothing() {
        let document = Document::new(1);
        let (a, b) = (rect(&document), ellipse(&document));
        document.delete_objects(&[b]).unwrap();
        let before = counters(&document);
        assert_eq!(
            document.edit_style(&[a, b], &StyleEdit::StrokeColor(red())),
            Err(StyleEditError::NoSuchObject)
        );
        assert_eq!(counters(&document), before);
        assert_eq!(style_of(&document, a), Style::default());
    }

    #[test]
    fn an_invalid_width_refuses_and_writes_nothing() {
        let document = Document::new(1);
        let a = rect(&document);
        let before = counters(&document);
        for bad in [-1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(
                document.edit_style(&[a], &StyleEdit::StrokeWidth(Length::from_mm(bad))),
                Err(StyleEditError::InvalidWidth)
            );
        }
        assert_eq!(counters(&document), before);
    }

    /// `0017` criteria 9, 15: a stroke edit of colour, opacity or width turns an
    /// off stroke on; a fill edit never turns a fill on; only Paint does.
    #[test]
    fn only_the_stroke_turns_itself_on_by_an_edit() {
        let document = Document::new(1);
        let a = rect(&document);
        document
            .edit_style(&[a], &StyleEdit::StrokeEnabled(false))
            .unwrap();
        document
            .edit_style(
                &[a],
                &StyleEdit::StrokeRgba(red(), Opacity::new(0.5).unwrap()),
            )
            .unwrap();
        let stroke = style_of(&document, a).stroke;
        assert!(stroke.enabled);
        assert_eq!((stroke.color, stroke.opacity.get()), (red(), 0.5));

        document
            .edit_style(&[a], &StyleEdit::FillColor(red()))
            .unwrap();
        document
            .edit_style(
                &[a],
                &StyleEdit::FillRgba(Color::BLACK, Opacity::new(0.25).unwrap()),
            )
            .unwrap();
        document
            .edit_style(&[a], &StyleEdit::FillOpacity(Opacity::new(0.75).unwrap()))
            .unwrap();
        let fill = style_of(&document, a).fill;
        assert!(!fill.enabled, "a colour edit leaves the fill off");
        assert_eq!(fill.opacity.get(), 0.75);
        document
            .edit_style(&[a], &StyleEdit::FillEnabled(true))
            .unwrap();
        let fill = style_of(&document, a).fill;
        assert!(fill.enabled);
        assert_eq!((fill.color, fill.opacity.get()), (Color::BLACK, 0.75));
    }

    #[test]
    fn a_duplicate_id_in_the_batch_is_applied_once() {
        let document = Document::new(1);
        let a = rect(&document);
        let (ops, _) = counters(&document);
        document
            .edit_style(&[a, a], &StyleEdit::StrokeColor(red()))
            .unwrap();
        assert_eq!(counters(&document).0 - ops, 1);
    }
}
