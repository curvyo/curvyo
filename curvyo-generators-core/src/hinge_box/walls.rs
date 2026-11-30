//! The hinge box's body: the Box's bottom and four walls per hinge and the lid seat frame whose
//! tabs enter the side walls' top edges (ADR 0106 decision 3, Amendment 3 decisions 4 and 7).
//!
//! In the hinge frame (Amendment 2 decision 6): `front` is the catch wall, `back` the hinge wall,
//! `left` and `right` the cheek walls. A side wall is drawn from outside, front edge at the left
//! for the left wall and at the right for the right one; `u` is the distance from the back wall's
//! outer face along it.

use curvyo_document_core::{Length, Point};

use super::{Hinge, Sizes, catch};
use crate::boxes::plates::Sizes as BoxSizes;
use crate::fields::seat;
use crate::footprint::{Footprint, Shape, Tab};
use crate::joint_layout::{Joints, Pattern};
use crate::part_layout::Piece;
use crate::plate::{Corner, Edge, Fingers, Plate};
use crate::wall_plates::{opening, tabbed};

/// A ring tab is about this far from the next.
const TAB_PITCH: f64 = 30.0;

/// The Band's side tab: from `u` to `u + width` along the side wall, under the lid's back leaf.
pub(crate) fn side_tab(s: &Sizes) -> (f64, f64) {
    (3.0 * s.thickness, 3.0 * s.thickness + s.joint)
}

/// The ear's outer radius round the axis (In wall).
fn ear(s: &Sizes) -> f64 {
    s.pivot().outer
}

/// The centres of the frame's tabs along each side wall, as `u`: even over the side's inner run,
/// a thickness from each end, on the Band 2 t clear of the side tab, In wall 2 t in front of the
/// ear.
pub(crate) fn ring_tab_centres(s: &Sizes) -> Vec<f64> {
    let t = s.thickness;
    // The tabs are two thicknesses wide whatever the frame's thickness and width.
    let width = 2.0 * t;
    let from = match s.hinge {
        Hinge::Pin => 2.0 * t,
        Hinge::Band => side_tab(s).1 + 2.0 * t,
        Hinge::Wall => ear(s) + 2.0 * t,
    };
    let to = s.depth + t;
    let length = to - from;
    if length < width {
        return Vec::new();
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let fits = (length / (2.0 * width)).floor().max(1.0) as u32;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let count = ((length / TAB_PITCH).round().max(1.0) as u32).min(fits);
    (0..count)
        .map(|k| from + (f64::from(k) + 0.5) / f64::from(count) * length)
        .collect()
}

fn box_sizes(s: &Sizes, wall: f64) -> BoxSizes {
    BoxSizes {
        width: s.outer_width(),
        depth: s.outer_depth(),
        wall,
        thickness: s.thickness,
        clearance: s.clearance,
        finger: s.finger.clone(),
    }
}

/// The top edge of a side wall: the frame's notches and, on the Band, the tab up into the lid.
fn side_top(s: &Sizes, back_at_right: bool) -> Edge {
    let length = s.outer_depth();
    let widen = s.clearance / 4.0;
    let mut runs: Vec<(f64, f64, f64)> = Vec::new();
    if let Some(ring) = s.ring {
        for u in ring_tab_centres(s) {
            runs.push((u - s.thickness - widen, u + s.thickness + widen, ring));
        }
    }
    if s.hinge == Hinge::Band {
        let (a, b) = side_tab(s);
        runs.push((a, b, -s.thickness));
    }
    if runs.is_empty() {
        return Edge::Plain;
    }
    let mut placed: Vec<(f64, f64, f64)> = runs
        .into_iter()
        .map(|(a, b, inset)| {
            if back_at_right {
                (length - b, length - a, inset)
            } else {
                (a, b, inset)
            }
        })
        .collect();
    placed.sort_by(|x, y| x.0.total_cmp(&y.0));
    Edge::Runs(placed)
}

/// The five plates in numbering order: bottom, front, back, left side, right side.
pub(crate) fn plates(s: &Sizes) -> Vec<Plate> {
    let t = s.thickness;
    let body = box_sizes(s, s.height + t);
    let bottom = body.horizontal();
    let mut front = body.wall(body.width, &s.finger.0, true, false);
    front.hollow = s.hollow;
    if s.catch {
        front.edges[0] = Edge::Runs(catch::cheeks(t, body.width, s.catch_inset));
    }
    let mut back = match s.hinge {
        Hinge::Pin | Hinge::Wall => body.wall(body.width, &s.finger.0, true, false),
        Hinge::Band => box_sizes(s, s.height + 2.0 * t).wall(body.width, &s.finger.0, true, true),
    };
    // In wall (ADR 0106 Amendment 3 decision 4): the cheek walls own the hinge-side corner
    // columns from the top down the ear's radius; below it the joints follow their own split.
    let hinge_end = s.hinge_run.as_ref().map(|split| (ear(s), split));
    if let Some((radius, split)) = hinge_end {
        back.corners[0] = Corner::Notched;
        back.corners[1] = Corner::Notched;
        back.depths[0] = radius;
        let run = Edge::Fingered(Fingers::new(radius, s.height, split, true));
        back.edges[1] = run.clone();
        back.edges[3] = run;
    }
    let side = |back_at_right: bool| {
        let mut plate = body.wall(body.depth, &s.finger.1, false, false);
        plate.edges[0] = side_top(s, back_at_right);
        if let Some((radius, split)) = hinge_end {
            let run = Edge::Fingered(Fingers::new(radius, s.height, split, false));
            plate.edges[if back_at_right { 1 } else { 3 }] = run;
        }
        plate
    };
    vec![bottom, front, back, side(true), side(false)]
}

/// The lid seat frame: the inner footprint with tabs on its two side runs only and the opening
/// one ring width in, the Rounded box's ring (`fields/seat.rs`).
pub(crate) fn frame(s: &Sizes, ring: f64) -> Piece {
    let (w, d, wall) = (s.width, s.depth, s.thickness);
    let mm = Length::from_mm;
    let inner = Footprint::rounded_rect(mm(w), mm(d), mm(0.0), mm(wall));
    let centres = ring_tab_centres(s);
    let mut tabs = Vec::new();
    for span in &inner.spans {
        let Shape::Straight { from, to } = span.shape else {
            continue;
        };
        if (from.x - to.x).abs() > 1e-9 || (from.x.abs() - w / 2.0).abs() > 1e-9 {
            continue;
        }
        for u in &centres {
            // The plan's back is y = -d/2; u counts from the back wall's outer face.
            let y = -d / 2.0 + (u - wall);
            let along = (y - from.y) * (to.y - from.y).signum();
            if along > -1e-9 && along < span.length + 1e-9 {
                tabs.push(Tab {
                    s: span.s0 + along,
                    centre: Point::new(from.x, y),
                    along: (0.0, (to.y - from.y).signum()),
                });
            }
        }
    }
    tabs.sort_by(|a, b| a.s.total_cmp(&b.s));
    let joints = Joints {
        pattern: Pattern::Even,
        count: None,
        width: None,
        gap: None,
        spread: 0.0,
    };
    let hole = seat::opening_footprint((w, d, 0.0), (s.ring_width / 2.0, wall));
    // `ring` is the frame's material thickness; its tabs stay two wall thicknesses wide.
    Piece::new(
        vec![
            tabbed(&inner, &tabs, joints.half(wall), wall),
            opening(&hole),
        ],
        ring,
        "ring",
    )
}
