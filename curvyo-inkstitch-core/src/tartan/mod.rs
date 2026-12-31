// SPDX-License-Identifier: GPL-3.0-or-later
// Ported from Ink/Stitch `lib/stitches/tartan_fill.py` (`tartan_fill`, `_generate_tartan_lines`,
// `_split_warp_weft`, `_get_rotation_center`, `_get_dimensions`, `_get_tartan_color_segments`,
// `_get_segment_lines`, `_get_fill_stitch_groups`) and `lib/tartan/utils.py`
// (`stripes_to_shapes`, `_stripes_to_sett`, `_get_polygon`;
// https://github.com/inkstitch/inkstitch); Copyright (c) 2023 Authors (see git history); changed
// for Curvyo (see `NOTICE.md`).

//! The tartan fill (`specs/0160-embroidery` criterion 151, `adrs.md` EM51): a sett of coloured
//! stripes repeated across an area in both directions; diagonal rows alternate between the warp
//! (stripes across the area's width) and the weft (stripes across its height), and each row
//! takes the colour of the stripe it lies in. One run list per colour of the sett.

use kurbo::{Point, Vec2};

use crate::clip::{intersect, segment_inside};
use crate::polygon::Polygon;
use crate::running_stitch::{RUNNING_TOLERANCE, running_stitch};
use crate::tatami_fill::{Shape, TravelEnds, drawn_rows_travel};
use crate::{Angle, Mm};

/// One stripe of a sett: its colour (an index the caller gives meaning) and its width.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stripe {
    /// The colour's index.
    pub colour: usize,
    /// The stripe's width.
    pub width: Mm,
}

/// The numbers of a tartan fill.
#[derive(Debug, Clone, PartialEq)]
pub struct Tartan {
    /// The stripes, in order.
    pub sett: Vec<Stripe>,
    /// The sett mirrored at its last stripe, the pivots not repeated (upstream `symmetry`).
    pub symmetric: bool,
    /// The turn of the whole pattern (upstream `rotate`).
    pub angle: Angle,
    /// The spacing of the rows of one direction (warp or weft).
    pub row_spacing: Mm,
    /// The running stitch along each row and the travel.
    pub stitch_length: Mm,
}

/// The rows' angle to the stripes: upstream's default `tartan_angle`, -45 degrees.
const ROW_DEGREES: f64 = -45.0;

/// One run of the fill in one colour.
#[derive(Debug, Clone, PartialEq)]
pub struct TartanRun {
    /// The colour's index, as the sett names it.
    pub colour: usize,
    /// The needle points in mm.
    pub run: Vec<Point>,
}

/// The full sett (upstream `_stripes_to_sett`): mirrored when symmetric, without repeating its
/// first and last stripe; stripes without width left out.
fn full_sett(t: &Tartan) -> Vec<Stripe> {
    let mut sett: Vec<Stripe> = t
        .sett
        .iter()
        .copied()
        .filter(|s| s.width.get() > 0.0)
        .collect();
    if t.symmetric && sett.len() > 2 {
        let mirrored: Vec<Stripe> = sett[1..sett.len() - 1].iter().rev().copied().collect();
        sett.extend(mirrored);
    }
    sett
}

/// The frame the stripes are straight in: turned by `-angle` about `centre`.
#[derive(Clone, Copy)]
struct Frame {
    centre: Point,
    cos: f64,
    sin: f64,
}

impl Frame {
    fn to_sett(self, p: Point) -> Point {
        let d = p - self.centre;
        self.centre
            + Vec2::new(
                d.x * self.cos + d.y * self.sin,
                -d.x * self.sin + d.y * self.cos,
            )
    }

    fn to_page(self, p: Point) -> Point {
        let d = p - self.centre;
        self.centre
            + Vec2::new(
                d.x * self.cos - d.y * self.sin,
                d.x * self.sin + d.y * self.cos,
            )
    }
}

/// The stripes of one direction across `from..to` as `(colour, start, end)`, the sett repeated
/// from `from` (upstream `stripes_to_shapes`).
fn bands(sett: &[Stripe], from: f64, to: f64) -> Vec<(usize, f64, f64)> {
    let mut out = Vec::new();
    let mut at = from;
    while at <= to {
        for s in sett {
            out.push((s.colour, at, at + s.width.get()));
            at += s.width.get();
        }
    }
    out
}

/// The tartan fill of the even-odd area of `rings` (page mm): per colour, in the order of its
/// first stripe, the warp rows of its stripes, then the weft rows. Each stripe's part of the area
/// is filled with its rows from where the last part ended: a convex part back and forth, any
/// other joined by travel along its outline (upstream routes each colour's rows through one
/// travel graph of the whole area); `ends.start` begins the first.
#[must_use]
pub fn tartan_fill(rings: &[Vec<Point>], t: &Tartan, ends: TravelEnds) -> Vec<TartanRun> {
    let sett = full_sett(t);
    let points = || rings.iter().flatten();
    let (Some(min_x), Some(max_x), Some(min_y), Some(max_y)) = (
        points().map(|p| p.x).reduce(f64::min),
        points().map(|p| p.x).reduce(f64::max),
        points().map(|p| p.y).reduce(f64::min),
        points().map(|p| p.y).reduce(f64::max),
    ) else {
        return Vec::new();
    };
    if sett.is_empty() {
        return Vec::new();
    }
    // Upstream `_get_rotation_center` and `_get_dimensions`: the bounding box's centre, a square
    // around it reaching every turn of the area, and room for one sett more.
    let centre = Point::new(f64::midpoint(min_x, max_x), f64::midpoint(min_y, max_y));
    let radius = libm::hypot(max_x - min_x, max_y - min_y) / 2.0;
    let sett_width: f64 = sett.iter().map(|s| s.width.get()).sum();
    let spacing = t.row_spacing.get().max(0.1) / 2.0;
    let extra = sett_width.max(4.0 * spacing);
    let (lo, hi) = (-radius - extra, radius + extra);
    let a = t.angle.radians();
    let frame = Frame {
        centre,
        cos: libm::cos(a),
        sin: libm::sin(a),
    };
    let turned: Vec<Vec<Point>> = rings
        .iter()
        .map(|r| r.iter().map(|&p| frame.to_sett(p)).collect())
        .collect();
    let row = ROW_DEGREES * (std::f64::consts::PI / 180.0);
    let along = Vec2::new(libm::cos(row), libm::sin(row));
    let normal = Vec2::new(-along.y, along.x);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a page's rows
    let count = ((hi - lo) / spacing).ceil() as usize + 1;
    let stitch = t.stitch_length;
    let mut colours: Vec<usize> = Vec::new();
    for s in &sett {
        if !colours.contains(&s.colour) {
            colours.push(s.colour);
        }
    }
    let warp = bands(&sett, centre.x + lo, centre.x + hi);
    let weft = bands(&sett, centre.y + lo, centre.y + hi);
    let mut start = ends.start.map(|p| frame.to_sett(p));
    let mut out = Vec::new();
    for &colour in &colours {
        for (weft_rows, stripes) in [(false, &warp), (true, &weft)] {
            for &(_, from, to) in stripes.iter().filter(|b| b.0 == colour) {
                let window = if weft_rows {
                    rect(centre.x + lo, from, centre.x + hi, to)
                } else {
                    rect(from, centre.y + lo, to, centre.y + hi)
                };
                for polygon in intersect(&turned, &window) {
                    let rows = stripe_rows(
                        &polygon,
                        centre,
                        (along, normal),
                        (lo, spacing, count),
                        weft_rows,
                        stitch,
                    );
                    if rows.is_empty() {
                        continue;
                    }
                    let routed = if polygon.holes.is_empty() && convex(&polygon.exterior) {
                        vec![back_and_forth(&rows, start, stitch)]
                    } else {
                        drawn_rows_travel(
                            &Shape::new(&polygon),
                            &rows,
                            TravelEnds { start, end: None },
                            stitch,
                            (row, false),
                        )
                    };
                    for run in routed {
                        start = run.last().copied().or(start);
                        out.push(TartanRun {
                            colour,
                            run: run.into_iter().map(|p| frame.to_page(p)).collect(),
                        });
                    }
                }
            }
        }
    }
    out
}

/// Whether `ring` turns one way only (collinear points allowed).
fn convex(ring: &[Point]) -> bool {
    let n = ring.len();
    let (mut left, mut right) = (false, false);
    for i in 0..n {
        let (a, b, c) = (ring[i], ring[(i + 1) % n], ring[(i + 2) % n]);
        let turn = (b - a).cross(c - b);
        left |= turn > 1e-9;
        right |= turn < -1e-9;
    }
    !(left && right)
}

/// The rows of a convex part sewn back and forth in order, each joined to the next by a straight
/// running stitch, which stays inside the part; begun from the end of the first or last row
/// nearest `start` (Curvyo's: upstream routes every part through its travel graph).
fn back_and_forth(rows: &[Vec<Point>], start: Option<Point>, stitch: Mm) -> Vec<Point> {
    let mut rows: Vec<Vec<Point>> = rows.to_vec();
    if let Some(start) = start {
        let near = |r: &Vec<Point>| {
            r.first()
                .map_or(f64::INFINITY, |p| p.distance(start))
                .min(r.last().map_or(f64::INFINITY, |p| p.distance(start)))
        };
        if rows.last().map_or(f64::INFINITY, near) < rows.first().map_or(f64::INFINITY, near) {
            rows.reverse();
        }
        if let Some(first) = rows.first_mut()
            && first.last().map(|p| p.distance(start)) < first.first().map(|p| p.distance(start))
        {
            first.reverse();
        }
    }
    let mut out: Vec<Point> = Vec::new();
    for mut r in rows {
        if let Some(&end) = out.last() {
            let (a, b) = (r[0].distance(end), r[r.len() - 1].distance(end));
            if b < a {
                r.reverse();
            }
            let join = running_stitch(&[end, r[0]], stitch, RUNNING_TOLERANCE);
            out.extend(join.into_iter().skip(1));
            out.extend(r.into_iter().skip(1));
        } else {
            out = r;
        }
    }
    out
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> [Point; 4] {
    [
        Point::new(x0, y0),
        Point::new(x1, y0),
        Point::new(x1, y1),
        Point::new(x0, y1),
    ]
}

/// The rows of one direction inside `polygon` (upstream `_split_warp_weft` with one row per
/// thread and `_get_segment_lines`): every other line of the diagonal grating, the warp's the
/// even ones and the weft's the odd ones, cut to the polygon and sewn as running stitch.
fn stripe_rows(
    polygon: &Polygon,
    centre: Point,
    (along, normal): (Vec2, Vec2),
    (lo, spacing, count): (f64, f64, usize),
    weft: bool,
    stitch: Mm,
) -> Vec<Vec<Point>> {
    let offsets = polygon.exterior.iter().map(|&p| (p - centre).dot(normal));
    let (Some(near), Some(far)) = (offsets.clone().reduce(f64::min), offsets.reduce(f64::max))
    else {
        return Vec::new();
    };
    let rings: Vec<Vec<Point>> = std::iter::once(polygon.exterior.clone())
        .chain(polygon.holes.iter().cloned())
        .collect();
    #[allow(clippy::cast_precision_loss)] // a page's rows
    let half = count as f64 * spacing;
    let mut rows = Vec::new();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a page's rows
    let first = (((near - lo) / spacing).floor().max(0.0)) as usize;
    for k in first..count {
        #[allow(clippy::cast_precision_loss)] // a page's rows
        let offset = lo + k as f64 * spacing;
        if offset > far {
            break;
        }
        if (k % 2 == 1) != weft {
            continue;
        }
        let base = centre + normal * offset;
        let (a, b) = (base - along * half, base + along * half);
        for (p, q) in segment_inside(&rings, a, b) {
            if p.distance(q) < 0.05 {
                continue;
            }
            rows.push(running_stitch(&[p, q], stitch, RUNNING_TOLERANCE));
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(side: f64) -> Vec<Point> {
        vec![
            Point::new(0.0, 0.0),
            Point::new(side, 0.0),
            Point::new(side, side),
            Point::new(0.0, side),
        ]
    }

    fn red_black(symmetric: bool) -> Tartan {
        Tartan {
            sett: vec![
                Stripe {
                    colour: 0,
                    width: Mm::new(10.0).unwrap(),
                },
                Stripe {
                    colour: 1,
                    width: Mm::new(5.0).unwrap(),
                },
            ],
            symmetric,
            angle: Angle::from_degrees(0.0).unwrap(),
            row_spacing: Mm::new(0.6).unwrap(),
            stitch_length: Mm::new(3.0).unwrap(),
        }
    }

    #[test]
    fn a_symmetric_sett_mirrors_without_repeating_its_pivots() {
        let mut t = red_black(true);
        t.sett.push(Stripe {
            colour: 2,
            width: Mm::new(2.0).unwrap(),
        });
        let colours: Vec<usize> = full_sett(&t).iter().map(|s| s.colour).collect();
        assert_eq!(colours, vec![0, 1, 2, 1]);
    }

    #[test]
    fn every_red_row_lies_in_a_red_stripe() {
        // Criterion 151: sett red 10 mm and black 5 mm, Symmetric off, Angle 0.
        let t = red_black(false);
        let runs = tartan_fill(&[square(60.0)], &t, TravelEnds::default());
        let colours: Vec<usize> = runs.iter().map(|r| r.colour).collect();
        let first_black = colours.iter().position(|&c| c == 1).unwrap();
        assert!(colours[..first_black].iter().all(|&c| c == 0));
        assert!(
            colours[first_black..].iter().all(|&c| c == 1),
            "one block per colour"
        );
        // The sett starts at the square's far corner; a point is red when its x or y lies in a
        // red stripe of that sett.
        let radius = libm::hypot(60.0, 60.0) / 2.0;
        let origin = 30.0 - radius - 15.0;
        let red = |v: f64| {
            (v - origin).rem_euclid(15.0) <= 10.0 + 0.1
                || (v - origin).rem_euclid(15.0) >= 15.0 - 0.1
        };
        for r in runs.iter().filter(|r| r.colour == 0) {
            for p in &r.run {
                assert!(red(p.x) || red(p.y), "{p:?}");
                assert!(p.x > -0.1 && p.x < 60.1 && p.y > -0.1 && p.y < 60.1);
            }
        }
    }
}
