//! Clipped raster items (ADR 0109 §7, `specs/0067-clipping` criterion 27): the dot grid, the tone
//! and the dither run over the unclipped item, then every dot whose centre lies outside the clip
//! area is left off, so a clip never shifts or re-dithers the dots inside. Sweeps are cut where a
//! gap opens and sweeps without a burned dot are dropped.

use std::sync::Arc;

use curvyo_document_core::Point;
use curvyo_geometry_core::ClipArea;

use crate::job_input::PointUm;
use crate::job_raster_rows::{GAP_UM, Levels, Sweep};

/// The parameters along the line from `a` to `b` (mm, `a` at 0, `b` at 1) where it is inside
/// `area` by the nonzero rule, as sorted intervals: the clip area's spans on one scan line.
#[allow(clippy::many_single_char_names)] // the geometry of a line and an edge
fn spans_on_line(area: &ClipArea, a: Point, b: Point) -> Vec<(f64, f64)> {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let side = |p: Point| dx * (p.y - a.y) - dy * (p.x - a.x);
    let mut crossings: Vec<(f64, i32)> = Vec::new();
    for outline in area.outlines() {
        let n = outline.len();
        for i in 0..n {
            let (p, q) = (outline[i], outline[(i + 1) % n]);
            let (sp, sq) = (side(p), side(q));
            let up = sp <= 0.0 && sq > 0.0;
            let down = sp > 0.0 && sq <= 0.0;
            if !(up || down) {
                continue;
            }
            let (ex, ey) = (q.x - p.x, q.y - p.y);
            let denominator = dx * ey - dy * ex;
            if denominator == 0.0 {
                continue;
            }
            let t = ((p.x - a.x) * ey - (p.y - a.y) * ex) / denominator;
            crossings.push((t, if up { 1 } else { -1 }));
        }
    }
    crossings.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut spans = Vec::new();
    let mut winding = 0;
    let mut from = 0.0;
    for (t, delta) in crossings {
        let before = winding;
        winding += delta;
        if before == 0 && winding != 0 {
            from = t;
        } else if before != 0 && winding == 0 {
            spans.push((from, t));
        }
    }
    spans
}

fn distance_um(a: PointUm, b: PointUm) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let (dx, dy) = ((b.x - a.x) as f64, (b.y - a.y) as f64);
    libm::hypot(dx, dy)
}

fn mm(p: PointUm) -> Point {
    #[allow(clippy::cast_precision_loss)]
    let point = Point::new(p.x as f64 / 1000.0, p.y as f64 / 1000.0);
    point
}

/// `sweeps` with every dot outside `area` off, cut into sweeps of burned dots at gaps over
/// [`GAP_UM`]; the dots inside keep their places and levels.
#[must_use]
pub fn mask_sweeps(sweeps: &[Arc<Sweep>], area: &ClipArea) -> Vec<Arc<Sweep>> {
    let mut out = Vec::new();
    for sweep in sweeps {
        let len = sweep.levels.len();
        if len == 0 {
            continue;
        }
        let grey = matches!(sweep.levels, Levels::Grey(_));
        let pitch = distance_um(sweep.start, sweep.end) / {
            #[allow(clippy::cast_precision_loss)]
            let n = len as f64;
            n
        };
        #[allow(clippy::cast_precision_loss)]
        let max_gap = (GAP_UM as f64 / pitch.max(1.0)).floor();
        // The clip area's spans on this scan line; a dot burns where its centre lies inside.
        let spans = spans_on_line(area, mm(sweep.start), mm(sweep.end));
        // The dots of each span by index, walked once: no per-dot test (the dots outside every
        // span are skipped whole, a sweep wholly outside costs its crossings only).
        let mut kept: Vec<(usize, u8)> = Vec::new();
        #[allow(
            clippy::cast_precision_loss,
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss
        )]
        for &(t0, t1) in &spans {
            // Dot i's centre is at (i + 0.5) / len; inside where t0 <= it <= t1.
            let first = ((t0 * len as f64 - 0.5).ceil().max(0.0)) as usize;
            let last = ((t1 * len as f64 - 0.5).floor()).min(len as f64 - 1.0);
            if last < 0.0 {
                continue;
            }
            for i in first..=(last as usize) {
                let level = sweep.levels.get(i);
                if level > 0 {
                    kept.push((i, level));
                }
            }
        }
        let mut from = 0;
        while from < kept.len() {
            let mut to = from + 1;
            #[allow(clippy::cast_precision_loss)]
            while to < kept.len() && ((kept[to].0 - kept[to - 1].0 - 1) as f64) <= max_gap {
                to += 1;
            }
            let (a, b) = (kept[from].0, kept[to - 1].0);
            let mut dense = vec![0_u8; b - a + 1];
            for &(i, level) in &kept[from..to] {
                dense[i - a] = level;
            }
            out.push(Arc::new(Sweep {
                start: sweep.point(a),
                end: sweep.point(b + 1),
                levels: Levels::new(&dense, grey),
            }));
            from = to;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sweep(levels: &[u8]) -> Arc<Sweep> {
        let n = i64::try_from(levels.len()).unwrap();
        Arc::new(Sweep {
            start: PointUm::new(0, 500),
            end: PointUm::new(1000 * n, 500),
            levels: Levels::new(levels, false),
        })
    }

    #[test]
    fn dots_outside_the_area_go_off_and_those_inside_keep_their_places() {
        let area = ClipArea::from_outlines(vec![vec![
            Point::new(2.0, 0.0),
            Point::new(6.0, 0.0),
            Point::new(6.0, 1.0),
            Point::new(2.0, 1.0),
        ]]);
        let masked = mask_sweeps(&[sweep(&[255; 10])], &area);
        assert_eq!(masked.len(), 1);
        assert_eq!(masked[0].start, PointUm::new(2000, 500));
        assert_eq!(masked[0].end, PointUm::new(6000, 500));
        assert_eq!(masked[0].burned_dots(), 4);
        let none = ClipArea::from_outlines(vec![vec![
            Point::new(50.0, 50.0),
            Point::new(60.0, 50.0),
            Point::new(60.0, 60.0),
        ]]);
        assert!(
            mask_sweeps(&[sweep(&[255; 10])], &none).is_empty(),
            "an empty row is dropped"
        );
    }
}
