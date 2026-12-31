//! What Face, Bore, Chamfer and Dogbone slot make of one item for the Operations view: the
//! loops, the area the tool cuts and the tool lines
//! (`specs/bn46-cnc-flat-and-round-operations` criteria 5, 9, 23, 29, 38, `ux-notes.md` 4.1).

use curvyo_cnc_core::{
    ItemLoops, ItemOutline, LeaveMm, OpKind, OperationSettings, RasterAngle, Side, Style, Tool,
    band_of_pieces, bore_item, chamfer_item, cut_pieces, dogbone_item, face_item,
};
use curvyo_document_core::Point;

/// The numbers a flat or round kind's cut is made from; the fields its kind never reads stay at
/// fixed values, so an edit of them keeps the cached cut (CN12).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct FlatCut {
    /// The step-over in mm.
    step: f64,
    /// A Face's raster angle in degrees.
    angle: RasterAngle,
    /// A Bore's Leave in mm.
    leave: LeaveMm,
    /// A Dogbone slot's style.
    style: Style,
}

/// The numbers of `s` with `tool` that its kind's cut reads; `None` for the other kinds.
pub(super) fn flat_cut(s: &OperationSettings, tool: &Tool) -> Option<FlatCut> {
    let step = s.pocket.step_over.of(tool.diameter);
    let fixed = FlatCut {
        step,
        angle: RasterAngle::default(),
        // invariant: 0 is within the Leave's range
        leave: LeaveMm::new(0.0).unwrap_or_else(|| unreachable!()),
        style: Style::Inline,
    };
    match s.kind {
        OpKind::Face => Some(FlatCut {
            angle: s.flat.angle,
            ..fixed
        }),
        OpKind::Bore => Some(FlatCut {
            leave: s.pocket.leave,
            ..fixed
        }),
        OpKind::Dogbone => Some(FlatCut {
            style: s.flat.style,
            ..fixed
        }),
        OpKind::Chamfer => Some(FlatCut { step: 0.0, ..fixed }),
        _ => None,
    }
}

/// The loops of a flat or round kind on `outlines`; `None` for another kind.
pub(super) fn loops(
    kind: OpKind,
    flat: Option<FlatCut>,
    outlines: &[ItemOutline],
    (radius, side, tip): (f64, Side, f64),
) -> Option<ItemLoops> {
    let f = flat?;
    Some(match kind {
        OpKind::Face => face_item(outlines, radius, f.step, f.angle),
        OpKind::Bore => bore_item(outlines, radius, f.step, f.leave),
        OpKind::Dogbone => dogbone_item(outlines, radius, f.step, f.style),
        OpKind::Chamfer => chamfer_item(outlines, side, tip / 2.0),
        _ => return None,
    })
}

fn circle(centre: Point, r: f64) -> Vec<Point> {
    let step = 2.0 * libm::acos(1.0 - (0.008 / r.max(0.01)).min(1.0));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    // invariant: at least 8 and a few thousand sides
    let n = (std::f64::consts::TAU / step.max(1e-3)).ceil().max(8.0) as u32;
    (0..n)
        .map(|k| {
            let a = f64::from(k) * std::f64::consts::TAU / f64::from(n);
            Point::new(centre.x + r * libm::cos(a), centre.y + r * libm::sin(a))
        })
        .collect()
}

/// The tool lines of `loops`: each as a polyline and whether it is closed.
pub(super) fn lines(loops: &ItemLoops) -> Option<Vec<(Vec<Point>, bool)>> {
    Some(match loops {
        ItemLoops::Raster(r) => {
            let mut out: Vec<(Vec<Point>, bool)> = Vec::new();
            for (i, s) in r.spans.iter().enumerate() {
                if s.linked && i > 0 {
                    out.push((vec![r.spans[i - 1].to, s.from], false));
                }
                out.push((vec![s.from, s.to], false));
            }
            out.extend(r.contours.iter().map(|c| (c.clone(), true)));
            out
        }
        ItemLoops::Bore(b) => b
            .radii
            .iter()
            .map(|&r| (circle(b.centre, r), true))
            .collect(),
        ItemLoops::Slot(s) => {
            let mut out: Vec<(Vec<Point>, bool)> =
                s.rings.iter().map(|r| (r.to_vec(), true)).collect();
            if let Some(first) = s.rings.first() {
                out.extend(
                    first
                        .iter()
                        .zip(&s.reliefs)
                        .filter(|(c, r)| c.vector_to(**r).length() > 1e-6)
                        .map(|(c, r)| (vec![*c, *r], false)),
                );
            }
            out
        }
        _ => return None,
    })
}

/// The rings bounding the area `loops` cut with a tool of radius `radius` and a cut `width` wide
/// at Z 0 (a Chamfer's V-bit band); `None` for the other loops.
pub(super) fn band(loops: &ItemLoops, radius: f64, width: f64) -> Option<Vec<Vec<Point>>> {
    let pieces: Vec<(Vec<Point>, bool)> = match loops {
        ItemLoops::Loops(l) => {
            let pieces: Vec<_> = l.iter().flat_map(cut_pieces).collect();
            return Some(band_of_pieces(&pieces, width));
        }
        ItemLoops::Bore(b) => return Some(vec![circle(b.centre, b.radii[0] + radius)]),
        ItemLoops::Raster(_) | ItemLoops::Slot(_) => lines(loops)?,
        _ => return None,
    };
    Some(band_of_pieces(&pieces, 2.0 * radius))
}
