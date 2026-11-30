//! The In wall hinge's outlines spliced into finished contours: the cheek wall's ear round the
//! axis, the lid's pins on its corner cut-outs (ADR 0106 Amendment 3 decisions 3 and 5).
//!
//! A cheek wall is drawn from outside with its top edge at `y = 0` (screen `y` is `-z` of the
//! pivot's section plane); the lid with its front edge at the left, as `Pivot::lid`.

use curvyo_document_core::Point;

use super::pivot::{Pivot, RUNNING_GAP, circle};
use crate::contour::{Contour, Seg};
use crate::outline::polar;
use crate::plate::{Corner, Edge, Plate};

/// Two points closer than this (mm) are one.
const SAME: f64 = 1e-9;

fn near(a: Point, b: Point) -> bool {
    libm::hypot(a.x - b.x, a.y - b.y) <= SAME
}

/// The walk from `from` along the tangent onto the circle of `centre` and `radius`, clockwise on
/// screen round it, and along the other tangent to `to`: the outline of the convex hull of the
/// circle and the two points between them.
fn round(centre: Point, radius: f64, from: Point, to: Point) -> Contour {
    // The tangent touch from a point: the angle towards it, turned by the half angle of the cone.
    let touch = |point: Point, turn: f64| {
        let (dx, dy) = (point.x - centre.x, point.y - centre.y);
        // invariant: both points lie outside the circle (they are R_o from the corner, the axis
        // behind and above it), so the ratio is inside -1..1.
        let half = libm::acos((radius / libm::hypot(dx, dy)).clamp(-1.0, 1.0));
        libm::atan2(dy, dx) + turn * half
    };
    let tau = std::f64::consts::TAU;
    let start = touch(from, 1.0);
    let mut end = touch(to, -1.0);
    while end <= start {
        end += tau;
    }
    while end - start > tau {
        end -= tau;
    }
    let mut contour = Contour::new();
    contour.line_to(from, polar(centre, radius, start));
    contour.arc(centre, radius, start, end - start);
    contour.line_to(polar(centre, radius, end), to);
    contour
}

/// `contour` with its corner `corner` between two lines replaced by `with`: the line into the
/// corner ends where `with` starts, the line out of it starts where `with` ends.
fn splice(contour: &Contour, corner: Point, with: &Contour) -> Contour {
    let segs = &contour.segs;
    let n = segs.len();
    let into = (0..n).find(|&i| {
        matches!(segs[i], Seg::Line { to, .. } if near(to, corner))
            && matches!(segs[(i + 1) % n], Seg::Line { from, .. } if near(from, corner))
    });
    // The plates are built with this corner between two straight runs (an open or notched
    // corner of plain or finger edges that keep clear of it); the tests pin each splice.
    debug_assert!(
        into.is_some(),
        "the corner {corner:?} lies between two lines"
    );
    let Some(into) = into else {
        return contour.clone();
    };
    let out = (into + 1) % n;
    let (first, last) = (with.segs[0].start(), with.segs[with.segs.len() - 1].end());
    let mut spliced = Contour::new();
    for (index, seg) in segs.iter().enumerate() {
        if index == into {
            spliced.line_to(seg.start(), first);
            spliced.segs.extend(with.segs.iter().copied());
        } else if index == out {
            spliced.line_to(last, seg.end());
        } else {
            spliced.push(*seg);
        }
    }
    spliced
}

/// The cheek wall `plate` with its ear at the hinge end, the end at the right when
/// `back_at_right`, and the axle hole: the outline and the hole.
pub(crate) fn cheek(plate: &Plate, pivot: &Pivot, back_at_right: bool) -> Vec<Contour> {
    let (t, radius, length) = (pivot.thickness, pivot.outer, plate.width);
    let (corner, centre, from, to) = if back_at_right {
        (
            Point::new(length, 0.0),
            Point::new(length + pivot.behind, -t / 2.0),
            Point::new(length - radius, 0.0),
            Point::new(length, radius),
        )
    } else {
        (
            Point::new(0.0, 0.0),
            Point::new(-pivot.behind, -t / 2.0),
            Point::new(0.0, radius),
            Point::new(radius, 0.0),
        )
    };
    let ear = round(centre, radius, from, to);
    vec![
        splice(&plate.contour(), corner, &ear),
        circle(centre, pivot.hole).reversed(),
    ]
}

/// How far the lid's back corners are cut out along its long edges: from its back edge to the
/// ear's outer radius and a running gap in front of the hinge wall's outer face.
pub(crate) fn cut_out_length(pivot: &Pivot) -> f64 {
    pivot.behind + pivot.tail + pivot.outer + RUNNING_GAP
}

/// The In wall lid before its pins: the Pin lid with plain long edges and its two back corners
/// cut out a thickness deep, so its back part turns between the ears.
pub(crate) fn lid_plate(pivot: &Pivot, outer_width: f64, outer_depth: f64) -> Plate {
    let mut plate = pivot.lid(outer_width, outer_depth);
    plate.edges = [Edge::Plain, Edge::Plain, Edge::Plain, Edge::Plain];
    plate.corners = [Corner::Open, Corner::Notched, Corner::Notched, Corner::Open];
    plate.depths = [pivot.thickness, cut_out_length(pivot), pivot.thickness, 0.0];
    plate
}

/// The lid of `plate` (`lid_plate`, with its catch) with a pin on each cut-out's edge over the
/// axis, standing out a thickness and the running gap: flush with the cheek wall's outer face.
pub(crate) fn lid(plate: &Plate, pivot: &Pivot, outer_depth: f64) -> Contour {
    let (t, q) = (pivot.thickness, RUNNING_GAP);
    let (length, height) = (plate.width, plate.height);
    let axis = outer_depth + pivot.behind;
    let (a, b) = (axis - pivot.front_reach(), axis + pivot.back_reach());
    let cut = length - cut_out_length(pivot);
    let walk = |points: &[(f64, f64)]| {
        let mut contour = Contour::new();
        for pair in points.windows(2) {
            contour.line_to(
                Point::new(pair[0].0, pair[0].1),
                Point::new(pair[1].0, pair[1].1),
            );
        }
        contour
    };
    let top = walk(&[(a, t), (a, -q), (b, -q), (b, t), (length, t)]);
    let bottom = walk(&[
        (b, height - t),
        (b, height + q),
        (a, height + q),
        (a, height - t),
        (cut, height - t),
    ]);
    let contour = splice(&plate.contour(), Point::new(length, t), &top);
    splice(&contour, Point::new(cut, height - t), &bottom)
}
