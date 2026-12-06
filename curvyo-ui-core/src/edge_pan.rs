//! How far the view pans in one frame while a drag holds the pointer at or past the canvas edge.

/// The band along each canvas edge, in CSS pixels, in which a drag starts to pan the view
/// (`specs/0004-canvas-navigation-and-selection` criterion 20a, a Proposal).
pub const EDGE_PAN_BAND_PX: f64 = 24.0;

/// The pan speed, in CSS pixels per 60 Hz frame, reached when the pointer is a full band outside
/// the canvas edge or further (a Proposal).
pub const EDGE_PAN_MAX_PX_PER_FRAME: f64 = 20.0;

/// The most 60 Hz frames one tick may account for, so a stalled tab does not jump the view.
pub const EDGE_PAN_MAX_FRAMES: f64 = 3.0;

/// One axis: the signed pan in pixels for a pointer at `position` on an axis of `length`.
/// Zero at the inner edge of the band, growing linearly to the maximum a band outside the edge.
fn axis_pan(position: f64, length: f64, frames: f64) -> f64 {
    let speed = |depth: f64| {
        EDGE_PAN_MAX_PX_PER_FRAME * (depth / (2.0 * EDGE_PAN_BAND_PX)).clamp(0.0, 1.0) * frames
    };
    if position < EDGE_PAN_BAND_PX {
        -speed(EDGE_PAN_BAND_PX - position)
    } else if position > length - EDGE_PAN_BAND_PX {
        speed(position - (length - EDGE_PAN_BAND_PX))
    } else {
        0.0
    }
}

/// The screen-pixel delta to pan the view by for a pointer at canvas pixel `pointer` on a canvas
/// of `canvas` `(width, height)`, over `frames` 60 Hz frames (the caller measures the time; 1.0 is
/// one frame, clamped to [`EDGE_PAN_MAX_FRAMES`]). Positive x or y shows more to the right or
/// below, the sign of `Viewport::pan_by_screen_delta`. `(0.0, 0.0)` inside the band's inner edge,
/// for a canvas not yet sized, or for a non-finite input.
#[must_use]
pub fn edge_pan_delta(pointer: (f64, f64), canvas: (f64, f64), frames: f64) -> (f64, f64) {
    let all = [pointer.0, pointer.1, canvas.0, canvas.1, frames];
    if all.iter().any(|v| !v.is_finite()) || canvas.0 <= 0.0 || canvas.1 <= 0.0 {
        return (0.0, 0.0);
    }
    let frames = frames.clamp(0.0, EDGE_PAN_MAX_FRAMES);
    (
        axis_pan(pointer.0, canvas.0, frames),
        axis_pan(pointer.1, canvas.1, frames),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const CANVAS: (f64, f64) = (800.0, 600.0);

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn inside_the_band_nothing_pans() {
        assert_eq!(edge_pan_delta((400.0, 300.0), CANVAS, 1.0), (0.0, 0.0));
        assert_eq!(edge_pan_delta((24.0, 576.0), CANVAS, 1.0), (0.0, 0.0));
    }

    #[test]
    fn speed_grows_from_zero_at_the_band_edge_to_the_maximum_a_band_outside() {
        let (dx, _) = edge_pan_delta((12.0, 300.0), CANVAS, 1.0);
        assert!(
            near(dx, -5.0),
            "half way into the band is a quarter of the maximum: {dx}"
        );
        let (dx, _) = edge_pan_delta((0.0, 300.0), CANVAS, 1.0);
        assert!(near(dx, -10.0), "on the edge: {dx}");
        let (dx, _) = edge_pan_delta((-24.0, 300.0), CANVAS, 1.0);
        assert!(near(dx, -20.0), "a band outside: {dx}");
        let (dx, _) = edge_pan_delta((-500.0, 300.0), CANVAS, 1.0);
        assert!(near(dx, -20.0), "clamped: {dx}");
    }

    #[test]
    fn every_edge_pans_towards_it_and_corners_pan_both_axes() {
        let (dx, dy) = edge_pan_delta((824.0, 624.0), CANVAS, 1.0);
        assert!(near(dx, 20.0) && near(dy, 20.0));
        let (dx, dy) = edge_pan_delta((400.0, -24.0), CANVAS, 1.0);
        assert!(near(dx, 0.0) && near(dy, -20.0));
    }

    #[test]
    fn the_step_scales_with_the_frames_and_is_clamped() {
        let (dx, _) = edge_pan_delta((824.0, 300.0), CANVAS, 0.5);
        assert!(near(dx, 10.0));
        let (dx, _) = edge_pan_delta((824.0, 300.0), CANVAS, 100.0);
        assert!(near(dx, 60.0));
        assert_eq!(edge_pan_delta((824.0, 300.0), CANVAS, 0.0), (0.0, 0.0));
    }

    #[test]
    fn an_unsized_canvas_or_bad_input_pans_nothing() {
        assert_eq!(edge_pan_delta((0.0, 0.0), (0.0, 0.0), 1.0), (0.0, 0.0));
        assert_eq!(edge_pan_delta((f64::NAN, 0.0), CANVAS, 1.0), (0.0, 0.0));
    }
}
