//! The tool centre loops of a Profile operation on one item (`specs/0161-cnc-output` criteria 6,
//! 7 and 34, `adrs.md` CN3, CN11, CN14): the item's filled region offset by the tool radius,
//! outward for Outside and inward for Inside, with round joins, flattened; On the line the
//! outlines themselves, open ones included.

use curvyo_document_core::{DashPattern, Length, LineCap, LineJoin, Markers, Point, Tolerance};
use curvyo_geometry_core::{
    OffsetAnchor, OffsetError, OffsetJoin, Outline, OutlineTriple, StrokeShape, flatten_outline,
    offset, outline_nesting, signed_area_mm2, stroke_outline,
};

use crate::operation::Side;

/// The offset's distance from the exact curve, in mm: half of the 0.01 mm budget (criterion 6).
pub const OFFSET_TOLERANCE_MM: f64 = 0.004;
/// The flattening's distance from the offset curve, in mm: the other half less the rounding.
pub const FLATTEN_TOLERANCE_MM: f64 = 0.004;

/// One outline of an item in page mm.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemOutline {
    /// The anchors `(point, handle in, handle out)` in path order.
    pub anchors: Vec<OutlineTriple>,
    /// Whether it is closed.
    pub closed: bool,
}

/// One tool-centre path in page mm: a closed loop, or an open groove On the line.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolLoop {
    /// The polyline; a closed one does not repeat its first point.
    pub points: Vec<Point>,
    /// Whether it bounds the offset region from outside (else it bounds a hole); an open path
    /// counts as outer.
    pub outer: bool,
    /// Whether it is closed.
    pub closed: bool,
    /// The tab lifts on it (`crate::profile_tabs`, criterion 50): none from the offset.
    pub lifts: Vec<crate::profile_tabs::TabLift>,
}

/// What an operation makes of one item.
#[derive(Debug, Clone, PartialEq)]
pub enum ItemLoops {
    /// A Profile's tool-centre paths, ordered by the job.
    Loops(Vec<ToolLoop>),
    /// A Pocket's rings in run order, outside in (`crate::pocket`).
    Rings(crate::pocket::PocketRings),
    /// A Drill's point: the item's bounding-box centre (`crate::drill`).
    Point(crate::drill::DrillPoint),
    /// A V-carve's tip paths (`crate::vcarve`).
    Carve(crate::vcarve::VCarve),
    /// An Adaptive or Plunge Pocket's paths and holes (`crate::clearing`).
    Cleared(crate::clearing::Cleared),
    /// A Face's raster lines (`crate::face`).
    Raster(crate::face::Raster),
    /// A Bore's rings (`crate::bore`).
    Bore(crate::bore::BoreRings),
    /// A Dogbone slot's rings and reliefs (`crate::dogbone`).
    Slot(crate::dogbone::SlotRings),
    /// A Face, Bore, Chamfer or Dogbone slot item that is skipped, with the reason.
    Skipped(crate::job_moves::Skip),
    /// The item has an open outline: not milled (criterion 6).
    OpenPath,
    /// A piece of the region vanishes under the tool (criterion 7).
    TooNarrow,
    /// A Pocket's Offset leaves nothing of the item (criterion 147).
    Gone,
}

/// `anchors` run the other way round.
fn reversed(anchors: &[OutlineTriple]) -> Vec<OutlineTriple> {
    anchors.iter().rev().map(|&(p, i, o)| (p, o, i)).collect()
}

/// The outlines oriented by nesting depth (CN11, Proposal): shapes positive, holes negative, so
/// the region they paint is the item's even-odd fill.
pub(crate) fn oriented(outlines: &[ItemOutline]) -> Vec<Vec<OutlineTriple>> {
    let views: Vec<Outline<'_>> = outlines
        .iter()
        .map(|o| Outline::new(&o.anchors, true))
        .collect();
    let nesting = outline_nesting(&views);
    let tolerance = Tolerance::from_mm(FLATTEN_TOLERANCE_MM);
    outlines
        .iter()
        .zip(nesting)
        .map(|(o, n)| {
            let area = signed_area_mm2(&flatten_outline(&o.anchors, true, tolerance));
            let want_positive = n.depth.is_multiple_of(2);
            if (area > 0.0) == want_positive {
                o.anchors.clone()
            } else {
                reversed(&o.anchors)
            }
        })
        .collect()
}

/// The flattened polyline of `anchors`, closed ones without their repeated first point.
pub(crate) fn polyline(anchors: &[OutlineTriple], closed: bool, tolerance: f64) -> Vec<Point> {
    let mut points = flatten_outline(anchors, closed, Tolerance::from_mm(tolerance));
    if closed && points.len() > 1 && points.first() == points.last() {
        points.pop();
    }
    points
}

/// The triples of an offset result's outline.
pub(crate) fn triples(outline: &[OffsetAnchor]) -> Vec<OutlineTriple> {
    outline
        .iter()
        .map(|a| (a.point, a.handle_in, a.handle_out))
        .collect()
}

/// On the line (criterion 34): every outline is its own tool-centre path, open ones included;
/// a closed one is outer at an even nesting depth.
fn on_line_loops(outlines: &[ItemOutline]) -> ItemLoops {
    let views: Vec<Outline<'_>> = outlines
        .iter()
        .map(|o| Outline::new(&o.anchors, o.closed))
        .collect();
    let nesting = outline_nesting(&views);
    let loops = outlines
        .iter()
        .zip(nesting)
        .map(|(o, n)| {
            let mut points = polyline(&o.anchors, o.closed, FLATTEN_TOLERANCE_MM);
            if o.closed {
                // Each loop region-positive at its depth, as an offset's result is.
                let positive = n.depth.is_multiple_of(2);
                if (signed_area_mm2(&points) > 0.0) != positive {
                    points.reverse();
                }
            }
            ToolLoop {
                points,
                outer: !o.closed || n.depth.is_multiple_of(2),
                closed: o.closed,
                lifts: Vec::new(),
            }
        })
        .filter(|l| l.points.len() > 1)
        .collect();
    ItemLoops::Loops(loops)
}

/// The tool-centre loops of `outlines` on `side` with a tool of radius `radius_mm`.
#[must_use]
pub fn profile_loops(outlines: &[ItemOutline], side: Side, radius_mm: f64) -> ItemLoops {
    if side == Side::OnLine {
        return on_line_loops(outlines);
    }
    if outlines.iter().any(|o| !o.closed) {
        return ItemLoops::OpenPath;
    }
    let anchors = oriented(outlines);
    let operand: Vec<Outline<'_>> = anchors.iter().map(|a| Outline::new(a, true)).collect();
    let distance = match side {
        Side::Inside => -radius_mm,
        Side::Outside | Side::OnLine => radius_mm,
    };
    let result = offset(
        &operand,
        Length::from_mm(distance),
        OffsetJoin::Round,
        Tolerance::from_mm(OFFSET_TOLERANCE_MM),
    );
    let outlines_out = match result {
        Ok(result) => result.into_outlines(),
        Err(OffsetError::Empty) => return ItemLoops::TooNarrow,
        Err(_) => return ItemLoops::Loops(Vec::new()),
    };
    if outlines_out.len() < operand.len() {
        return ItemLoops::TooNarrow;
    }
    let tolerance = Tolerance::from_mm(FLATTEN_TOLERANCE_MM);
    let loops = outlines_out
        .iter()
        .map(|outline| {
            let triples: Vec<OutlineTriple> = outline
                .iter()
                .map(|a| (a.point, a.handle_in, a.handle_out))
                .collect();
            let points = flatten_outline(&triples, true, tolerance);
            let outer = signed_area_mm2(&points) > 0.0;
            ToolLoop {
                points,
                outer,
                closed: true,
                lifts: Vec::new(),
            }
        })
        .collect();
    ItemLoops::Loops(loops)
}

/// The tolerance of the band's offset edge in the Operations view, mm (`adrs.md` CN12: within
/// 0.008 mm of the exact edge).
pub const BAND_TOLERANCE_MM: f64 = 0.008;

/// The rings that bound the band a Profile's tool sweeps on `outlines` with a tool of radius
/// `radius_mm` (`adrs.md` CN13, CN20, lead decision 2026-11-29), each closed and not repeating
/// its first point, filled by the even-odd rule: Outside the item's own outlines and their offset
/// by the tool's diameter outward, Inside the same inward, On the line the offsets by the radius
/// either way (an item with an open path: the stroke of the tool's width with round caps). Empty
/// for an open item off the line; where the inward offset leaves nothing the band is the whole
/// region.
#[must_use]
pub fn band_rings(outlines: &[ItemOutline], side: Side, radius_mm: f64) -> Vec<Vec<Point>> {
    let edge = BAND_TOLERANCE_MM / 2.0;
    if side == Side::OnLine && outlines.iter().any(|o| !o.closed) {
        let views: Vec<Outline<'_>> = outlines
            .iter()
            .map(|o| Outline::new(&o.anchors, o.closed))
            .collect();
        let shape = StrokeShape {
            width: Length::from_mm(2.0 * radius_mm),
            join: LineJoin::Round,
            cap: LineCap::Round,
            dash: DashPattern::default(),
            markers: Markers::default(),
            dash_fit: false,
        };
        return stroke_outline(&views, &shape, Tolerance::from_mm(edge + 0.002)).map_or_else(
            |_| Vec::new(),
            |result| {
                result
                    .outlines()
                    .iter()
                    .map(|o| polyline(&triples(o), true, edge))
                    .collect()
            },
        );
    }
    if outlines.iter().any(|o| !o.closed) {
        return Vec::new();
    }
    let anchors = oriented(outlines);
    let operand: Vec<Outline<'_>> = anchors.iter().map(|a| Outline::new(a, true)).collect();
    let rings_of = |distance: f64| -> Vec<Vec<Point>> {
        offset(
            &operand,
            Length::from_mm(distance),
            OffsetJoin::Round,
            Tolerance::from_mm(edge),
        )
        .map(|result| {
            result
                .outlines()
                .iter()
                .map(|o| polyline(&triples(o), true, edge))
                .collect()
        })
        .unwrap_or_default()
    };
    let (mut rings, distances) = match side {
        Side::Outside => (own_rings(outlines), [Some(2.0 * radius_mm), None]),
        Side::Inside => (own_rings(outlines), [Some(-2.0 * radius_mm), None]),
        Side::OnLine => (Vec::new(), [Some(radius_mm), Some(-radius_mm)]),
    };
    for distance in distances.into_iter().flatten() {
        rings.extend(rings_of(distance));
    }
    rings
}

/// The rings of the band `width` mm wide the tool cuts at Z 0 along `pieces` (open or closed
/// polylines in page mm) with round ends: the band of a Profile with tabs (criterion 55).
#[must_use]
pub fn band_of_pieces(pieces: &[(Vec<Point>, bool)], width: f64) -> Vec<Vec<Point>> {
    let edge = BAND_TOLERANCE_MM / 2.0;
    let anchors: Vec<(Vec<OutlineTriple>, bool)> = pieces
        .iter()
        .map(|(points, closed)| {
            let triples = points
                .iter()
                .map(|&p| {
                    (
                        p,
                        curvyo_document_core::Vec2::ZERO,
                        curvyo_document_core::Vec2::ZERO,
                    )
                })
                .collect();
            (triples, *closed)
        })
        .collect();
    let views: Vec<Outline<'_>> = anchors.iter().map(|(a, c)| Outline::new(a, *c)).collect();
    let shape = StrokeShape {
        width: Length::from_mm(width),
        join: LineJoin::Round,
        cap: LineCap::Round,
        dash: DashPattern::default(),
        markers: Markers::default(),
        dash_fit: false,
    };
    stroke_outline(&views, &shape, Tolerance::from_mm(edge + 0.002)).map_or_else(
        |_| Vec::new(),
        |result| {
            result
                .outlines()
                .iter()
                .map(|o| polyline(&triples(o), true, edge))
                .collect()
        },
    )
}

/// The band a tool of radius `radius_mm` cuts `width` mm wide at Z 0 on `side` (criterion 55): a
/// ball end mill above its radius or a V-bit cut narrower than their diameter, centred on the
/// tool-centre path; the full diameter is [`band_rings`].
#[must_use]
pub fn band_rings_of_width(
    outlines: &[ItemOutline],
    side: Side,
    radius_mm: f64,
    width: f64,
) -> Vec<Vec<Point>> {
    if width >= 2.0 * radius_mm - 1e-9 {
        return band_rings(outlines, side, radius_mm);
    }
    if side == Side::OnLine {
        return band_rings(outlines, side, width / 2.0);
    }
    if outlines.iter().any(|o| !o.closed) {
        return Vec::new();
    }
    let edge = BAND_TOLERANCE_MM / 2.0;
    let anchors = oriented(outlines);
    let operand: Vec<Outline<'_>> = anchors.iter().map(|a| Outline::new(a, true)).collect();
    let sign = if side == Side::Inside { -1.0 } else { 1.0 };
    [radius_mm - width / 2.0, radius_mm + width / 2.0]
        .into_iter()
        .flat_map(|d| {
            offset(
                &operand,
                Length::from_mm(sign * d),
                OffsetJoin::Round,
                Tolerance::from_mm(edge),
            )
            .map(|result| {
                result
                    .outlines()
                    .iter()
                    .map(|o| polyline(&triples(o), true, edge))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
        })
        .collect()
}

/// The item's own outlines flattened, as band rings.
fn own_rings(outlines: &[ItemOutline]) -> Vec<Vec<Point>> {
    outlines
        .iter()
        .map(|o| polyline(&o.anchors, true, FLATTEN_TOLERANCE_MM))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use curvyo_document_core::Vec2;

    fn polygon(points: &[(f64, f64)]) -> ItemOutline {
        ItemOutline {
            anchors: points
                .iter()
                .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
                .collect(),
            closed: true,
        }
    }

    #[test]
    fn the_band_of_a_square_outside_is_the_square_and_its_offset_by_the_diameter() {
        let square = polygon(&[(0.0, 0.0), (50.0, 0.0), (50.0, 30.0), (0.0, 30.0)]);
        let rings = band_rings(&[square], Side::Outside, 1.5);
        assert_eq!(rings.len(), 2);
        let xs = |r: &Vec<Point>| r.iter().map(|p| p.x).fold(f64::NEG_INFINITY, f64::max);
        assert!((xs(&rings[0]) - 50.0).abs() < 1e-9);
        assert!((xs(&rings[1]) - 53.0).abs() < 0.01, "{}", xs(&rings[1]));
    }

    #[test]
    fn c34_on_the_line_the_tool_centre_is_the_outline_and_takes_open_paths() {
        let square = polygon(&[(0.0, 0.0), (50.0, 0.0), (50.0, 30.0), (0.0, 30.0)]);
        let ItemLoops::Loops(l) = profile_loops(std::slice::from_ref(&square), Side::OnLine, 1.5)
        else {
            panic!()
        };
        assert_eq!(l.len(), 1);
        assert!(l[0].closed && l[0].outer);
        let mut want: Vec<Point> = square.anchors.iter().map(|a| a.0).collect();
        let mut got = l[0].points.clone();
        let key = |p: &Point| (p.x.to_bits(), p.y.to_bits());
        want.sort_by_key(key);
        got.sort_by_key(key);
        assert_eq!(got, want);
        let mut line = polygon(&[(0.0, 0.0), (100.0, 0.0)]);
        line.closed = false;
        let ItemLoops::Loops(l) = profile_loops(std::slice::from_ref(&line), Side::OnLine, 1.5)
        else {
            panic!()
        };
        assert_eq!(l[0].points, [Point::new(0.0, 0.0), Point::new(100.0, 0.0)]);
        assert!(!l[0].closed);
        // The band of an open groove: the stroke of the tool's width, round caps.
        let band = band_rings(&[line], Side::OnLine, 1.5);
        assert_eq!(band.len(), 1);
        let xs = band[0]
            .iter()
            .map(|p| p.x)
            .fold(f64::NEG_INFINITY, f64::max);
        assert!((xs - 101.5).abs() < 0.01, "{xs}");
        // A closed one: the offsets by the radius either way.
        let rings = band_rings(&[square], Side::OnLine, 1.5);
        assert_eq!(rings.len(), 2);
    }

    #[test]
    fn an_open_path_is_not_milled_and_a_narrow_slot_is_too_narrow() {
        let mut open = polygon(&[(0.0, 0.0), (10.0, 0.0)]);
        open.closed = false;
        assert_eq!(
            profile_loops(&[open], Side::Outside, 1.0),
            ItemLoops::OpenPath
        );
        let slot = polygon(&[(0.0, 0.0), (20.0, 0.0), (20.0, 2.0), (0.0, 2.0)]);
        assert_eq!(
            profile_loops(&[slot], Side::Inside, 1.5875),
            ItemLoops::TooNarrow
        );
    }
}
