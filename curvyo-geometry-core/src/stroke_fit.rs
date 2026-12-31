//! Fitting a drawn stroke's samples to a cubic centre line with a width profile (ADR 0095
//! decision 5 and amendment S2, `specs/0158-pen-display` slice 1 criteria 2, 5, 9, slice 3
//! criteria 8 to 10).
//!
//! The curve keeps every sample within the accuracy (floored at [`MIN_ACCURACY_MM`]): the samples
//! are cut at seams into chunks ([`live`]), each corner-free run of a chunk is covered by the
//! fewest cubics a greedy farthest reach finds ([`runs`]), and the release joins the chunks again
//! where one cubic fits ([`consolidate`]). A corner is a turn of more than [`CORNER_DEGREES`]
//! between the chords to the samples `reach` before and after.

mod chunks;
mod consolidate;
mod live;
mod runs;
mod seams;

use curvyo_document_core::{Length, Point as DocPoint};

pub use live::{ChunkView, LiveFit, SEAM_SPACING_MM, StartPin};
pub use runs::CORNER_DEGREES;

use crate::{OutlineTriple, WidthProfile};

/// The least accuracy of a fit, in millimetres: Smoothing 0 stays within 0.1 mm (criterion 9).
pub const MIN_ACCURACY_MM: f64 = 0.05;
/// A fixed width bound below this (mm) is taken as this, so equal Min and Max still fit.
const MIN_WIDTH_BOUND_MM: f64 = 1e-6;
/// Samples this close (mm) are one sample.
const COINCIDENT_MM: f64 = 1e-6;

/// One sample of a drawn stroke: where it is and how wide the line is there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StrokeSample {
    /// The document point.
    pub point: DocPoint,
    /// The line width at the sample.
    pub width: Length,
}

/// A fitted stroke: the open centre line, its widest sampled width and its profile on that
/// width (multipliers of `width`), `None` when no width tolerance was asked for.
#[derive(Debug, Clone)]
pub struct FittedStroke {
    /// The anchors as `(point, handle_in, handle_out)`.
    pub anchors: Vec<OutlineTriple>,
    /// The widest sampled width.
    pub width: Length,
    /// The width profile, multipliers of `width` on normalised arc length.
    pub profile: Option<WidthProfile>,
}

/// Fits `samples` to an open cubic centre line within `accuracy` (floored at
/// [`MIN_ACCURACY_MM`]) of every sample, and, with a `width_tolerance`, a width profile within
/// half of it of every sample's width: the live fit over all samples at once. `None` for fewer
/// than two distinct points.
#[must_use]
pub fn fit_stroke(
    samples: &[StrokeSample],
    accuracy: Length,
    width_tolerance: Option<Length>,
) -> Option<FittedStroke> {
    let mut live = LiveFit::new(accuracy, width_tolerance);
    live.extend(samples, 0);
    live.finish(None)
}

#[cfg(test)]
fn distance(a: DocPoint, b: DocPoint) -> f64 {
    libm::hypot(a.x - b.x, a.y - b.y)
}

#[cfg(test)]
#[path = "stroke_fit_tests.rs"]
mod tests;
