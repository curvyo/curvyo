//! The turning angle of a node, and whether it is a corner at a given angle.
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

use curvyo_document_core::{Point, Vec2};

/// Below this length a handle or a chord has no direction (millimetres).
const NO_DIRECTION_MM: f64 = 1e-12;

/// The corner angle of the Node tool's Simplify, in degrees (`0172` criterion 38).
pub const DEFAULT_CORNER_DEGREES: f64 = 35.0;

/// The unit direction of `v`, `None` when it is too short to have one.
fn unit(v: Vec2) -> Option<Vec2> {
    let length = libm::hypot(v.x, v.y);
    (length > NO_DIRECTION_MM).then(|| Vec2::new(v.x / length, v.y / length))
}

/// The direction a path travels when it arrives at `node` from `previous`: the reversed incoming
/// handle, or the chord from `previous` when that handle is zero.
#[must_use]
pub fn arriving_direction(previous: Point, node: Point, handle_in: Vec2) -> Option<Vec2> {
    unit(Vec2::new(-handle_in.x, -handle_in.y)).or_else(|| unit(previous.vector_to(node)))
}

/// The direction a path travels when it leaves `node` towards `next`: the outgoing handle, or the
/// chord to `next` when that handle is zero.
#[must_use]
pub fn leaving_direction(node: Point, handle_out: Vec2, next: Point) -> Option<Vec2> {
    unit(handle_out).or_else(|| unit(node.vector_to(next)))
}

/// The turning angle at a node in degrees, 0 (straight on) to 180 (a reversal): the angle between
/// the arriving and the leaving direction. A node whose neighbour sits on it has no direction on
/// that side and does not turn.
#[must_use]
pub fn node_turn(
    previous: Point,
    node: Point,
    handle_in: Vec2,
    handle_out: Vec2,
    next: Point,
) -> f64 {
    let (Some(a), Some(b)) = (
        arriving_direction(previous, node, handle_in),
        leaving_direction(node, handle_out, next),
    ) else {
        return 0.0;
    };
    let cross = a.x * b.y - a.y * b.x;
    let dot = a.x * b.x + a.y * b.y;
    libm::atan2(cross.abs(), dot) * (180.0 / core::f64::consts::PI)
}

/// Whether a node that turns by `turn` degrees is a corner at `corner` degrees: it turns by at
/// least that much.
#[must_use]
pub fn is_corner(turn: f64, corner: f64) -> bool {
    turn >= corner
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    #[test]
    fn a_right_angle_turns_ninety_and_a_straight_pass_zero() {
        let right = node_turn(
            p(0.0, 0.0),
            p(10.0, 0.0),
            Vec2::ZERO,
            Vec2::ZERO,
            p(10.0, 10.0),
        );
        assert!((right - 90.0).abs() < 1e-9);
        let straight = node_turn(
            p(0.0, 0.0),
            p(10.0, 0.0),
            Vec2::ZERO,
            Vec2::ZERO,
            p(20.0, 0.0),
        );
        assert!(straight.abs() < 1e-9);
    }

    #[test]
    fn a_turn_just_under_the_angle_is_no_corner_and_at_it_is() {
        assert!(!is_corner(34.9, 35.0));
        assert!(is_corner(35.0, 35.0));
        // Built from geometry: a node turning by 34.9 degrees.
        let turn = 34.9_f64 * (core::f64::consts::PI / 180.0);
        let next = p(10.0 + libm::cos(turn), libm::sin(turn));
        let t = node_turn(p(0.0, 0.0), p(10.0, 0.0), Vec2::ZERO, Vec2::ZERO, next);
        assert!(!is_corner(t, 35.0));
    }

    #[test]
    fn a_zero_length_handle_takes_the_chord_and_a_real_handle_wins() {
        // Arrives along +x by chord, leaves along +y by a handle: 90 degrees.
        let t = node_turn(
            p(0.0, 0.0),
            p(10.0, 0.0),
            Vec2::ZERO,
            Vec2::new(0.0, 3.0),
            p(30.0, 0.0),
        );
        assert!((t - 90.0).abs() < 1e-9);
        // A smooth node (opposite handles) does not turn, whatever the chords say.
        let smooth = node_turn(
            p(0.0, 5.0),
            p(10.0, 0.0),
            Vec2::new(-3.0, 0.0),
            Vec2::new(3.0, 0.0),
            p(20.0, 5.0),
        );
        assert!(smooth.abs() < 1e-9);
    }

    #[test]
    fn coincident_neighbours_do_not_turn() {
        let t = node_turn(
            p(10.0, 0.0),
            p(10.0, 0.0),
            Vec2::ZERO,
            Vec2::ZERO,
            p(20.0, 5.0),
        );
        assert!(t.abs() < 1e-12);
    }
}
