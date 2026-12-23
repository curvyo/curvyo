//! The head ring and the target rings: constant-size screen markers drawn at a document point.

use curvyo_document_core::{Point, ViewTransform};

use crate::glyphs::{DrawList, circle, ring};
use crate::theme::{ACCENT, OP_INK, SELECTION_CASING};

/// The head of the play bar and of a running frame: a ring with its casing and a dot, constant
/// in screen size (`specs/0029` UX notes 5, `specs/0118` W33).
#[must_use]
pub fn head_ring(at: Point, view: ViewTransform) -> DrawList {
    let px = 1.0 / view.scale();
    let mut list = ring(at, 20.0 * px, 4.0 * px, SELECTION_CASING);
    list.extend(ring(at, 16.0 * px, 2.0 * px, OP_INK));
    list.extend(circle(at, 2.0 * px, OP_INK));
    list
}

/// The target of a go to point: the head ring without its dot, constant in screen size
/// (`specs/0118` W59), so the head's dot sits in it on arrival.
#[must_use]
pub fn target_ring(at: Point, view: ViewTransform) -> DrawList {
    target_ring_in(at, view, false)
}

/// The target ring, in the accent while `hot`: the Continue job's entry ring under the pointer or
/// held by a drag (`specs/x0k2-continue-job` ux-notes 6, X44, X45).
#[must_use]
pub fn target_ring_in(at: Point, view: ViewTransform, hot: bool) -> DrawList {
    let px = 1.0 / view.scale();
    let mut list = ring(at, 20.0 * px, 4.0 * px, SELECTION_CASING);
    list.extend(ring(
        at,
        16.0 * px,
        2.0 * px,
        if hot { ACCENT } else { OP_INK },
    ));
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hot_target_ring_has_the_accent_for_ink_and_the_same_shape() {
        let view = ViewTransform::new(1.0, Point::new(0.0, 0.0));
        let at = Point::new(3.0, 4.0);
        let ink = target_ring(at, view);
        let hot = target_ring_in(at, view, true);
        assert_eq!(ink.triangles.len(), hot.triangles.len());
        assert!(ink.triangles.iter().any(|v| v.color == OP_INK));
        assert!(hot.triangles.iter().all(|v| v.color != OP_INK));
        assert!(hot.triangles.iter().any(|v| v.color == ACCENT));
        assert_eq!(target_ring_in(at, view, false).triangles, ink.triangles);
    }
}
