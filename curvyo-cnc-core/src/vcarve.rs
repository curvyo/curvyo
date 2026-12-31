//! A V-carve of one item (`specs/0161-cnc-output` criteria 52, 53 and 55, `adrs.md` CN18): the
//! V-bit's tip along the carve axis of the item's area at the depth its clearance gives, along
//! the area offset inward by the capped radius where the clearance exceeds it, and whether a
//! middle stays uncut.

use curvyo_document_core::{Length, Point, Tolerance};
use curvyo_geometry_core::{
    CARVE_TOLERANCE_MM, CarveSample, OffsetJoin, Outline, carve_axis, flatten_outline, offset,
};

use crate::profile_toolpath::{
    FLATTEN_TOLERANCE_MM, ItemLoops, ItemOutline, OFFSET_TOLERANCE_MM, oriented, triples,
};
use crate::tools::Tool;
use crate::units::Depth;

/// One point of a carve path: where the tip is and how deep, in mm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CarvePoint {
    /// The tip's position, page mm.
    pub at: Point,
    /// The depth below the top of the material, at least 0.
    pub depth: f64,
}

/// One path of the V-bit's tip.
#[derive(Debug, Clone, PartialEq)]
pub struct CarvePath {
    /// The points; a closed path does not repeat its first.
    pub points: Vec<CarvePoint>,
    /// Whether it is closed.
    pub closed: bool,
}

/// What a V-carve makes of one item.
#[derive(Debug, Clone, PartialEq)]
pub struct VCarve {
    /// The tip's paths: the axis pieces within the cap, then the capped contours.
    pub paths: Vec<CarvePath>,
    /// The capped cutting radius `r_cap` = min(Max depth x tan(A / 2) + Tip / 2, Diameter / 2).
    pub r_cap: f64,
    /// Whether a middle wider than the bit reaches stays uncut (criterion 53).
    pub uncut: bool,
}

/// The capped cutting radius of `tool` at `max_depth` (CN18).
#[must_use]
pub fn capped_radius(tool: &Tool, max_depth: Depth) -> f64 {
    (max_depth.get() * tool.angle.half_tan() + tool.tip.get() / 2.0).min(tool.radius_mm())
}

/// The depth at clearance `c` with `tool`: (c - Tip / 2) / tan(A / 2), at least 0.
fn depth_at(c: f64, tool: &Tool) -> f64 {
    ((c - tool.tip.get() / 2.0) / tool.angle.half_tan()).max(0.0)
}

/// The pieces of the run `samples` (a ring when `closed`) whose clearance is at most `r_cap`,
/// each cut at the crossing (linear in the clearance).
fn within_cap(samples: &[CarveSample], closed: bool, r_cap: f64) -> Vec<(Vec<CarveSample>, bool)> {
    let over = |s: &CarveSample| s.clearance > r_cap;
    let mut run: Vec<CarveSample> = samples.to_vec();
    if closed {
        let Some(start) = run.iter().position(over) else {
            return vec![(run, true)];
        };
        run.rotate_left(start);
        run.push(run[0]);
    }
    let crossing = |a: &CarveSample, b: &CarveSample| {
        let t = (r_cap - a.clearance) / (b.clearance - a.clearance);
        CarveSample {
            point: Point::new(
                a.point.x + (b.point.x - a.point.x) * t,
                a.point.y + (b.point.y - a.point.y) * t,
            ),
            clearance: r_cap,
        }
    };
    let mut out = Vec::new();
    let mut piece: Vec<CarveSample> = Vec::new();
    for (i, s) in run.iter().enumerate() {
        if over(s) {
            if let Some(prev) = i.checked_sub(1).map(|j| &run[j])
                && !over(prev)
            {
                piece.push(crossing(prev, s));
            }
            if piece.len() > 1 {
                out.push((std::mem::take(&mut piece), false));
            }
            piece.clear();
        } else {
            if let Some(prev) = i.checked_sub(1).map(|j| &run[j])
                && over(prev)
            {
                piece.push(crossing(prev, s));
            }
            piece.push(*s);
        }
    }
    if piece.len() > 1 {
        out.push((piece, false));
    }
    out
}

/// The region of `anchors` offset by `distance` mm, flattened, each loop not repeating its start.
fn offset_loops(
    anchors: &[Vec<curvyo_geometry_core::OutlineTriple>],
    distance: f64,
) -> Vec<Vec<Point>> {
    let operand: Vec<Outline<'_>> = anchors.iter().map(|a| Outline::new(a, true)).collect();
    let Ok(result) = offset(
        &operand,
        Length::from_mm(distance),
        OffsetJoin::Round,
        Tolerance::from_mm(OFFSET_TOLERANCE_MM),
    ) else {
        return Vec::new();
    };
    let tolerance = Tolerance::from_mm(FLATTEN_TOLERANCE_MM);
    result
        .into_outlines()
        .iter()
        .map(|o| {
            let mut points = flatten_outline(&triples(o), true, tolerance);
            if points.len() > 1 && points.first() == points.last() {
                points.pop();
            }
            points
        })
        .filter(|p| p.len() > 2)
        .collect()
}

/// The V-carve of `outlines` with the V-bit `tool` down to `max_depth` (criterion 52): an open
/// outline is not milled.
#[must_use]
pub fn vcarve(outlines: &[ItemOutline], tool: &Tool, max_depth: Depth) -> ItemLoops {
    if outlines.iter().any(|o| !o.closed) {
        return ItemLoops::OpenPath;
    }
    let r_cap = capped_radius(tool, max_depth);
    let anchors = oriented(outlines);
    let views: Vec<Outline<'_>> = anchors.iter().map(|a| Outline::new(a, true)).collect();
    let Ok(axis) = carve_axis(&views, CARVE_TOLERANCE_MM) else {
        return ItemLoops::Carve(VCarve {
            paths: Vec::new(),
            r_cap,
            uncut: false,
        });
    };
    let widest = axis
        .edges
        .iter()
        .chain(&axis.rings)
        .flatten()
        .map(|s| s.clearance)
        .fold(0.0, f64::max);
    let cap_depth = depth_at(r_cap, tool);
    let to_path = |(samples, closed): (Vec<CarveSample>, bool)| CarvePath {
        points: samples
            .iter()
            .map(|s| CarvePoint {
                at: s.point,
                depth: depth_at(s.clearance.min(r_cap), tool),
            })
            .collect(),
        closed,
    };
    let mut paths: Vec<CarvePath> = axis
        .edges
        .iter()
        .flat_map(|e| within_cap(e, false, r_cap))
        .chain(axis.rings.iter().flat_map(|r| within_cap(r, true, r_cap)))
        .map(to_path)
        .collect();
    if widest > r_cap + CARVE_TOLERANCE_MM {
        paths.extend(offset_loops(&anchors, -r_cap).into_iter().map(|points| {
            CarvePath {
                points: points
                    .into_iter()
                    .map(|at| CarvePoint {
                        at,
                        depth: cap_depth,
                    })
                    .collect(),
                closed: true,
            }
        }));
    }
    let uncut = widest > 2.0 * r_cap + CARVE_TOLERANCE_MM
        && !offset_loops(&anchors, -2.0 * r_cap).is_empty();
    ItemLoops::Carve(VCarve {
        paths,
        r_cap,
        uncut,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::ToolKind;
    use curvyo_document_core::Vec2;

    fn rect(x: f64, y: f64, w: f64, h: f64) -> ItemOutline {
        ItemOutline {
            anchors: [(x, y), (x + w, y), (x + w, y + h), (x, y + h)]
                .iter()
                .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
                .collect(),
            closed: true,
        }
    }

    fn bit() -> Tool {
        Tool::new_of(ToolKind::VBit, "v")
    }

    #[test]
    fn c52_a_rectangle_carves_half_its_width_deep_in_the_middle_and_zero_at_the_corners() {
        let ItemLoops::Carve(carve) = vcarve(
            &[rect(0.0, 0.0, 100.0, 10.0)],
            &bit(),
            Depth::new(10.0).unwrap(),
        ) else {
            panic!("a carve")
        };
        assert!(!carve.uncut);
        let points: Vec<&CarvePoint> = carve.paths.iter().flat_map(|p| &p.points).collect();
        for p in points.iter().filter(|p| (10.0..=90.0).contains(&p.at.x)) {
            assert!((p.depth - 5.0).abs() <= 0.15, "{p:?}");
        }
        for c in [(0.0, 0.0), (100.0, 0.0), (100.0, 10.0), (0.0, 10.0)] {
            let near = points
                .iter()
                .min_by(|a, b| {
                    let d = |p: &&&CarvePoint| libm::hypot(p.at.x - c.0, p.at.y - c.1);
                    d(a).total_cmp(&d(b))
                })
                .unwrap();
            assert!(near.depth <= 0.05, "corner {c:?}: {near:?}");
        }
    }

    #[test]
    fn c53_a_strip_wider_than_the_bit_reaches_leaves_its_middle_and_runs_the_capped_contour() {
        let ItemLoops::Carve(carve) = vcarve(
            &[rect(0.0, 0.0, 120.0, 30.0)],
            &bit(),
            Depth::new(5.0).unwrap(),
        ) else {
            panic!("a carve")
        };
        assert!((carve.r_cap - 5.0).abs() < 1e-9);
        assert!(carve.uncut);
        let deepest = carve
            .paths
            .iter()
            .flat_map(|p| &p.points)
            .map(|p| p.depth)
            .fold(0.0, f64::max);
        assert!((deepest - 5.0).abs() < 1e-9);
        // The capped contour runs 5 mm inside the edge, on the middle's long sides at y 5 and 25.
        let contour = carve.paths.iter().find(|p| p.closed).unwrap();
        assert!(contour.points.iter().all(|p| (p.depth - 5.0).abs() < 1e-9));
        assert!(contour.points.iter().any(|p| (p.at.y - 5.0).abs() < 0.01));
        assert!(contour.points.iter().any(|p| (p.at.y - 25.0).abs() < 0.01));
    }
}
