//! Draws a written line's centre lines as a grey raster along its baseline (ADR 0095 W3).
//!
//! Black 0 on white 255, anti-aliased by the exact distance to each segment, independent of the
//! strokes' colour, width, cap, opacity and pressure; deterministic.
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

use curvyo_document_core::Point;

use super::lines::WrittenLine;

/// The pen width as a share of H (Proposal; the quality harness sweeps it).
pub const PEN_WIDTH: f64 = 0.12;
/// The frame reaches this many H above the baseline.
pub const ABOVE_BASELINE: f64 = 1.25;
/// ... and this many H below it.
pub const BELOW_BASELINE: f64 = 0.5;
/// The frame starts and ends this many H beyond the line's ink.
pub const END_MARGIN: f64 = 0.3;
/// The crop's scale is at least this percentile of the main strokes' heights across the
/// baseline (see `crop_scale`).
pub const INK_PERCENTILE: f64 = 0.9;
/// The narrowest crop, px.
pub const MIN_COLUMNS: usize = 8;
/// The widest crop the shipped recogniser reads (vectrace v0.1.1's private `MAX_WIDTH`), px;
/// a longer line is squeezed along x.
pub const MAX_COLUMNS: usize = 3200;

/// A line as a grey raster, row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GreyLine {
    /// Columns.
    pub width: usize,
    /// Rows.
    pub height: usize,
    /// `width` x `height` grey values, 0 black, 255 white.
    pub pixels: Vec<u8>,
}

/// `line` of `strokes` drawn `height_px` rows high with a round pen `pen_width` H wide (callers
/// pass [`PEN_WIDTH`]); `None` for a line without height.
#[must_use]
pub fn render_line(
    line: &WrittenLine,
    strokes: &[Vec<Point>],
    height_px: usize,
    pen_width: f64,
) -> Option<GreyLine> {
    let (cos, sin) = line.baseline.along();
    let o = line.baseline.origin;
    let to_frame = |p: &Point| {
        let (dx, dy) = (p.x - o.x, p.y - o.y);
        (dx * cos + dy * sin, -dx * sin + dy * cos)
    };
    let framed: Vec<Vec<(f64, f64)>> = line
        .strokes
        .iter()
        .filter(|i| !line.kept.contains(i))
        .filter_map(|&i| strokes.get(i))
        .map(|s| s.iter().map(to_frame).collect())
        .collect();
    let h = crop_scale(line, strokes, &to_frame);
    if h.is_nan() || h <= 0.0 || height_px == 0 {
        return None;
    }
    let (u0, u1) = framed
        .iter()
        .flatten()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &(u, _)| {
            (lo.min(u), hi.max(u))
        });
    if !u0.is_finite() {
        return None;
    }
    let (u0, u1) = (u0 - END_MARGIN * h, u1 + END_MARGIN * h);
    // invariant: `height_px` is a small row count.
    #[allow(clippy::cast_precision_loss)]
    let sy = height_px as f64 / ((ABOVE_BASELINE + BELOW_BASELINE) * h);
    // invariant: a positive finite column count, clamped.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let width = (((u1 - u0) * sy).ceil() as usize).clamp(MIN_COLUMNS, MAX_COLUMNS);
    #[allow(clippy::cast_precision_loss)]
    let sx = (width as f64 / (u1 - u0)).min(sy);
    let to_px = |&(u, v): &(f64, f64)| ((u - u0) * sx, (v + ABOVE_BASELINE * h) * sy);
    let mut cover = vec![0.0_f64; width * height_px];
    let radius = 0.5 * pen_width * h * sy;
    for stroke in &framed {
        let px: Vec<(f64, f64)> = stroke.iter().map(to_px).collect();
        let segments = px.windows(2).map(|w| (w[0], w[1]));
        let single = (px.len() == 1).then(|| (px[0], px[0]));
        for (a, b) in segments.chain(single) {
            paint_segment(&mut cover, width, height_px, a, b, radius);
        }
    }
    // invariant: coverage is within 0..=1, so the grey is within 0..=255.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let pixels = cover
        .iter()
        .map(|c| (255.0 * (1.0 - c)).round() as u8)
        .collect();
    Some(GreyLine {
        width,
        height: height_px,
        pixels,
    })
}

/// The crop's scale is rounded to this step, mm.
const SCALE_STEP_MM: f64 = 0.05;

/// The crop's scale: H, or the [`INK_PERCENTILE`] of the main strokes' heights across the
/// baseline when that is larger (a line of x-height letters has its x-height as H, and its
/// descenders must still fit the frame).
fn crop_scale(
    line: &WrittenLine,
    strokes: &[Vec<Point>],
    to_frame: &dyn Fn(&Point) -> (f64, f64),
) -> f64 {
    let mut heights: Vec<f64> = line
        .strokes
        .iter()
        .filter(|i| !line.kept.contains(i) && !line.marks.contains(i))
        .filter_map(|&i| strokes.get(i))
        .map(|s| {
            let (lo, hi) = s
                .iter()
                .map(|p| to_frame(p).1)
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
                    (lo.min(v), hi.max(v))
                });
            if lo.is_finite() { hi - lo } else { 0.0 }
        })
        .collect();
    heights.sort_by(f64::total_cmp);
    // invariant: a rank within 1..=len, non-negative.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let rank =
        ((INK_PERCENTILE * heights.len() as f64).ceil() as usize).clamp(1, heights.len().max(1));
    let ink = heights.get(rank - 1).copied().unwrap_or(0.0);
    let scale = line.h.as_mm().max(ink);
    // Rounded, so that the same samples refitted at another zoom give the same raster.
    ((scale / SCALE_STEP_MM).round() * SCALE_STEP_MM).max(SCALE_STEP_MM.min(scale))
}

/// Raises `cover` to the coverage of a round segment from `a` to `b` of `radius` px.
fn paint_segment(
    cover: &mut [f64],
    width: usize,
    height: usize,
    start: (f64, f64),
    end: (f64, f64),
    radius: f64,
) {
    let (a, b) = (start, end);
    let reach = radius + 1.0;
    // invariant: clamped to the raster before the cast.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let span = |lo: f64, hi: f64, n: usize| {
        let lo = (lo - reach).floor().clamp(0.0, n as f64) as usize;
        let hi = (hi + reach).ceil().clamp(0.0, n as f64) as usize;
        lo..hi
    };
    let (ab_x, ab_y) = (b.0 - a.0, b.1 - a.1);
    let len2 = ab_x * ab_x + ab_y * ab_y;
    for y in span(a.1.min(b.1), a.1.max(b.1), height) {
        for x in span(a.0.min(b.0), a.0.max(b.0), width) {
            #[allow(clippy::cast_precision_loss)]
            let (cx, cy) = (x as f64 + 0.5, y as f64 + 0.5);
            let t = if len2 > 0.0 {
                (((cx - a.0) * ab_x + (cy - a.1) * ab_y) / len2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let distance = libm::hypot(cx - a.0 - t * ab_x, cy - a.1 - t * ab_y);
            let coverage = (radius + 0.5 - distance).clamp(0.0, 1.0);
            let at = &mut cover[y * width + x];
            *at = at.max(coverage);
        }
    }
}

#[cfg(test)]
#[path = "render_tests.rs"]
mod tests;
