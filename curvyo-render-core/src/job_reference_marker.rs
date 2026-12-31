//! The reference marker of the Continue job's Workpiece step, as a draw list.

use curvyo_document_core::{Point, Vec2, ViewTransform};

use crate::glyphs::{DrawList, push_thick_line, ring};
use crate::theme::{ACCENT, OP_INK, SELECTION_CASING};

/// The reference marker of the Continue job's Workpiece step: a 12 px ring crossed by two 20 px
/// lines with a 4 px gap at the centre, in a 4 px white casing, constant in screen size
/// (`specs/x0k2-continue-job` ux-notes 6, X27). Ink, or the accent while its confirm is the next
/// one. It has no centre dot, so the burned mark under it stays visible, and it is no target
/// ring: it never says "where the head goes".
#[must_use]
pub fn job_reference_marker(at: Point, view: ViewTransform, accent: bool) -> DrawList {
    let px = 1.0 / view.scale();
    let colour = if accent { ACCENT } else { OP_INK };
    let mut list = ring(at, 16.0 * px, 4.0 * px, SELECTION_CASING);
    let arms = [
        Vec2::new(1.0, 0.0),
        Vec2::new(-1.0, 0.0),
        Vec2::new(0.0, 1.0),
        Vec2::new(0.0, -1.0),
    ];
    for arm in arms {
        let from = at.translated(arm.scaled(2.0 * px));
        let to = at.translated(arm.scaled(10.0 * px));
        push_thick_line(&mut list, from, to, 6.0 * px, SELECTION_CASING);
    }
    list.extend(ring(at, 12.0 * px, 2.0 * px, colour));
    for arm in arms {
        let from = at.translated(arm.scaled(2.0 * px));
        let to = at.translated(arm.scaled(10.0 * px));
        push_thick_line(&mut list, from, to, 2.0 * px, colour);
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    fn extent(list: &DrawList) -> f64 {
        list.triangles
            .iter()
            .map(|v| v.position.x.abs().max(v.position.y.abs()))
            .fold(0.0, f64::max)
    }

    #[test]
    fn the_reference_marker_keeps_its_screen_size_and_takes_the_accent_when_next() {
        let at = Point::new(0.0, 0.0);
        let view = |scale| ViewTransform::new(scale, Point::new(0.0, 0.0));
        let one = job_reference_marker(at, view(1.0), false);
        let four = job_reference_marker(at, view(4.0), false);
        // The arms reach 10 px, the casing 3 px beside them: 13 px at scale 1 at most.
        assert!((extent(&one) - 10.0).abs() < 1.5, "{}", extent(&one));
        assert!((extent(&one) / extent(&four) - 4.0).abs() < 1e-6);
        let ink = |list: &DrawList| list.triangles.iter().any(|v| v.color == OP_INK);
        let accent = |list: &DrawList| list.triangles.iter().any(|v| v.color == ACCENT);
        assert!(ink(&one) && !accent(&one));
        let next = job_reference_marker(at, view(1.0), true);
        assert!(accent(&next) && !ink(&next));
        // No centre dot: nothing is drawn inside the 2 px gap's radius.
        assert!(
            one.triangles
                .iter()
                .filter(|v| v.color == OP_INK)
                .all(|v| (libm::hypot(v.position.x, v.position.y)) >= 1.9)
        );
    }
}
