//! What the Pencil shows over the edit target and under the eraser (`specs/0158-pen-display`
//! slice 3 criteria 22, 31; UX notes 12.5, 12.6; design-system rows "Pencil edit target", "Redraw
//! preview", "Segment erase highlight"). Data in, triangles out: the session resolves the target,
//! the cut points and the piece.

use curvyo_document_core::{AnchorKind, AnchorSnapshot, NewAnchor, Point, ViewTransform};

use crate::color::RgbaColor;
use crate::glyphs::{self, DrawList};
use crate::pen_cue::idle_glyph;
use crate::shape_preview::UNUSED_ANCHOR_ID;
use crate::stroke;
use crate::theme;

/// The redraw veil's extra width over the object's stroke, screen px.
const VEIL_EXTRA_PX: f64 = 2.0;
/// The cut squares' size, screen px.
const CUT_SQUARE_PX: f64 = 10.0;
/// The veil's strength: the document ground at 65 % over the stretch.
const VEIL_ALPHA: u8 = 166;

/// The cues over the edit target.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PencilCue {
    /// The end nodes of an open target: idle node glyphs.
    pub ends: Vec<(Point, AnchorKind)>,
    /// End nodes the pen is near (the continue ring) or a stroke would close on.
    pub rings: Vec<Point>,
    /// The two cut points of an armed redraw: hollow Corner squares.
    pub cuts: Vec<Point>,
    /// Straight stretches from a snapped end to the stroke in progress, in the preview's look.
    pub connectors: Vec<(Point, Point)>,
}

fn px(view: ViewTransform, pixels: f64) -> f64 {
    pixels / view.scale()
}

/// An open polyline as anchors.
fn polyline(points: &[Point]) -> Vec<AnchorSnapshot> {
    points
        .iter()
        .map(|&p| NewAnchor::corner(UNUSED_ANCHOR_ID, p))
        .collect()
}

/// The veil over the stretch an armed redraw replaces: a band in `ground` at 65 % strength, the
/// object's `stroke_mm` plus 2 px wide, butt caps; drawn under the preview.
#[must_use]
pub fn build_redraw_veil(
    stretch: &[Point],
    stroke_mm: f64,
    ground: RgbaColor,
    view: ViewTransform,
) -> DrawList {
    if stretch.len() < 2 {
        return DrawList::default();
    }
    stroke::path_stroke(
        &polyline(stretch),
        false,
        stroke_mm + px(view, VEIL_EXTRA_PX),
        ground.with_alpha(VEIL_ALPHA),
        px(view, theme::DISPLAY_TOLERANCE_PX),
    )
}

/// The cues as triangles: connectors, cut squares, end glyphs, rings, in that order.
#[must_use]
pub fn build_pencil_cue(cue: &PencilCue, view: ViewTransform) -> DrawList {
    let mut list = DrawList::default();
    let line = px(view, theme::LIVE_PREVIEW_STROKE_PX);
    for &(a, b) in &cue.connectors {
        list.extend(glyphs::thick_line(
            a,
            b,
            line * theme::CASING_WIDTH_FACTOR,
            theme::SELECTION_CASING,
        ));
        list.extend(glyphs::thick_line(a, b, line, theme::PREVIEW_NEW));
    }
    let square = px(view, CUT_SQUARE_PX);
    let outline = px(view, theme::NODE_OUTLINE_PX);
    for &cut in &cue.cuts {
        list.extend(glyphs::square(cut, square, theme::PREVIEW_NEW));
        list.extend(glyphs::square(
            cut,
            square - 2.0 * outline,
            RgbaColor::WHITE,
        ));
    }
    for &(point, kind) in &cue.ends {
        list.extend(idle_glyph(point, kind, view));
    }
    for &point in &cue.rings {
        list.extend(glyphs::ring(
            point,
            px(view, theme::HOVER_RING_DIAMETER_PX),
            px(view, 1.0),
            theme::ACCENT_HOVER,
        ));
    }
    list
}

/// The piece a Segment erase would remove: a 4 px band in the hover colour over its casing along
/// `piece`, constant on screen.
#[must_use]
pub fn build_segment_band(piece: &[Point], view: ViewTransform) -> DrawList {
    if piece.len() < 2 {
        return DrawList::default();
    }
    let anchors = polyline(piece);
    let width = px(view, theme::SEGMENT_HOVER_WIDTH_PX);
    let tolerance = px(view, theme::DISPLAY_TOLERANCE_PX);
    let mut list = stroke::path_stroke(
        &anchors,
        false,
        width + 2.0 * px(view, 1.0),
        theme::HOVER_BOX_CASING,
        tolerance,
    );
    list.extend(stroke::path_stroke(
        &anchors,
        false,
        width,
        theme::HOVER_BOX,
        tolerance,
    ));
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> ViewTransform {
        ViewTransform::new(4.0, Point::new(0.0, 0.0))
    }

    #[test]
    fn each_cue_draws_in_its_colour() {
        let cue = PencilCue {
            ends: vec![(Point::new(0.0, 0.0), AnchorKind::Corner)],
            rings: vec![Point::new(0.0, 0.0)],
            cuts: vec![Point::new(5.0, 0.0)],
            connectors: vec![(Point::new(5.0, 0.0), Point::new(5.0, 1.0))],
        };
        let colours: Vec<_> = build_pencil_cue(&cue, view())
            .triangles
            .iter()
            .map(|v| v.color)
            .collect();
        for colour in [theme::ACCENT_HOVER, theme::PREVIEW_NEW, theme::NODE_STROKE] {
            assert!(colours.contains(&colour));
        }
        let stretch = [Point::new(0.0, 0.0), Point::new(10.0, 0.0)];
        assert!(build_redraw_veil(&stretch, 1.0, theme::CANVAS_BG, view()).triangle_count() > 0);
        let band = build_segment_band(&stretch, view());
        assert!(band.triangles.iter().any(|v| v.color == theme::HOVER_BOX));
        assert_eq!(
            build_segment_band(&stretch[..1], view()).triangle_count(),
            0
        );
    }
}
