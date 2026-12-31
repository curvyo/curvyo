//! The draw list of a Pencil stroke in progress (`specs/0158-pen-display` slice 1 criterion 10,
//! slice 3 criteria 7 and 8, ADR 0095 decision 7 and amendment S3, design-system rows "Live
//! preview outline" and "Pencil stabiliser rope").
//!
//! With widths, the hollow outline of points along the fitted centre line: each side offset by
//! half the width along the local normal, joined by round ends, drawn as the 1.5 px
//! `--preview-new` line over its white casing; without widths the centre line in the same look.
//! A stroke is drawn chunk by chunk (the sides of each chunk, the round ends separately), so a
//! final chunk's triangles can be kept; linear in the point count, no boolean union.

use curvyo_document_core::{AnchorSnapshot, NewAnchor, Point, Vec2, ViewTransform};

use crate::glyphs::DrawList;
use crate::shape_preview::UNUSED_ANCHOR_ID;
use crate::stroke;
use crate::theme;

/// Line pieces of each round end (a half circle).
const CAP_STEPS: u32 = 8;
/// Steps shorter than this (mm) give no direction of their own.
const COINCIDENT_MM: f64 = 1e-9;

/// The preview of a stroke through `points` (document space); `widths` (mm, one per point) draw
/// the hollow outline, `None` the centre line.
#[must_use]
pub fn build_pencil_preview(
    points: &[Point],
    widths: Option<&[f64]>,
    view: ViewTransform,
) -> DrawList {
    if points.is_empty() {
        return DrawList::default();
    }
    let (outline, closed) = match widths {
        Some(widths) if widths.len() == points.len() => (hollow_outline(points, widths), true),
        _ => (points.to_vec(), false),
    };
    let anchors: Vec<AnchorSnapshot> = outline
        .into_iter()
        .map(|p| NewAnchor::corner(UNUSED_ANCHOR_ID, p))
        .collect();
    let width_mm = theme::LIVE_PREVIEW_STROKE_PX / view.scale();
    let tolerance_mm = theme::DISPLAY_TOLERANCE_PX / view.scale();
    let mut list = stroke::path_stroke(
        &anchors,
        closed,
        width_mm * theme::CASING_WIDTH_FACTOR,
        theme::SELECTION_CASING,
        tolerance_mm,
    );
    list.extend(stroke::path_stroke(
        &anchors,
        closed,
        width_mm,
        theme::PREVIEW_NEW,
        tolerance_mm,
    ));
    list
}

/// One chunk's triangles: its casing and its line, drawn casings first so that no casing covers a
/// neighbour's line.
#[derive(Debug, Clone, Default)]
pub struct PencilChunkDraw {
    /// The white casing.
    pub casing: DrawList,
    /// The `--preview-new` line.
    pub line: DrawList,
    /// The `--preview-fill` tint of an outline brush (`crate::outline_brush_preview`), drawn
    /// under every casing; empty for Round.
    pub fill: DrawList,
}

/// The sides of one chunk of a stroke through `samples` (document points, widths in mm or `None`
/// for the centre line), with the round start when `start_cap`.
#[must_use]
pub fn build_pencil_chunk(
    samples: &[(Point, Option<f64>)],
    start_cap: bool,
    view: ViewTransform,
) -> PencilChunkDraw {
    let (points, widths) = split(samples);
    let Some(widths) = widths else {
        return lines(&[points], view);
    };
    let normals = normals(&points);
    let side = |s: f64| -> Vec<Point> {
        (0..points.len())
            .map(|i| offset(points[i], normals[i], widths[i] / 2.0 * s))
            .collect()
    };
    let (left, right) = (side(1.0), side(-1.0));
    let mut polylines = vec![left.clone(), right.clone()];
    if start_cap && !points.is_empty() {
        let mut start = vec![right[0]];
        cap(&mut start, points[0], normals[0], widths[0] / 2.0, -1.0);
        start.push(left[0]);
        polylines.push(start);
    }
    lines(&polylines, view)
}

/// The round end after the last of `samples` (nothing without widths).
#[must_use]
pub fn build_pencil_end_cap(
    samples: &[(Point, Option<f64>)],
    view: ViewTransform,
) -> PencilChunkDraw {
    let (points, widths) = split(samples);
    let (Some(widths), Some(last)) = (widths, points.len().checked_sub(1)) else {
        return PencilChunkDraw::default();
    };
    let normal = normals(&points)[last];
    let radius = widths[last] / 2.0;
    let mut end = vec![offset(points[last], normal, radius)];
    cap(&mut end, points[last], normal, radius, 1.0);
    end.push(offset(points[last], normal, -radius));
    lines(&[end], view)
}

/// The Stabiliser's rope: a 1 px dashed `--pen-rope` line (3 on, 2 off) from the tip to the pen
/// over a white 1 px casing on both sides, screen-space and constant at every zoom.
#[must_use]
pub fn build_pencil_rope(tip: Point, pen: Point, view: ViewTransform) -> DrawList {
    let px = 1.0 / view.scale();
    let mut list = crate::glyphs::thick_line(tip, pen, 3.0 * px, theme::SELECTION_CASING);
    list.extend(crate::pen_cue::dash_polyline(
        &[tip, pen],
        3.0 * px,
        2.0 * px,
        px,
        theme::PEN_ROPE,
    ));
    list
}

fn split(samples: &[(Point, Option<f64>)]) -> (Vec<Point>, Option<Vec<f64>>) {
    let points = samples.iter().map(|s| s.0).collect();
    let widths = samples.iter().map(|s| s.1).collect::<Option<Vec<f64>>>();
    (points, widths)
}

pub(crate) fn offset(point: Point, normal: Vec2, distance: f64) -> Point {
    let r = distance.max(-1e9);
    Point::new(point.x + normal.x * r, point.y + normal.y * r)
}

/// Open polylines as the casing and the line of the preview.
pub(crate) fn lines(polylines: &[Vec<Point>], view: ViewTransform) -> PencilChunkDraw {
    let width_mm = theme::LIVE_PREVIEW_STROKE_PX / view.scale();
    let tolerance_mm = theme::DISPLAY_TOLERANCE_PX / view.scale();
    let mut draw = PencilChunkDraw::default();
    for polyline in polylines.iter().filter(|p| p.len() >= 2) {
        let anchors: Vec<AnchorSnapshot> = polyline
            .iter()
            .map(|&p| NewAnchor::corner(UNUSED_ANCHOR_ID, p))
            .collect();
        draw.casing.extend(stroke::path_stroke(
            &anchors,
            false,
            width_mm * theme::CASING_WIDTH_FACTOR,
            theme::SELECTION_CASING,
            tolerance_mm,
        ));
        draw.line.extend(stroke::path_stroke(
            &anchors,
            false,
            width_mm,
            theme::PREVIEW_NEW,
            tolerance_mm,
        ));
    }
    draw
}

/// The unit normal (left of travel) at each point, from its neighbours; a point with none of its
/// own takes the last one found (x for a stroke that never moved).
pub(crate) fn normals(points: &[Point]) -> Vec<Vec2> {
    let n = points.len();
    let mut out = Vec::with_capacity(n);
    let mut last = Vec2::new(0.0, 1.0);
    for i in 0..n {
        let (a, b) = (points[i.saturating_sub(1)], points[(i + 1).min(n - 1)]);
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let length = libm::hypot(dx, dy);
        if length > COINCIDENT_MM {
            last = Vec2::new(-dy / length, dx / length);
        }
        out.push(last);
    }
    // The first points before any movement take the first direction found.
    if let Some(first) = out.iter().position(|v| *v != Vec2::new(0.0, 1.0)) {
        let direction = out[first];
        for v in &mut out[..first] {
            *v = direction;
        }
    }
    out
}

/// The closed outline: the left side forward, the round end, the right side back, the round start.
fn hollow_outline(points: &[Point], widths: &[f64]) -> Vec<Point> {
    let normals = normals(points);
    let at = |i: usize, side: f64| {
        let r = widths[i].max(0.0) / 2.0 * side;
        Point::new(
            points[i].x + normals[i].x * r,
            points[i].y + normals[i].y * r,
        )
    };
    let mut out = Vec::with_capacity(2 * points.len() + 2 * CAP_STEPS as usize);
    out.extend((0..points.len()).map(|i| at(i, 1.0)));
    let last = points.len() - 1;
    cap(
        &mut out,
        points[last],
        normals[last],
        widths[last] / 2.0,
        1.0,
    );
    out.extend((0..points.len()).rev().map(|i| at(i, -1.0)));
    cap(&mut out, points[0], normals[0], widths[0] / 2.0, -1.0);
    out
}

/// The inner points of a half circle of `radius` around `centre`, from the left side (`normal`)
/// to the right one, bulging forward (`ahead` 1, the end) or back (−1, the start, drawn from the
/// right side to the left).
pub(crate) fn cap(out: &mut Vec<Point>, centre: Point, normal: Vec2, radius: f64, ahead: f64) {
    let forward = Vec2::new(normal.y, -normal.x);
    for k in 1..CAP_STEPS {
        let angle = std::f64::consts::PI * f64::from(k) / f64::from(CAP_STEPS);
        let (side, along) = (libm::cos(angle) * ahead, libm::sin(angle) * ahead);
        let r = radius.max(0.0);
        out.push(Point::new(
            centre.x + (normal.x * side + forward.x * along) * r,
            centre.y + (normal.y * side + forward.y * along) * r,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> ViewTransform {
        ViewTransform::new(4.0, Point::new(0.0, 0.0))
    }

    fn line(n: usize) -> Vec<Point> {
        #[allow(clippy::cast_precision_loss)]
        (0..n).map(|i| Point::new(i as f64, 10.0)).collect()
    }

    #[test]
    fn the_outline_lies_half_a_width_beside_the_samples_and_closes_round() {
        let points = line(5);
        let widths = [1.0, 2.0, 2.0, 2.0, 4.0];
        let outline = hollow_outline(&points, &widths);
        assert_eq!(outline.len(), 10 + 2 * (CAP_STEPS as usize - 1));
        // Left of travel along +x in y-down document space is +y for this normal convention.
        assert!((outline[0].y - 10.5).abs() < 1e-9);
        assert!((outline[4].y - 12.0).abs() < 1e-9);
        // The end cap bulges past the last sample by its radius.
        let farthest = outline.iter().map(|p| p.x).fold(f64::MIN, f64::max);
        assert!((farthest - (4.0 + 2.0)).abs() < 0.05, "{farthest}");
        let nearest = outline.iter().map(|p| p.x).fold(f64::MAX, f64::min);
        assert!((nearest - (0.0 - 0.5)).abs() < 0.05, "{nearest}");
    }

    #[test]
    fn both_looks_draw_the_preview_colour_over_the_casing() {
        for widths in [Some(vec![1.0; 30]), None] {
            let list = build_pencil_preview(&line(30), widths.as_deref(), view());
            let colours: Vec<_> = list.triangles.iter().map(|v| v.color).collect();
            assert!(colours.contains(&theme::PREVIEW_NEW));
            assert!(colours.contains(&theme::SELECTION_CASING));
            let first_line = colours
                .iter()
                .position(|c| *c == theme::PREVIEW_NEW)
                .unwrap();
            assert!(
                colours[..first_line]
                    .iter()
                    .all(|c| *c == theme::SELECTION_CASING)
            );
        }
        assert_eq!(build_pencil_preview(&[], None, view()).triangle_count(), 0);
    }

    #[test]
    fn chunks_draw_their_sides_and_the_ends_their_caps() {
        let samples: Vec<(Point, Option<f64>)> =
            line(20).into_iter().map(|p| (p, Some(1.0))).collect();
        let first = build_pencil_chunk(&samples, true, view());
        let middle = build_pencil_chunk(&samples, false, view());
        assert!(first.line.triangle_count() > middle.line.triangle_count());
        assert!(build_pencil_end_cap(&samples, view()).line.triangle_count() > 0);
        let centre: Vec<(Point, Option<f64>)> = line(20).into_iter().map(|p| (p, None)).collect();
        assert!(
            build_pencil_chunk(&centre, true, view())
                .line
                .triangle_count()
                > 0
        );
        assert_eq!(
            build_pencil_end_cap(&centre, view()).line.triangle_count(),
            0
        );
        let rope = build_pencil_rope(Point::new(0.0, 0.0), Point::new(10.0, 0.0), view());
        let colours: Vec<_> = rope.triangles.iter().map(|v| v.color).collect();
        assert!(colours.contains(&theme::PEN_ROPE));
        assert!(colours.contains(&theme::SELECTION_CASING));
    }

    #[test]
    fn a_stroke_that_never_moved_still_draws() {
        let points = vec![Point::new(1.0, 1.0); 4];
        let list = build_pencil_preview(&points, Some(&[1.0; 4]), view());
        assert!(list.triangle_count() > 0);
    }
}
