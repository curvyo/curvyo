//! The canvas dashes of a stroke whose pattern is fitted to its corners
//! (`specs/0180-dash-corners` `adrs.md` decision 6): the pieces `curvyo-geometry-core` fits, as
//! `lyon` sub-paths, under the same limits as the unfitted walk of `dash.rs`.

use curvyo_document_core::{DashPattern, Length, LineCap};
use curvyo_geometry_core::{DashPiece, Outline, OutlineTriple, fitted_dash_pieces};
use kurbo::PathSeg;
use lyon::math::point;
use lyon::path::Path;

use crate::dash::{DashBudget, MAX_DASHES_PER_OBJECT, MIN_DASH_PERIOD_PX};
use crate::stroke::{OutlineRef, build_path};

/// The fitted dashed version of each outline of **one object**, or `None` to draw it solid: the
/// rules of `dash::dashed_object` (a solid pattern, a period under [`MIN_DASH_PERIOD_PX`] on
/// screen, a width past the display cap, more dashes than the object or the frame may draw). An
/// outline the fit draws solid (a closed one its dashes cover whole) keeps its solid path.
pub(crate) fn fitted_dashed_object(
    outlines: &[OutlineRef<'_>],
    pattern: &DashPattern,
    cap: LineCap,
    width_mm: f64,
    scale: f64,
    budget: &mut DashBudget,
) -> Option<Vec<Path>> {
    let ratios: f64 = pattern.as_slice().iter().sum();
    let walked = if pattern.as_slice().len() % 2 == 1 {
        2.0 * ratios
    } else {
        ratios
    };
    let usable = width_mm.is_finite()
        && width_mm > 0.0
        && width_mm <= crate::artwork::MAX_DISPLAY_STROKE_WIDTH_MM
        && !pattern.as_slice().is_empty();
    let period_px = walked * width_mm * scale;
    if !usable || period_px.is_nan() || period_px < MIN_DASH_PERIOD_PX {
        return None;
    }
    let width = Length::from_mm(width_mm);
    let mut drawn = 0_usize;
    let mut parts = Vec::with_capacity(outlines.len());
    for outline in outlines.iter().filter(|outline| outline.anchors.len() >= 2) {
        let triples: Vec<OutlineTriple> = outline
            .anchors
            .iter()
            .map(|a| (a.point, a.handle_in, a.handle_out))
            .collect();
        let fitted =
            fitted_dash_pieces(Outline::new(&triples, outline.closed), pattern, width, cap);
        match fitted {
            Some(pieces) => {
                drawn += pieces.len();
                parts.push(lyon_path(&pieces, width_mm));
            }
            None => parts.extend(build_path(outline.anchors, outline.closed)),
        }
    }
    if drawn > MAX_DASHES_PER_OBJECT || drawn > budget.remaining() {
        return None;
    }
    budget.spend(drawn);
    Some(parts)
}

/// The `pieces` as one path of open sub-paths; a dot is a segment of two thousandths of the width
/// along the outline, so a round or square cap draws it (as `dash_walk.rs` draws a dot).
#[allow(clippy::cast_possible_truncation)] // `lyon` takes `f32`
fn lyon_path(pieces: &[DashPiece], width_mm: f64) -> Path {
    let p = |q: kurbo::Point| point(q.x as f32, q.y as f32);
    let mut builder = Path::builder();
    for piece in pieces {
        match piece {
            DashPiece::Dash(chain) => {
                let Some(first) = chain.first() else {
                    continue;
                };
                builder.begin(p(kurbo::ParamCurve::start(first)));
                for segment in chain {
                    match *segment {
                        PathSeg::Line(line) => builder.line_to(p(line.p1)),
                        PathSeg::Quad(quad) => builder.quadratic_bezier_to(p(quad.p1), p(quad.p2)),
                        PathSeg::Cubic(c) => builder.cubic_bezier_to(p(c.p1), p(c.p2), p(c.p3)),
                    };
                }
                builder.end(false);
            }
            DashPiece::Dot { at, ahead } => {
                let half = *ahead * (width_mm * 0.001);
                builder.begin(p(*at - half));
                builder.line_to(p(*at + half));
                builder.end(false);
            }
        }
    }
    builder.build()
}

#[cfg(test)]
mod tests {
    use curvyo_document_core::{
        AnchorId, AnchorSnapshot, LineJoin, Markers, NewAnchor, Point, Tolerance,
    };
    use curvyo_geometry_core::{StrokeShape, contains_point_in_outlines, stroke_outline};
    use lyon::path::Event;

    use super::*;

    fn corner(id: u64, x: f64, y: f64) -> AnchorSnapshot {
        NewAnchor::corner(AnchorId::new(1, id), Point::new(x, y))
    }

    /// The ends of every canvas dash (all straight here): its first two and last two points.
    fn dash_ends(path: &Path) -> Vec<(Point, Point, Point, Point)> {
        let q = |v: lyon::math::Point| Point::new(f64::from(v.x), f64::from(v.y));
        let mut dashes: Vec<Vec<Point>> = Vec::new();
        for event in path {
            match event {
                Event::Begin { at } => dashes.push(vec![q(at)]),
                Event::Line { to, .. } => dashes.last_mut().unwrap().push(q(to)),
                _ => {}
            }
        }
        dashes
            .iter()
            .map(|p| (p[0], p[1], p[p.len() - 2], p[p.len() - 1]))
            .collect()
    }

    /// Criterion 12 of `specs/0180-dash-corners`: the canvas and the laser job's Stroke burn (the
    /// stroke outline, `0166`) dash the same outline at the same places, within 0.01 mm.
    #[test]
    fn the_canvas_dashes_end_where_the_jobs_stroke_outline_ends() {
        let anchors = [
            corner(1, 0.0, 0.0),
            corner(2, 47.0, 0.0),
            corner(3, 47.0, 23.0),
        ];
        let pattern = DashPattern::new(vec![6.0, 4.0]).unwrap();
        let canvas = fitted_dashed_object(
            &[OutlineRef {
                anchors: &anchors,
                closed: false,
            }],
            &pattern,
            LineCap::Butt,
            1.0,
            10.0,
            &mut DashBudget::per_frame(),
        )
        .unwrap();
        let ends = dash_ends(&canvas[0]);
        let triples: Vec<OutlineTriple> = anchors
            .iter()
            .map(|a| (a.point, a.handle_in, a.handle_out))
            .collect();
        let job = stroke_outline(
            &[Outline::new(&triples, false)],
            &StrokeShape {
                width: Length::from_mm(1.0),
                join: LineJoin::Miter,
                cap: LineCap::Butt,
                dash: pattern,
                markers: Markers::default(),
                dash_fit: true,
            },
            Tolerance::from_mm(0.01),
        )
        .unwrap();
        let rings: Vec<Vec<OutlineTriple>> = job
            .outlines()
            .iter()
            .map(|ring| {
                ring.iter()
                    .map(|a| (a.point, a.handle_in, a.handle_out))
                    .collect()
            })
            .collect();
        let region: Vec<Outline<'_>> = rings.iter().map(|r| Outline::new(r, true)).collect();
        assert_eq!(rings.len(), ends.len(), "one burnt piece per canvas dash");
        let inside = |p: Point| contains_point_in_outlines(&region, p);
        let step = |from: Point, to: Point, by: f64| {
            let (dx, dy) = (to.x - from.x, to.y - from.y);
            let length = libm::hypot(dx, dy);
            Point::new(from.x + dx / length * by, from.y + dy / length * by)
        };
        for (start, second, before_end, end) in ends {
            // 0.01 mm inside each dash end is burnt, 0.01 mm outside is not.
            assert!(inside(step(start, second, 0.01)), "{start:?}");
            assert!(!inside(step(start, second, -0.01)), "{start:?}");
            assert!(inside(step(end, before_end, 0.01)), "{end:?}");
            assert!(!inside(step(end, before_end, -0.01)), "{end:?}");
        }
    }
}
