//! The Pin hinge as geometry: the pivot axis and the tail that stops the opening lid, derived from
//! the thickness and the Opening angle, and the parts it is made of (ADR 0106 decision 4).
//!
//! Section plane: `y` from the back wall's outer face toward the front, `z` up from the walls'
//! top edge. Millimetres; angles in radians.

use curvyo_document_core::Point;

use crate::contour::Contour;
use crate::plate::{Corner, Edge, Plate};

/// The running gap of the disc in its hole and of the lid between the bearings (**Proposal**, a
/// constant, not a row).
pub(crate) const RUNNING_GAP: f64 = 0.2;

/// The least axle hole diameter: the disc (radius 1.5 t, room for the slot round the pin) and a
/// running gap on each side.
pub(crate) fn least_hole(t: f64) -> f64 {
    3.0 * t + 2.0 * RUNNING_GAP
}

/// The pivot of one hinge box: every measure of the Pin hinge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Pivot {
    pub(crate) thickness: f64,
    /// The Opening angle.
    pub(crate) angle: f64,
    /// How far the axis lies behind the back wall's outer face.
    pub(crate) behind: f64,
    /// The tail of the lid behind the axis.
    pub(crate) tail: f64,
    pub(crate) disc: f64,
    pub(crate) hole: f64,
    /// The outer radius of the bearing round the axis.
    pub(crate) outer: f64,
    /// The pin's width along the lid's edge.
    pub(crate) pin: f64,
}

impl Pivot {
    #[cfg(test)]
    /// The pivot for thickness `t` and Opening angle `angle` (110 to 150 degrees), the axle hole
    /// at its least.
    pub(crate) fn new(t: f64, angle: f64) -> Self {
        Self::with_hole(t, angle, least_hole(t))
    }

    /// The pivot of `hinge` (Pin or In wall).
    pub(crate) fn for_hinge(hinge: super::Hinge, t: f64, angle: f64, hole: f64) -> Self {
        if hinge == super::Hinge::Wall {
            Self::free(t, hole)
        } else {
            Self::with_hole(t, angle, hole)
        }
    }

    /// The In wall pivot (ADR 0106 Amendment 3, Frage 484 A): the pin sits at the very back of the
    /// lid, so the lid has no tail and no stop and opens freely. The axis lies as far behind the
    /// back wall as the lid's back corner needs to swing clear of the wall's top edge, and the
    /// ear's ring is a thickness wide.
    pub(crate) fn free(t: f64, hole: f64) -> Self {
        // The angle only feeds the Pin's stop, which this pivot drops.
        let mut pivot = Self::with_hole(t, 120.0_f64.to_radians(), hole);
        let half = pivot.pin / 2.0;
        pivot.tail = half;
        pivot.behind = half + t / 2.0;
        pivot.outer = pivot.hole + t;
        pivot
    }

    /// The pivot with an axle hole of diameter `hole` (at least `least_hole`): the disc is a
    /// running gap smaller, the ear a ring of 4 t / 3 less a running gap wider.
    pub(crate) fn with_hole(t: f64, angle: f64, hole: f64) -> Self {
        let (sin, cos) = (libm::sin(angle), libm::cos(angle));
        let hole = hole.max(least_hole(t)) / 2.0;
        let disc = hole - RUNNING_GAP;
        // The tail length at which the contact lies exactly t/2 below the wall top.
        let least_tail = t * (1.0 - cos / 2.0) / sin;
        let stop = -cos * least_tail + t / 2.0 * sin;
        let behind = hole.max(stop);
        let tail = (behind - t / 2.0 * sin) / -cos;
        Self {
            thickness: t,
            angle,
            behind,
            tail,
            disc,
            hole,
            outer: hole + 4.0 * t / 3.0 - RUNNING_GAP,
            pin: 4.0 * t / 3.0,
        }
    }

    #[cfg(test)]
    /// How far below the wall top the tail's lower back corner meets the back wall's outer face
    /// when the lid is open at the Opening angle.
    pub(crate) fn contact_depth(&self) -> f64 {
        let t = self.thickness;
        self.tail * libm::sin(self.angle) - t / 2.0 * (1.0 - libm::cos(self.angle))
    }

    #[cfg(test)]
    /// The lid's point `(y, z)` of the closed lid, turned about the axis by `angle`.
    pub(crate) fn turned(&self, (y, z): (f64, f64), angle: f64) -> (f64, f64) {
        let (ay, az) = (-self.behind, self.thickness / 2.0);
        let (dy, dz) = (y - ay, z - az);
        let (sin, cos) = (libm::sin(angle), libm::cos(angle));
        (ay + dy * cos - dz * sin, az + dy * sin + dz * cos)
    }

    /// The lid: a plain plate `width` across (the outer width less a running gap on each side)
    /// and `depth + behind + tail` long, front edge at the left, with a pin on each long edge
    /// over the axis standing out a thickness plus the running gap.
    pub(crate) fn lid(&self, outer_width: f64, outer_depth: f64) -> Plate {
        let t = self.thickness;
        let length = outer_depth + self.behind + self.tail;
        let axis = outer_depth + self.behind;
        let pins = || Edge::Tabs(vec![(axis - self.pin / 2.0, axis + self.pin / 2.0)]);
        let out = t + RUNNING_GAP;
        Plate {
            width: length,
            height: outer_width - 2.0 * RUNNING_GAP,
            corners: [Corner::Open; 4],
            edges: [pins(), Edge::Plain, pins(), Edge::Plain],
            depths: [out, 0.0, out, 0.0],
            clearance: 0.0,
            hollow: None,
        }
    }

    /// The bearing glued onto a side wall of `wall_height` and outer `depth`: the hull of the
    /// circle round the axis and the glue lobe, with the hole, in the section plane drawn with
    /// `y` to the right and `z` up (screen `y` is `-z`).
    pub(crate) fn bearing(&self, wall_height: f64, depth: f64) -> Vec<Contour> {
        let t = self.thickness;
        let below = 16.0 * t / 3.0;
        let lobe = (11.0 * t / 3.0)
            .min(wall_height - below)
            .min(depth / 2.0)
            .max(t / 2.0);
        let axis = Point::new(-self.behind, -t / 2.0);
        vec![
            hull(axis, self.outer, Point::new(lobe, below), lobe),
            circle(axis, self.hole).reversed(),
        ]
    }

    /// The slotted disc: a circle with a centred slot as wide as the pin and as tall as the lid,
    /// each side widened by a quarter of `clearance`.
    pub(crate) fn disc(&self, clearance: f64) -> Vec<Contour> {
        let (x, y) = (
            self.pin / 2.0 + clearance / 4.0,
            self.thickness / 2.0 + clearance / 4.0,
        );
        let mut slot = Contour::new();
        let corners = [
            Point::new(-x, -y),
            Point::new(-x, y),
            Point::new(x, y),
            Point::new(x, -y),
        ];
        for (index, from) in corners.iter().enumerate() {
            slot.line_to(*from, corners[(index + 1) % 4]);
        }
        vec![circle(Point::new(0.0, 0.0), self.disc), slot]
    }
}

/// A full circle walked clockwise on screen.
pub(super) fn circle(centre: Point, radius: f64) -> Contour {
    let mut contour = Contour::new();
    contour.arc(centre, radius, 0.0, std::f64::consts::TAU);
    contour
}

/// The convex hull of two circles, clockwise on screen: the far side of the first, the outer
/// tangent, the far side of the second, the other tangent.
fn hull(c1: Point, r1: f64, c2: Point, r2: f64) -> Contour {
    let (dx, dy) = (c2.x - c1.x, c2.y - c1.y);
    let distance = libm::hypot(dx, dy);
    let towards = libm::atan2(dy, dx);
    // invariant: the circles are apart by more than their difference of radii (the axis lies
    // behind the wall, the lobe in front of it), so the ratio is inside -1..1.
    let half = libm::acos(((r1 - r2) / distance).clamp(-1.0, 1.0));
    let at = |centre: Point, radius: f64, angle: f64| {
        Point::new(
            centre.x + radius * libm::cos(angle),
            centre.y + radius * libm::sin(angle),
        )
    };
    let tau = std::f64::consts::TAU;
    let mut contour = Contour::new();
    contour.arc(c1, r1, towards + half, tau - 2.0 * half);
    contour.line_to(at(c1, r1, towards - half), at(c2, r2, towards - half));
    contour.arc(c2, r2, towards - half, 2.0 * half);
    contour.line_to(at(c2, r2, towards + half), at(c1, r1, towards + half));
    contour
}
