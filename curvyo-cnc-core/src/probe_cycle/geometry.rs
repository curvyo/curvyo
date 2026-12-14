//! The geometry of a probe's contacts: where the surface is from where the ball's centre
//! stood, the middle of a hole and its diameter (S16-C6, C9). Pure arithmetic in mm.

use super::{Mm, Sign};

/// The coordinate of the surface touched: the ball's centre stood at `contact` moving towards
/// `sign`, so the surface lies one `radius` farther on.
#[must_use]
pub fn edge_zero(contact: Mm, sign: Sign, radius: Mm) -> Mm {
    Mm(contact.get() + sign.factor() * radius.get())
}

/// The middle and the diameter of a hole from the two contacts on one axis, probed from inside
/// towards plus (`plus`) and minus (`minus`): the radius cancels in the middle and adds twice to
/// the diameter.
#[must_use]
pub fn hole_centre(plus: Mm, minus: Mm, radius: Mm) -> (Mm, Mm) {
    (
        Mm(f64::midpoint(plus.get(), minus.get())),
        Mm(plus.get() - minus.get() + 2.0 * radius.get()),
    )
}
