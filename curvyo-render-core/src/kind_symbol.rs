//! One operation kind's symbol, or a removal's ×, drawn in its 16 px cell of a pill
//! (`docs/ui-elements.md` §13), split from `operation_symbol` (bn46 follow-ups).

use curvyo_document_core::{Angle, Point};

use crate::color::RgbaColor;
use crate::glyphs::{DrawList, filled_rect, rounded_rect, thick_line};
use crate::operation_symbol::{CELL_PX, CellMark, Glyph, IMAGE_RAMP, OUTLINE_PX};
use crate::theme::{OP_ARMED, OP_CUT, OP_INK, OP_MUTED_INK};

/// The radius of an armed cell's ground, screen pixels.
const ARMED_RADIUS_PX: f64 = 3.0;
/// The × of a marked cell spans this many pixels from its cell's edge to the other.
const CROSS_INSET_PX: f64 = 4.0;

/// The × of a cell's removal in its 16 px box: in ink under the pointer, white on a rounded
/// `--destructive` ground when armed (`docs/design-system.md` "Armed action").
pub(crate) fn remove_mark(mark: CellMark, at: &dyn Fn(f64, f64) -> Point, scale: f64) -> DrawList {
    let mut list = DrawList::default();
    let ink: RgbaColor = match mark {
        CellMark::Remove => OP_INK,
        CellMark::Armed => {
            let half = CELL_PX / 2.0;
            list.extend(rounded_rect(
                at(half, half),
                (CELL_PX / scale, CELL_PX / scale),
                ARMED_RADIUS_PX / scale,
                Angle::from_radians(0.0),
                OP_ARMED,
            ));
            RgbaColor::WHITE
        }
    };
    let (near, far) = (CROSS_INSET_PX, CELL_PX - CROSS_INSET_PX);
    let width = OUTLINE_PX / scale;
    list.extend(thick_line(at(near, near), at(far, far), width, ink));
    list.extend(thick_line(at(far, near), at(near, far), width, ink));
    list
}

/// The symbol inside its 16 px box; `at` maps box pixels to document millimetres. A muted symbol
/// is all `--panel-muted-fg`.
pub(crate) fn symbol(
    glyph: Glyph,
    at: &dyn Fn(f64, f64) -> Point,
    scale: f64,
    muted: bool,
) -> DrawList {
    let mut list = DrawList::default();
    let red = matches!(
        glyph,
        Glyph::Cut | Glyph::CutOut | Glyph::Perforate | Glyph::Wavy
    );
    let ink = if muted { OP_MUTED_INK } else { OP_INK };
    let colour = if red && !muted { OP_CUT } else { ink };
    let box_width = OUTLINE_PX / scale;
    match glyph {
        Glyph::Cut => list.extend(square_outline(at, box_width, colour, None)),
        Glyph::CutOut => list.extend(square_outline(at, box_width, colour, Some((4.0, 2.0)))),
        Glyph::Perforate => {
            let (near, far) = (2.25, 13.75);
            let corners = [
                (near, near),
                (far, near),
                (far, far),
                (near, far),
                (near, near),
            ];
            list.extend(polyline(
                at,
                &corners,
                box_width,
                colour,
                Some((1.5, 1.5, 0.0)),
            ));
        }
        Glyph::Score => {
            // Five 1.5 px dots every 3 px, centred in the cell: 1.25 to 14.75.
            for dot in 0_u8..5 {
                let x = 1.25 + f64::from(dot) * 3.0;
                list.extend(filled_rect(at(x, 7.25), at(x + 1.5, 8.75), colour));
            }
        }
        Glyph::Engrave => list.extend(hatch_box(at, 1.0 / scale, ink)),
        Glyph::EngraveOutline => {
            list.extend(hatch_box(at, 1.0 / scale, ink));
            list.extend(square_outline(at, box_width, ink, None));
        }
        Glyph::Image => {
            for (column, rows) in (0_u8..).zip(IMAGE_RAMP) {
                for &row in rows {
                    let (x, y) = (f64::from(column) * 4.0 + 1.0, f64::from(row) * 4.0 + 1.0);
                    list.extend(filled_rect(at(x, y), at(x + 2.0, y + 2.0), ink));
                }
            }
        }
        Glyph::Draw
        | Glyph::RunningStitch
        | Glyph::TatamiFill
        | Glyph::Satin
        | Glyph::BeanStitch
        | Glyph::ManualStitch
        | Glyph::ZigzagStitch
        | Glyph::EStitch
        | Glyph::Ripple
        | Glyph::SatinColumn
        | Glyph::Contour
        | Glyph::Guided
        | Glyph::Meander
        | Glyph::Circular
        | Glyph::Gradient
        | Glyph::PatternStitch
        | Glyph::CrossStitch
        | Glyph::Tartan
        | Glyph::Lettering
        | Glyph::ProfileOutside
        | Glyph::ProfileInside
        | Glyph::ProfileOnLine
        | Glyph::Pocket
        | Glyph::Drill
        | Glyph::VCarve => list.extend(family_symbol(glyph, at, scale, ink)),
        Glyph::Face | Glyph::Bore | Glyph::Chamfer | Glyph::Dogbone => {
            list.extend(crate::cnc_flat_symbol::flat_symbol(glyph, at, scale, ink));
        }
        Glyph::Wavy | Glyph::Deboss | Glyph::EngraveLine | Glyph::Foil => {
            list.extend(crate::plotter_symbol::plotter_symbol(
                glyph, at, scale, colour,
            ));
        }
    }
    list
}

/// A family kind's symbol (`OperationGlyphs.tsx` on its 16 px grid, ADR 0098 decision 3), in
/// `ink`.
fn family_symbol(
    glyph: Glyph,
    at: &dyn Fn(f64, f64) -> Point,
    scale: f64,
    ink: crate::color::RgbaColor,
) -> DrawList {
    let mut list = DrawList::default();
    let box_width = 1.5 / scale;
    match glyph {
        Glyph::Draw => {
            let nib = [
                (3.0, 13.0),
                (11.0, 5.0),
                (13.0, 7.0),
                (5.0, 15.0),
                (3.0, 13.0),
            ];
            list.extend(polyline(at, &nib, box_width, ink, None));
            list.extend(polyline(
                at,
                &[(2.0, 14.0), (3.0, 13.0)],
                box_width,
                ink,
                None,
            ));
        }
        Glyph::RunningStitch
        | Glyph::BeanStitch
        | Glyph::ManualStitch
        | Glyph::ZigzagStitch
        | Glyph::EStitch
        | Glyph::Ripple
        | Glyph::SatinColumn
        | Glyph::Contour
        | Glyph::Guided
        | Glyph::Meander
        | Glyph::Circular
        | Glyph::Gradient
        | Glyph::PatternStitch
        | Glyph::CrossStitch
        | Glyph::Tartan
        | Glyph::Lettering
        | Glyph::TatamiFill
        | Glyph::Satin => list.extend(crate::stitch_symbol::stitch_symbol(glyph, at, scale, ink)),
        Glyph::ProfileOutside | Glyph::ProfileInside => {
            let (inner, outer) = ((4.25, 4.25, 11.75, 11.75), (1.25, 1.25, 14.75, 14.75));
            let dash = Some((3.0, 1.5));
            let outside = glyph == Glyph::ProfileOutside;
            let thin = 1.0 / scale;
            list.extend(rect_outline(
                at,
                inner,
                if outside { thin } else { box_width },
                ink,
                if outside { None } else { dash },
            ));
            list.extend(rect_outline(
                at,
                outer,
                if outside { box_width } else { thin },
                ink,
                if outside { dash } else { None },
            ));
        }
        Glyph::ProfileOnLine | Glyph::Pocket | Glyph::Drill | Glyph::VCarve => {
            list.extend(cnc_symbol(glyph, at, scale, ink));
        }
        _ => {}
    }
    list
}

/// A CNC slice 3 kind's symbol (`OperationGlyphs.tsx`, `0161` UX 18.1), in `ink`.
fn cnc_symbol(
    glyph: Glyph,
    at: &dyn Fn(f64, f64) -> Point,
    scale: f64,
    ink: crate::color::RgbaColor,
) -> DrawList {
    let mut list = DrawList::default();
    let (thin, box_width) = (1.0 / scale, 1.5 / scale);
    let dash = Some((3.0, 1.5));
    match glyph {
        Glyph::ProfileOnLine => {
            let square = (2.75, 2.75, 13.25, 13.25);
            list.extend(rect_outline(at, square, thin, ink, None));
            list.extend(rect_outline(at, square, box_width, ink, dash));
        }
        Glyph::Pocket => {
            list.extend(rect_outline(
                at,
                (1.25, 1.25, 14.75, 14.75),
                thin,
                ink,
                None,
            ));
            list.extend(rect_outline(
                at,
                (4.25, 4.25, 11.75, 11.75),
                box_width,
                ink,
                dash,
            ));
            list.extend(rect_outline(at, (7.0, 7.0, 9.0, 9.0), box_width, ink, None));
        }
        Glyph::Drill => {
            let ring: Vec<(f64, f64)> = (0..=32)
                .map(|k| {
                    let a = f64::from(k) * std::f64::consts::TAU / 32.0;
                    (8.0 + 5.5 * libm::cos(a), 8.0 + 5.5 * libm::sin(a))
                })
                .collect();
            list.extend(polyline(at, &ring, thin, ink, None));
            list.extend(filled_rect(at(6.5, 6.5), at(9.5, 9.5), ink));
        }
        Glyph::VCarve => {
            let groove = [(2.0, 3.0), (8.0, 13.0), (14.0, 3.0)];
            list.extend(polyline(at, &groove, box_width, ink, None));
        }
        _ => {}
    }
    list
}

/// The outline of the 16 px cell, drawn inside it (its centre line half the outline width in from
/// the cell edge, so the stroke ends on the edge and the symbol stays centred); `dash` = (on, off)
/// pixels, or a solid outline.
fn square_outline(
    at: &dyn Fn(f64, f64) -> Point,
    width_mm: f64,
    colour: RgbaColor,
    dash: Option<(f64, f64)>,
) -> DrawList {
    let (near, far) = (OUTLINE_PX / 2.0, CELL_PX - OUTLINE_PX / 2.0);
    let corners = [
        (near, near),
        (far, near),
        (far, far),
        (near, far),
        (near, near),
    ];
    polyline(
        at,
        &corners,
        width_mm,
        colour,
        dash.map(|(on, off)| (on, off, 0.0)),
    )
}

/// The outline of the box-pixel rectangle `(x0, y0)` to `(x1, y1)`, solid or dashed.
pub(crate) fn rect_outline(
    at: &dyn Fn(f64, f64) -> Point,
    (x0, y0, x1, y1): (f64, f64, f64, f64),
    width_mm: f64,
    colour: crate::color::RgbaColor,
    dash: Option<(f64, f64)>,
) -> DrawList {
    let corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)];
    polyline(
        at,
        &corners,
        width_mm,
        colour,
        dash.map(|(on, off)| (on, off, 0.0)),
    )
}

/// Lines through `points` (box pixels); `dash` = (on, off, phase) pixels per segment, the phase
/// shifting where the first dash starts, or solid lines.
pub(crate) fn polyline(
    at: &dyn Fn(f64, f64) -> Point,
    points: &[(f64, f64)],
    width_mm: f64,
    colour: crate::color::RgbaColor,
    dash: Option<(f64, f64, f64)>,
) -> DrawList {
    let mut list = DrawList::default();
    for pair in points.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        let length = libm::hypot(to.0 - from.0, to.1 - from.1);
        let Some((on, off, phase)) = dash else {
            list.extend(thick_line(
                at(from.0, from.1),
                at(to.0, to.1),
                width_mm,
                colour,
            ));
            continue;
        };
        let along = |t: f64| {
            let u = t / length;
            (from.0 + (to.0 - from.0) * u, from.1 + (to.1 - from.1) * u)
        };
        let mut t = phase;
        while t < length {
            let p = along(t);
            let q = along((t + on).min(length));
            list.extend(thick_line(at(p.0, p.1), at(q.0, q.1), width_mm, colour));
            t += on + off;
        }
    }
    list
}

/// Three 45 degree lines inside the 16 px box.
fn hatch_box(at: &dyn Fn(f64, f64) -> Point, width_mm: f64, colour: RgbaColor) -> DrawList {
    let mut list = DrawList::default();
    for c in [-5.0_f64, 0.0, 5.0] {
        // The line y = x - c inside [0, 16]^2.
        let x0 = c.max(0.0);
        let x1 = (16.0 + c).min(16.0);
        list.extend(thick_line(at(x0, x0 - c), at(x1, x1 - c), width_mm, colour));
    }
    list
}
