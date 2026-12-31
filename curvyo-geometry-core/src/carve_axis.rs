//! The axis a V-bit carves along (`specs/0161-cnc-output` criterion 52, `adrs.md` CN18, ADR 0063
//! §3 note of 2026-11-29): the medial axis of each filled region with its runs carried into the
//! outline's corners, as edges and rings of points with their clearance.
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

use curvyo_document_core::Point;

use crate::Outline;
use crate::medial_axis::{AxisSample, CentreLineError, Ends, medial_axis, regions};

/// The tolerance a carve axis reaches the corners with: 0.01 mm (CN18).
pub const CARVE_TOLERANCE_MM: f64 = 0.01;

/// One point of a carve axis and its clearance: the distance to the nearest outline, in mm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CarveSample {
    /// The position in mm.
    pub point: Point,
    /// The distance to the outline in mm.
    pub clearance: f64,
}

/// The carve axis of a set of outlines.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CarveAxis {
    /// The runs between junctions and corners, each at least two samples, in a deterministic
    /// order.
    pub edges: Vec<Vec<CarveSample>>,
    /// Closed loops without a junction (a ring's axis), not repeating their first sample.
    pub rings: Vec<Vec<CarveSample>>,
}

fn sample(s: &AxisSample) -> CarveSample {
    CarveSample {
        point: Point::new(s.point.x, s.point.y),
        clearance: s.radius,
    }
}

/// The carve axis of the regions `outlines` fill under the nonzero rule, each run into a corner
/// kept until its disc reaches within `tolerance` mm of the corner.
///
/// # Errors
/// [`CentreLineError`] for a nonfinite or out-of-range coordinate, or a region that does not
/// triangulate.
pub fn carve_axis(outlines: &[Outline<'_>], tolerance: f64) -> Result<CarveAxis, CentreLineError> {
    let mut out = CarveAxis::default();
    for region in regions(outlines)? {
        let axis = medial_axis(&region, Ends::Corners { tolerance })?;
        out.edges.extend(
            axis.edges
                .iter()
                .map(|e| e.samples.iter().map(sample).collect()),
        );
        out.rings
            .extend(axis.rings.iter().map(|r| r.iter().map(sample).collect()));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::OutlineTriple;
    use crate::medial_axis::tests::{arc, corner};

    fn polygon(points: &[(f64, f64)]) -> Vec<OutlineTriple> {
        points.iter().map(|&(x, y)| corner(x, y)).collect()
    }

    fn axis_of(rings: &[Vec<OutlineTriple>]) -> CarveAxis {
        let outlines: Vec<Outline<'_>> = rings.iter().map(|r| Outline::new(r, true)).collect();
        carve_axis(&outlines, CARVE_TOLERANCE_MM).unwrap()
    }

    fn dist(a: Point, b: Point) -> f64 {
        libm::hypot(a.x - b.x, a.y - b.y)
    }

    fn samples(axis: &CarveAxis) -> impl Iterator<Item = &CarveSample> {
        axis.edges.iter().chain(&axis.rings).flatten()
    }

    /// The nearest axis sample to `p` and its distance.
    fn nearest(axis: &CarveAxis, p: Point) -> (f64, CarveSample) {
        samples(axis)
            .map(|s| (dist(s.point, p), *s))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap()
    }

    #[test]
    fn c52_a_rectangle_s_axis_is_half_its_width_in_the_middle_and_reaches_every_corner() {
        let axis = axis_of(&[polygon(&[
            (0.0, 0.0),
            (100.0, 0.0),
            (100.0, 10.0),
            (0.0, 10.0),
        ])]);
        let middle: Vec<&CarveSample> = samples(&axis)
            .filter(|s| (10.0..=90.0).contains(&s.point.x))
            .collect();
        assert!(middle.len() > 10);
        for s in middle {
            assert!((s.clearance - 5.0).abs() <= 0.15, "{s:?}");
            assert!((s.point.y - 5.0).abs() <= 0.15, "{s:?}");
        }
        for c in [(0.0, 0.0), (100.0, 0.0), (100.0, 10.0), (0.0, 10.0)] {
            let (d, s) = nearest(&axis, Point::new(c.0, c.1));
            assert!(d <= 0.05 && s.clearance <= 0.05, "corner {c:?}: {d} {s:?}");
        }
        assert_eq!(axis.rings.len(), 0);
    }

    #[test]
    fn c52_a_ring_s_axis_is_one_circle_between_its_outlines() {
        let c = kurbo::Point::new(50.0, 50.0);
        let mut hole = arc(c, 15.0, 0.0, std::f64::consts::TAU);
        hole.reverse();
        let hole: Vec<OutlineTriple> = hole.into_iter().map(|(p, i, o)| (p, o, i)).collect();
        let axis = axis_of(&[arc(c, 20.0, 0.0, std::f64::consts::TAU), hole]);
        assert_eq!(axis.rings.len(), 1, "{} edges", axis.edges.len());
        assert!(axis.edges.is_empty(), "no spur of the flattening");
        for s in samples(&axis) {
            let r = dist(s.point, Point::new(50.0, 50.0));
            assert!((r - 17.5).abs() <= 0.075, "{s:?}");
            assert!((s.clearance - 2.5).abs() <= 0.075, "{s:?}");
        }
    }

    /// A letter-like outline of 200 nodes about 25 mm high: a wavy ring with a wavy hole.
    pub(crate) fn letter() -> Vec<Vec<OutlineTriple>> {
        let ring = |r: f64, wave: f64, n: usize, reverse: bool| {
            let mut out: Vec<OutlineTriple> = (0..n)
                .map(|k| {
                    #[allow(clippy::cast_precision_loss)]
                    let a = k as f64 * std::f64::consts::TAU / n as f64;
                    let rr = r + wave * libm::sin(5.0 * a) + 0.4 * wave * libm::cos(13.0 * a);
                    corner(12.5 + rr * libm::cos(a), 12.5 + 1.3 * rr * libm::sin(a))
                })
                .collect();
            if reverse {
                out.reverse();
            }
            out
        };
        vec![ring(9.5, 1.2, 140, false), ring(4.0, 0.6, 60, true)]
    }

    /// The release probe of CN21 (criterion 60 b): printed, the budget is asserted on the
    /// editor's V-carve item.
    #[test]
    fn probe_the_carve_axis_of_criterion_52_s_shapes_a_hexagon_and_a_letter() {
        let c = kurbo::Point::new(50.0, 50.0);
        let mut hole = arc(c, 15.0, 0.0, std::f64::consts::TAU);
        hole.reverse();
        let hole: Vec<OutlineTriple> = hole.into_iter().map(|(p, i, o)| (p, o, i)).collect();
        let hexagon: Vec<(f64, f64)> = (0..6)
            .map(|k| {
                let a = f64::from(k) * std::f64::consts::FRAC_PI_3;
                (50.0 + 20.0 * libm::cos(a), 50.0 + 20.0 * libm::sin(a))
            })
            .collect();
        let shapes = [
            (
                "rectangle",
                vec![polygon(&[
                    (0.0, 0.0),
                    (100.0, 0.0),
                    (100.0, 10.0),
                    (0.0, 10.0),
                ])],
            ),
            ("ring", vec![arc(c, 20.0, 0.0, std::f64::consts::TAU), hole]),
            ("hexagon", vec![polygon(&hexagon)]),
            ("letter", letter()),
        ];
        for (name, rings) in shapes {
            let t0 = crate::medial_axis::tests::thread_time_unscaled();
            let axis = axis_of(&rings);
            let took = crate::medial_axis::tests::thread_time_unscaled().saturating_sub(t0);
            eprintln!(
                "carve axis probe {name}: {took:?} (thread CPU), {} edges, {} rings",
                axis.edges.len(),
                axis.rings.len()
            );
        }
    }

    #[test]
    fn a_hexagon_s_axis_reaches_its_obtuse_corners() {
        let corners: Vec<(f64, f64)> = (0..6)
            .map(|k| {
                let a = f64::from(k) * std::f64::consts::FRAC_PI_3;
                (50.0 + 20.0 * libm::cos(a), 50.0 + 20.0 * libm::sin(a))
            })
            .collect();
        let axis = axis_of(&[polygon(&corners)]);
        for &(x, y) in &corners {
            let (d, s) = nearest(&axis, Point::new(x, y));
            assert!(
                d <= 0.1 && s.clearance <= 0.1,
                "corner ({x}, {y}): {d} {s:?}"
            );
        }
        // The ends (edge ends no other edge shares) are the six corners: no stray spur.
        let ends: Vec<Point> = axis
            .edges
            .iter()
            .flat_map(|e| [e[0].point, e[e.len() - 1].point])
            .collect();
        let single = ends
            .iter()
            .filter(|p| ends.iter().filter(|q| dist(**p, **q) < 1e-9).count() == 1)
            .count();
        assert_eq!(single, 6, "{} edges", axis.edges.len());
    }
}
