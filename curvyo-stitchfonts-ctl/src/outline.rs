//! A stitch glyph's drawn shapes as TrueType contours (`specs/0160-embroidery` criterion 172,
//! `adrs.md` EM64): flattened, overlaps merged by the nonzero union, rounded to integer font
//! units with y up, outer contours clockwise.

use curvyo_document_core::{Point, Tolerance, Vec2};
use curvyo_geometry_core::{BooleanOp, Outline, OutlineTriple, boolean};
use kurbo::{Affine, BezPath, PathEl};

/// The flattening accuracy in output font units (EM64).
const FLATTEN_UNITS: f64 = 0.25;
/// The simplification of a glyph over the point limit, in font units (EM64).
const SIMPLIFY_UNITS: f64 = 0.5;
/// The most points a `glyf` glyph has here: text-core's limit, so the app draws every glyph.
pub const MAX_POINTS: usize = curvyo_text_core::limits::MAX_GLYPH_POINTS;

/// One contour: integer points in font units, y up, not repeating its first point.
pub type Contour = Vec<(i32, i32)>;

/// Why a glyph cannot be written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutlineError {
    /// Over the point limit after simplification, or outside the `i16` range.
    TooComplex,
}

/// The subpaths of `path` flattened within [`FLATTEN_UNITS`], each a closed polygon.
fn polygons(path: &BezPath) -> Vec<Vec<OutlineTriple>> {
    let zero = Vec2 { x: 0.0, y: 0.0 };
    let mut out: Vec<Vec<OutlineTriple>> = Vec::new();
    curvyo_geometry_core::flatten_path(path.iter(), FLATTEN_UNITS, |el| match el {
        PathEl::MoveTo(p) => out.push(vec![(Point { x: p.x, y: p.y }, zero, zero)]),
        PathEl::LineTo(p) => {
            if let Some(last) = out.last_mut() {
                last.push((Point { x: p.x, y: p.y }, zero, zero));
            }
        }
        _ => {}
    });
    out.retain(|p| p.len() >= 3);
    out
}

/// Twice the signed area of `contour` (positive counter-clockwise with y up).
fn twice_area(contour: &[(i32, i32)]) -> i64 {
    let n = contour.len();
    (0..n)
        .map(|i| {
            let (a, b) = (contour[i], contour[(i + 1) % n]);
            i64::from(a.0) * i64::from(b.1) - i64::from(b.0) * i64::from(a.1)
        })
        .sum()
}

/// `points` without repeats and without points on the line between their neighbours.
fn cleaned(points: Vec<(i32, i32)>) -> Contour {
    let mut out: Contour = Vec::with_capacity(points.len());
    for p in points {
        if out.last() != Some(&p) {
            out.push(p);
        }
    }
    while out.len() > 1 && out.first() == out.last() {
        out.pop();
    }
    loop {
        let n = out.len();
        if n < 3 {
            return out;
        }
        let keep: Vec<bool> = (0..n)
            .map(|i| {
                let (a, b, c) = (out[(i + n - 1) % n], out[i], out[(i + 1) % n]);
                let cross = i64::from(b.0 - a.0) * i64::from(c.1 - a.1)
                    - i64::from(b.1 - a.1) * i64::from(c.0 - a.0);
                cross != 0
            })
            .collect();
        if keep.iter().all(|k| *k) {
            return out;
        }
        out = out
            .iter()
            .zip(&keep)
            .filter(|(_, k)| **k)
            .map(|(p, _)| *p)
            .collect();
    }
}

/// The glyph `path` (em units, y down, as text-core draws it) as contours in a font of
/// `units_per_em`: merged, rounded, y up, outer contours clockwise and holes counter-clockwise.
///
/// # Errors
/// [`OutlineError::TooComplex`] for a glyph over [`MAX_POINTS`] after simplification, or
/// outside the `i16` range.
pub fn glyph_contours(path: &BezPath, units_per_em: u16) -> Result<Vec<Contour>, OutlineError> {
    let scaled = Affine::scale(f64::from(units_per_em)) * path.clone();
    let parts = polygons(&scaled);
    let outlines: Vec<Outline<'_>> = parts.iter().map(|p| Outline::new(p, true)).collect();
    if outlines.is_empty() {
        return Ok(Vec::new());
    }
    let Ok(merged) = boolean(
        BooleanOp::Union,
        &[&outlines],
        Tolerance::from_mm(FLATTEN_UNITS),
    ) else {
        return Ok(Vec::new());
    };
    let mut contours = Vec::new();
    for polygon in merged.outlines() {
        let mut points = Vec::with_capacity(polygon.len());
        for p in polygon {
            let (x, y) = (p.x.round(), -p.y.round());
            if x.abs() > f64::from(i16::MAX) || y.abs() > f64::from(i16::MAX) {
                return Err(OutlineError::TooComplex);
            }
            // invariant: both are integers within the i16 range, checked above.
            #[allow(clippy::cast_possible_truncation)]
            points.push((x as i32, y as i32));
        }
        let contour = cleaned(points);
        if contour.len() >= 3 && twice_area(&contour) != 0 {
            contours.push(contour);
        }
    }
    let total: usize = contours.iter().map(Vec::len).sum();
    if total > MAX_POINTS {
        contours = contours.into_iter().map(|c| simplified(&c)).collect();
        contours.retain(|c| c.len() >= 3);
        if contours.iter().map(Vec::len).sum::<usize>() > MAX_POINTS {
            return Err(OutlineError::TooComplex);
        }
    }
    Ok(contours)
}

/// Distance of `p` from the segment `a`–`b`.
fn distance(p: (i32, i32), a: (i32, i32), b: (i32, i32)) -> f64 {
    let (px, py) = (f64::from(p.0), f64::from(p.1));
    let (ax, ay, bx, by) = (
        f64::from(a.0),
        f64::from(a.1),
        f64::from(b.0),
        f64::from(b.1),
    );
    let (dx, dy) = (bx - ax, by - ay);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 {
        (((px - ax) * dx + (py - ay) * dy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    libm::hypot(px - ax - t * dx, py - ay - t * dy)
}

/// `contour` simplified within [`SIMPLIFY_UNITS`] (Douglas–Peucker over the closed ring, split
/// at its first point and the point farthest from it).
fn simplified(contour: &Contour) -> Contour {
    let n = contour.len();
    let far = (1..n)
        .max_by(|&i, &j| {
            let d = |k: usize| {
                let (a, b) = (contour[0], contour[k]);
                i64::from(a.0 - b.0).pow(2) + i64::from(a.1 - b.1).pow(2)
            };
            d(i).cmp(&d(j))
        })
        .unwrap_or(0);
    let mut keep = vec![false; n];
    keep[0] = true;
    keep[far] = true;
    let mut stack = vec![(0, far), (far, n)];
    while let Some((from, to)) = stack.pop() {
        let end = contour[to % n];
        let worst = (from + 1..to)
            .map(|k| (k, distance(contour[k], contour[from], end)))
            .max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((k, d)) = worst
            && d > SIMPLIFY_UNITS
        {
            keep[k] = true;
            stack.push((from, k));
            stack.push((k, to));
        }
    }
    contour
        .iter()
        .zip(keep)
        .filter(|(_, k)| *k)
        .map(|(p, _)| *p)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x: f64, y: f64, side: f64) -> BezPath {
        let mut p = BezPath::new();
        p.move_to((x, y));
        p.line_to((x + side, y));
        p.line_to((x + side, y + side));
        p.line_to((x, y + side));
        p.close_path();
        p
    }

    /// EM64: two overlapping squares merge into one contour, wound clockwise with y up.
    #[test]
    fn overlaps_merge_and_outer_contours_run_clockwise() {
        let mut path = square(0.0, -0.5, 0.5);
        path.extend(square(0.25, -0.5, 0.5).iter());
        let contours = glyph_contours(&path, 1000).unwrap();
        assert_eq!(contours.len(), 1);
        assert_eq!(contours[0].len(), 4);
        assert!(twice_area(&contours[0]) < 0, "{:?}", contours[0]);
        assert!(contours[0].iter().all(|&(_, y)| (0..=500).contains(&y)));
    }

    /// EM64: a hole runs counter-clockwise.
    #[test]
    fn holes_run_counter_clockwise() {
        let mut path = square(0.0, -1.0, 1.0);
        let mut hole = BezPath::new();
        for (k, (x, y)) in [(0.25, -0.75), (0.25, -0.25), (0.75, -0.25), (0.75, -0.75)]
            .into_iter()
            .enumerate()
        {
            if k == 0 {
                hole.move_to((x, y));
            } else {
                hole.line_to((x, y));
            }
        }
        hole.close_path();
        path.extend(hole.iter());
        let contours = glyph_contours(&path, 1000).unwrap();
        let mut signs: Vec<bool> = contours.iter().map(|c| twice_area(c) > 0).collect();
        signs.sort_unstable();
        assert_eq!(signs, [false, true]);
    }

    /// EM64: a glyph over the `i16` range is too complex.
    #[test]
    fn a_glyph_outside_i16_is_reported() {
        assert_eq!(
            glyph_contours(&square(0.0, -40.0, 40.0), 1000),
            Err(OutlineError::TooComplex)
        );
    }

    /// EM64: a contour over the point limit is simplified within half a unit.
    #[test]
    fn a_dense_contour_is_simplified_within_half_a_unit() {
        let n = 70_000;
        #[allow(clippy::cast_possible_truncation)]
        let ring: Contour = (0..n)
            .map(|k| {
                let a = std::f64::consts::TAU * f64::from(k) / f64::from(n);
                (
                    (20_000.0 * libm::cos(a)).round() as i32,
                    (20_000.0 * libm::sin(a)).round() as i32,
                )
            })
            .collect();
        let simple = simplified(&ring);
        assert!(simple.len() < MAX_POINTS, "{}", simple.len());
        assert!(simple.len() > 100);
    }
}
