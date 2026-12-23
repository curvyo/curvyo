//! Tester acceptance cases of `specs/x0k2-continue-job` criterion 23 in the render core (slice 5):
//! the hot entry ring has the same shape as the plain ring and differs only in its colour
//! (`ux-notes.md` section 6, X45), written from the spec before the implementation was read.
#![allow(clippy::unwrap_used, clippy::float_cmp, dead_code, missing_docs)]

use curvyo_document_core::{Point, ViewTransform};
use curvyo_render_core::{target_ring, target_ring_in};

#[test]
fn c23_the_hot_target_ring_has_the_same_shape_and_a_different_colour() {
    let at = Point::new(40.0, 30.0);
    let view = ViewTransform::identity();
    let plain = target_ring_in(at, view, false);
    let hot = target_ring_in(at, view, true);
    assert_eq!(
        plain.triangles.len(),
        hot.triangles.len(),
        "same number of triangles"
    );
    assert_ne!(plain, hot, "the hot ring is drawn in the accent");
    assert_eq!(
        target_ring(at, view),
        plain,
        "the plain variant is the old target ring"
    );
}
