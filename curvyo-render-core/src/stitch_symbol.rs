//! The embroidery kinds' symbols in their 16 px cell (`OperationGlyphs.tsx`, `specs/0160-embroidery`
//! UX 2, 18.1, 20.1, 21.1 and 26.1), split from `operation_symbol` (bn46 follow-ups).

use curvyo_document_core::Point;

use crate::glyphs::{DrawList, filled_rect};
use crate::operation_symbol::{Glyph, polyline, rect_outline};

/// An embroidery kind's symbol (`OperationGlyphs.tsx`, `0160` UX 2 and 18.1), in `ink`.
pub(crate) fn stitch_symbol(
    glyph: Glyph,
    at: &dyn Fn(f64, f64) -> Point,
    scale: f64,
    ink: crate::color::RgbaColor,
) -> DrawList {
    let mut list = DrawList::default();
    let box_width = 1.5 / scale;
    match glyph {
        Glyph::RunningStitch => {
            list.extend(polyline(
                at,
                &[(2.0, 8.0), (14.0, 8.0)],
                box_width,
                ink,
                Some((2.5, 1.5, 0.0)),
            ));
        }
        Glyph::TatamiFill => {
            for (y, phase) in [(4.0, 0.0), (8.0, 2.0), (12.0, 0.0)] {
                list.extend(polyline(
                    at,
                    &[(2.0, y), (14.0, y)],
                    box_width,
                    ink,
                    Some((3.0, 1.0, phase)),
                ));
            }
        }
        Glyph::Satin => {
            let zigzag = [
                (3.0, 3.0),
                (13.0, 5.0),
                (3.0, 7.0),
                (13.0, 9.0),
                (3.0, 11.0),
                (13.0, 13.0),
            ];
            list.extend(polyline(at, &zigzag, box_width, ink, None));
        }
        Glyph::BeanStitch => {
            list.extend(polyline(
                at,
                &[(2.0, 8.0), (14.0, 8.0)],
                2.5 / scale,
                ink,
                Some((3.0, 1.5, 0.0)),
            ));
        }
        Glyph::ManualStitch => {
            let nodes = [(2.0, 12.0), (6.0, 5.0), (10.0, 11.0), (14.0, 4.0)];
            list.extend(polyline(at, &nodes, 1.0 / scale, ink, None));
            for (x, y) in nodes {
                list.extend(filled_rect(at(x - 1.5, y - 1.5), at(x + 1.5, y + 1.5), ink));
            }
        }
        Glyph::ZigzagStitch => {
            let zigzag = [
                (2.0, 10.0),
                (4.0, 6.0),
                (6.0, 10.0),
                (8.0, 6.0),
                (10.0, 10.0),
                (12.0, 6.0),
                (14.0, 10.0),
            ];
            list.extend(polyline(at, &zigzag, box_width, ink, None));
        }
        Glyph::EStitch => {
            list.extend(polyline(
                at,
                &[(2.0, 12.0), (14.0, 12.0)],
                box_width,
                ink,
                None,
            ));
            for x in [4.0, 8.0, 12.0] {
                list.extend(polyline(at, &[(x, 12.0), (x, 5.0)], box_width, ink, None));
            }
        }
        Glyph::Ripple => {
            for r in [6.5, 4.0, 1.5] {
                let ring: Vec<(f64, f64)> = (0..=32)
                    .map(|k| {
                        let a = f64::from(k) * std::f64::consts::TAU / 32.0;
                        (8.0 + r * libm::cos(a), 8.0 + r * libm::sin(a))
                    })
                    .collect();
                list.extend(polyline(at, &ring, box_width, ink, None));
            }
        }
        Glyph::SatinColumn => list.extend(satin_column_symbol(at, scale, ink)),
        Glyph::Contour => list.extend(contour_symbol(at, box_width, ink)),
        Glyph::Guided | Glyph::Meander | Glyph::Circular | Glyph::Gradient => {
            list.extend(fill_symbol(glyph, at, box_width, ink));
        }
        Glyph::PatternStitch | Glyph::CrossStitch | Glyph::Tartan => {
            list.extend(pattern_symbol(glyph, at, scale, ink));
        }
        Glyph::Lettering => list.extend(lettering_symbol(at, box_width, scale, ink)),
        _ => {}
    }
    list
}

/// The symbols of slice 13 (`0160` UX 26.1): Pattern stitch's diamonds on a line, Cross
/// stitch's four X's and Tartan's plaid.
fn pattern_symbol(
    glyph: Glyph,
    at: &dyn Fn(f64, f64) -> Point,
    scale: f64,
    ink: crate::color::RgbaColor,
) -> DrawList {
    let mut list = DrawList::default();
    let thin = 1.25 / scale;
    match glyph {
        Glyph::PatternStitch => {
            list.extend(polyline(
                at,
                &[(1.0, 12.0), (15.0, 12.0)],
                1.5 / scale,
                ink,
                None,
            ));
            for x in [4.0, 8.0, 12.0] {
                let diamond = [
                    (x, 5.5),
                    (x + 2.0, 8.5),
                    (x, 11.5),
                    (x - 2.0, 8.5),
                    (x, 5.5),
                ];
                list.extend(polyline(at, &diamond, thin, ink, None));
            }
        }
        Glyph::CrossStitch => {
            for (dx, dy) in [(0.0, 0.0), (6.0, 0.0), (0.0, 6.0), (6.0, 6.0)] {
                for line in [[(3.0, 3.0), (7.0, 7.0)], [(7.0, 3.0), (3.0, 7.0)]] {
                    let moved = line.map(|(x, y)| (x + dx, y + dy));
                    list.extend(polyline(at, &moved, thin, ink, None));
                }
            }
        }
        Glyph::Tartan => {
            list.extend(rect_outline(
                at,
                (1.5, 1.5, 14.5, 14.5),
                1.0 / scale,
                ink,
                None,
            ));
            for (c, w) in [(5.5, 2.5), (11.0, 1.0)] {
                list.extend(polyline(at, &[(c, 1.5), (c, 14.5)], w / scale, ink, None));
                list.extend(polyline(at, &[(1.5, c), (14.5, c)], w / scale, ink, None));
            }
        }
        _ => {}
    }
    list
}

/// The symbols of slice 7's fills (`0160` UX 21.1): Guided's three dashed arcs, Meander's square
/// wave, Circular's two-turn spiral and Gradient's thinning dashed rows.
fn fill_symbol(
    glyph: Glyph,
    at: &dyn Fn(f64, f64) -> Point,
    width: f64,
    ink: crate::color::RgbaColor,
) -> DrawList {
    let mut list = DrawList::default();
    match glyph {
        Glyph::Guided => {
            for dy in [0.0, 4.0, 8.0] {
                let arc: Vec<(f64, f64)> =
                    [(2.0, 6.0), (5.0, 4.0), (8.0, 3.5), (11.0, 4.0), (14.0, 6.0)]
                        .iter()
                        .map(|&(x, y)| (x, y + dy))
                        .collect();
                list.extend(polyline(at, &arc, width, ink, Some((3.0, 1.0, 0.0))));
            }
        }
        Glyph::Meander => {
            let wave = [
                (2.0, 13.0),
                (2.0, 3.0),
                (6.0, 3.0),
                (6.0, 13.0),
                (10.0, 13.0),
                (10.0, 3.0),
                (14.0, 3.0),
                (14.0, 13.0),
            ];
            list.extend(polyline(at, &wave, width, ink, None));
        }
        Glyph::Circular => {
            let spiral: Vec<(f64, f64)> = (0..=48)
                .map(|k| {
                    let theta = f64::from(k) * std::f64::consts::PI / 12.0;
                    let r = 1.0 + 5.5 * theta / (4.0 * std::f64::consts::PI);
                    (8.0 + r * libm::cos(theta), 8.0 + r * libm::sin(theta))
                })
                .collect();
            list.extend(polyline(at, &spiral, width, ink, None));
        }
        _ => {
            for y in [2.5, 4.5, 7.5, 12.5] {
                list.extend(polyline(
                    at,
                    &[(2.0, y), (14.0, y)],
                    width,
                    ink,
                    Some((3.0, 1.0, 0.0)),
                ));
            }
        }
    }
    list
}

/// The Contour symbol (`0160` UX 21.1): three nested closed squares, sides 12, 7 and 2.
fn contour_symbol(
    at: &dyn Fn(f64, f64) -> Point,
    width: f64,
    ink: crate::color::RgbaColor,
) -> DrawList {
    let mut list = DrawList::default();
    for side in [12.0, 7.0, 2.0] {
        let h = side / 2.0;
        let ring = [
            (8.0 - h, 8.0 - h),
            (8.0 + h, 8.0 - h),
            (8.0 + h, 8.0 + h),
            (8.0 - h, 8.0 + h),
            (8.0 - h, 8.0 - h),
        ];
        list.extend(polyline(at, &ring, width, ink, None));
    }
    list
}

/// The Satin column symbol (`0160` UX 20.1): two 1.5 px rails widening to the right and a 1 px
/// zigzag between them.
fn satin_column_symbol(
    at: &dyn Fn(f64, f64) -> Point,
    scale: f64,
    ink: crate::color::RgbaColor,
) -> DrawList {
    let mut list = DrawList::default();
    for rail in [[(2.0, 5.0), (14.0, 3.0)], [(2.0, 11.0), (14.0, 13.0)]] {
        list.extend(polyline(at, &rail, 1.5 / scale, ink, None));
    }
    let zigzag = [
        (3.0, 11.17),
        (4.5, 4.58),
        (6.0, 11.67),
        (7.5, 4.08),
        (9.0, 12.17),
        (10.5, 3.58),
        (12.0, 12.67),
        (13.5, 3.08),
    ];
    list.extend(polyline(at, &zigzag, 1.0 / scale, ink, None));
    list
}

/// The Lettering symbol (`0160` UX 30.1): a capital A from (2, 14) to (7, 2) to (12, 14) with its
/// crossbar at y 10, a needle from (10, 3) to (15, 15) and its eye, a 1 x 2 px slot at (10.5, 4).
fn lettering_symbol(
    at: &dyn Fn(f64, f64) -> Point,
    box_width: f64,
    scale: f64,
    ink: crate::color::RgbaColor,
) -> DrawList {
    let mut list = DrawList::default();
    let a = [(2.0, 14.0), (7.0, 2.0), (12.0, 14.0)];
    list.extend(polyline(at, &a, box_width, ink, None));
    let bar = [(3.67, 10.0), (10.33, 10.0)];
    list.extend(polyline(at, &bar, box_width, ink, None));
    let needle = [(10.0, 3.0), (15.0, 15.0)];
    list.extend(polyline(at, &needle, box_width, ink, None));
    list.extend(rect_outline(
        at,
        (10.5, 4.0, 11.5, 6.0),
        0.5 / scale,
        ink,
        None,
    ));
    list
}
