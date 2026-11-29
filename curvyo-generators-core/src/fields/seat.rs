//! The lid seat fields of a box, from the rows to the ring that holds the lid.

use curvyo_document_core::Length;
use curvyo_extension_core::{Param, ShownWhen};

use super::material::following;
use crate::footprint::{Footprint, Tab};
use crate::joint_layout::Joints;
use crate::part_layout::Piece;
use crate::schema::{switch_on, when};
use crate::wall_plates::{opening, tabbed};

/// The Lid seat and Ring thickness rows, drawn while `seat` (always for `None`) and `ring` hold.
pub(crate) fn rows(seat: Option<ShownWhen>, ring: ShownWhen) -> Vec<Param> {
    let mut on = switch_on("lid_seat", "Lid seat");
    on.shown_when = seat;
    vec![
        on,
        when(following("ring_thickness", "Ring thickness"), ring),
    ]
}

/// The widest a ring may be: its opening keeps two wall thicknesses across (a following value is
/// limited quietly).
pub(crate) fn ring_limit(smallest: f64, wall: f64) -> f64 {
    ((smallest - 2.0 * wall) / 4.0).max(0.1)
}

/// The ring of a seated lid on a rounded-rectangle footprint: the tabbed outline of `inner` and
/// the opening `hole`, `thickness` thick, cut from a wall of thickness `wall`.
pub(crate) fn ring(
    inner: &Footprint,
    (tabs, joints): (&[Tab], &Joints),
    (thickness, wall): (f64, f64),
    hole: &Footprint,
) -> Piece {
    Piece::new(
        vec![
            tabbed(inner, tabs, joints.half(thickness), wall),
            opening(hole),
        ],
        thickness,
        "ring",
    )
}

/// The opening of the ring of a rounded box: `width` by `depth` with corner `radius`, two ring
/// widths smaller than the box on each side.
pub(crate) fn opening_footprint(
    (width, depth, radius): (f64, f64, f64),
    (ring, wall): (f64, f64),
) -> Footprint {
    let mm = Length::from_mm;
    let ring_width = 2.0 * ring;
    Footprint::rounded_rect(
        mm(width - 2.0 * ring_width),
        mm(depth - 2.0 * ring_width),
        mm((radius - ring_width).max(0.0)),
        mm(wall),
    )
}
