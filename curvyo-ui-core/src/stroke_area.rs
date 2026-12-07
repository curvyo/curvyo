//! The area a leaf's stroke paints, as closed outlines in document space (`specs/0166-stroke-burn`
//! `adrs.md` B1): the one implementation behind Stroke to path, the SVG export's Strokes as paths
//! and the laser job's Burns Stroke.

use curvyo_document_core::{PathSnapshot, Style};
use curvyo_geometry_core::{
    OffsetAnchor, Outline, OutlineTriple, StrokeOutlineError, StrokeShape, stroke_outline,
};

use crate::boolean::BOOLEAN_TOLERANCE;
use crate::stroke_to_path_plan::draws_stroke;

/// Why a stroke area could not be made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum StrokeAreaError {
    /// The width profile's artwork was refused (degenerate or out of range).
    #[error("the variable stroke has no outline")]
    NoArtwork,
    /// The kernel refused the constant stroke.
    #[error(transparent)]
    Outline(StrokeOutlineError),
}

/// The closed outlines (outer outlines positive, holes negative) of the area `style`'s stroke
/// paints along `outlines` (point, handle in, handle out; closed), markers drawn when `markers`.
/// A `profiled` path (one with width points) takes the outline of its variable-stroke artwork
/// from `artwork` instead. `Ok(None)` when the stroke paints nothing.
///
/// # Errors
/// [`StrokeAreaError`] when the stroke has a coordinate out of range or its width profile has no
/// artwork.
pub fn stroke_area(
    style: &Style,
    outlines: &[(Vec<OutlineTriple>, bool)],
    markers: bool,
    profiled: Option<&PathSnapshot>,
    artwork: &crate::VariableArtworkLookup<'_>,
) -> Result<Option<Vec<Vec<OffsetAnchor>>>, StrokeAreaError> {
    if !draws_stroke(style) {
        return Ok(None);
    }
    if let Some(path) = profiled.filter(|path| !path.width_points.is_empty()) {
        let computed = artwork(path).ok_or(StrokeAreaError::NoArtwork)?;
        return Ok(computed.1.as_ref().map(|outline| {
            outline
                .subpaths()
                .map(|subpath| {
                    subpath
                        .anchors
                        .iter()
                        .map(|anchor| OffsetAnchor {
                            point: anchor.point,
                            handle_in: anchor.handle_in,
                            handle_out: anchor.handle_out,
                            smooth: anchor.kind != curvyo_document_core::AnchorKind::Corner,
                        })
                        .collect()
                })
                .collect()
        }));
    }
    let stroke = &style.stroke;
    let shape = StrokeShape {
        width: stroke.width,
        join: stroke.join,
        cap: stroke.cap,
        dash: stroke.dash.clone(),
        markers: if markers {
            stroke.markers
        } else {
            curvyo_document_core::Markers::default()
        },
        dash_fit: stroke.dash_fit,
    };
    let borrowed: Vec<Outline<'_>> = outlines
        .iter()
        .map(|(anchors, closed)| Outline::new(anchors, *closed))
        .collect();
    match stroke_outline(&borrowed, &shape, BOOLEAN_TOLERANCE) {
        Ok(result) => Ok(Some(result.outlines().to_vec())),
        Err(StrokeOutlineError::Empty) => Ok(None),
        Err(error) => Err(StrokeAreaError::Outline(error)),
    }
}
