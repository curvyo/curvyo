//! What the Handwriting mode draws over the canvas (`specs/0158-pen-display` slice 6, UX notes
//! 15.3 to 15.5): the ink look, the line guides, the pause ring and the busy cue.

use curvyo_document_core::{
    AnchorKind, AnchorSnapshot, NewAnchor, PathSnapshot, Point, ViewTransform,
};

use crate::color::RgbaColor;
use crate::glyphs::{self, DrawList};
use crate::offset_preview::at_strength;
use crate::shape_preview::UNUSED_ANCHOR_ID;
use crate::stroke;
use crate::theme;

/// The ring's outer diameter, its track and arc width and its casing, screen px (UX 15.4).
const RING_DIAMETER_PX: f64 = 24.0;
const RING_WIDTH_PX: f64 = 3.0;
const CASING_PX: f64 = 1.0;
/// The ring's track: `--toolbar-icon` at 25 %.
const RING_TRACK_ALPHA: u8 = 64;
/// The arc is drawn with one point every this many degrees.
const RING_STEP_DEGREES: f64 = 6.0;
/// The busy cue's arc, degrees (UX 15.5).
const BUSY_ARC_DEGREES: f64 = 90.0;
/// A guide line's width, screen px, and its strength (UX 15.3).
const GUIDE_PX: f64 = 1.0;
const GUIDE_STRENGTH: f64 = 0.5;
/// The cap line's dash and gap, screen px.
const DASH_PX: f64 = 3.0;

fn px(view: ViewTransform, pixels: f64) -> f64 {
    pixels / view.scale()
}

fn polyline(points: &[Point]) -> Vec<AnchorSnapshot> {
    points
        .iter()
        .map(|&p| NewAnchor::corner(UNUSED_ANCHOR_ID, p))
        .collect()
}

/// `paths` drawn in `--handwriting-ink` (`--preview-new`) at their own uniform stroke width, no
/// casing, at `strength` (0 to 1): the ink of a window's ink set (UX 15.3).
#[must_use]
pub fn build_handwriting_ink(
    paths: &[PathSnapshot],
    strength: f64,
    view: ViewTransform,
) -> DrawList {
    let color = at_strength(theme::PREVIEW_NEW, strength);
    let tolerance = px(view, theme::DISPLAY_TOLERANCE_PX);
    let mut list = DrawList::default();
    for path in paths {
        let width = path.style.stroke.width.as_mm().max(px(view, GUIDE_PX));
        list.extend(stroke::path_stroke(
            &path.anchors,
            path.closed,
            width,
            color,
            tolerance,
        ));
        for sub in &path.extra_subpaths {
            list.extend(stroke::path_stroke(
                &sub.anchors,
                sub.closed,
                width,
                color,
                tolerance,
            ));
        }
    }
    list
}

/// One line's guide: `[baseline start, baseline end, cap start, cap end]` as a solid baseline
/// and a dashed cap line, 1 px of the ink at half strength on a white casing (UX 15.3).
#[must_use]
pub fn build_handwriting_guide(guide: [Point; 4], view: ViewTransform) -> DrawList {
    let [b0, b1, c0, c1] = guide;
    let color = at_strength(theme::PREVIEW_NEW, GUIDE_STRENGTH);
    let (width, casing) = (px(view, GUIDE_PX), px(view, GUIDE_PX + 2.0 * CASING_PX));
    let tolerance = px(view, theme::DISPLAY_TOLERANCE_PX);
    let dashes = dashed(c0, c1, px(view, DASH_PX));
    let mut list = DrawList::default();
    for (a, b) in std::iter::once((b0, b1)).chain(dashes.iter().copied()) {
        list.extend(stroke::path_stroke(
            &polyline(&[a, b]),
            false,
            casing,
            RgbaColor::WHITE,
            tolerance,
        ));
    }
    for (a, b) in std::iter::once((b0, b1)).chain(dashes) {
        list.extend(stroke::path_stroke(
            &polyline(&[a, b]),
            false,
            width,
            color,
            tolerance,
        ));
    }
    list
}

/// The dashes of the line from `a` to `b`, each `dash` long with a gap as long.
fn dashed(a: Point, b: Point, dash: f64) -> Vec<(Point, Point)> {
    let length = libm::hypot(b.x - a.x, b.y - a.y);
    if length <= 0.0 || dash <= 0.0 {
        return Vec::new();
    }
    let at = |d: f64| {
        let k = (d / length).min(1.0);
        Point::new(a.x + k * (b.x - a.x), a.y + k * (b.y - a.y))
    };
    let mut out = Vec::new();
    let mut start = 0.0;
    while start < length {
        out.push((at(start), at(start + dash)));
        start += 2.0 * dash;
    }
    out
}

/// The pause ring at `centre`: a white-cased track and the ink arc filled clockwise from 12
/// o'clock to `share`; with `busy`, a 90 degree arc turned to `turn` (0 to 1) of a circle instead
/// (UX 15.4, 15.5).
#[must_use]
pub fn build_handwriting_ring(
    centre: Point,
    share: f64,
    busy: Option<f64>,
    view: ViewTransform,
) -> DrawList {
    let width = px(view, RING_WIDTH_PX);
    let diameter = px(view, RING_DIAMETER_PX);
    let mut list = glyphs::ring(
        centre,
        diameter + 2.0 * px(view, CASING_PX),
        width + 2.0 * px(view, CASING_PX),
        RgbaColor::WHITE,
    );
    list.extend(glyphs::ring(
        centre,
        diameter,
        width,
        theme::OP_INK.with_alpha(RING_TRACK_ALPHA),
    ));
    let (from, sweep) = match busy {
        Some(turn) => (-90.0 + 360.0 * turn.fract(), BUSY_ARC_DEGREES),
        None => (-90.0, share.clamp(0.0, 1.0) * 360.0),
    };
    if sweep <= 0.0 {
        return list;
    }
    let radius = (diameter - width) / 2.0;
    // invariant: the sweep is at most 360 degrees, so the count is small.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let steps = (sweep / RING_STEP_DEGREES).ceil().max(1.0) as usize;
    let arc: Vec<AnchorSnapshot> = (0..=steps)
        .map(|k| {
            #[allow(clippy::cast_precision_loss)]
            let degrees = from + sweep * k as f64 / steps as f64;
            let (sin, cos) = libm::sincos(degrees * (core::f64::consts::PI / 180.0));
            NewAnchor {
                id: UNUSED_ANCHOR_ID,
                point: Point::new(centre.x + radius * cos, centre.y + radius * sin),
                handle_in: curvyo_document_core::Vec2::new(0.0, 0.0),
                handle_out: curvyo_document_core::Vec2::new(0.0, 0.0),
                kind: AnchorKind::Corner,
            }
        })
        .collect();
    list.extend(stroke::path_stroke(
        &arc,
        false,
        width,
        theme::PREVIEW_NEW,
        px(view, theme::DISPLAY_TOLERANCE_PX),
    ));
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_guide_and_a_ring_draw_something_and_an_empty_ring_only_its_track() {
        let view = ViewTransform::new(4.0, Point::new(0.0, 0.0));
        let guide = [
            Point::new(0.0, 10.0),
            Point::new(20.0, 10.0),
            Point::new(0.0, 4.0),
            Point::new(20.0, 4.0),
        ];
        assert!(build_handwriting_guide(guide, view).triangles.len() > 6);
        let empty = build_handwriting_ring(Point::new(0.0, 0.0), 0.0, None, view);
        let half = build_handwriting_ring(Point::new(0.0, 0.0), 0.5, None, view);
        let busy = build_handwriting_ring(Point::new(0.0, 0.0), 0.0, Some(0.25), view);
        assert!(half.triangles.len() > empty.triangles.len());
        assert!(busy.triangles.len() > empty.triangles.len());
    }

    #[test]
    fn dashes_cover_half_the_line() {
        let d = dashed(Point::new(0.0, 0.0), Point::new(12.0, 0.0), 3.0);
        assert_eq!(d.len(), 2);
    }
}
