//! The catch of a hinge box as runs along the catch wall: two lugs of the lid between two cheeks
//! each, held by a press (ADR 0106 Amendment 2 decisions 2 to 4, spec `0167` criteria 20 to 22).
//!
//! Every position is along the catch wall's outer length `length` from one of its outer ends;
//! the catches are mirrored about its centre, so either end gives the same runs.

use super::pivot::RUNNING_GAP;

/// The press of a lug between its cheeks: the lug is this much wider than the slot
/// (**Proposal**, a constant, not a row).
pub(crate) const CATCH_PRESS: f64 = 0.1;

/// The least width of the finger hollow (its row's lower bound), which must still fit between
/// the catches.
const LEAST_HOLLOW: f64 = 5.0;

/// The least inset: a catch keeps `2 t` from the corner fingers (the closest the catch wall's
/// least length allowed a quarter of it to lie).
pub(crate) fn least_inset(t: f64) -> f64 {
    5.0 * t + RUNNING_GAP - CATCH_PRESS / 2.0
}

/// The most inset a wall `length` long outside allows: the two catches keep `2 t` between their
/// cheeks, with the finger hollow on also room for its narrowest width and `2 t` each side.
pub(crate) fn most_inset(t: f64, length: f64, hollow: bool) -> f64 {
    let room = if hollow {
        length - 8.0 * t - 2.0 * RUNNING_GAP + CATCH_PRESS - LEAST_HOLLOW
    } else {
        length - 6.0 * t
    };
    (room / 2.0).max(least_inset(t))
}

/// How far a catch's centre lies from its wall end: the maker's value (Catch position) between
/// the least and the most, or automatic: 6 t (Frage 485 A), never past a quarter of the wall,
/// where the two catches kept clear of the corner fingers and the hollow before.
pub(crate) fn inset(t: f64, length: f64, hollow: bool, own: Option<f64>) -> f64 {
    match own {
        Some(value) => value.clamp(least_inset(t), most_inset(t, length, hollow)),
        None => (6.0 * t).min(length / 4.0),
    }
}

/// The centres of the two catches on a catch wall `length` long outside, `inset` from its ends.
fn centres(length: f64, inset: f64) -> [f64; 2] {
    [inset, length - inset]
}

/// The four cheeks on the catch wall's top: tabs a thickness `t` wide standing `t` up, the gap
/// between a pair `2 t - p` wide; `(from, to, inset)` runs of `Edge::Runs`.
pub(crate) fn cheeks(t: f64, length: f64, inset: f64) -> Vec<(f64, f64, f64)> {
    let p = CATCH_PRESS;
    centres(length, inset)
        .into_iter()
        .flat_map(|c| {
            [
                (c - 2.0 * t + p / 2.0, c - t + p / 2.0, -t),
                (c + t - p / 2.0, c + 2.0 * t - p / 2.0, -t),
            ]
        })
        .collect()
}

/// The four notches of the lid's free edge, `(from, to)` along the catch wall: from a running gap
/// outside a cheek's outer face to the lug's face, so the lug is `2 t` wide between them.
pub(crate) fn notches(t: f64, length: f64, inset: f64) -> Vec<(f64, f64)> {
    let (p, q) = (CATCH_PRESS, RUNNING_GAP);
    centres(length, inset)
        .into_iter()
        .flat_map(|c| {
            [
                (c - 2.0 * t + p / 2.0 - q, c - t),
                (c + t, c + 2.0 * t - p / 2.0 + q),
            ]
        })
        .collect()
}

/// How deep a lid notch reaches in from the free edge: through the wall and a running gap behind.
pub(crate) fn notch_depth(t: f64) -> f64 {
    t + RUNNING_GAP
}

/// The least outer length of the catch wall: each catch keeps `2 t` from the corner fingers, and
/// with a finger hollow `2 t` from the narrowest hollow too.
pub(crate) fn least_wall(t: f64, hollow: bool) -> f64 {
    let (p, q) = (CATCH_PRESS, RUNNING_GAP);
    let corners = 20.0 * t + 4.0 * q - 2.0 * p;
    if hollow {
        corners.max(16.0 * t + 4.0 * q - 2.0 * p + 2.0 * LEAST_HOLLOW)
    } else {
        corners
    }
}

/// The widest finger hollow that keeps `2 t` from both catches on a wall `length` long outside.
pub(crate) fn widest_hollow(t: f64, length: f64, inset: f64) -> f64 {
    length - 2.0 * inset - 8.0 * t - 2.0 * RUNNING_GAP + CATCH_PRESS
}

/// Where the outer face of the far cheek of the second catch lies along the wall.
pub(crate) fn far_end(t: f64, length: f64, inset: f64) -> f64 {
    centres(length, inset)[1] + 2.0 * t - CATCH_PRESS / 2.0
}
