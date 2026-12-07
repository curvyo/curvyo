//! The fitted chunks of a live stroke and the view of them the preview draws.

use curvyo_document_core::{Length, Point as DocPoint};
use kurbo::BezPath;

use crate::{OutlineTriple, PathMeasure, WidthProfile};

/// One fitted chunk: its tips, its curve and the preview widths along it.
#[derive(Debug, Clone)]
pub(super) struct Chunk {
    pub(super) from: usize,
    pub(super) to: usize,
    pub(super) path: BezPath,
    /// Per segment: whether its end is a corner of the chunk's runs.
    pub(super) corner_after: Vec<bool>,
    pub(super) anchors: Vec<OutlineTriple>,
    pub(super) profile: Option<(WidthProfile, f64)>,
    pub(super) stale: bool,
}

/// One chunk of the preview: its anchors and its widths (`None` without a width tolerance).
#[derive(Debug, Clone, Copy)]
pub struct ChunkView<'a> {
    /// The anchors as `(point, handle_in, handle_out)`.
    pub anchors: &'a [OutlineTriple],
    pub(super) profile: Option<&'a (WidthProfile, f64)>,
}

impl ChunkView<'_> {
    /// Points along the chunk every `step` of arc (both ends included) with the width there.
    #[must_use]
    pub fn samples(&self, step: Length) -> Vec<(DocPoint, Option<f64>)> {
        let measure = PathMeasure::new(self.anchors, false);
        let total = measure.length().as_mm();
        let step = step.as_mm().max(1e-3);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let count = ((total / step).ceil() as usize).max(1);
        (0..=count)
            .map(|k| {
                #[allow(clippy::cast_precision_loss)]
                let s = total * k as f64 / count as f64;
                let point = measure.at(Length::from_mm(s)).point;
                let width = self.profile.map(|(profile, base)| {
                    let at = if total > 0.0 { s / total } else { 0.0 };
                    profile.sample(at).unwrap_or(1.0) * base
                });
                (point, width)
            })
            .collect()
    }
}
