//! Where one contour is cut by the others and by itself (`specs/0158-pen-display` slice 3
//! criterion 26; ADR 0095 amendment S8): the kernel of `0036` limited to the segment pairs that
//! involve the target.

use crate::curve_intersections::{CutParameter, cuts_focused};
use crate::{Outline, OutlineTriple};

/// The cut parameters of `target` where it crosses, touches or overlaps any of `partners` or
/// itself, sorted along it, as [`crate::cut_parameters`] reports them for it. Partners whose box,
/// grown by the touch distance, misses the target's are left out first.
#[must_use]
pub fn cut_parameters_of(target: &Outline<'_>, partners: &[Outline<'_>]) -> Vec<CutParameter> {
    let reach = crate::outline_touch::TOUCH_DISTANCE_MM;
    let target_box = bounds(target.anchors);
    let near: Vec<Outline<'_>> = partners
        .iter()
        .filter(|p| overlaps(target_box, bounds(p.anchors), reach))
        .copied()
        .collect();
    let mut contours = Vec::with_capacity(near.len() + 1);
    contours.push(*target);
    contours.extend(near);
    cuts_focused(&contours, Some(0)).swap_remove(0)
}

/// The box of a contour's points and control points.
fn bounds(anchors: &[OutlineTriple]) -> (f64, f64, f64, f64) {
    let mut b = (
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
    );
    for &(p, i, o) in anchors {
        for (x, y) in [(p.x, p.y), (p.x + i.x, p.y + i.y), (p.x + o.x, p.y + o.y)] {
            b = (b.0.min(x), b.1.max(x), b.2.min(y), b.3.max(y));
        }
    }
    b
}

fn overlaps(a: (f64, f64, f64, f64), b: (f64, f64, f64, f64), reach: f64) -> bool {
    a.0 - reach <= b.1 && b.0 - reach <= a.1 && a.2 - reach <= b.3 && b.2 - reach <= a.3
}

#[cfg(test)]
mod tests {
    use curvyo_document_core::{Point, Vec2};

    use super::*;

    fn line(a: (f64, f64), b: (f64, f64)) -> Vec<OutlineTriple> {
        vec![
            (Point::new(a.0, a.1), Vec2::ZERO, Vec2::ZERO),
            (Point::new(b.0, b.1), Vec2::ZERO, Vec2::ZERO),
        ]
    }

    #[test]
    fn the_target_is_cut_where_the_full_kernel_cuts_it() {
        let target = line((0.0, 0.0), (100.0, 0.0));
        let others = [
            line((30.0, -10.0), (30.0, 10.0)),
            line((70.0, -10.0), (70.0, 10.0)),
            line((0.0, 50.0), (100.0, 50.0)),
        ];
        let outlines: Vec<Outline<'_>> = std::iter::once(&target)
            .chain(&others)
            .map(|a| Outline::new(a, false))
            .collect();
        let full = crate::cut_parameters(&outlines);
        let focused = cut_parameters_of(&outlines[0], &outlines[1..]);
        assert_eq!(focused, full[0]);
        assert_eq!(focused.len(), 2);
        assert!((focused[0].t - 0.3).abs() < 1e-4 && (focused[1].t - 0.7).abs() < 1e-4);
    }
}
