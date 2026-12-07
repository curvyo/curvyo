//! The outlines of a finished outline-brush stroke (`specs/0158-pen-display` slice 4 criteria 2 to
//! 8, ADR 0095 amendment B3 to B5): Calligraphy sweeps the flat nib along the fitted centre line,
//! Marker is the region the Round stroke paints with round caps and joins.

use curvyo_document_core::{Angle, DashPattern, LineCap, LineJoin, Markers, NewAnchor};
use curvyo_geometry_core::{
    FittedStroke, NibSweepError, Outline, REFIT_TOLERANCE, StrokeOutlineError, StrokeShape,
    VariableStrokeError, nib_sweep_outline, refit_outlines, stroke_outline,
    variable_stroke_outline,
};

use crate::anchor_id_minter::AnchorIdMinter;
use crate::boolean::BOOLEAN_TOLERANCE;
use crate::offset_plan::path_outlines;
use crate::width_preset::WidthPreset;

/// The Pencil's brushes (criterion 1): Round writes a centre line with a width profile, the two
/// outline brushes a filled closed shape (Frage 410 C).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Brush {
    /// A centre line with a width profile (slices 1 to 3).
    #[default]
    Round,
    /// A flat nib swept along the centre line.
    Calligraphy,
    /// The area of the Round stroke with round ends.
    Marker,
}

impl Brush {
    /// Whether the brush writes a filled outline instead of a centre line.
    #[must_use]
    pub const fn is_outline(self) -> bool {
        !matches!(self, Self::Round)
    }

    /// The host's code: `round`, `calligraphy` or `marker`.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Round => "round",
            Self::Calligraphy => "calligraphy",
            Self::Marker => "marker",
        }
    }

    /// The brush of a host code, `None` for another one.
    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        Some(match code {
            "round" => Self::Round,
            "calligraphy" => Self::Calligraphy,
            "marker" => Self::Marker,
            _ => return None,
        })
    }
}

/// Where a Round stroke's widths come from at draw time (criterion 23): the pen (Pressure) or
/// one of the Style panel's presets.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DrawProfile {
    /// Pen pressure, or Simulate pressure, as slice 1.
    #[default]
    Pressure,
    /// The ramps of a Style-panel preset at Max (criterion 24).
    Preset(WidthPreset),
}

impl DrawProfile {
    /// The host's code: `pressure` or the preset's code.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Pressure => "pressure",
            Self::Preset(preset) => preset.code(),
        }
    }

    /// The profile of a host code, `None` for another one.
    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        if code == "pressure" {
            Some(Self::Pressure)
        } else {
            WidthPreset::from_code(code).map(Self::Preset)
        }
    }
}

/// Why a finished outline-brush stroke gave no outline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BrushOutlineError {
    /// Round writes a centre line, not an outline.
    #[error("the Round brush writes no outline")]
    NotAnOutlineBrush,
    /// The nib sweep refused the centre line.
    #[error(transparent)]
    Nib(#[from] NibSweepError),
    /// The Marker's stroke outline refused it.
    #[error(transparent)]
    Stroke(#[from] StrokeOutlineError),
    /// The Marker's variable outline refused it.
    #[error(transparent)]
    Variable(#[from] VariableStrokeError),
}

/// The closed outlines `brush` makes of `fitted` (its widths are the nib length or the marker
/// width; without a profile the width is constant), within 0.01 mm of the exact outline and its
/// polyline rings refitted as curves within a further [`REFIT_TOLERANCE`], with fresh anchor ids;
/// a smooth node is asymmetric, every other one a corner.
///
/// # Errors
/// [`BrushOutlineError`]: Round, or a centre line the kernel refuses (no length, out of range).
pub fn brush_outlines(
    fitted: &FittedStroke,
    brush: Brush,
    nib_angle: Angle,
    minter: &mut AnchorIdMinter,
) -> Result<Vec<(Vec<NewAnchor>, bool)>, BrushOutlineError> {
    let centre = Outline::new(&fitted.anchors, false);
    let outlines = match brush {
        Brush::Round => return Err(BrushOutlineError::NotAnOutlineBrush),
        Brush::Calligraphy => nib_sweep_outline(
            centre,
            fitted.width,
            fitted.profile.as_ref(),
            nib_angle,
            BOOLEAN_TOLERANCE,
        )?,
        Brush::Marker => {
            let shape = StrokeShape {
                width: fitted.width,
                join: LineJoin::Round,
                cap: LineCap::Round,
                dash: DashPattern::default(),
                markers: Markers::default(),
                dash_fit: false,
            };
            match fitted.profile.as_ref() {
                Some(profile) => {
                    variable_stroke_outline(centre, &shape, profile, BOOLEAN_TOLERANCE)?
                }
                None => stroke_outline(&[centre], &shape, BOOLEAN_TOLERANCE)?,
            }
        }
    };
    // Polyline rings (Marker with pressure, a Calligraphy ring the rebuild could not match) and
    // dense ones become curves within `REFIT_TOLERANCE` (criterion 3).
    let rings = refit_outlines(outlines.outlines(), REFIT_TOLERANCE);
    Ok(path_outlines(&rings, minter))
}

#[cfg(test)]
#[path = "pencil_brush_tests.rs"]
mod tests;
