//! What an Ink/Stitch glyph looks like on a page that does not sew (`specs/0160-embroidery`
//! criterion 162): a satin as the area between its two rails, a fill as its area, a running
//! stitch as a stroke of thread width, all closed and wound alike so they fill as one.

use kurbo::{BezPath, Cap, Join, ParamCurve, PathEl, PathSeg, Shape, Stroke, StrokeOpts};

use super::glyph::{StitchElementKind, StitchGlyph};
use crate::outline::GlyphOutline;

/// The width a running stitch is drawn at, in mm at the font's own size (a thread).
pub(super) const RUN_WIDTH_MM: f64 = 0.4;
/// The stroke outline's accuracy in em.
const STROKE_TOLERANCE: f64 = 1e-4;

/// The subpaths of `path`, each its own path.
fn subpaths(path: &BezPath) -> Vec<BezPath> {
    let mut out: Vec<BezPath> = Vec::new();
    for el in path.elements() {
        if matches!(el, PathEl::MoveTo(_)) || out.is_empty() {
            out.push(BezPath::new());
        }
        if let Some(last) = out.last_mut() {
            last.push(*el);
        }
    }
    out.retain(|p| p.elements().len() > 1);
    out
}

/// `path` (one subpath) run backwards.
fn reversed(path: &BezPath) -> BezPath {
    let segments: Vec<PathSeg> = path.segments().collect();
    let mut out = BezPath::new();
    for (k, seg) in segments.iter().rev().enumerate() {
        let seg = seg.reverse();
        if k == 0 {
            out.move_to(seg.start());
        }
        match seg {
            PathSeg::Line(l) => out.line_to(l.p1),
            PathSeg::Quad(q) => out.quad_to(q.p1, q.p2),
            PathSeg::Cubic(c) => out.curve_to(c.p1, c.p2, c.p3),
        }
    }
    out
}

fn closed(path: &BezPath) -> BezPath {
    let mut out = path.clone();
    if !matches!(out.elements().last(), Some(PathEl::ClosePath)) {
        out.close_path();
    }
    out
}

/// The length of `path` as the chords of 32 equal parameter steps per segment: only `+ - * /` and
/// `sqrt`, so it is the same on every system, and a mirrored copy gets bit-identical length.
fn rail_length(path: &BezPath) -> f64 {
    const STEPS: u32 = 32;
    let mut total = 0.0;
    for seg in path.segments() {
        let mut last = seg.start();
        for k in 1..=STEPS {
            let at = seg.eval(f64::from(k) / f64::from(STEPS));
            total += (at - last).hypot();
            last = at;
        }
    }
    total
}

/// The area between the two longest subpaths of a satin, rails turned to run alike. Rails of equal
/// length (a mirrored pair is the usual case) keep their order: the sort is stable.
fn satin_area(path: &BezPath) -> Vec<BezPath> {
    let mut parts = subpaths(path);
    let keys: Vec<f64> = parts.iter().map(rail_length).collect();
    let mut order: Vec<usize> = (0..parts.len()).collect();
    order.sort_by(|a, b| keys[*b].total_cmp(&keys[*a]));
    parts = order.into_iter().map(|i| parts[i].clone()).collect();
    let [first, second, ..] = parts.as_slice() else {
        return parts.iter().map(closed).collect();
    };
    let ends = |p: &BezPath| {
        let segs: Vec<PathSeg> = p.segments().collect();
        segs.first()
            .zip(segs.last())
            .map(|(a, b)| (a.start(), b.end()))
    };
    let (Some((a0, a1)), Some((b0, b1))) = (ends(first), ends(second)) else {
        return Vec::new();
    };
    let second = if a0.distance(b0) + a1.distance(b1) > a0.distance(b1) + a1.distance(b0) {
        reversed(second)
    } else {
        second.clone()
    };
    let mut area = first.clone();
    for el in reversed(&second).elements() {
        match el {
            PathEl::MoveTo(p) => area.line_to(*p),
            other => area.push(*other),
        }
    }
    area.close_path();
    vec![area]
}

/// `rings` of one element turned so its largest ring winds positively.
fn wound(rings: Vec<BezPath>) -> Vec<BezPath> {
    let largest = rings
        .iter()
        .map(Shape::area)
        .max_by(|a, b| a.abs().total_cmp(&b.abs()))
        .unwrap_or(0.0);
    if largest >= 0.0 {
        rings
    } else {
        rings.iter().map(|r| closed(&reversed(r))).collect()
    }
}

/// The drawn shapes of `glyph` in em units; runs `run_width` em wide.
pub(super) fn glyph_shapes(glyph: &StitchGlyph, run_width: f64) -> GlyphOutline {
    let mut path = BezPath::new();
    for element in &glyph.elements {
        let rings = match element.kind {
            StitchElementKind::Fill => subpaths(&element.path).iter().map(closed).collect(),
            StitchElementKind::Satin => satin_area(&element.path),
            StitchElementKind::Run => {
                let style = Stroke::new(run_width)
                    .with_caps(Cap::Round)
                    .with_join(Join::Round);
                let outline = kurbo::stroke(
                    element.path.iter(),
                    &style,
                    &StrokeOpts::default(),
                    STROKE_TOLERANCE,
                );
                subpaths(&outline).iter().map(closed).collect()
            }
        };
        for ring in wound(rings) {
            path.extend(ring.elements().iter().copied());
        }
    }
    // Glyph outlines hold no quadratics (`outline.rs`): raise each one exactly.
    let mut last = kurbo::Point::ZERO;
    let mut cubic = BezPath::new();
    for el in path.elements() {
        match *el {
            PathEl::QuadTo(c, p) => {
                cubic.curve_to(
                    last + (c - last) * (2.0 / 3.0),
                    p + (c - p) * (2.0 / 3.0),
                    p,
                );
            }
            other => cubic.push(other),
        }
        if let Some(end) = el.end_point() {
            last = end;
        }
    }
    let path = cubic;
    let finite = path.elements().iter().all(|el| {
        el.end_point()
            .is_none_or(|p| p.x.is_finite() && p.y.is_finite())
    });
    GlyphOutline {
        path: if finite { path } else { BezPath::new() },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rail(sign: f64, y0: f64) -> BezPath {
        let mut p = BezPath::new();
        p.move_to((sign * 1.0, y0));
        p.curve_to(
            (sign * 3.0, y0 + 2.0),
            (sign * 1.5, y0 + 6.0),
            (sign * 4.0, y0 + 9.0),
        );
        p
    }

    fn two(a: &BezPath, b: &BezPath) -> BezPath {
        let mut p = a.clone();
        p.extend(b.elements().iter().copied());
        p
    }

    fn start(area: &[BezPath]) -> kurbo::Point {
        match area[0].elements()[0] {
            PathEl::MoveTo(p) => p,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn mirrored_rails_have_the_same_length_to_the_bit() {
        assert_eq!(
            rail_length(&rail(1.0, 0.0)).to_bits(),
            rail_length(&rail(-1.0, 0.0)).to_bits()
        );
    }

    #[test]
    fn mirrored_rails_keep_their_order_whichever_comes_first() {
        let (left, right) = (rail(-1.0, 0.0), rail(1.0, 0.0));
        assert_eq!(
            start(&satin_area(&two(&left, &right))),
            kurbo::Point::new(-1.0, 0.0)
        );
        assert_eq!(
            start(&satin_area(&two(&right, &left))),
            kurbo::Point::new(1.0, 0.0)
        );
    }

    #[test]
    fn the_longer_rail_comes_first_and_a_line_is_measured_exactly() {
        let mut line = BezPath::new();
        line.move_to((0.0, 0.0));
        line.line_to((3.0, 4.0));
        assert!((rail_length(&line) - 5.0).abs() < 1e-12);
        let (short, long) = (rail(1.0, 0.0), rail(5.0, 0.0));
        assert_eq!(
            start(&satin_area(&two(&short, &long))),
            kurbo::Point::new(5.0, 0.0)
        );
    }
}
