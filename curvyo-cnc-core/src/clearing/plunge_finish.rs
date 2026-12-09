//! A Plunge Pocket's finish (`specs/0161-cnc-output` criteria 139 and 140, `adrs.md` CN55): the
//! Rings' rings from the outside in, each kept only where material remains after the holes and
//! the rings before it, with the largest engagement it meets.

use curvyo_document_core::Point;
use curvyo_geometry_core::signed_area_mm2;

use super::cleared_map::{ClearedMap, cell_for};
use super::{ClearPath, ClearPlan, bounds, dist};
use crate::pocket::{clear_band, link_inside, pocket_rings};
use crate::profile_toolpath::{ItemLoops, ItemOutline, ToolLoop};

/// A step of the engagement measure, as a share of the diameter (CN54's δ).
const STEP_SHARE: f64 = 1.0 / 20.0;

/// The material model of `clear` (the region the tool centre reaches) for a tool of radius
/// `r`: uncut wherever the tool can reach.
pub(crate) fn material(clear: &[Vec<Point>], r: f64) -> Option<ClearedMap> {
    let band = clear_band(clear, r);
    let (lo, hi) = bounds(&band)?;
    let margin = 2.0 * r / 50.0;
    let (lo, hi) = (
        Point::new(lo.x - margin, lo.y - margin),
        Point::new(hi.x + margin, hi.y + margin),
    );
    let cell = cell_for(2.0 * r, hi.x - lo.x, hi.y - lo.y);
    let mut map = ClearedMap::new(lo, hi, cell);
    map.fill(&band);
    Some(map)
}

/// Cuts the tool of radius `r` along `points` into `map`; the largest engagement met, as a
/// share of the diameter, measured in steps of a twentieth of it.
pub(crate) fn cut_along(map: &mut ClearedMap, points: &[Point], r: f64) -> f64 {
    let diameter = 2.0 * r;
    let step = diameter * STEP_SHARE;
    let cell2 = map.cell() * map.cell();
    let mut most: f64 = 0.0;
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let len = dist(a, b);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        // invariant: a finite segment length over a positive step
        let steps = (len / step).ceil().max(1.0) as u32;
        let mut from = a;
        for at in 1..=steps {
            let share = f64::from(at) / f64::from(steps);
            let to = Point::new(a.x + (b.x - a.x) * share, a.y + (b.y - a.y) * share);
            let moved = dist(from, to);
            if moved > 0.0 {
                let area = f64::from(map.uncut_ahead(from, to, r)) * cell2;
                most = most.max(area / (moved * diameter));
            }
            map.cut_capsule(from, to, r);
            from = to;
        }
    }
    most
}

/// `ring`'s points turned so a region-positive ring runs the way the Rings run it.
fn directed(ring: &ToolLoop, climb: bool) -> Vec<Point> {
    let mut points = ring.points.clone();
    let positive = climb != ring.outer;
    if (signed_area_mm2(&points) > 0.0) != positive {
        points[1..].reverse();
    }
    points
}

/// The runs of `ring` (closed) whose segments meet uncut material within `r` plus a cell.
fn pieces(map: &ClearedMap, ring: &[Point], r: f64) -> Vec<Vec<Point>> {
    let n = ring.len();
    let reach = r + map.cell();
    let wanted: Vec<bool> = (0..n)
        .map(|i| map.uncut_in_capsule(ring[i], ring[(i + 1) % n], reach) > 0)
        .collect();
    let Some(first_free) = wanted.iter().position(|w| !w) else {
        let mut all = ring.to_vec();
        all.push(ring[0]);
        return vec![all];
    };
    let mut out = Vec::new();
    let mut run: Vec<Point> = Vec::new();
    for k in 1..=n {
        let i = (first_free + k) % n;
        if wanted[i] {
            if run.is_empty() {
                run.push(ring[i]);
            }
            run.push(ring[(i + 1) % n]);
        } else if !run.is_empty() {
            out.push(std::mem::take(&mut run));
        }
    }
    if !run.is_empty() {
        out.push(run);
    }
    out
}

/// The finish of a Plunge Pocket on `area` after `holes` (criterion 139): its paths and the
/// largest engagement they meet in whole percent (criterion 140).
pub(crate) fn finish(
    area: &[ItemOutline],
    clear: &[Vec<Point>],
    holes: &[Point],
    plan: &ClearPlan,
) -> (Vec<ClearPath>, u32) {
    let r = plan.radius;
    let ItemLoops::Rings(rings) = pocket_rings(area, r, plan.step) else {
        return (Vec::new(), 0);
    };
    let Some(mut map) = material(clear, r) else {
        return (Vec::new(), 0);
    };
    for &h in holes {
        map.cut_disc(h, r);
    }
    let mut paths: Vec<ClearPath> = Vec::new();
    let mut most: f64 = 0.0;
    for ring in &rings.rings {
        for piece in pieces(&map, &directed(ring, plan.climb), r) {
            let linked = paths.last().is_some_and(|last| {
                let end = last.points[last.points.len() - 1];
                link_inside(clear, end, piece[0]) && map.uncut_in_capsule(end, piece[0], r) == 0
            });
            most = most.max(cut_along(&mut map, &piece, r));
            paths.push(ClearPath {
                points: piece,
                linked,
            });
        }
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    // invariant: a share between 0 and about 1
    let pct = (most * 100.0).round() as u32;
    (paths, pct)
}
