//! The smallest pan that brings a screen point inside the canvas (`specs/0172-node-edit-overhaul`
//! criterion 83, ADR note N12); never a zoom.

/// How far inside the canvas edge a revealed point lands, screen pixels.
pub const REVEAL_MARGIN_PX: f64 = 24.0;

/// The delta for `Viewport::pan_by_screen_delta` that puts the screen point `(x, y)` at least
/// `margin` pixels inside a canvas of `size` (width, height): zero when it is already inside,
/// otherwise the smallest delta on each axis. A canvas smaller than two margins centres the
/// point.
#[must_use]
pub fn reveal_pan(point: (f64, f64), size: (f64, f64), margin: f64) -> (f64, f64) {
    (
        reveal_axis(point.0, size.0, margin),
        reveal_axis(point.1, size.1, margin),
    )
}

fn reveal_axis(position: f64, extent: f64, margin: f64) -> f64 {
    if extent <= 2.0 * margin {
        return position - extent / 2.0;
    }
    if position < margin {
        position - margin
    } else if position > extent - margin {
        position - (extent - margin)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (f64, f64) = (800.0, 600.0);

    /// Criterion 83: nothing moves for a point inside, the smallest delta lands 24 px inside
    /// at each edge and in a corner.
    #[test]
    fn zero_inside_and_the_smallest_delta_outside() {
        assert_eq!(reveal_pan((400.0, 300.0), SIZE, 24.0), (0.0, 0.0));
        assert_eq!(reveal_pan((24.0, 24.0), SIZE, 24.0), (0.0, 0.0));
        assert_eq!(reveal_pan((-100.0, 300.0), SIZE, 24.0), (-124.0, 0.0));
        assert_eq!(reveal_pan((900.0, 300.0), SIZE, 24.0), (124.0, 0.0));
        assert_eq!(reveal_pan((400.0, -10.0), SIZE, 24.0), (0.0, -34.0));
        assert_eq!(reveal_pan((400.0, 700.0), SIZE, 24.0), (0.0, 124.0));
        assert_eq!(reveal_pan((10.0, 590.0), SIZE, 24.0), (-14.0, 14.0));
        assert_eq!(reveal_pan((1000.0, -50.0), SIZE, 24.0), (224.0, -74.0));
    }
}
