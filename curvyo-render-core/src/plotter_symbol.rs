//! The symbols of the plotter's slice 4 kinds (`specs/0159-cutting-plotter` `ux-notes.md` 20.1,
//! `OperationGlyphs.tsx` on the same 16 px grid): Wavy, Deboss, Engrave and Foil.

use curvyo_document_core::Point;

use crate::DrawList;
use crate::color::RgbaColor;
use crate::operation_symbol::{Glyph, polyline};

/// The wave of Wavy's top (`sign` -1) or bottom (`sign` 1) edge at `y`, two waves from x = 2.25
/// to 13.75 in steps of 0.25.
fn wave(y: f64, sign: f64) -> Vec<(f64, f64)> {
    (0_u8..=46)
        .map(|step| {
            let x = 2.25 + f64::from(step) * 0.25;
            let s = libm::sin(std::f64::consts::PI * (x - 2.25) / 2.875);
            (x, y + sign * 1.25 * s)
        })
        .collect()
}

/// The symbol of `glyph` in `colour` (red for Wavy, ink for the rest); nothing for another glyph.
pub(crate) fn plotter_symbol(
    glyph: Glyph,
    at: &dyn Fn(f64, f64) -> Point,
    scale: f64,
    colour: RgbaColor,
) -> DrawList {
    let mut list = DrawList::default();
    let (thin, width) = (1.0 / scale, 1.5 / scale);
    match glyph {
        Glyph::Wavy => {
            let mut outline = wave(3.5, -1.0);
            outline.extend(wave(12.5, 1.0).into_iter().rev());
            outline.push(outline[0]);
            list.extend(polyline(at, &outline, width, colour, None));
        }
        Glyph::Deboss => {
            let line = [
                (2.0, 6.0),
                (6.0, 6.0),
                (8.0, 10.0),
                (10.0, 6.0),
                (14.0, 6.0),
            ];
            list.extend(polyline(at, &line, width, colour, None));
        }
        Glyph::EngraveLine => {
            list.extend(polyline(
                at,
                &[(2.0, 8.0), (14.0, 8.0)],
                width,
                colour,
                None,
            ));
            for (x0, x1) in [(3.5, 5.5), (7.0, 9.0), (10.5, 12.5)] {
                list.extend(polyline(at, &[(x0, 11.0), (x1, 5.0)], thin, colour, None));
            }
        }
        Glyph::Foil => {
            let ribbon = [
                (5.25, 5.5),
                (10.75, 5.5),
                (12.5, 6.25),
                (13.25, 8.0),
                (12.5, 9.75),
                (10.75, 10.5),
                (5.25, 10.5),
                (3.5, 9.75),
                (2.75, 8.0),
                (3.5, 6.25),
                (5.25, 5.5),
            ];
            list.extend(polyline(at, &ribbon, width, colour, None));
        }
        _ => {}
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_slice_4_glyph_draws_and_wavy_closes_on_its_start() {
        let at = |x: f64, y: f64| Point::new(x, y);
        for glyph in [Glyph::Wavy, Glyph::Deboss, Glyph::EngraveLine, Glyph::Foil] {
            let list = plotter_symbol(glyph, &at, 1.0, crate::OP_INK);
            assert!(!list.triangles.is_empty(), "{glyph:?}");
        }
        let top = wave(3.5, -1.0);
        assert_eq!(top.len(), 47);
        assert!((top[46].1 - 3.5).abs() < 1e-9, "two whole waves");
    }
}
