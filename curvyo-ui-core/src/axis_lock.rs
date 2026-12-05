//! The axis-locked displacement of every drag: the Select move, the segment bend and the Node
//! tool's node and handle drags all limit a displacement to one axis by this one rule.

use curvyo_document_core::Vec2;

/// Two absolute displacements closer than this (millimetres) are equal: an exact tie of the
/// axis choice keeps the previous axis (`0010` criterion 30).
pub(crate) const AXIS_TIE_EPSILON_MM: f64 = 1e-12;

/// One of the document's two axes, the one an axis-locked move runs along
/// (the document's own, never the rotated axes of a rotated object).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    /// The horizontal axis: the offset is `(Dx, 0)`.
    X,
    /// The vertical axis: the offset is `(0, Dy)`.
    Y,
}

/// `displacement` limited to the axis on which it is larger, chosen again on every call (no
/// latch, no hysteresis); an exact tie keeps `last_axis`, x if there was none. The one rule of
/// an axis-locked move, an axis-locked segment bend (`0031` criterion 13) and an axis-locked
/// node or handle drag (`0172` criteria 1 and 4).
pub(crate) fn lock_axis(displacement: Vec2, last_axis: Option<Axis>) -> (Vec2, Axis) {
    let (across_x, across_y) = (displacement.x.abs(), displacement.y.abs());
    let axis = if (across_x - across_y).abs() <= AXIS_TIE_EPSILON_MM {
        last_axis.unwrap_or(Axis::X)
    } else if across_x > across_y {
        Axis::X
    } else {
        Axis::Y
    };
    let locked = match axis {
        Axis::X => Vec2::new(displacement.x, 0.0),
        Axis::Y => Vec2::new(0.0, displacement.y),
    };
    (locked, axis)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_larger_component_wins_and_the_other_is_zeroed() {
        let (v, axis) = lock_axis(Vec2::new(30.0, 3.0), None);
        assert_eq!((v, axis), (Vec2::new(30.0, 0.0), Axis::X));
        let (v, axis) = lock_axis(Vec2::new(-2.0, -40.0), Some(Axis::X));
        assert_eq!((v, axis), (Vec2::new(0.0, -40.0), Axis::Y));
    }

    #[test]
    fn an_exact_tie_keeps_the_previous_axis_and_defaults_to_x() {
        assert_eq!(lock_axis(Vec2::new(5.0, -5.0), None).1, Axis::X);
        assert_eq!(lock_axis(Vec2::new(5.0, 5.0), Some(Axis::Y)).1, Axis::Y);
        assert_eq!(
            lock_axis(Vec2::new(5.0, 5.0 + 1e-13), Some(Axis::X)).1,
            Axis::X
        );
    }
}
