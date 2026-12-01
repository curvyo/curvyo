// SPDX-License-Identifier: GPL-3.0-or-later
// Ported from Ink/Stitch `lib/stitches/guided_fill.py` (`extend_line`, `prepare_copy_guide`,
// `_get_direction_and_start_row`, `intersect_region_with_grating_guideline`,
// `_stagger_and_cut_segments`, `_apply_stagger`, `_linestring_to_segments`;
// https://github.com/inkstitch/inkstitch); Copyright (c) 2010 Authors (see git history); changed
// for Curvyo (see `NOTICE.md`).

//! The guided fill (`specs/0160-embroidery` criterion 82): rows that follow a guide line, made by
//! copying the guide along its normal (or passed in as parallel offsets), each stitched from a
//! staggered start and cut to the area, the rows pulled into sections back and forth.

use kurbo::{Point, Vec2};

use crate::line::Line;
use crate::polygon::ring_contains;
use crate::tatami_fill::{per_polygon, stitched_rows_travel};
use crate::{Mm, Tatami, TravelEnds, tatami_fill, tatami_fill_travel};

/// The numbers of a guided fill (criterion 82).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Guided {
    /// The distance between rows.
    pub row_spacing: Mm,
    /// The stitch length along a row.
    pub max_stitch: Mm,
    /// The rows before the stitch positions repeat.
    pub staggers: u8,
}

/// The bounds of `rings`.
fn bounds(rings: &[Vec<Point>]) -> Option<(Point, Point)> {
    let mut points = rings.iter().flatten();
    let first = *points.next()?;
    Some(points.fold((first, first), |(lo, hi), p| {
        (
            Point::new(lo.x.min(p.x), lo.y.min(p.y)),
            Point::new(hi.x.max(p.x), hi.y.max(p.y)),
        )
    }))
}

/// `guide` lengthened at both ends along the line from its start to its end, far enough to reach
/// across the area's bounds from either end (upstream `extend_line`, without its random jitter).
#[must_use]
pub fn extend_guide(guide: &[Point], rings: &[Vec<Point>]) -> Vec<Point> {
    let (Some(&start), Some(&end), Some((lo, hi))) = (guide.first(), guide.last(), bounds(rings))
    else {
        return guide.to_vec();
    };
    let chord = end - start;
    if chord.hypot() == 0.0 {
        return guide.to_vec();
    }
    let direction = chord / chord.hypot();
    let corners = [lo, Point::new(hi.x, lo.y), hi, Point::new(lo.x, hi.y)];
    let farthest = |p: Point| corners.iter().map(|c| c.distance(p)).fold(0.0, f64::max);
    let length = farthest(start).max(farthest(end));
    let mut out = vec![start - direction * length];
    out.extend_from_slice(guide);
    out.push(end + direction * length);
    out
}

/// The left normal of the guide's chord on the page (upstream `rotate_left` of its unit
/// direction), the direction Copy shifts the guide.
fn copy_direction(guide: &[Point]) -> Option<Vec2> {
    let chord = *guide.last()? - *guide.first()?;
    let length = chord.hypot();
    (length > 0.0).then(|| Vec2::new(chord.y, -chord.x) / length)
}

/// Copy's rows: the guide extended and shifted along its normal by whole multiples of the row
/// spacing, the unshifted guide among them, in order of the shift, each meeting the area's bounds
/// (upstream `intersect_region_with_grating_guideline` with strategy 0).
#[must_use]
pub fn guided_copy_rows(rings: &[Vec<Point>], guide: &[Point], row_spacing: Mm) -> Vec<Vec<Point>> {
    let (Some(normal), Some((lo, hi))) = (copy_direction(guide), bounds(rings)) else {
        return Vec::new();
    };
    let spacing = row_spacing.get().max(0.1);
    let line = extend_guide(guide, rings);
    let along = |p: &Point| p.to_vec2().dot(normal);
    let corners = [lo, Point::new(hi.x, lo.y), hi, Point::new(lo.x, hi.y)];
    let (area_lo, area_hi) = corners
        .iter()
        .map(along)
        .fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(v), b.max(v)));
    let (line_lo, line_hi) = line
        .iter()
        .map(along)
        .fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(v), b.max(v)));
    #[allow(clippy::cast_possible_truncation)] // bounded by the area's size over the spacing
    let (first, last) = (
        ((area_lo - line_hi) / spacing).floor() as i64,
        ((area_hi - line_lo) / spacing).ceil() as i64,
    );
    #[allow(clippy::cast_precision_loss)] // row numbers, far below 2^52
    (first..=last)
        .map(|k| {
            let shift = normal * (k as f64 * spacing);
            line.iter().map(|&p| p + shift).collect()
        })
        .collect()
}

/// The parts of `row` inside the even-odd area of `rings`, as distances along it (upstream
/// `_linestring_to_segments`: cut where the row crosses the outline, a part kept when its middle
/// lies inside).
pub(crate) fn inside_parts(row: &Line, rings: &[Line]) -> Vec<(f64, f64)> {
    let mut cuts: Vec<f64> = rings
        .iter()
        .flat_map(|ring| row.crossings(ring).into_iter().map(|(d, _)| d))
        .collect();
    cuts.push(0.0);
    cuts.push(row.length());
    cuts.sort_by(f64::total_cmp);
    cuts.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    let open: Vec<Vec<Point>> = rings
        .iter()
        .map(|r| r.points()[..r.points().len().saturating_sub(1)].to_vec())
        .collect();
    let inside = |p: Point| open.iter().filter(|r| ring_contains(r, p)).count() % 2 == 1;
    cuts.windows(2)
        .filter(|w| w[1] - w[0] > 1e-9 && inside(row.interpolate(f64::midpoint(w[0], w[1]))))
        .map(|w| (w[0], w[1]))
        .collect()
}

/// The needle points of row `i` inside the area: from `start` on, every `step` along the row,
/// with each part's ends where it crosses the outline (upstream `_apply_stagger` then
/// `_linestring_to_segments`; fixed steps, as upstream's stagger positions, Proposal).
fn stitched_parts(row: &Line, parts: &[(f64, f64)], start: f64, step: f64) -> Vec<Vec<Point>> {
    parts
        .iter()
        .map(|&(from, to)| {
            let mut points = vec![row.interpolate(from)];
            let mut d = start + ((from - start) / step).floor() * step;
            while d <= from {
                d += step;
            }
            while d < to {
                points.push(row.interpolate(d));
                d += step;
            }
            points.push(row.interpolate(to));
            Line::new(&points).points().to_vec()
        })
        .filter(|p| p.len() >= 2)
        .collect()
}

/// Whether `next` continues the section that `previous` ends: its nearer end close to the
/// previous end and the join between them inside the area.
fn joins(previous: &[Point], next: &[Point], reach: f64, inside: &dyn Fn(Point) -> bool) -> bool {
    let (Some(&end), Some(&a), Some(&b)) = (previous.last(), next.first(), next.last()) else {
        return false;
    };
    let near = if end.distance(a) <= end.distance(b) {
        a
    } else {
        b
    };
    end.distance(near) <= reach && inside(end.midpoint(near))
}

/// Each row of `rows` stitched from its staggered start and cut to the even-odd area of `rings`:
/// per row its parts inside the area, in order along the row (upstream
/// `_stagger_and_cut_segments`).
fn stitched_rows(rings: &[Vec<Point>], rows: &[Vec<Point>], g: &Guided) -> Vec<Vec<Vec<Point>>> {
    let step = g.max_stitch.get().max(0.1);
    let staggers = f64::from(g.staggers.max(1));
    let closed = closed_rings(rings);
    let mut stitched: Vec<Vec<Vec<Point>>> = Vec::new();
    for row in rows {
        let line = Line::new(row);
        let parts = inside_parts(&line, &closed);
        if parts.is_empty() {
            continue;
        }
        #[allow(clippy::cast_precision_loss)] // a row count
        let i = stitched.len() as f64;
        let start = ((i / staggers) % 1.0) * step;
        stitched.push(stitched_parts(&line, &parts, start, step));
    }
    stitched
}

/// The rings of an area as closed lines.
fn closed_rings(rings: &[Vec<Point>]) -> Vec<Line> {
    rings
        .iter()
        .filter(|r| r.len() >= 3)
        .map(|r| {
            let mut points = r.clone();
            points.push(r[0]);
            Line::new(&points)
        })
        .collect()
}

/// The guided fill of the even-odd area of `rings` along `rows` (in order across the area): each
/// row stitched from its staggered start and cut to the area, the parts pulled into sections
/// sewn back and forth, one needle point list per section, a section entered by a jump as the
/// tatami's are (`adrs.md` EM21; upstream's travel graph is slice 9).
#[must_use]
pub fn guided_fill(rings: &[Vec<Point>], rows: &[Vec<Point>], g: &Guided) -> Vec<Vec<Point>> {
    let spacing = g.row_spacing.get().max(0.1);
    let closed = closed_rings(rings);
    let open: Vec<&Vec<Point>> = rings.iter().filter(|r| r.len() >= 3).collect();
    // A join between two row ends on the outline runs along it: on the outline counts as inside.
    let on_outline = |p: Point| closed.iter().any(|r| r.nearest(p).1.distance(p) < 1e-6);
    let inside =
        |p: Point| open.iter().filter(|r| ring_contains(r, p)).count() % 2 == 1 || on_outline(p);
    let mut stitched = stitched_rows(rings, rows, g);
    // Pull the first part off each row in turn while it continues the section (as the tatami's
    // `pull_runs`), alternating the direction.
    let reach = (5.0 * spacing).max(1.0);
    for row in &mut stitched {
        row.reverse();
    }
    let mut sections = Vec::new();
    while stitched.iter().any(|r| !r.is_empty()) {
        let mut section: Vec<Point> = Vec::new();
        for row in &mut stitched {
            let Some(next) = row.last() else {
                continue;
            };
            if !section.is_empty() && !joins(&section, next, reach, &inside) {
                break;
            }
            let mut next = row.pop().unwrap_or_default();
            if let (Some(&end), Some(&a), Some(&b)) = (section.last(), next.first(), next.last())
                && end.distance(b) < end.distance(a)
            {
                next.reverse();
            }
            section.extend(next);
        }
        stitched.retain(|r| !r.is_empty());
        if section.len() >= 2 {
            sections.push(section);
        }
    }
    sections
}

/// The guided fill of `rings` along `rows` with Travel on (upstream `guided_fill`'s graph per
/// connected part, `adrs.md` EM21, EM41): per polygon the stitched row parts joined by travel
/// with underpath, from `ends.start` to `ends.end`.
#[must_use]
pub fn guided_fill_travel(
    rings: &[Vec<Point>],
    rows: &[Vec<Point>],
    g: &Guided,
    ends: TravelEnds,
) -> Vec<Vec<Point>> {
    per_polygon(rings, ends, &mut |shape, ends| {
        let parts: Vec<Vec<Point>> = stitched_rows(&shape.rings, rows, g)
            .into_iter()
            .flatten()
            .collect();
        stitched_rows_travel(shape, &parts, ends, g.max_stitch)
    })
}

/// The fill of an area without a guide line with Travel on: the tatami at angle 0 with travel
/// (upstream `fallback`).
#[must_use]
pub fn guided_fallback_travel(
    rings: &[Vec<Point>],
    g: &Guided,
    ends: TravelEnds,
) -> Vec<Vec<Point>> {
    tatami_fill_travel(rings, &fallback_tatami(g), ends)
}

/// The fill of an area without a guide line: a tatami at angle 0 with the guided numbers
/// (upstream `fallback`, criterion 82).
#[must_use]
pub fn guided_fallback(rings: &[Vec<Point>], g: &Guided) -> Vec<Vec<Point>> {
    tatami_fill(rings, &fallback_tatami(g))
}

/// The tatami numbers of the fallback: angle 0 with the guided numbers.
fn fallback_tatami(g: &Guided) -> Tatami {
    Tatami {
        angle: crate::Angle::default(),
        row_spacing: g.row_spacing,
        end_row_spacing: None,
        max_stitch: g.max_stitch,
        staggers: g.staggers,
    }
}

#[cfg(test)]
#[path = "guided_fill_tests.rs"]
mod tests;
