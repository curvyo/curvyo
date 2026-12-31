//! The path direction marks of the Show path direction view: arrows along each outline, a ring at
//! its start and a bar at the end of an open one (`specs/0172-node-edit-overhaul` criteria 21 to 26,
//! UX notes section 5). Pure geometry: the outlines come in, a draw list goes out.

use curvyo_document_core::{Point, Vec2, ViewTransform};

use crate::glyphs::{DrawList, push_thick_line, ring};
use crate::theme;

/// A segment at least this long on screen gets an arrow at its middle (screen pixels).
pub const LONG_SEGMENT_PX: f64 = 24.0;
/// A run of short segments gets an arrow every this many pixels of its length.
pub const RUN_ARROW_EVERY_PX: f64 = 96.0;
/// The first arrow of a run sits this far from the run's start; a shorter run gets none.
pub const RUN_FIRST_PX: f64 = 48.0;
/// At most this many arrows are drawn, the ones nearest the viewport centre.
pub const ARROW_CAP: usize = 400;
/// The start ring's outer diameter.
pub const START_RING_PX: f64 = 26.0;
/// The end bar's length.
pub const END_BAR_PX: f64 = 26.0;
/// The chevron: apex ahead of the anchor point, arm depth and half width.
const CHEVRON_AHEAD_PX: f64 = 2.5;
const CHEVRON_BACK_PX: f64 = 5.0;
const CHEVRON_LINE_PX: f64 = 1.5;
const CASING_EXTRA_PX: f64 = 2.0;

/// One outline as the view reads it: each node's point, incoming and outgoing handle, and whether
/// it is closed.
#[derive(Debug, Clone, PartialEq)]
pub struct DirectionOutline {
    /// `(point, handle_in, handle_out)` in document millimetres, handles relative to the point.
    pub nodes: Vec<(Point, Vec2, Vec2)>,
    /// Whether the last node connects back to the first.
    pub closed: bool,
}

/// Where the marks go, in document millimetres.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DirectionMarks {
    /// An arrow: its anchor point and unit direction.
    pub arrows: Vec<(Point, Vec2)>,
    /// The first node of every outline.
    pub starts: Vec<Point>,
    /// The last node of every open outline and the unit direction of the path there.
    pub ends: Vec<(Point, Vec2)>,
}

/// A flattened segment: points in document space, its length in screen pixels.
struct Flat {
    points: Vec<Point>,
    length_px: f64,
}

#[allow(clippy::many_single_char_names)] // the Bernstein weights a to d
fn cubic(p0: Point, p1: Point, p2: Point, p3: Point, t: f64) -> Point {
    let u = 1.0 - t;
    let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
    Point::new(
        a * p0.x + b * p1.x + c * p2.x + d * p3.x,
        a * p0.y + b * p1.y + c * p2.y + d * p3.y,
    )
}

#[allow(clippy::cast_precision_loss)] // a step count of at most 64
fn flatten(from: (Point, Vec2, Vec2), to: (Point, Vec2, Vec2), scale: f64) -> Flat {
    let c1 = from.0.translated(from.2);
    let c2 = to.0.translated(to.1);
    let polygon_px =
        (from.0.vector_to(c1).length() + c1.vector_to(c2).length() + c2.vector_to(to.0).length())
            * scale;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let steps = ((polygon_px / 6.0).ceil() as usize).clamp(1, 64);
    let points: Vec<Point> = (0..=steps)
        .map(|i| cubic(from.0, c1, c2, to.0, i as f64 / steps as f64))
        .collect();
    let length_px = points
        .windows(2)
        .map(|w| w[0].vector_to(w[1]).length())
        .sum::<f64>()
        * scale;
    Flat { points, length_px }
}

/// The point at `distance_px` along `points` (document space) and the unit direction there.
fn along(points: &[Point], scale: f64, distance_px: f64) -> Option<(Point, Vec2)> {
    let mut left = distance_px / scale;
    for w in points.windows(2) {
        let v = w[0].vector_to(w[1]);
        let len = v.length();
        if len <= 0.0 {
            continue;
        }
        if left <= len {
            let t = left / len;
            return Some((
                Point::new(w[0].x + v.x * t, w[0].y + v.y * t),
                Vec2::new(v.x / len, v.y / len),
            ));
        }
        left -= len;
    }
    let w = points
        .windows(2)
        .rev()
        .find(|w| w[0].vector_to(w[1]).length() > 0.0)?;
    let v = w[0].vector_to(w[1]);
    let len = v.length();
    Some((w[1], Vec2::new(v.x / len, v.y / len)))
}

/// The marks of `outlines` at `view` for a canvas of `viewport_px` pixels.
#[must_use]
pub fn direction_marks(
    outlines: &[DirectionOutline],
    view: ViewTransform,
    viewport_px: (f64, f64),
) -> DirectionMarks {
    let scale = view.scale();
    let inside = |p: Point| {
        let (x, y) = view.document_to_screen(p);
        x >= 0.0 && y >= 0.0 && x <= viewport_px.0 && y <= viewport_px.1
    };
    let centre = Point::new(viewport_px.0 / 2.0, viewport_px.1 / 2.0);
    let mut marks = DirectionMarks::default();
    let mut arrows: Vec<(f64, Point, Vec2)> = Vec::new();
    for outline in outlines {
        let n = outline.nodes.len();
        let Some(first) = outline.nodes.first() else {
            continue;
        };
        marks.starts.push(first.0);
        let segment_count = if outline.closed {
            n
        } else {
            n.saturating_sub(1)
        };
        let flats: Vec<Flat> = (0..segment_count)
            .map(|i| flatten(outline.nodes[i], outline.nodes[(i + 1) % n], scale))
            .collect();
        if !outline.closed
            && let Some(last) = flats.last()
            && let Some((point, dir)) = along(&last.points, scale, last.length_px)
        {
            marks.ends.push((point, dir));
        }
        let mut run: Vec<&Flat> = Vec::new();
        let flush = |run: &mut Vec<&Flat>, arrows: &mut Vec<(f64, Point, Vec2)>| {
            let total: f64 = run.iter().map(|f| f.length_px).sum();
            let mut at = RUN_FIRST_PX;
            while at < total {
                let mut rest = at;
                for flat in run.iter() {
                    if rest <= flat.length_px {
                        if let Some((p, d)) = along(&flat.points, scale, rest)
                            && inside(p)
                        {
                            arrows.push((0.0, p, d));
                        }
                        break;
                    }
                    rest -= flat.length_px;
                }
                at += RUN_ARROW_EVERY_PX;
            }
            run.clear();
        };
        for flat in &flats {
            if flat.length_px < LONG_SEGMENT_PX {
                run.push(flat);
                continue;
            }
            flush(&mut run, &mut arrows);
            if let Some((p, d)) = along(&flat.points, scale, flat.length_px / 2.0)
                && inside(p)
            {
                arrows.push((0.0, p, d));
            } else {
                // The middle is off screen: the arrow goes to the middle of the visible part.
                let visible: Vec<usize> = (0..flat.points.len())
                    .filter(|&i| inside(flat.points[i]))
                    .collect();
                if let Some(&i) = visible.get(visible.len() / 2) {
                    let j = if i + 1 < flat.points.len() { i } else { i - 1 };
                    let v = flat.points[j].vector_to(flat.points[j + 1]);
                    let len = v.length();
                    if len > 0.0 {
                        arrows.push((0.0, flat.points[i], Vec2::new(v.x / len, v.y / len)));
                    }
                }
            }
        }
        flush(&mut run, &mut arrows);
    }
    for entry in &mut arrows {
        let (x, y) = view.document_to_screen(entry.1);
        entry.0 = libm::hypot(x - centre.x, y - centre.y);
    }
    arrows.sort_by(|a, b| a.0.total_cmp(&b.0));
    arrows.truncate(ARROW_CAP);
    marks.arrows = arrows.into_iter().map(|(_, p, d)| (p, d)).collect();
    marks
}

/// The marks as a draw list: white casing first, then `--direction-mark` (the accent), sizes in
/// screen pixels at every zoom.
#[must_use]
pub fn build_direction_marks(view: ViewTransform, marks: &DirectionMarks) -> DrawList {
    let px = 1.0 / view.scale();
    let mut list = DrawList::default();
    let accent = theme::ACCENT;
    let casing = theme::SELECTION_CASING;
    for &(at, dir) in &marks.arrows {
        let normal = Vec2::new(-dir.y, dir.x);
        let apex = at.translated(Vec2::new(
            dir.x * CHEVRON_AHEAD_PX * px,
            dir.y * CHEVRON_AHEAD_PX * px,
        ));
        let arms = [1.0, -1.0].map(|side| {
            Point::new(
                apex.x - dir.x * CHEVRON_BACK_PX * px + normal.x * side * CHEVRON_BACK_PX * px,
                apex.y - dir.y * CHEVRON_BACK_PX * px + normal.y * side * CHEVRON_BACK_PX * px,
            )
        });
        for (width, color) in [
            (CHEVRON_LINE_PX + CASING_EXTRA_PX, casing),
            (CHEVRON_LINE_PX, accent),
        ] {
            for arm in arms {
                push_thick_line(&mut list, arm, apex, width * px, color);
            }
        }
    }
    for &(at, dir) in &marks.ends {
        let normal = Vec2::new(-dir.y, dir.x);
        let half = END_BAR_PX / 2.0 * px;
        let (a, b) = (
            Point::new(at.x - normal.x * half, at.y - normal.y * half),
            Point::new(at.x + normal.x * half, at.y + normal.y * half),
        );
        push_thick_line(&mut list, a, b, (3.0 + CASING_EXTRA_PX) * px, casing);
        push_thick_line(&mut list, a, b, 3.0 * px, accent);
    }
    for &at in &marks.starts {
        list.extend(ring(
            at,
            (START_RING_PX + 1.0) * px,
            (2.0 + CASING_EXTRA_PX) * px,
            casing,
        ));
        list.extend(ring(at, START_RING_PX * px, 2.0 * px, accent));
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(points: &[(f64, f64)]) -> DirectionOutline {
        DirectionOutline {
            nodes: points
                .iter()
                .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
                .collect(),
            closed: false,
        }
    }

    fn view(scale: f64, origin: (f64, f64)) -> ViewTransform {
        ViewTransform::new(scale, Point::new(origin.0, origin.1))
    }

    /// AC 21: three 100 mm segments at 100 % (3.78 px per mm): three arrows first to last.
    #[test]
    fn three_long_segments_get_three_arrows_pointing_first_to_last() {
        let outline = line(&[(0.0, 0.0), (100.0, 0.0), (200.0, 0.0), (300.0, 0.0)]);
        let marks = direction_marks(&[outline], view(3.78, (-10.0, -10.0)), (1400.0, 200.0));
        assert_eq!(marks.arrows.len(), 3);
        assert!(
            marks
                .arrows
                .iter()
                .all(|&(_, d)| (d.x - 1.0).abs() < 1e-9 && d.y.abs() < 1e-9)
        );
        let mut xs: Vec<f64> = marks.arrows.iter().map(|&(p, _)| p.x).collect();
        xs.sort_by(f64::total_cmp);
        assert_eq!(xs, vec![50.0, 150.0, 250.0]);
        assert_eq!(marks.starts, vec![Point::new(0.0, 0.0)]);
        assert_eq!(marks.ends.len(), 1);
    }

    /// AC 21 (c): the midpoints are off screen, each visible part carries one arrow.
    #[test]
    fn a_segment_whose_middle_is_off_screen_gets_an_arrow_in_its_visible_part() {
        let outline = line(&[(-1000.0, 0.0), (1000.0, 0.0)]);
        let marks = direction_marks(&[outline], view(1.0, (0.0, -10.0)), (200.0, 100.0));
        assert_eq!(marks.arrows.len(), 1);
        assert!(marks.arrows[0].0.x >= 0.0 && marks.arrows[0].0.x <= 200.0);
    }

    /// AC 21 (b): 300 nodes of 0.5 mm at 100 %: an arrow about every 96 px.
    #[test]
    fn a_run_of_short_segments_gets_an_arrow_every_96_pixels() {
        let points: Vec<(f64, f64)> = (0..300).map(|i| (f64::from(i) * 0.5, 0.0)).collect();
        let marks = direction_marks(&[line(&points)], view(3.78, (-5.0, -5.0)), (2000.0, 100.0));
        // 149.5 mm = 565 px: arrows at 48, 144, ..., below 565.
        assert_eq!(marks.arrows.len(), 6);
        let mut xs: Vec<f64> = marks.arrows.iter().map(|&(p, _)| p.x).collect();
        xs.sort_by(f64::total_cmp);
        let pitch = (xs[1] - xs[0]) * 3.78;
        assert!((pitch - 96.0).abs() < 1e-6, "{pitch}");
        let short = direction_marks(
            &[line(&points[..20])],
            view(3.78, (-5.0, -5.0)),
            (2000.0, 100.0),
        );
        assert!(short.arrows.is_empty(), "a run under 48 px gets none");
    }

    /// AC 22, 26: a ring per outline, an end bar only for open ones.
    #[test]
    fn every_outline_has_its_own_start_and_a_closed_one_no_end() {
        let mut closed = line(&[(0.0, 0.0), (50.0, 0.0), (50.0, 50.0)]);
        closed.closed = true;
        let open = line(&[(100.0, 0.0), (150.0, 0.0)]);
        let marks = direction_marks(&[closed, open], view(3.78, (-10.0, -10.0)), (800.0, 300.0));
        assert_eq!(marks.starts.len(), 2);
        assert_eq!(marks.ends.len(), 1);
    }

    /// AC 24: the cap keeps the start marks and the arrows nearest the centre.
    #[test]
    fn the_cap_keeps_four_hundred_arrows_and_every_start() {
        let points: Vec<(f64, f64)> = (0..1000).map(|i| (f64::from(i) * 10.0, 0.0)).collect();
        let marks = direction_marks(
            &[line(&points)],
            view(3.78, (-10.0, -10.0)),
            (40000.0, 100.0),
        );
        assert_eq!(marks.arrows.len(), ARROW_CAP);
        assert_eq!(marks.starts.len(), 1);
        let list = build_direction_marks(view(3.78, (0.0, 0.0)), &marks);
        assert!(list.triangle_count() > 0);
    }
}
