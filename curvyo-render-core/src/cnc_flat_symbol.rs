//! The symbols of the CNC kinds Face, Bore, Chamfer and Dogbone slot on the 16 px grid
//! (`specs/bn46-cnc-flat-and-round-operations/ux-notes.md` section 2), in `ink`.

use crate::color::RgbaColor;
use crate::glyphs::{DrawList, filled_rect};
use crate::operation_symbol::{Glyph, polyline, rect_outline};
use curvyo_document_core::Point;

/// A circle of radius `r` around (8, 8) as a regular 32-gon.
fn ring(r: f64) -> Vec<(f64, f64)> {
    (0..=32)
        .map(|k| {
            let a = f64::from(k) * std::f64::consts::TAU / 32.0;
            (8.0 + r * libm::cos(a), 8.0 + r * libm::sin(a))
        })
        .collect()
}

/// The symbol of `glyph` (a Face, Bore, Chamfer or Dogbone glyph; anything else draws nothing).
pub(crate) fn flat_symbol(
    glyph: Glyph,
    at: &dyn Fn(f64, f64) -> Point,
    scale: f64,
    ink: RgbaColor,
) -> DrawList {
    let mut list = DrawList::default();
    let (thin, box_width) = (1.0 / scale, 1.5 / scale);
    let dash = Some((3.0, 1.5, 0.0));
    match glyph {
        Glyph::Face => {
            list.extend(rect_outline(
                at,
                (1.25, 1.25, 14.75, 14.75),
                thin,
                ink,
                None,
            ));
            let zigzag = [
                (4.0, 4.5),
                (12.0, 4.5),
                (12.0, 8.0),
                (4.0, 8.0),
                (4.0, 11.5),
                (12.0, 11.5),
            ];
            list.extend(polyline(at, &zigzag, box_width, ink, dash));
        }
        Glyph::Bore => {
            list.extend(polyline(at, &ring(6.25), thin, ink, None));
            list.extend(polyline(at, &ring(3.75), box_width, ink, dash));
            list.extend(filled_rect(at(7.0, 7.0), at(9.0, 9.0), ink));
        }
        Glyph::Chamfer => {
            list.extend(polyline(at, &[(1.5, 5.0), (7.0, 5.0)], thin, ink, None));
            list.extend(polyline(at, &[(12.0, 10.0), (12.0, 14.5)], thin, ink, None));
            list.extend(polyline(
                at,
                &[(7.0, 5.0), (12.0, 10.0)],
                box_width,
                ink,
                None,
            ));
        }
        Glyph::Dogbone => {
            list.extend(rect_outline(
                at,
                (2.75, 4.75, 13.25, 11.25),
                thin,
                ink,
                None,
            ));
            for (cx, cy) in [(2.75, 4.75), (13.25, 4.75), (13.25, 11.25), (2.75, 11.25)] {
                let circle: Vec<(f64, f64)> = ring(1.5)
                    .into_iter()
                    .map(|(x, y)| (x - 8.0 + cx, y - 8.0 + cy))
                    .collect();
                list.extend(polyline(at, &circle, box_width, ink, None));
            }
        }
        _ => {}
    }
    list
}
