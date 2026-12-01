//! A Curvyo item as the rails of a satin column (`specs/0160-embroidery` criterion 56,
//! `adrs.md` EM19): two or more subpaths go to the port as they are; one path becomes two rails
//! half its local width (its width profile, else its stroke width) left and right of it.

use curvyo_geometry_core::WidthProfile;
use curvyo_inkstitch_core::{SatinColumn, Subpath};
use kurbo::{Point, Vec2};

use crate::item_runs::polyline;
use crate::plan::{ItemOutline, PlanItem};

/// The column of `item` sewn at `spacing`, `None` when it gives no two rails.
pub(crate) fn column_of(item: &PlanItem, spacing: f64) -> Option<SatinColumn> {
    let lines: Vec<(Vec<Point>, Vec<Point>)> = item
        .outlines
        .iter()
        .map(|o| (polyline(o), nodes(o)))
        .filter(|(l, _)| l.len() >= 2)
        .collect();
    match lines.as_slice() {
        [] => None,
        [(line, nodes)] => {
            let closed = item.outlines.iter().any(|o| o.closed);
            let profile = (!item.width_points.is_empty())
                .then(|| WidthProfile::new(item.width_points.clone(), closed))
                .flatten();
            one_path(
                line,
                nodes,
                item.stroke_width.get(),
                profile.as_ref(),
                spacing,
            )
        }
        _ => {
            let subpaths: Vec<Subpath<'_>> = lines
                .iter()
                .map(|(line, nodes)| Subpath { line, nodes })
                .collect();
            SatinColumn::from_subpaths(&subpaths)
        }
    }
}

/// The anchors of `o`, a closed outline's first again at its end.
fn nodes(o: &ItemOutline) -> Vec<Point> {
    let mut nodes: Vec<Point> = o.anchors.iter().map(|a| Point::new(a.0.x, a.0.y)).collect();
    if o.closed
        && let Some(&first) = nodes.first()
    {
        nodes.push(first);
    }
    nodes
}

/// The line's points at most `step` apart, its own vertices kept, each with its arc length.
fn resampled(line: &[Point], step: f64) -> Vec<(Point, f64, usize)> {
    let mut out = Vec::new();
    let mut arc = 0.0;
    for (i, w) in line.windows(2).enumerate() {
        let length = w[0].distance(w[1]);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        // invariant: a finite length over a positive step
        let n = ((length / step).ceil() as usize).max(1);
        for k in 0..n {
            #[allow(clippy::cast_precision_loss)]
            let t = k as f64 / n as f64;
            out.push((w[0].lerp(w[1], t), arc + t * length, i));
        }
        arc += length;
    }
    if let Some(&last) = line.last() {
        out.push((last, arc, line.len() - 1));
    }
    out
}

fn unit(v: Vec2) -> Vec2 {
    let h = v.hypot();
    if h > 0.0 { v / h } else { Vec2::ZERO }
}

/// The line's direction at vertex `i` of `line` (the mean of its two segments at an inner one;
/// a closed line's seam joins its last and first).
fn direction_at(line: &[Point], i: usize, closed: bool) -> Vec2 {
    let n = line.len();
    let before = if i > 0 {
        Some(line[i] - line[i - 1])
    } else if closed && n > 2 {
        Some(line[n - 1] - line[n - 2])
    } else {
        None
    };
    let after = if i + 1 < n {
        Some(line[i + 1] - line[i])
    } else if closed && n > 2 {
        Some(line[1] - line[0])
    } else {
        None
    };
    match (before, after) {
        (Some(b), Some(a)) => unit(unit(b) + unit(a)),
        (Some(v), None) | (None, Some(v)) => unit(v),
        (None, None) => Vec2::ZERO,
    }
}

/// The two rails of one path (criterion 56 (c), (d)), sampled at most a quarter of the zigzag
/// spacing apart, paired at the path's inner nodes.
fn one_path(
    line: &[Point],
    nodes: &[Point],
    stroke: f64,
    profile: Option<&WidthProfile>,
    spacing: f64,
) -> Option<SatinColumn> {
    let closed = line.len() > 2 && line.first() == line.last();
    let total: f64 = line.windows(2).map(|w| w[0].distance(w[1])).sum();
    if stroke <= 0.0 || total <= 0.0 {
        return None;
    }
    let samples = resampled(line, (spacing / 4.0).max(0.01));
    let mut first = Vec::with_capacity(samples.len());
    let mut second = Vec::with_capacity(samples.len());
    for &(p, arc, segment) in &samples {
        let at_vertex = line[segment].distance(p) < 1e-12;
        let d = if at_vertex {
            direction_at(line, segment, closed)
        } else {
            unit(line[(segment + 1).min(line.len() - 1)] - line[segment])
        };
        let multiplier = profile.map_or(Some(1.0), |w| w.sample((arc / total).clamp(0.0, 1.0)));
        let half = stroke * multiplier.unwrap_or(1.0) / 2.0;
        let normal = Vec2::new(-d.y, d.x) * half;
        first.push(p + normal);
        second.push(p - normal);
    }
    // The rungs at the inner nodes: the sample at each node, in order along the line.
    let inner = if nodes.len() > 2 {
        &nodes[1..nodes.len() - 1]
    } else {
        &[][..]
    };
    let mut cuts = Vec::with_capacity(inner.len());
    let mut from = 0;
    for node in inner {
        if let Some(found) = samples[from..]
            .iter()
            .position(|(p, _, _)| p.distance(*node) < 1e-9)
        {
            from += found;
            cuts.push(from);
        }
    }
    SatinColumn::from_rails(&first, &second, &cuts)
}
