//! The Pencil's outline brushes in the session (`specs/0158-pen-display` slice 4 criteria 1, 6,
//! 9, 11, 14, 29; ADR 0095 amendment B5, B6, B9): their settings, the commit of a finished
//! Calligraphy or Marker stroke as one filled shape, and their live preview and nib marker.

use curvyo_document_core::{Angle, FillPaint, Length, Point, Style, ViewTransform};
use curvyo_render_core::{DrawList, PencilChunkDraw, PreviewNib};
use curvyo_ui_core::{Brush, DrawProfile, PencilStroke, WidthSource, brush_outlines};

use super::Session;

/// The commit label of a Calligraphy stroke ("Calligraphy stroke" in the history).
pub(super) const CALLIGRAPHY_STROKE_LABEL: &str = "calligraphy_stroke";
/// The commit label of a Marker stroke ("Marker stroke" in the history).
pub(super) const MARKER_STROKE_LABEL: &str = "marker_stroke";
/// The largest nib angle in degrees (criterion 1).
const MAX_NIB_ANGLE_DEGREES: f64 = 179.0;

impl Session {
    /// The brush (criterion 1).
    #[must_use]
    pub const fn pencil_brush(&self) -> Brush {
        self.pencil.settings.brush
    }

    /// Sets the brush; from the next stroke.
    pub fn set_pencil_brush(&mut self, brush: Brush) {
        self.pencil.settings.brush = brush;
    }

    /// Where a Round stroke's widths come from (criterion 23).
    #[must_use]
    pub const fn pencil_profile(&self) -> DrawProfile {
        self.pencil.settings.profile
    }

    /// Sets the draw-time profile; from the next stroke.
    pub fn set_pencil_profile(&mut self, profile: DrawProfile) {
        self.pencil.settings.profile = profile;
    }

    /// The nib angle in whole degrees, 0 to 179.
    #[must_use]
    pub fn pencil_nib_angle(&self) -> f64 {
        (self.pencil.settings.nib_angle.as_radians() * (180.0 / core::f64::consts::PI)).round()
    }

    /// Sets the nib angle in degrees, rounded to whole degrees and clamped to 0 to 179; from the
    /// next stroke. Not a number is refused.
    pub fn set_pencil_nib_angle(&mut self, degrees: f64) -> bool {
        if !degrees.is_finite() {
            return false;
        }
        let degrees = degrees.round().clamp(0.0, MAX_NIB_ANGLE_DEGREES);
        self.pencil.settings.nib_angle =
            Angle::from_radians(degrees * (core::f64::consts::PI / 180.0));
        true
    }

    /// The centre line the last finished stroke was fitted to as `(point, handle in, handle
    /// out)`, for any brush: every brush draws from the same one (criterion 5).
    #[must_use]
    pub fn pencil_last_centre_line(&self) -> &[curvyo_geometry_core::OutlineTriple] {
        &self.pencil.last_centre
    }

    /// Writes a finished Calligraphy or Marker stroke as one closed filled path in one step
    /// (criteria 6, 8, 14): Fill Solid in the stroke colour and opacity of a new path, Stroke off,
    /// no width profile, selected; nothing when the kernel refuses the centre line.
    pub(super) fn commit_outline_stroke(&mut self, stroke: &mut PencilStroke) {
        let settings = *stroke.settings();
        let Some(mut fitted) = stroke.fitted() else {
            return;
        };
        self.pencil.last_centre.clone_from(&fitted.anchors);
        if stroke.source() == WidthSource::Uniform {
            fitted.profile = None;
            fitted.width = settings.widths.max();
        }
        let Ok(outlines) = brush_outlines(
            &fitted,
            settings.brush,
            settings.nib_angle,
            &mut self.minter,
        ) else {
            return;
        };
        let label = if settings.brush == Brush::Marker {
            MARKER_STROKE_LABEL
        } else {
            CALLIGRAPHY_STROKE_LABEL
        };
        let style = outline_style();
        if self.pencil.options.blob && self.commit_blob(&outlines, &style.fill, label) {
            return;
        }
        self.recording_unguarded(|this| {
            let created = this
                .document
                .batch(label, |doc| doc.create_outlines(&outlines, &style).ok());
            if let Some(id) = created {
                this.selection.select_single(id);
                this.pencil.fresh = Some((id, this.selection.changes()));
            }
        });
    }

    /// The nib of the stroke in progress for its preview, `None` for Round.
    pub(super) fn preview_nib(&self) -> Option<PreviewNib> {
        let settings = self.pencil.tool.stroke()?.settings();
        match settings.brush {
            Brush::Round => None,
            Brush::Marker => Some(PreviewNib::Round),
            Brush::Calligraphy => Some(flat_nib(settings.nib_angle)),
        }
    }

    /// One chunk of an outline brush's preview: its samples at the stroke's width, or Max
    /// without pressure.
    pub(super) fn outline_chunk(
        samples: &[(Point, Option<f64>)],
        max: Length,
        (nib, start): (PreviewNib, bool),
        view: ViewTransform,
    ) -> PencilChunkDraw {
        let samples = widths_or(samples, max);
        curvyo_render_core::build_outline_chunk(&samples, nib, start, view)
    }

    /// The end of an outline brush's preview.
    pub(super) fn outline_end(
        samples: &[(Point, Option<f64>)],
        max: Length,
        nib: PreviewNib,
        view: ViewTransform,
    ) -> PencilChunkDraw {
        curvyo_render_core::build_outline_end(&widths_or(samples, max), nib, view)
    }

    /// The Calligraphy nib marker at the pointer while no stroke runs (UX notes 13.4).
    pub(super) fn nib_marker(&self, view: ViewTransform) -> DrawList {
        let settings = &self.drawing_settings();
        if settings.brush != Brush::Calligraphy
            || self.pencil.tool.in_contact()
            || self.pencil.eraser_end
            || self.pencil.eraser_mode
        {
            return DrawList::default();
        }
        let (Some(point), PreviewNib::Flat { axis, thickness }) =
            (self.pointer_position, flat_nib(settings.nib_angle))
        else {
            return DrawList::default();
        };
        curvyo_render_core::build_nib_marker(
            point,
            settings.widths.max().as_mm(),
            axis,
            thickness,
            view,
        )
    }
}

/// The style of an outline brush's shape: a new path's stroke colour and opacity as Fill Solid,
/// Stroke off (criterion 6).
pub(super) fn outline_style() -> Style {
    let mut style = Style::default();
    style.fill.enabled = true;
    style.fill.color = style.stroke.color;
    style.fill.opacity = style.stroke.opacity;
    style.fill.paint = FillPaint::Colour;
    style.stroke.enabled = false;
    style
}

/// The flat nib at `angle` (counter-clockwise on screen in a y-down document).
fn flat_nib(angle: Angle) -> PreviewNib {
    let theta = angle.as_radians();
    PreviewNib::Flat {
        axis: curvyo_document_core::Vec2::new(libm::cos(theta), -libm::sin(theta)),
        thickness: curvyo_geometry_core::NIB_THICKNESS,
    }
}

fn widths_or(samples: &[(Point, Option<f64>)], max: Length) -> Vec<(Point, f64)> {
    samples
        .iter()
        .map(|&(point, width)| (point, width.unwrap_or_else(|| max.as_mm())))
        .collect()
}
