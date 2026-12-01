//! The family-neutral look of a path's start triangle and direction chevron (`specs/0139`
//! `ux-notes.md` 5.2, 6.1; reused by `specs/0160` 23.1, 23.3, 23.4), in document mm at a view
//! scale.

use curvyo_document_core::Point;
use curvyo_render_core::{DrawList, OP_INK, RgbaColor, Vertex, thick_line};

/// `--accent`, the selection colour of every handle (as `print_and_cut_overlay.rs`).
pub(in crate::session) const ACCENT: RgbaColor = RgbaColor::opaque(0x2F, 0x6F, 0xEE);
/// The triangle: 10 px from its base to its tip, 8 px across its base (UX 5.2).
const LENGTH_PX: f64 = 10.0;
const BASE_PX: f64 = 8.0;
/// The Automatic marker's accent ring.
pub(in crate::session) const RING_PX: f64 = 1.5;
/// The chevron's arms (UX 6.1).
const CHEVRON_PX: f64 = 5.0;
/// The chevron's ink width and its white casing.
const CHEVRON_WIDTH_PX: f64 = 1.5;
const CASING_PX: f64 = 3.0;

/// A start triangle whose base sits on `base` and whose tip points along the unit `(dx, dy)`:
/// solid `--accent` when `solid`, else white with an accent ring.
pub(in crate::session) fn start_triangle(
    list: &mut DrawList,
    base: Point,
    (dx, dy): (f64, f64),
    scale: f64,
    solid: bool,
) {
    let (len, half) = (LENGTH_PX / scale, BASE_PX / 2.0 / scale);
    let tip = Point::new(base.x + dx * len, base.y + dy * len);
    let left = Point::new(base.x - dy * half, base.y + dx * half);
    let right = Point::new(base.x + dy * half, base.y - dx * half);
    let fill = if solid { ACCENT } else { RgbaColor::WHITE };
    for (position, color) in [(tip, fill), (left, fill), (right, fill)] {
        list.triangles.push(Vertex { position, color });
    }
    if !solid {
        let ring = RING_PX / scale;
        for (a, b) in [(tip, left), (left, right), (right, tip)] {
            list.extend(thick_line(a, b, ring, ACCENT));
        }
    }
}

/// An open ink chevron at `at` pointing along the unit `direction`, with its white casing
/// (UX 6.1).
pub(in crate::session) fn chevron(
    list: &mut DrawList,
    at: Point,
    direction: (f64, f64),
    scale: f64,
) {
    let (dx, dy) = direction;
    let arm = CHEVRON_PX / scale;
    let back = |side: f64| {
        Point::new(
            at.x - (dx + side * -dy) * arm * std::f64::consts::FRAC_1_SQRT_2,
            at.y - (dy + side * dx) * arm * std::f64::consts::FRAC_1_SQRT_2,
        )
    };
    for (width, color) in [
        (CASING_PX / scale, RgbaColor::WHITE),
        (CHEVRON_WIDTH_PX / scale, OP_INK),
    ] {
        list.extend(thick_line(back(1.0), at, width, color));
        list.extend(thick_line(back(-1.0), at, width, color));
    }
}
