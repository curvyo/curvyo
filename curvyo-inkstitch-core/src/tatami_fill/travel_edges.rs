// SPDX-License-Identifier: GPL-3.0-or-later
// Ported from Ink/Stitch `lib/stitches/tatami_fill.py` (`travel_grating`, `build_travel_edges`;
// https://github.com/inkstitch/inkstitch); Copyright (c) 2010 Authors (see git history); changed
// for Curvyo (see `NOTICE.md`).

//! The travel edges inside an area: two diagonal gratings and one across the rows, split where
//! they cross so the pieces meet at shared points.

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, SQRT_2};

use kurbo::Point;

use super::fill_graph::Shape;
use super::grating::{Segment, intersect_region_with_grating};
use crate::units::PX_MM;

/// The area under which the gratings are twice as dense (upstream 10,000 px²).
const SMALL_AREA_MM2: f64 = 10_000.0 * PX_MM * PX_MM;
/// A vertical piece's end within this of a diagonal node takes the node (GEOS `snap`, 0.005 px).
const SNAP_MM: f64 = 0.005 * PX_MM;

/// The runs of the grating at `angle`, `spacing` apart, in the area (upstream `travel_grating`).
fn travel_grating(shape: &Shape, angle: f64, spacing: f64) -> Vec<Segment> {
    intersect_region_with_grating(&shape.rings, angle, spacing, None)
        .into_iter()
        .flat_map(|row| row.runs)
        .collect()
}

/// Where the segment `a`-`b` crosses `c`-`d`, as fractions along each.
#[allow(clippy::many_single_char_names)] // the textbook names of the segment intersection
fn crossing(a: Point, b: Point, c: Point, d: Point) -> Option<(f64, f64)> {
    let r = b - a;
    let s = d - c;
    let denom = r.cross(s);
    if denom == 0.0 {
        return None;
    }
    let qp = c - a;
    let t = qp.cross(s) / denom;
    let u = qp.cross(r) / denom;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some((t, u))
}

/// `run` cut at the points `cuts` (each with its fraction along the run) into pieces.
fn pieces(run: Segment, mut cuts: Vec<(f64, Point)>, out: &mut Vec<Segment>) {
    cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut from = run.0;
    for (_, at) in cuts {
        if at != from && at != run.1 {
            out.push((from, at));
            from = at;
        }
    }
    if from != run.1 {
        out.push((from, run.1));
    }
}

/// The ends of every grating run, and the travel edges: the diagonal gratings split at their
/// crossings, then the grating across the rows split where it crosses the first diagonal one,
/// its ends snapped to the diagonal nodes (upstream `build_travel_edges`); `None` when a
/// diagonal grating misses the area (upstream `NoGratingsError`).
pub(crate) fn build_travel_edges(
    shape: &Shape,
    fill_angle: f64,
) -> Option<(Vec<Point>, Vec<Segment>)> {
    let scale = if shape.area() < SMALL_AREA_MM2 {
        0.5
    } else {
        1.0
    };
    let grating1 = travel_grating(shape, fill_angle + FRAC_PI_4, scale * 2.0);
    let grating2 = travel_grating(shape, fill_angle - FRAC_PI_4, scale * 2.0);
    let grating3 = travel_grating(shape, fill_angle - FRAC_PI_2, scale * SQRT_2);
    let endpoints: Vec<Point> = [&grating1, &grating2, &grating3]
        .into_iter()
        .flatten()
        .flat_map(|run| [run.0, run.1])
        .collect();
    if grating1.is_empty() || grating2.is_empty() {
        return None;
    }
    // The crossings of the two diagonal gratings, computed once for both pieces.
    let mut cuts1: Vec<Vec<(f64, Point)>> = vec![Vec::new(); grating1.len()];
    let mut cuts2: Vec<Vec<(f64, Point)>> = vec![Vec::new(); grating2.len()];
    for (i, r1) in grating1.iter().enumerate() {
        for (j, r2) in grating2.iter().enumerate() {
            if let Some((t, u)) = crossing(r1.0, r1.1, r2.0, r2.1) {
                let at = r1.0.lerp(r1.1, t);
                cuts1[i].push((t, at));
                cuts2[j].push((u, at));
            }
        }
    }
    let mut edges = Vec::new();
    for (run, cuts) in grating1.iter().zip(&cuts1) {
        pieces(*run, cuts.clone(), &mut edges);
    }
    for (run, cuts) in grating2.iter().zip(cuts2) {
        pieces(*run, cuts, &mut edges);
    }
    // The diagonal nodes along each run of the first grating, by their fraction.
    let mut nodes1: Vec<Vec<(f64, Point)>> = cuts1;
    for (run, nodes) in grating1.iter().zip(&mut nodes1) {
        nodes.push((0.0, run.0));
        nodes.push((1.0, run.1));
        nodes.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    for run in &grating3 {
        let mut cuts = Vec::new();
        for (r1, nodes) in grating1.iter().zip(&nodes1) {
            let Some((t, u)) = crossing(run.0, run.1, r1.0, r1.1) else {
                continue;
            };
            let mut at = run.0.lerp(run.1, t);
            let k = nodes.partition_point(|n| n.0 < u);
            for n in &nodes[k.saturating_sub(1)..(k + 1).min(nodes.len())] {
                if n.1.distance(at) <= SNAP_MM {
                    at = n.1;
                    break;
                }
            }
            cuts.push((t, at));
        }
        pieces(*run, cuts, &mut edges);
    }
    Some((endpoints, edges))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::polygon::Polygon;

    #[test]
    fn the_travel_edges_meet_at_shared_nodes_inside_a_square() {
        let square = Polygon {
            exterior: vec![
                Point::new(0.0, 0.0),
                Point::new(20.0, 0.0),
                Point::new(20.0, 20.0),
                Point::new(0.0, 20.0),
            ],
            holes: Vec::new(),
        };
        let shape = Shape::new(&square);
        let (ends, edges) = build_travel_edges(&shape, 0.0).unwrap();
        assert_ne!(ends.len(), 0);
        assert!(edges.len() > 100);
        // Every inner end of an edge is the end of at least two edges (the pieces share it).
        let count = |p: Point| edges.iter().filter(|e| e.0 == p || e.1 == p).count();
        for e in &edges {
            for p in [e.0, e.1] {
                let inner = p.x > 0.01 && p.x < 19.99 && p.y > 0.01 && p.y < 19.99;
                if inner {
                    assert!(count(p) >= 2, "{p:?}");
                }
            }
        }
    }
}
