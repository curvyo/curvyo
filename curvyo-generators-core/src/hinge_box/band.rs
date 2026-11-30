//! The Band hinge's lid: one strip from the front edge over the free leaf, the slit band and the
//! back leaf, developed flat, with the fingers into the back wall and the notches of the side
//! walls' tabs (ADR 0106 decision 5, spec `0167` criteria 5 and 6).
//!
//! Strip coordinates: `x` from the lid's front edge (0) to its back edge, `y` across the lid from
//! the left side wall's outer face (0) to the right one's.

use curvyo_document_core::{Length, Point};

use super::walls::side_tab;
use super::{Sizes, catch};
use crate::contour::Contour;
use crate::fingers::is_notched;
use crate::footprint::{Footprint, Shape, Tab};
use crate::slit_bend::SlitPattern;
use crate::wall::{Ends, Joint, Step, Wall};

/// The three lengths of the lid along its depth, on the neutral line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Leaves {
    /// Over the back wall, a margin, the side walls' tab, a margin: 5 t + j.
    pub(crate) back: f64,
    /// The slit band: Opening angle times (radius + t / 2).
    pub(crate) band: f64,
    /// The rest to the front edge.
    pub(crate) free: f64,
}

/// The back leaf of thickness `t` with side tabs `joint` wide.
pub(crate) fn back_leaf(t: f64, joint: f64) -> f64 {
    5.0 * t + joint
}

/// The leaves of a lid `depth` long (the outer depth).
pub(crate) fn leaves(s: &Sizes, radius: f64, depth: f64) -> Leaves {
    let back = back_leaf(s.thickness, s.joint);
    let band = s.angle * (radius + s.thickness / 2.0);
    Leaves {
        back,
        band,
        free: depth - back - band,
    }
}

/// The footprint of the lid: free leaf, the bend of the band, back leaf.
fn footprint(s: &Sizes, radius: f64, leaves: Leaves) -> Footprint {
    let q = std::f64::consts::FRAC_PI_2;
    let centre = Point::new(leaves.free, radius);
    let end = s.angle - q;
    let start = Point::new(
        centre.x + radius * libm::cos(end),
        centre.y + radius * libm::sin(end),
    );
    let direction = (libm::cos(s.angle), libm::sin(s.angle));
    let shapes = [
        Shape::Straight {
            from: Point::new(0.0, 0.0),
            to: Point::new(leaves.free, 0.0),
        },
        Shape::Bend {
            centre,
            radius,
            from: -q,
            sweep: s.angle,
        },
        Shape::Straight {
            from: start,
            to: Point::new(
                start.x + direction.0 * leaves.back,
                start.y + direction.1 * leaves.back,
            ),
        },
    ];
    Footprint::from_shapes(&shapes, s.thickness, 2.0 * s.thickness)
}

/// The steps of the lid's back edge, across it: the lid owns the corner cubes over the side
/// walls and the even pieces of the back wall's top; the odd pieces are cut back by a thickness
/// and widened by a quarter of the clearance on each side.
fn back_steps(s: &Sizes, length: f64) -> Vec<Step> {
    let t = s.thickness;
    let width = s.outer_width();
    let split = &s.finger.0;
    let widen = s.clearance / 4.0;
    let (cut, full) = (length - t, length);
    let step = s.width / f64::from(split.segments);
    let mut pieces: Vec<(f64, f64)> = Vec::new();
    let mut at = t;
    for index in 0..split.segments {
        let (a, b) = match split.widths.get(index as usize) {
            Some(piece) => {
                let start = at;
                at += piece;
                (start, at)
            }
            None => (t + step * f64::from(index), t + step * f64::from(index + 1)),
        };
        pieces.push((a, b));
    }
    let mut spans = vec![(0.0, t, full)];
    for (index, &(a, b)) in pieces.iter().enumerate() {
        let notched = is_notched(u32::try_from(index).unwrap_or(0), true);
        if notched {
            spans.push((a - widen, b + widen, cut));
        } else {
            let a = if index > 0 { a + widen } else { a };
            let b = if index + 1 < pieces.len() {
                b - widen
            } else {
                b
            };
            spans.push((a, b, full));
        }
    }
    spans.push((width - t, width, full));
    let mut steps: Vec<Step> = Vec::new();
    for (y0, y1, x) in spans {
        match steps.last_mut() {
            Some(last) if (last.x - x).abs() < 1e-12 => last.y1 = y1,
            _ => steps.push(Step { y0, y1, x }),
        }
    }
    steps
}

/// The steps of the lid's front edge, across it: flush with the catch wall's outer face, cut back
/// round the cheeks while the catch is on.
fn front_steps(s: &Sizes) -> Vec<Step> {
    let width = s.outer_width();
    if !s.catch {
        return vec![Step {
            y0: 0.0,
            y1: width,
            x: 0.0,
        }];
    }
    let depth = catch::notch_depth(s.thickness);
    let mut steps = Vec::new();
    let mut at = 0.0;
    for (a, b) in catch::notches(s.thickness, width, s.catch_inset) {
        steps.push(Step {
            y0: at,
            y1: a,
            x: 0.0,
        });
        steps.push(Step {
            y0: a,
            y1: b,
            x: depth,
        });
        at = b;
    }
    steps.push(Step {
        y0: at,
        y1: width,
        x: 0.0,
    });
    steps
}

/// The lid's contours, outline first; `draft` gives only the plain rectangle.
pub(crate) fn lid(s: &Sizes, radius: f64, pattern: SlitPattern, draft: bool) -> Vec<Contour> {
    let depth = s.outer_depth();
    let leaves = leaves(s, radius, depth);
    let footprint = footprint(s, radius, leaves);
    let length = footprint.total();
    let (a, b) = side_tab(s);
    let along = length - f64::midpoint(a, b);
    let tabs = [Tab {
        s: along,
        centre: Point::new(along, 0.0),
        along: (1.0, 0.0),
    }];
    let joint = |from_top| Joint {
        thickness: Length::from_mm(s.thickness),
        half_width: Length::from_mm((b - a) / 2.0 + s.clearance / 4.0),
        inset: Length::from_mm(0.0),
        from_top,
    };
    let wall = Wall {
        footprint: &footprint,
        height: Length::from_mm(s.outer_width()),
        pattern,
        slits_everywhere: false,
        joints: vec![joint(true), joint(false)],
        draft,
        ends: (!draft).then(|| Ends {
            start: front_steps(s),
            end: back_steps(s, length),
            lead: 0.0,
            trail: 0.0,
        }),
        local_spacing: None,
        runs: false,
        seam_margin: 0.0,
    };
    wall.contours(&tabs)
}
