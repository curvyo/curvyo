//! The overlay marks of a hinge box: a number badge on every part and the glue hatch where the
//! pivot is glued (ADR 0106 Amendment 4, spec `0167` criteria 49 and 50). Marks are drawn over
//! the box, never cut, exported or in the job.

use curvyo_document_core::{Length, Point, Vec2};
use curvyo_extension_core::{ClosedPath, Mark, Marks};

use super::pivot::RUNNING_GAP;
use super::{Hinge, Sizes, band};
use crate::part_layout::Placed;

/// The path's points, each cubic sampled at four places, for the inside tests.
pub(super) fn flat(path: &ClosedPath) -> Vec<Point> {
    let mut points = vec![path.start];
    let mut from = path.start;
    for cubic in &path.segments {
        for k in 1..=4 {
            let t = f64::from(k) / 4.0;
            let u = 1.0 - t;
            let at = |f: fn(Point) -> f64| {
                u * u * u * f(from)
                    + 3.0 * u * u * t * f(cubic.c1)
                    + 3.0 * u * t * t * f(cubic.c2)
                    + t * t * t * f(cubic.to)
            };
            points.push(Point::new(at(|p| p.x), at(|p| p.y)));
        }
        from = cubic.to;
    }
    points
}

/// Whether `at` lies in the material of `paths` (the outline first, then its holes), even-odd.
pub(super) fn in_material(paths: &[Vec<Point>], at: Point) -> bool {
    let mut inside = false;
    for ring in paths {
        for (index, a) in ring.iter().enumerate() {
            let b = ring[(index + 1) % ring.len()];
            if (a.y > at.y) != (b.y > at.y) && at.x < a.x + (at.y - a.y) / (b.y - a.y) * (b.x - a.x)
            {
                inside = !inside;
            }
        }
    }
    inside
}

/// How far `at` lies from the nearest contour edge.
fn clearance(paths: &[Vec<Point>], at: Point) -> f64 {
    let mut least = f64::MAX;
    for ring in paths {
        for (index, a) in ring.iter().enumerate() {
            let b = ring[(index + 1) % ring.len()];
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let length2 = dx * dx + dy * dy;
            let k = if length2 < 1e-18 {
                0.0
            } else {
                (((at.x - a.x) * dx + (at.y - a.y) * dy) / length2).clamp(0.0, 1.0)
            };
            least = least.min(libm::hypot(at.x - a.x - k * dx, at.y - a.y - k * dy));
        }
    }
    least
}

/// The bounding box `(min x, min y, max x, max y)` of the outline.
pub(super) fn bounds(ring: &[Point]) -> (f64, f64, f64, f64) {
    ring.iter()
        .fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |b, p| {
            (b.0.min(p.x), b.1.min(p.y), b.2.max(p.x), b.3.max(p.y))
        })
}

/// The grid over a part's box searched for a badge point.
const GRID: u32 = 15;

/// Where a part's badge goes: the middle of its bounding box when that is material, else the
/// point of a grid over it that is material with the most room round it.
fn badge_point(paths: &[Vec<Point>]) -> Point {
    let (x0, y0, x1, y1) = bounds(&paths[0]);
    let middle = Point::new(f64::midpoint(x0, x1), f64::midpoint(y0, y1));
    if in_material(paths, middle) {
        return middle;
    }
    let mut best = (middle, -1.0);
    for i in 0..=GRID {
        for j in 0..=GRID {
            let at = Point::new(
                x0 + (x1 - x0) * f64::from(i) / f64::from(GRID),
                y0 + (y1 - y0) * f64::from(j) / f64::from(GRID),
            );
            if in_material(paths, at) {
                let room = clearance(paths, at);
                if room > best.1 {
                    best = (at, room);
                }
            }
        }
    }
    best.0
}

fn shifted(points: &[(f64, f64)], offset: (f64, f64)) -> Mark {
    Mark::Glue {
        outline: points
            .iter()
            .map(|&(x, y)| Point::new(x + offset.0, y + offset.1))
            .collect(),
    }
}

/// The outermost thickness of each pin of the lid, where a disc is glued on: the lid's two long
/// edges, `end` the pin's end measured from the lid's edge outward (negative `y` at the top).
fn pin_glue(s: &Sizes, offset: (f64, f64), out: &mut Vec<Mark>) {
    let (t, pivot) = (s.thickness, s.pivot());
    let (a, b) = pivot.pin_span(s.outer_depth());
    let height = s.outer_width() - 2.0 * RUNNING_GAP;
    let end = if s.hinge == Hinge::Wall {
        -RUNNING_GAP
    } else {
        -(t + RUNNING_GAP)
    };
    for (near, far) in [(end, end + t), (height - end - t, height - end)] {
        out.push(shifted(&[(a, near), (b, near), (b, far), (a, far)], offset));
    }
}

/// The bearing's lobe on each side wall's outer face (Pin only).
fn bearing_glue(s: &Sizes, placed: &[Placed], out: &mut Vec<Mark>) {
    let depth = s.outer_depth();
    let area = s.pivot().glue_area(s.height + s.thickness, depth);
    for wall in placed.iter().filter(|p| matches!(p.role, "left" | "right")) {
        // The left wall is drawn with the back at its right end.
        let mirrored = wall.role == "left";
        let points: Vec<(f64, f64)> = area
            .iter()
            .map(|p| (if mirrored { depth - p.x } else { p.x }, p.y))
            .collect();
        out.push(shifted(&points, wall.offset));
    }
}

/// The marks of the placed `parts`: badges numbered by their place in the layout, and the glue
/// hatch of the hinge.
pub(super) fn marks(s: &Sizes, placed: &[Placed]) -> Marks {
    let mut on_parts = Vec::new();
    for (index, part) in placed.iter().enumerate() {
        let paths: Vec<Vec<Point>> = part.part.paths.iter().map(flat).collect();
        let (x0, y0, x1, y1) = bounds(&paths[0]);
        let (at, side) = if part.role == "lid" && s.hinge == Hinge::Band {
            // The free leaf, the part of the lid in front of the band.
            let free = band::leaves(s, s.radius.unwrap_or(0.0), s.outer_depth()).free;
            (
                Point::new(
                    part.offset.0 + free / 2.0,
                    part.offset.1 + s.outer_width() / 2.0,
                ),
                free.min(s.outer_width()),
            )
        } else {
            (badge_point(&paths), (x1 - x0).min(y1 - y0))
        };
        on_parts.push(Mark::Piece {
            number: u32::try_from(index + 1).unwrap_or(u32::MAX),
            at,
            inward: Vec2::ZERO,
            length: Length::from_mm(side),
        });
    }
    match s.hinge {
        Hinge::Band => {}
        Hinge::Pin | Hinge::Wall => {
            if let Some(lid) = placed.iter().find(|p| p.role == "lid") {
                pin_glue(s, lid.offset, &mut on_parts);
            }
            if s.hinge == Hinge::Pin {
                bearing_glue(s, placed, &mut on_parts);
            }
        }
    }
    Marks {
        footprint: Vec2::ZERO,
        on_footprint: Vec::new(),
        on_parts,
    }
}
