//! The cubic that replaces a run of deleted nodes (`specs/0172-node-edit-overhaul` criterion 86,
//! ADR note N14).
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]
// Segment counts are far below 2^52.
#![allow(clippy::cast_precision_loss)]

use curvyo_document_core::{Point, Vec2};

use crate::node_turn::{arriving_direction, leaving_direction};
use crate::path_reduce::span_fit::{eval, span_fit};
use crate::path_reduce::stretch_deviation;

/// Samples per source segment, as Smart simplify costs a stretch.
const SAMPLES_PER_SEGMENT: usize = 8;

/// The new handles of the two nodes that stay, each relative to its node, and how far the cubic
/// lies from the old stretch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RunRefit {
    /// The first node's new outgoing handle.
    pub handle_out: Vec2,
    /// The last node's new incoming handle.
    pub handle_in: Vec2,
    /// The two-sided deviation of the cubic from the old stretch, millimetres (an upper bound,
    /// the Smart simplify readout's measure).
    pub deviation_mm: f64,
}

fn k_point(p: Point) -> kurbo::Point {
    kurbo::Point::new(p.x, p.y)
}

fn k_vec(v: Vec2) -> kurbo::Vec2 {
    kurbo::Vec2::new(v.x, v.y)
}

/// The one cubic from the first to the last of `stretch` (anchors with their handles, at least
/// three: the two that stay around the deleted run). It leaves the first node along its own
/// outgoing handle and arrives along the last node's own incoming handle (a zero handle takes the
/// chord to the neighbour), so the segments beyond the two nodes are untouched. `None` when the
/// stretch has fewer than three nodes.
#[must_use]
pub fn refit_run(stretch: &[(Point, Vec2, Vec2)]) -> Option<RunRefit> {
    let (&first, &last) = (stretch.first()?, stretch.last()?);
    if stretch.len() < 3 {
        return None;
    }
    let t_out = leaving_direction(first.0, first.2, stretch[1].0).map(k_vec);
    let t_in = arriving_direction(stretch[stretch.len() - 2].0, last.0, last.1).map(k_vec);
    let mut samples: Vec<kurbo::Point> = Vec::new();
    for pair in stretch.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let control = [
            k_point(a.0),
            k_point(a.0.translated(a.2)),
            k_point(b.0.translated(b.1)),
            k_point(b.0),
        ];
        let straight = a.2 == Vec2::ZERO && b.1 == Vec2::ZERO;
        for j in 0..SAMPLES_PER_SEGMENT {
            let t = j as f64 / SAMPLES_PER_SEGMENT as f64;
            samples.push(if straight {
                kurbo::Point::new(
                    control[0].x + (control[3].x - control[0].x) * t,
                    control[0].y + (control[3].y - control[0].y) * t,
                )
            } else {
                eval(control, t)
            });
        }
    }
    samples.push(k_point(last.0));
    let fit = span_fit(&samples, t_out, t_in);
    let handle_out = Vec2::new(fit.handle_out.x, fit.handle_out.y);
    let handle_in = Vec2::new(fit.handle_in.x, fit.handle_in.y);
    Some(RunRefit {
        handle_out,
        handle_in,
        deviation_mm: stretch_deviation(stretch, handle_out, handle_in),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A node on a circle of radius 50 at `degrees`, handles 4/3 tan(step/4) r along the tangent.
    fn arc_nodes(count: usize, step_degrees: f64) -> Vec<(Point, Vec2, Vec2)> {
        let r = 50.0;
        let k = 4.0 / 3.0 * libm::tan((step_degrees * (core::f64::consts::PI / 180.0)) / 4.0) * r;
        (0..count)
            .map(|i| {
                let a = (step_degrees * i as f64) * (core::f64::consts::PI / 180.0);
                let tangent = Vec2::new(-libm::sin(a), libm::cos(a));
                (
                    Point::new(r * libm::cos(a), r * libm::sin(a)),
                    Vec2::new(-tangent.x * k, -tangent.y * k),
                    Vec2::new(tangent.x * k, tangent.y * k),
                )
            })
            .collect()
    }

    /// AC 86: the apex of a 5-node arc removed, outline within 0.05 mm, and the true distance
    /// of the new cubic from the circle agrees.
    #[test]
    fn the_apex_of_an_arc_is_removed_within_the_tolerance() {
        let nodes = arc_nodes(5, 22.5);
        let refit = refit_run(&nodes[1..4]).unwrap();
        assert!(refit.deviation_mm < 0.05, "{}", refit.deviation_mm);
        let (a, b) = (nodes[1], nodes[3]);
        let control = [
            k_point(a.0),
            k_point(a.0.translated(refit.handle_out)),
            k_point(b.0.translated(refit.handle_in)),
            k_point(b.0),
        ];
        for j in 0..=20 {
            let p = eval(control, f64::from(j) / 20.0);
            assert!((libm::hypot(p.x, p.y) - 50.0).abs() < 0.05);
        }
    }

    /// AC 86: the corner of a square cannot be fitted; the deviation is the true one (large) and
    /// the handles still follow the neighbours' tangents.
    #[test]
    fn a_square_corner_returns_the_true_deviation() {
        let corner = |x, y| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO);
        let stretch = [corner(0.0, 0.0), corner(10.0, 0.0), corner(10.0, 10.0)];
        let refit = refit_run(&stretch).unwrap();
        assert!(refit.deviation_mm > 0.3, "{}", refit.deviation_mm);
        assert!(refit.handle_out.y.abs() < 1e-9 && refit.handle_out.x > 0.0);
        assert!(refit.handle_in.x.abs() < 1e-9 && refit.handle_in.y < 0.0);
    }

    /// Two runs give the same bytes; fewer than three nodes give nothing.
    #[test]
    fn the_result_is_deterministic() {
        let nodes = arc_nodes(5, 22.5);
        assert_eq!(refit_run(&nodes[1..4]), refit_run(&nodes[1..4]));
        assert_eq!(refit_run(&nodes[1..3]), None);
    }
}
